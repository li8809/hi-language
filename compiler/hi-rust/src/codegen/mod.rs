//! 代码生成器：AST → LLVM IR（inkwell 0.5 / LLVM 18）
//!
//! 策略：
//!   - 局部变量一律 alloca（简化递归/循环/作用域）。
//!   - print/println 通过 libc printf 实现。
//!   - 用户的 main 生成为 hi_main，再生成 C main 包装调用。
//!   - 动态列表运行时表示：{ data: *mut T, len: i64, cap: i64 }。

// LLVM 18 opaque pointer 下 ptr_type 已废弃，但为兼容多版本 inkwell 保留调用
#![allow(deprecated)]

use crate::error::{HiError, HiResult, SourcePos};
use crate::parser::ast::*;
use inkwell::basic_block::BasicBlock;
use inkwell::builder::Builder;
use inkwell::context::Context;
use inkwell::module::Module;
use inkwell::types::{BasicMetadataTypeEnum, BasicType, BasicTypeEnum, StructType};
use inkwell::values::{
    BasicMetadataValueEnum, BasicValueEnum, FloatValue, FunctionValue, IntValue, PointerValue,
};
use inkwell::{AddressSpace, AtomicOrdering, AtomicRMWBinOp, FloatPredicate, IntPredicate};
use std::collections::HashMap;

fn addr() -> AddressSpace {
    AddressSpace::default()
}

/// 变量槽：alloca 指针 + Hi 类型
#[derive(Clone)]
struct VarSlot<'ctx> {
    ptr: PointerValue<'ctx>,
    ty: Type,
    owned: bool,
    /// K4：该槽是否指向「hi 运行时 malloc 出来的堆字符串」。
    /// `str` 在 0.1.8 里不区分常量与堆缓冲（都是 `i8*`），而 `free_str` 只能释放堆。
    /// 这里记录一个保守的静态判定：只有来源可追溯到堆生产函数（或沿别名传播）才置真，
    /// `free_str` 仅对这类槽真正调用 `free`，其余按 no-op 处理——与 hic 端
    /// （`free_str` 不发射 `free`）行为一致，避免 `free(): invalid pointer`。
    heap: bool,
}

impl<'ctx> VarSlot<'ctx> {
    fn llvm_ty(&self, cg: &CodeGen<'ctx>) -> HiResult<BasicTypeEnum<'ctx>> {
        cg.llvm_type(&self.ty)
    }
}

pub struct CodeGen<'ctx> {
    pub context: &'ctx Context,
    pub module: Module<'ctx>,
    builder: Builder<'ctx>,
    scopes: Vec<HashMap<String, VarSlot<'ctx>>>,
    functions: HashMap<String, FunctionValue<'ctx>>,
    structs: HashMap<String, (StructType<'ctx>, Vec<Field>)>,
    current_ret: Type,
    current_entry: Option<BasicBlock<'ctx>>,
    printf_fn: FunctionValue<'ctx>,
    malloc_fn: FunctionValue<'ctx>,
    free_fn: FunctionValue<'ctx>,
    /// 0.1.19 BUG-005: argv(i) 返回独立副本用 strdup
    strdup_fn: FunctionValue<'ctx>,
    /// 列表运行时类型 {data: ptr, len: i64, cap: i64}，全模块共享同一实例
    list_ty: StructType<'ctx>,
    /// pthread_create: i32(ptr, ptr, ptr, ptr)
    pthread_create_fn: FunctionValue<'ctx>,
    /// pthread_join: i32(i64, ptr)
    pthread_join_fn: FunctionValue<'ctx>,
    /// 函数签名表：name -> (params, ret)，用于生成线程 thunk
    func_sigs: HashMap<String, (Vec<Type>, Type)>,
    /// v4.0 FFI：外部 C 函数表 hi名 -> (LLVM函数, link_name)
    externs: HashMap<String, (FunctionValue<'ctx>, String)>,
    /// 已生成的线程 thunk 缓存：name -> FunctionValue
    thunks: HashMap<String, FunctionValue<'ctx>>,
    /// 原子槽数组 [1024 x i64]（全局，跨线程共享）；句柄为索引
    atomics: PointerValue<'ctx>,
    /// 原子槽分配计数器（全局 i64），用 atomicrmw 分配，线程安全
    atomic_counter: PointerValue<'ctx>,
    /// 并行 for 生成的 worker 函数计数（用于唯一命名）
    pfor_count: usize,
    /// 循环上下文栈：(continue 目标块, break 目标块)，供 break/continue 跳转（v1.9.4）
    loop_stack: Vec<(BasicBlock<'ctx>, BasicBlock<'ctx>)>,
    current_params: Vec<String>,
    steals: std::collections::HashMap<String, Vec<usize>>,
    /// 0.2 #9：闭包对象类型 { ptr fn, ptr env }
    closure_ty: StructType<'ctx>,
    /// 0.2 #9：隐藏 lambda 函数捕获表：name -> [(变量名, 类型)]
    lambda_captures: HashMap<String, Vec<(String, Type)>>,
    /// 0.2 #9：具名函数的统一 ABI thunk 缓存（i64(ptr env, i64 a0, ...)）
    fn_thunks: HashMap<String, FunctionValue<'ctx>>,
    /// 0.2 #9：正在生成 lambda thunk 时的真实返回类型（Some 时 return 需打包为 i64）
    lambda_ret: Option<Type>,
    /// 0.2 #12：SIGTERM/SIGINT 停止标志处理器（延迟生成，唯一实例）
    sig_handler: Option<FunctionValue<'ctx>>,
}

impl<'ctx> CodeGen<'ctx> {
    pub fn new(context: &'ctx Context, module_name: &str) -> HiResult<Self> {
        let module = context.create_module(module_name);
        let builder = context.create_builder();
        let i32_type = context.i32_type();
        let i8_ptr = context.i8_type().ptr_type(addr());
        let list_ty = context.struct_type(
            &[i8_ptr.into(), context.i64_type().into(), context.i64_type().into()],
            false,
        );

        let printf_type = i32_type.fn_type(&[i8_ptr.into()], true);
        let printf_fn = module.add_function("printf", printf_type, None);
        let malloc_type = i8_ptr.fn_type(&[context.i64_type().into()], false);
        let malloc_fn = module.add_function("malloc", malloc_type, None);
        let free_type = context.void_type().fn_type(&[i8_ptr.into()], false);
        let free_fn = module.add_function("free", free_type, None);
        let strdup_type = i8_ptr.fn_type(&[i8_ptr.into()], false);
        let strdup_fn = module.add_function("strdup", strdup_type, None);

        // 原子计数基础设施：全局 [1024 x i64] 槽数组 + 分配计数器。
        // 二者均为模块级全局，跨线程共享；句柄即槽索引（i64 标量）。
        let i64t = context.i64_type();
        let atomics_ty = i64t.array_type(1024);
        let atomics = module.add_global(atomics_ty, Some(addr()), "hi_atomics");
        let _ = atomics.set_initializer(&atomics_ty.const_zero());
        let atomic_counter = module.add_global(i64t, Some(addr()), "hi_atomic_counter");
        let _ = atomic_counter.set_initializer(&i64t.const_zero());

        // v1.9.0: 命令行参数全局，需在 gen_expr 之前存在（gen_main_wrapper 在 generate 末尾才运行）。
        let argc_g = module.add_global(i32_type, Some(addr()), "hi_argc");
        let _ = argc_g.set_initializer(&i32_type.const_zero());
        let argv_ty_global = i8_ptr.ptr_type(addr());
        let argv_g = module.add_global(argv_ty_global, Some(addr()), "hi_argv");
        let _ = argv_g.set_initializer(&argv_ty_global.const_null());

        // v1.9.30: 最近一次网络请求状态码（net_status 读取）
        let net_status_g = module.add_global(context.i64_type(), Some(addr()), "hi_net_status");
        let _ = net_status_g.set_initializer(&context.i64_type().const_zero());

        // 文本处理所需的 libc 函数（自举基础设施），按需从 module 取用
        module.add_function(
            "strlen",
            context.i64_type().fn_type(&[i8_ptr.into()], false),
            None,
        );
        module.add_function(
            "memcpy",
            i8_ptr.fn_type(&[i8_ptr.into(), i8_ptr.into(), context.i64_type().into()], false),
            None,
        );
        module.add_function(
            "fopen",
            i8_ptr.fn_type(&[i8_ptr.into(), i8_ptr.into()], false),
            None,
        );
        module.add_function(
            "fseek",
            i32_type.fn_type(&[i8_ptr.into(), context.i64_type().into(), i32_type.into()], false),
            None,
        );
        module.add_function(
            "ftell",
            context.i64_type().fn_type(&[i8_ptr.into()], false),
            None,
        );
        module.add_function(
            "fread",
            context.i64_type().fn_type(
                &[i8_ptr.into(), context.i64_type().into(), context.i64_type().into(), i8_ptr.into()],
                false,
            ),
            None,
        );
        module.add_function(
            "fclose",
            i32_type.fn_type(&[i8_ptr.into()], false),
            None,
        );
        // 更多自举/标准库原语所需 libc
        module.add_function(
            "fwrite",
            context.i64_type().fn_type(
                &[i8_ptr.into(), context.i64_type().into(), context.i64_type().into(), i8_ptr.into()],
                false,
            ),
            None,
        );
        module.add_function(
            "strtoll",
            context.i64_type().fn_type(&[i8_ptr.into(), i8_ptr.into(), i32_type.into()], false),
            None,
        );
        module.add_function(
            "sprintf",
            i32_type.fn_type(&[i8_ptr.into(), i8_ptr.into()], true),
            None,
        );
        // v1.9.0: libm 数学内置（float -> float）。链接时需 -lm（driver 已加）。
        let f64t = context.f64_type();
        for name in ["sqrt", "sin", "cos", "tan", "log", "exp", "floor", "ceil", "round", "fabs", "log2"].iter() {
            if module.get_function(*name).is_none() {
                module.add_function(*name, f64t.fn_type(&[f64t.into()], false), None);
            }
        }
        if module.get_function("pow").is_none() {
            module.add_function("pow", f64t.fn_type(&[f64t.into(), f64t.into()], false), None);
        }
        // v1.9.0: 自举编译器基础设施 —— system(cmd) 调用 libc system()
        if module.get_function("system").is_none() {
            module.add_function("system", i32_type.fn_type(&[i8_ptr.into()], false), None);
        }
        // v1.9.30: 网络内置（libcurl easy API）。
        // curl_easy_setopt 为变参函数：curl_easy_setopt(handle, option, ...)。
        let vararg = i32_type.fn_type(&[i8_ptr.into(), i32_type.into()], true);
        if module.get_function("curl_easy_init").is_none() {
            module.add_function("curl_easy_init", i8_ptr.fn_type(&[], false), None);
        }
        if module.get_function("curl_easy_setopt").is_none() {
            module.add_function("curl_easy_setopt", vararg, None);
        }
        if module.get_function("curl_easy_perform").is_none() {
            module.add_function("curl_easy_perform", i32_type.fn_type(&[i8_ptr.into()], false), None);
        }
        if module.get_function("curl_easy_getinfo").is_none() {
            module.add_function("curl_easy_getinfo", i32_type.fn_type(&[i8_ptr.into(), i32_type.into(), i8_ptr.into()], false), None);
        }
        if module.get_function("curl_easy_cleanup").is_none() {
            module.add_function("curl_easy_cleanup", context.void_type().fn_type(&[i8_ptr.into()], false), None);
        }
        if module.get_function("curl_easy_strerror").is_none() {
            module.add_function("curl_easy_strerror", i8_ptr.fn_type(&[i32_type.into()], false), None);
        }
        // v2.0: net 服务端内置（POSIX socket，Linux/macOS 在 libc 中）。
        // int socket(int,int,int) / int bind(int,ptr,i32) / int listen(int,int)
        // int accept(int,ptr,ptr) / i64 recv(int,ptr,i64,i32) / i64 send(int,ptr,i64,i32)
        // int close(int) / i16 htons(i16)
        let void_ty = context.void_type();
        if module.get_function("socket").is_none() {
            module.add_function("socket", i32_type.fn_type(&[i32_type.into(), i32_type.into(), i32_type.into()], false), None);
        }
        if module.get_function("bind").is_none() {
            module.add_function("bind", i32_type.fn_type(&[i32_type.into(), i8_ptr.into(), i32_type.into()], false), None);
        }
        if module.get_function("listen").is_none() {
            module.add_function("listen", i32_type.fn_type(&[i32_type.into(), i32_type.into()], false), None);
        }
        if module.get_function("accept").is_none() {
            module.add_function("accept", i32_type.fn_type(&[i32_type.into(), i8_ptr.into(), i8_ptr.into()], false), None);
        }
        if module.get_function("recv").is_none() {
            module.add_function("recv", context.i64_type().fn_type(&[i32_type.into(), i8_ptr.into(), context.i64_type().into(), i32_type.into()], false), None);
        }
        if module.get_function("send").is_none() {
            module.add_function("send", context.i64_type().fn_type(&[i32_type.into(), i8_ptr.into(), context.i64_type().into(), i32_type.into()], false), None);
        }
        if module.get_function("close").is_none() {
            module.add_function("close", i32_type.fn_type(&[i32_type.into()], false), None);
        }
        if module.get_function("htons").is_none() {
            module.add_function("htons", context.i16_type().fn_type(&[context.i16_type().into()], false), None);
        }
        let _ = void_ty;
        module.add_function(
            "memset",
            i8_ptr.fn_type(&[i8_ptr.into(), i32_type.into(), context.i64_type().into()], false),
            None,
        );
        // v1.9.3: 字符串比较（strcmp）与运行时错误终止（exit）。
        // strcmp 让 str 的 ==/!=/</<=/>/>= 拥有字典序语义，替代旧的 PointerValue panic。
        if module.get_function("strcmp").is_none() {
            module.add_function(
                "strcmp",
                i32_type.fn_type(&[i8_ptr.into(), i8_ptr.into()], false),
                None,
            );
        }
        if module.get_function("exit").is_none() {
            module.add_function(
                "exit",
                context.void_type().fn_type(&[i32_type.into()], false),
                None,
            );
        }
        // 并发原语：POSIX threads。opaque pointer 下函数指针与数据指针同为 ptr，
        // start routine 统一声明为 i8*（调用处把 thunk 的函数地址作为 ptr 传入）。
        // pthread_create(pthread_t* thread, const pthread_attr_t* attr,
        //                void* (*start)(void*), void* arg) -> i32
        let pthread_create_fn = module.add_function(
            "pthread_create",
            i32_type.fn_type(&[i8_ptr.into(), i8_ptr.into(), i8_ptr.into(), i8_ptr.into()], false),
            None,
        );
        // pthread_join(pthread_t thread, void** retval) -> i32
        let pthread_join_fn = module.add_function(
            "pthread_join",
            i32_type.fn_type(&[context.i64_type().into(), i8_ptr.into()], false),
            None,
        );

        Ok(Self {
            context,
            module,
            builder,
            scopes: Vec::new(),
            functions: HashMap::new(),
            structs: HashMap::new(),
            current_ret: Type::Void,
            current_entry: None,
            printf_fn,
            malloc_fn,
            free_fn,
            strdup_fn,
            list_ty,
            pthread_create_fn,
            pthread_join_fn,
            func_sigs: HashMap::new(),
            externs: HashMap::new(),
            thunks: HashMap::new(),
            atomics: atomics.as_pointer_value(),
            atomic_counter: atomic_counter.as_pointer_value(),
            pfor_count: 0,
            loop_stack: Vec::new(),
            current_params: Vec::new(),
            steals: std::collections::HashMap::new(),
            closure_ty: context.struct_type(&[i8_ptr.into(), i8_ptr.into()], false),
            lambda_captures: HashMap::new(),
            fn_thunks: HashMap::new(),
            lambda_ret: None,
            sig_handler: None,
        })
    }

    pub fn generate(&mut self, program: &Program) -> HiResult<()> {
        self.collect(program)?;
        for item in &program.items {
            if let Item::Function(f) = item {
                if f.name.starts_with("__hi_lam_") {
                    self.lambda_captures.insert(f.name.clone(), f.captures.clone());
                    continue;
                }
                let names: Vec<String> = f.params.iter().map(|p| p.name.clone()).collect();
                let hits = block_steals(&f.body, &names);
                let dropped: Vec<usize> = hits
                    .into_iter()
                    .filter(|&i| {
                        let ty = f.params[i].ty.clone().unwrap_or(Type::Int);
                        self.needs_drop(&ty)
                    })
                    .collect();
                if !dropped.is_empty() {
                    self.steals.insert(f.name.clone(), dropped);
                }
            }
        }
        for item in &program.items {
            if let Item::Function(f) = item {
                if f.name.starts_with("__hi_lam_") {
                    self.gen_lambda_function(f)?;
                } else {
                    self.gen_function(f)?;
                }
            }
        }
        self.gen_main_wrapper()?;
        self.module.verify().map_err(|e| {
            HiError::codegen(SourcePos::default(), format!("LLVM 模块验证失败: {}", e.to_string()))
        })?;
        Ok(())
    }

    fn collect(&mut self, program: &Program) -> HiResult<()> {
        // 1. 结构体占位
        for item in &program.items {
            if let Item::Struct(s) = item {
                let st = self.context.opaque_struct_type(&format!("struct.{}", s.name));
                let field_defs: Vec<Field> = s.fields.clone();
                self.structs.insert(s.name.clone(), (st, field_defs));
            }
        }
        // 2. 结构体字段类型
        for item in &program.items {
            if let Item::Struct(s) = item {
                let field_types: Vec<BasicTypeEnum<'ctx>> = s.fields.iter()
                    .map(|f| self.llvm_type(&f.ty))
                    .collect::<HiResult<Vec<_>>>()?;
                let (st, _) = *self.structs.get(&s.name).unwrap();
                st.set_body(&field_types, false);
            }
        }
        // 3a. v4.0 FFI：外部 C 函数声明（用 link_name 作为 LLVM 符号名）
        for item in &program.items {
            if let Item::Extern(e) = item {
                let ret_ty = e.ret_type.clone().unwrap_or(Type::Void);
                let ptypes: Vec<Type> = e.params.iter()
                    .map(|p| p.ty.clone().unwrap_or(Type::Ptr)).collect();
                // 0.1.9 ABI：只有「窄于 64 位」的 C 整数才真正需要 trunc / sext / zext。
                // i64 / u64 / size_t 在 LP64 下与 Hi 的 int 同宽，属纯标注、零成本，
                // 不生成包装 —— 这样既有的 extern（stdlib 的 time/getpid/arc4random_buf）
                // 产出的 IR 与改动前逐字相同。
                let mut narrow = matches!(&ret_ty, Type::FfiInt { bits, .. } if *bits < 64);
                for p in &ptypes {
                    if matches!(p, Type::FfiInt { bits, .. } if *bits < 64) { narrow = true; }
                }
                if narrow && e.name == e.link_name {
                    return Err(HiError::codegen(e.pos, format!(
                        "extern \"{}\" 带窄于 64 位的整数类型，需要 ABI 包装；\
                         Hi 侧函数名不能与链接名相同，请写成 extern \"{}\" c_{}(...)",
                        e.link_name, e.link_name, e.name)));
                }
                // raw 声明：真实 C 原型（close 就是 i32 (i32)）
                let ret = if ret_ty == Type::Void { None } else { Some(self.c_abi_type(&ret_ty)?) };
                let param_types: Vec<BasicMetadataTypeEnum<'ctx>> = ptypes.iter()
                    .map(|t| self.c_abi_type(t).map(|x| x.into()))
                    .collect::<HiResult<Vec<_>>>()?;
                let fn_type = match ret {
                    Some(r) => r.fn_type(&param_types, false),
                    None => self.context.void_type().fn_type(&param_types, false),
                };
                // 同名外部符号只声明一次（运行时可能已声明过，如 net_close 用到的 close）
                let raw_fv = if let Some(existing) = self.module.get_function(&e.link_name) {
                    existing
                } else {
                    self.module.add_function(&e.link_name, fn_type, None)
                };
                // 包装层：Hi 侧只看到 i64 (i64, ...)，宽度转换全部关在函数体内。
                // 这样调用点的代码生成一行都不用改 —— 这是本轮最关键的设计选择。
                let fv = if narrow {
                    let w_ret: Option<BasicTypeEnum<'ctx>> = if ret_ty == Type::Void {
                        None
                    } else if matches!(ret_ty, Type::FfiInt { .. }) {
                        Some(self.context.i64_type().into())
                    } else {
                        Some(self.c_abi_type(&ret_ty)?)
                    };
                    let mut w_params: Vec<BasicMetadataTypeEnum<'ctx>> = Vec::new();
                    for t in &ptypes {
                        if matches!(t, Type::FfiInt { .. }) {
                            w_params.push(self.context.i64_type().into());
                        } else {
                            w_params.push(self.c_abi_type(t)?.into());
                        }
                    }
                    let w_fnty = match w_ret {
                        Some(r) => r.fn_type(&w_params, false),
                        None => self.context.void_type().fn_type(&w_params, false),
                    };
                    let wf = self.module.add_function(&e.name, w_fnty, None);
                    let saved = self.builder.get_insert_block();
                    let entry = self.context.append_basic_block(wf, "entry");
                    self.builder.position_at_end(entry);
                    let mut cargs: Vec<BasicMetadataValueEnum<'ctx>> = Vec::new();
                    for (i, t) in ptypes.iter().enumerate() {
                        let p = wf.get_nth_param(i as u32).unwrap();
                        let v: BasicValueEnum<'ctx> = if let Type::FfiInt { bits, .. } = t {
                            if *bits < 64 {
                                let nt = self.context.custom_width_int_type(*bits as u32);
                                self.builder
                                    .build_int_truncate(p.into_int_value(), nt, "abi.a")
                                    .unwrap()
                                    .into()
                            } else {
                                p
                            }
                        } else {
                            p
                        };
                        cargs.push(v.into());
                    }
                    let call = self.builder.build_call(raw_fv, &cargs, "abi.call").unwrap();
                    if ret_ty == Type::Void {
                        let _ = self.builder.build_return(None);
                    } else {
                        let r = call.try_as_basic_value().left().unwrap();
                        if let Type::FfiInt { bits, signed } = &ret_ty {
                            if *bits < 64 {
                                let i64t = self.context.i64_type();
                                let ext = if *signed {
                                    self.builder.build_int_s_extend(r.into_int_value(), i64t, "abi.r")
                                } else {
                                    self.builder.build_int_z_extend(r.into_int_value(), i64t, "abi.r")
                                };
                                let _ = self.builder.build_return(Some(&ext.unwrap()));
                            } else {
                                let _ = self.builder.build_return(Some(&r));
                            }
                        } else {
                            let _ = self.builder.build_return(Some(&r));
                        }
                    }
                    if let Some(bb) = saved {
                        self.builder.position_at_end(bb);
                    }
                    wf
                } else if let Some(existing) = self.module.get_function(&e.link_name) {
                    existing
                } else {
                    self.module.add_function(&e.link_name, fn_type, None)
                };
                self.functions.insert(e.name.clone(), fv);
                // Hi 层一律把带位宽的 C 整数当 int 看待（读写、打印、算术都按 i64）
                let params: Vec<Type> = ptypes.iter().map(|t| match t {
                    Type::FfiInt { .. } => Type::Int,
                    x => x.clone(),
                }).collect();
                let ret_norm = match ret_ty {
                    Type::FfiInt { .. } => Type::Int,
                    x => x,
                };
                self.func_sigs.insert(e.name.clone(), (params, ret_norm));
                self.externs.insert(e.name.clone(), (raw_fv, e.link_name.clone()));
            }
        }
        // 3. 函数声明
        for item in &program.items {
            if let Item::Function(f) = item {
                if f.name.starts_with("__hi_lam_") {
                    // 0.2 #9：隐藏 lambda 统一按闭包 thunk ABI 声明：i64(ptr env, i64 a0...)
                    let i64t = self.context.i64_type();
                    let i8ptr = self.context.i8_type().ptr_type(addr());
                    let mut ptypes: Vec<BasicMetadataTypeEnum<'ctx>> = vec![i8ptr.into()];
                    for _ in &f.params {
                        ptypes.push(i64t.into());
                    }
                    let fn_type = i64t.fn_type(&ptypes, false);
                    let fv = self.module.add_function(&f.name, fn_type, None);
                    self.functions.insert(f.name.clone(), fv);
                    let params: Vec<Type> = f.params.iter()
                        .map(|p| p.ty.clone().unwrap_or(Type::Int)).collect();
                    let ret_ty = f.ret_type.clone().unwrap_or(Type::Void);
                    self.func_sigs.insert(f.name.clone(), (params, ret_ty));
                    continue;
                }
                let ret_ty = f.inferred_ret.clone().unwrap_or(Type::Void);
                let ret = if ret_ty == Type::Void { None } else { Some(self.llvm_type(&ret_ty)?) };
                let param_types: Vec<BasicMetadataTypeEnum<'ctx>> = f.params.iter()
                    .map(|p| self.llvm_type(p.ty.as_ref().unwrap_or(&Type::Int)).map(|t| t.into()))
                    .collect::<HiResult<Vec<_>>>()?;
                let fn_type = match ret {
                    Some(r) => r.fn_type(&param_types, false),
                    None => self.context.void_type().fn_type(&param_types, false),
                };
                let link_name = if f.name == "main" { "hi_main".to_string() } else { f.name.clone() };
                let fv = self.module.add_function(&link_name, fn_type, None);
                self.functions.insert(f.name.clone(), fv);
                // 记录 Hi 层签名（含 async 标记的类型信息），供线程 thunk 生成使用
                let params: Vec<Type> = f.params.iter()
                    .map(|p| p.ty.clone().unwrap_or(Type::Int)).collect();
                self.func_sigs.insert(f.name.clone(), (params, ret_ty));
            }
        }
        Ok(())
    }

    fn gen_main_wrapper(&mut self) -> HiResult<()> {
        let hi_main = match self.functions.get("main") {
            Some(f) => *f,
            None => return Ok(()),
        };
        // v1.9.0: C main 接收 argc/argv，存入 new() 中已声明的全局变量，供 argc()/argv(i) 读取。
        let i8_ptr = self.context.i8_type().ptr_type(addr());
        let i32t = self.context.i32_type();
        let argv_ty = i8_ptr.ptr_type(addr());
        let main_type = i32t.fn_type(&[i32t.into(), argv_ty.into()], false);
        let main_fn = self.module.add_function("main", main_type, None);
        let argc_param = main_fn.get_nth_param(0).unwrap().into_int_value();
        let argv_param = main_fn.get_nth_param(1).unwrap().into_pointer_value();

        let argc_g = self.module.get_global("hi_argc").unwrap();
        let argv_g = self.module.get_global("hi_argv").unwrap();

        let entry = self.context.append_basic_block(main_fn, "entry");
        self.builder.position_at_end(entry);
        let _ = self.builder.build_store(argc_g.as_pointer_value(), argc_param);
        let _ = self.builder.build_store(argv_g.as_pointer_value(), argv_param);
        // 0.1.13: main 的 int 返回值作为进程退出码（与 hic 一致；旧版恒返回 0）
        let call_res = self.builder.build_call(hi_main, &[], "call_hi_main");
        let mut ret_code = i32t.const_zero();
        if let Ok(call_val) = call_res {
            if let Some(bv) = call_val.try_as_basic_value().left() {
                if let BasicValueEnum::IntValue(iv) = bv {
                    let w = iv.get_type().get_bit_width();
                    if w > 32 {
                        ret_code = self.builder.build_int_truncate(iv, i32t, "main_ret").unwrap();
                    } else if w == 32 {
                        ret_code = iv;
                    } else {
                        ret_code = self.builder.build_int_z_extend(iv, i32t, "main_ret").unwrap();
                    }
                }
            }
        }
        let _ = self.builder.build_return(Some(&ret_code));
        Ok(())
    }

    // ============ 类型映射 ============

    fn llvm_type(&self, ty: &Type) -> HiResult<BasicTypeEnum<'ctx>> {
        Ok(match ty {
            Type::Int => self.context.i64_type().into(),
            Type::Float => self.context.f64_type().into(),
            Type::Bool => self.context.bool_type().into(),
            Type::Str => self.context.i8_type().ptr_type(addr()).into(),
            Type::Array(elem, n) => self.llvm_type(elem)?.array_type(*n as u32).into(),
            Type::List(_) => self.list_struct_type().into(),
            Type::Named(name) => match self.structs.get(name) {
                Some((st, _)) => (*st).into(),
                None => return Err(HiError::codegen(SourcePos::default(), format!("未知 struct 类型 '{}'", name))),
            },
            // 任务句柄即 pthread_t（i64）
            Type::Task(_) => self.context.i64_type().into(),
            // v4.0 FFI：不透明指针与函数指针（opaque pointer 下统一 i8*）
            Type::Ptr | Type::Callback(_, _) | Type::Func(_, _) => self.context.i8_type().ptr_type(addr()).into(),
            // 0.1.9 ABI：C 整数按真实位宽落地（i8/i16/i32/i64），不再一律 i64
            Type::FfiInt { bits, .. } => match bits {
                8 => self.context.i8_type().into(),
                16 => self.context.i16_type().into(),
                32 => self.context.i32_type().into(),
                _ => self.context.i64_type().into(),
            },
            _ => return Err(HiError::codegen(SourcePos::default(), format!("无法为类型 '{}' 生成 LLVM 类型", ty))),
        })
    }

    /// v7.1 FFI ABI 对齐：extern（C ABI）类型映射。
    /// C 没有 i1，bool 在 C 侧以 int/64 位传递；hic 后端也把 bool 映射为 i64。
    /// 因此 extern 声明里 bool → i64，避免 hi(i1) 与 hic(i64) 签名不一致。
    /// 注意：仅用于 extern，Hi 内部函数仍用 llvm_type（bool → i1）以保持内部语义。
    fn c_abi_type(&self, ty: &Type) -> HiResult<BasicTypeEnum<'ctx>> {
        match ty {
            Type::Bool => Ok(self.context.i64_type().into()),
            _ => self.llvm_type(ty),
        }
    }

    fn list_struct_type(&self) -> StructType<'ctx> {
        self.list_ty
    }

    fn zero_value(&self, ty: &Type) -> HiResult<BasicValueEnum<'ctx>> {
        Ok(self.llvm_type(ty)?.const_zero())
    }

    // ============ 所有权 / 自动释放 ============

    /// 类型是否拥有需要显式释放的堆资源。
    /// 注意：str 是全局字符串常量，不在此列；只有动态列表（及其容器）需要 drop。
    fn needs_drop(&self, ty: &Type) -> bool {
        match ty {
            Type::List(_) => true,
            Type::Array(elem, _) => self.needs_drop(elem),
            Type::Named(name) => self
                .structs
                .get(name)
                .map(|(_, fields)| fields.iter().any(|f| self.needs_drop(&f.ty)))
                .unwrap_or(false),
            _ => false,
        }
    }

    /// 清零槽中需要 drop 的部分（移动源后调用，避免作用域退出时重复释放）。
    fn zero_drop_value(&mut self, ptr: PointerValue<'ctx>, ty: &Type) -> HiResult<()> {
        match ty {
            Type::List(_) => {
                let null = self.context.i8_type().ptr_type(addr()).const_null();
                let z = self.build_struct_value(
                    self.list_ty,
                    &[
                        null.into(),
                        self.context.i64_type().const_zero().into(),
                        self.context.i64_type().const_zero().into(),
                    ],
                );
                let _ = self.builder.build_store(ptr, z);
                Ok(())
            }
            Type::Array(elem, n) => {
                let arr_llvm = self.llvm_type(ty)?;
                for i in 0..*n {
                    let ep = unsafe {
                        self.gep_array(arr_llvm, ptr, self.context.i64_type().const_int(i as u64, false), "ze")?
                    };
                    self.zero_drop_value(ep, elem)?;
                }
                Ok(())
            }
            Type::Named(name) => {
                let (st, fields) = self.structs.get(name).cloned().ok_or_else(|| {
                    HiError::codegen(SourcePos::default(), format!("未知 struct '{}'", name))
                })?;
                for (i, f) in fields.iter().enumerate() {
                    if self.needs_drop(&f.ty) {
                        let fp = self.builder.build_struct_gep(st, ptr, i as u32, "zf").map_err(|e| {
                            HiError::codegen(SourcePos::default(), format!("字段寻址失败: {}", e))
                        })?;
                        self.zero_drop_value(fp, &f.ty)?;
                    }
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// 释放 ptr 指向的值所拥有的堆资源（递归）。
    fn emit_drop(&mut self, ptr: PointerValue<'ctx>, ty: &Type) -> HiResult<()> {
        match ty {
            Type::List(elem) => {
                let dp = self.builder.build_struct_gep(self.list_ty, ptr, 0, "drop.dp").unwrap();
                let lp = self.builder.build_struct_gep(self.list_ty, ptr, 1, "drop.lp").unwrap();
                let data = self
                    .builder
                    .build_load(self.context.i8_type().ptr_type(addr()), dp, "drop.data")
                    .unwrap()
                    .into_pointer_value();
                let len = self.builder.build_load(self.context.i64_type(), lp, "drop.len").unwrap().into_int_value();
                // 元素自身也拥有堆资源时，逐个元素递归释放
                if self.needs_drop(elem) {
                    let elem_llvm = self.llvm_type(elem)?;
                    let i_ptr = self.alloca(self.context.i64_type().into(), "drop.i");
                    let _ = self.builder.build_store(i_ptr, self.context.i64_type().const_zero());
                    let fv = self.current_fn()?;
                    let cond_bb = self.context.append_basic_block(fv, "drop.cond");
                    let body_bb = self.context.append_basic_block(fv, "drop.body");
                    let end_bb = self.context.append_basic_block(fv, "drop.end");
                    let _ = self.builder.build_unconditional_branch(cond_bb);
                    self.builder.position_at_end(cond_bb);
                    let i = self.builder.build_load(self.context.i64_type(), i_ptr, "drop.ii").unwrap().into_int_value();
                    let cmp = self.builder.build_int_compare(IntPredicate::ULT, i, len, "drop.cmp").unwrap();
                    let _ = self.builder.build_conditional_branch(cmp, body_bb, end_bb);
                    self.builder.position_at_end(body_bb);
                    let i = self.builder.build_load(self.context.i64_type(), i_ptr, "drop.ii").unwrap().into_int_value();
                    let ep = unsafe { self.gep_elem(elem_llvm, data, i, "drop.ep")? };
                    self.emit_drop(ep, elem)?;
                    let next = self.builder.build_int_add(i, self.context.i64_type().const_int(1, false), "drop.next").unwrap();
                    let _ = self.builder.build_store(i_ptr, next);
                    let _ = self.builder.build_unconditional_branch(cond_bb);
                    self.builder.position_at_end(end_bb);
                }
                let _ = self.builder.build_call(self.free_fn, &[data.into()], "drop.free");
                Ok(())
            }
            Type::Array(elem, n) => {
                let arr_llvm = self.llvm_type(ty)?;
                for i in 0..*n {
                    let ep = unsafe {
                        self.gep_array(arr_llvm, ptr, self.context.i64_type().const_int(i as u64, false), "drop.ae")?
                    };
                    self.emit_drop(ep, elem)?;
                }
                Ok(())
            }
            Type::Named(name) => {
                let (st, fields) = self.structs.get(name).cloned().ok_or_else(|| {
                    HiError::codegen(SourcePos::default(), format!("未知 struct '{}'", name))
                })?;
                for (i, f) in fields.iter().enumerate() {
                    if self.needs_drop(&f.ty) {
                        let fp = self.builder.build_struct_gep(st, ptr, i as u32, "drop.f").map_err(|e| {
                            HiError::codegen(SourcePos::default(), format!("字段寻址失败: {}", e))
                        })?;
                        self.emit_drop(fp, &f.ty)?;
                    }
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// 深拷贝一个值（clone 的运行时语义）：为拥有的堆资源分配独立副本。
    /// 标量/字符串直接按值返回；列表重新 malloc 并递归拷贝元素；struct/数组递归拷贝字段。
    fn clone_value(&mut self, value: BasicValueEnum<'ctx>, ty: &Type) -> HiResult<BasicValueEnum<'ctx>> {
        match ty {
            Type::List(elem) => {
                let lp = self.alloca(self.list_ty.into(), "clone.lp");
                let _ = self.builder.build_store(lp, value);
                let dp = self.builder.build_struct_gep(self.list_ty, lp, 0, "clone.dp").unwrap();
                let lenp = self.builder.build_struct_gep(self.list_ty, lp, 1, "clone.lenp").unwrap();
                let old_data = self.builder.build_load(self.context.i8_type().ptr_type(addr()), dp, "clone.od").unwrap().into_pointer_value();
                let len = self.builder.build_load(self.context.i64_type(), lenp, "clone.len").unwrap().into_int_value();
                let elem_llvm = self.llvm_type(elem)?;
                let elem_size = elem_llvm.size_of().ok_or_else(|| HiError::codegen(SourcePos::default(), "无法计算克隆元素大小"))?;
                let bytes = self.builder.build_int_mul(elem_size, len, "clone.bytes").unwrap();
                let new_raw = self.builder.build_call(self.malloc_fn, &[bytes.into()], "clone.malloc").unwrap()
                    .try_as_basic_value().left().unwrap().into_pointer_value();
                let i_ptr = self.alloca(self.context.i64_type().into(), "clone.i");
                let _ = self.builder.build_store(i_ptr, self.context.i64_type().const_zero());
                let fv = self.current_fn()?;
                let cond_bb = self.context.append_basic_block(fv, "clone.cond");
                let body_bb = self.context.append_basic_block(fv, "clone.body");
                let end_bb = self.context.append_basic_block(fv, "clone.end");
                let _ = self.builder.build_unconditional_branch(cond_bb);
                self.builder.position_at_end(cond_bb);
                let i = self.builder.build_load(self.context.i64_type(), i_ptr, "clone.ii").unwrap().into_int_value();
                let cmp = self.builder.build_int_compare(IntPredicate::ULT, i, len, "clone.cmp").unwrap();
                let _ = self.builder.build_conditional_branch(cmp, body_bb, end_bb);
                self.builder.position_at_end(body_bb);
                let i = self.builder.build_load(self.context.i64_type(), i_ptr, "clone.ii").unwrap().into_int_value();
                let src = unsafe { self.gep_elem(elem_llvm, old_data, i, "clone.src")? };
                let dst = unsafe { self.gep_elem(elem_llvm, new_raw, i, "clone.dst")? };
                let ev = self.builder.build_load(elem_llvm, src, "clone.ev").unwrap();
                let ec = if self.needs_drop(elem) { self.clone_value(ev, elem)? } else { ev };
                let _ = self.builder.build_store(dst, ec);
                let next = self.builder.build_int_add(i, self.context.i64_type().const_int(1, false), "clone.next").unwrap();
                let _ = self.builder.build_store(i_ptr, next);
                let _ = self.builder.build_unconditional_branch(cond_bb);
                self.builder.position_at_end(end_bb);
                Ok(self.build_struct_value(self.list_ty, &[new_raw.into(), len.into(), len.into()]))
            }
            Type::Array(elem, n) => {
                let arr_llvm = self.llvm_type(ty)?;
                let new_ptr = self.alloca(arr_llvm, "clone.arr");
                let old_ptr = self.alloca(arr_llvm, "clone.oarr");
                let _ = self.builder.build_store(old_ptr, value);
                for i in 0..*n {
                    let iv = self.context.i64_type().const_int(i as u64, false);
                    let src = unsafe { self.gep_array(arr_llvm, old_ptr, iv, "clone.as")? };
                    let dst = unsafe { self.gep_array(arr_llvm, new_ptr, iv, "clone.ad")? };
                    let ev = self.builder.build_load(self.llvm_type(elem)?, src, "clone.ev").unwrap();
                    let ec = if self.needs_drop(elem) { self.clone_value(ev, elem)? } else { ev };
                    let _ = self.builder.build_store(dst, ec);
                }
                Ok(self.builder.build_load(arr_llvm, new_ptr, "clone.av").unwrap())
            }
            Type::Named(name) => {
                let (st, fields) = self.structs.get(name).cloned().ok_or_else(|| {
                    HiError::codegen(SourcePos::default(), format!("未知 struct '{}'", name))
                })?;
                let new_ptr = self.alloca(st.into(), "clone.st");
                let old_ptr = self.alloca(st.into(), "clone.ost");
                let _ = self.builder.build_store(old_ptr, value);
                let mut vals = Vec::new();
                for (i, f) in fields.iter().enumerate() {
                    let fp = self.builder.build_struct_gep(st, old_ptr, i as u32, "clone.fp").unwrap();
                    let fv = self.builder.build_load(self.llvm_type(&f.ty)?, fp, "clone.fv").unwrap();
                    let fc = if self.needs_drop(&f.ty) { self.clone_value(fv, &f.ty)? } else { fv };
                    vals.push(fc);
                }
                let st_bty: BasicTypeEnum<'ctx> = st.into();
                let _ = self.builder.build_store(new_ptr, self.build_struct_value(st, &vals));
                Ok(self.builder.build_load(st_bty, new_ptr, "clone.sv").unwrap())
            }
            // 标量、字符串（全局常量或共享缓冲）、函数按值返回
            _ => Ok(value),
        }
    }

    /// 释放一个作用域内的所有变量（从槽中读取指针）。
    fn drop_scope(&mut self, scope: &HashMap<String, VarSlot<'ctx>>) -> HiResult<()> {
        let vars: Vec<(PointerValue<'ctx>, Type)> = scope
            .values()
            .filter(|s| s.owned)
            .map(|s| (s.ptr, s.ty.clone()))
            .collect();
        for (ptr, ty) in vars {
            if self.needs_drop(&ty) {
                self.emit_drop(ptr, &ty)?;
            }
        }
        Ok(())
    }

    /// 释放所有活跃作用域（函数返回前调用）。
    fn drop_all_scopes(&mut self) -> HiResult<()> {
        let all: Vec<Vec<(PointerValue<'ctx>, Type)>> = self
            .scopes
            .iter()
            .map(|s| s.values().filter(|v| v.owned).map(|v| (v.ptr, v.ty.clone())).collect())
            .collect();
        for scope in all.into_iter().rev() {
            for (ptr, ty) in scope {
                if self.needs_drop(&ty) {
                    self.emit_drop(ptr, &ty)?;
                }
            }
        }
        Ok(())
    }

    /// 消费表达式后清零其 move 源槽，避免作用域退出时重复释放。
    fn clear_consumed(&mut self, expr: &Expr) -> HiResult<()> {
        match &expr.kind {
            ExprKind::Var(name) => {
                if let Some(slot) = self.lookup_slot(name) {
                    // 注意：即使槽是借用的形参也要清零。清零只是把槽置空（不释放），
                    // 但能防止 `y = 形参` 生成共享别名后，y 作为拥有者释放掉调用方的数据。
                    // 形参本身不参与 drop（owned=false），所以清零不会造成 double free。
                    if self.needs_drop(&slot.ty) {
                        let (ptr, ty) = (slot.ptr, slot.ty.clone());
                        self.zero_drop_value(ptr, &ty)?;
                    }
                }
                Ok(())
            }
            // 0.1.8：调用一律借用，实参槽不再清零（steals 函数已在 gen_call 内部清零）。
            ExprKind::Call { .. } => Ok(()),
            ExprKind::StructLit { args, .. } | ExprKind::ArrayLit(args) | ExprKind::ListLit(args) => {
                for a in args {
                    self.clear_consumed(a)?;
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// 在"值被消费"的位置生成表达式：先求值，再把被移动的源槽清零。
    fn gen_value(&mut self, expr: &Expr) -> HiResult<BasicValueEnum<'ctx>> {
        let v = self.gen_expr(expr)?;
        self.clear_consumed(expr)?;
        Ok(v)
    }

    // ============ 函数生成 ============

    fn gen_function(&mut self, f: &Function) -> HiResult<()> {
        let fv = *self.functions.get(&f.name).ok_or_else(|| HiError::codegen(f.pos, format!("函数 '{}' 未声明", f.name)))?;
        let entry = self.context.append_basic_block(fv, "entry");
        self.current_entry = Some(entry);
        self.builder.position_at_end(entry);
        self.current_ret = f.inferred_ret.clone().unwrap_or(Type::Void);

        self.current_params = f.params.iter().map(|p| p.name.clone()).collect();
        self.scopes.push(HashMap::new());
        for (i, p) in f.params.iter().enumerate() {
            let pty = p.ty.clone().unwrap_or(Type::Int);
            let llvm_ty = self.llvm_type(&pty)?;
            let ptr = self.alloca(llvm_ty, &p.name);
            let param_val = fv.get_nth_param(i as u32).ok_or_else(|| HiError::codegen(p.pos, "获取参数失败"))?;
            let _ = self.builder.build_store(ptr, param_val);
            self.scopes.last_mut().unwrap().insert(p.name.clone(), VarSlot { ptr, ty: pty, owned: false, heap: false });
        }

        self.gen_block(&f.body)?;

        let bb = self.builder.get_insert_block().unwrap();
        if bb.get_terminator().is_none() {
            // 隐式返回：先释放所有活跃作用域（含参数）的堆资源
            self.drop_all_scopes()?;
            if self.current_ret == Type::Void {
                let _ = self.builder.build_return(None);
            } else {
                let z = self.zero_value(&self.current_ret)?;
                let _ = self.builder.build_return(Some(&z));
            }
        }
        self.scopes.pop();
        self.current_entry = None;
        self.current_params.clear();
        Ok(())
    }

    /// 在 entry block 头部插入 alloca
    fn alloca(&self, ty: BasicTypeEnum<'ctx>, name: &str) -> PointerValue<'ctx> {
        let cur = self.builder.get_insert_block();
        let entry = self.current_entry.unwrap();
        match entry.get_first_instruction() {
            Some(inst) => self.builder.position_before(&inst),
            None => self.builder.position_at_end(entry),
        }
        let ptr = self.builder.build_alloca(ty, name).unwrap();
        if let Some(bb) = cur {
            self.builder.position_at_end(bb);
        }
        ptr
    }

    // ============ 语句生成 ============

    fn gen_block(&mut self, block: &Block) -> HiResult<()> {
        self.scopes.push(HashMap::new());
        for stmt in &block.stmts {
            // v1.9.4: break/continue/return 已终止当前基本块，其后的同块语句不可达，跳过。
            if self.builder.get_insert_block().unwrap().get_terminator().is_some() {
                break;
            }
            self.gen_stmt(stmt)?;
        }
        // 正常 fall-through（无终止符）时释放本作用域拥有的堆资源。
        // 若块以 return 结束，return 分支已调用 drop_all_scopes，此处不再重复。
        if self.builder.get_insert_block().unwrap().get_terminator().is_none() {
            let scope = self.scopes.last().cloned().unwrap_or_default();
            self.drop_scope(&scope)?;
        }
        self.scopes.pop();
        Ok(())
    }

    fn gen_stmt(&mut self, stmt: &Stmt) -> HiResult<()> {
        match stmt {
            Stmt::Let { name, init, ty, pos } => {
                // 0.1.8 BORROW-ARG：`y = <借用值>` 生成别名槽（owned=false），
                // 沿借用链传播。只有链头的原始槽负责释放，避免中途释放调用方内存。
                // hic 对 `y = xs`（数组）直接报 E14 禁止，所以这里不与 hic 冲突。
                let mut src_borrowed = match &init.kind {
                    ExprKind::Var(n) => self.lookup_slot(n).map(|sl| !sl.owned).unwrap_or(false),
                    _ => false,
                };
                let var_ty = ty.clone().or_else(|| init.ty.clone()).unwrap_or(Type::Int);
                // 列表元素读取（如 `b = a[0]` 取嵌套子列表）只是别名：数据指针由外层列表持有，
                // 不能把局部变量标成 owned=true，否则退出作用域时与外层重复 free 子列表。
                if matches!(init.kind, ExprKind::Index { .. }) && self.needs_drop(&var_ty) {
                    src_borrowed = true;
                }
                // K4：记录该槽是否为可释放的堆字符串（沿别名与 clone 传播）
                let lit_str_binding = var_ty == Type::Str && matches!(init.kind, ExprKind::StrLit(_));
                let mut heap = var_ty == Type::Str && self.is_heap_str_expr(init);
                let mut val = if src_borrowed { self.gen_expr(init)? } else { self.gen_value(init)? };
                // 0.1.18：字符串字面量绑定到变量时复制到可写堆缓冲，避免 byte_put 写只读段崩溃（与 hic 一致）。
                if lit_str_binding && val.is_pointer_value() {
                    val = self.dup_cstr(val.into_pointer_value())?.into();
                    heap = true;
                }
                if let Some(slot) = self.lookup_slot(name) {
                    let eff_ty = slot.ty.clone();
                    if eff_ty == Type::Float && val.is_int_value() {
                        val = self.builder.build_signed_int_to_float(val.into_int_value(), self.context.f64_type(), "let.i2f").unwrap().into();
                    }
                    let _ = self.builder.build_store(slot.ptr, val);
                    let ptr = slot.ptr;
                    let owned = slot.owned;
                    self.update_slot(name, |s| {
                        s.ptr = ptr;
                        s.owned = owned;
                        s.heap = heap;
                    });
                } else {
                    if var_ty == Type::Float && val.is_int_value() {
                        val = self.builder.build_signed_int_to_float(val.into_int_value(), self.context.f64_type(), "let.i2f").unwrap().into();
                    }
                    let llvm_ty = self.llvm_type(&var_ty)?;
                    let ptr = self.alloca(llvm_ty, name);
                    let _ = self.builder.build_store(ptr, val);
                    let owned = !src_borrowed;
                    self.scopes.last_mut().unwrap().insert(name.clone(), VarSlot { ptr, ty: var_ty, owned, heap });
                }
                let _ = pos;
                Ok(())
            }
            Stmt::Expr(e) => { self.gen_expr(e)?; Ok(()) }
            Stmt::Return { value, .. } => {
                match value {
                    Some(e) => {
                        // 先求值并清零被移动的源槽（返回值所有权移交给调用方），
                        // 再释放当前函数其余仍拥有的局部变量，最后返回 SSA 值。
                        let mut v = self.gen_value(e)?;
                        // 返回值类型适配：float 返回类型但表达式是 int 时隐式提升
                        if self.current_ret == Type::Float && v.is_int_value() {
                            v = self.builder.build_signed_int_to_float(v.into_int_value(), self.context.f64_type(), "ret.i2f").unwrap().into();
                        }
                        self.drop_all_scopes()?;
                        if self.lambda_ret.is_some() {
                            let rt = self.current_ret.clone();
                            let bits = self.pack_bits(v)?;
                            let _ = rt;
                            let _ = self.builder.build_return(Some(&bits));
                        } else {
                            let _ = self.builder.build_return(Some(&v));
                        }
                    }
                    None => {
                        self.drop_all_scopes()?;
                        if self.lambda_ret.is_some() {
                            let z = self.context.i64_type().const_zero();
                            let _ = self.builder.build_return(Some(&z));
                        } else {
                            let _ = self.builder.build_return(None);
                        }
                    }
                }
                Ok(())
            }
            Stmt::If { cond, then_block, else_block, .. } => {
                let fv = self.current_fn()?;
                let then_bb = self.context.append_basic_block(fv, "then");
                let else_bb = self.context.append_basic_block(fv, "else");
                let merge_bb = self.context.append_basic_block(fv, "merge");
                let cv = self.gen_expr(cond)?;
                let cb = self.as_bool(cv, &cond.ty.clone().unwrap_or(Type::Bool))?;
                let _ = self.builder.build_conditional_branch(cb, then_bb, else_bb);

                self.builder.position_at_end(then_bb);
                self.gen_block(then_block)?;
                if self.builder.get_insert_block().unwrap().get_terminator().is_none() {
                    let _ = self.builder.build_unconditional_branch(merge_bb);
                }

                self.builder.position_at_end(else_bb);
                if let Some(eb) = else_block { self.gen_block(eb)?; }
                if self.builder.get_insert_block().unwrap().get_terminator().is_none() {
                    let _ = self.builder.build_unconditional_branch(merge_bb);
                }

                self.builder.position_at_end(merge_bb);
                Ok(())
            }
            Stmt::While { cond, body, .. } => {
                let fv = self.current_fn()?;
                let cond_bb = self.context.append_basic_block(fv, "while.cond");
                let body_bb = self.context.append_basic_block(fv, "while.body");
                let merge_bb = self.context.append_basic_block(fv, "while.end");
                let _ = self.builder.build_unconditional_branch(cond_bb);

                self.builder.position_at_end(cond_bb);
                let cv = self.gen_expr(cond)?;
                let cb = self.as_bool(cv, &cond.ty.clone().unwrap_or(Type::Bool))?;
                let _ = self.builder.build_conditional_branch(cb, body_bb, merge_bb);

                // v1.9.4: push 循环上下文，break->merge_bb, continue->cond_bb
                self.loop_stack.push((cond_bb, merge_bb));
                self.builder.position_at_end(body_bb);
                self.gen_block(body)?;
                self.loop_stack.pop();
                if self.builder.get_insert_block().unwrap().get_terminator().is_none() {
                    let _ = self.builder.build_unconditional_branch(cond_bb);
                }
                self.builder.position_at_end(merge_bb);
                Ok(())
            }
            Stmt::Break { .. } => {
                let (_, merge_bb) = *self.loop_stack.last()
                    .ok_or_else(|| HiError::codegen(SourcePos::default(), "break 只能用在循环内"))?;
                let _ = self.builder.build_unconditional_branch(merge_bb);
                Ok(())
            }
            Stmt::Continue { .. } => {
                let (cond_bb, _) = *self.loop_stack.last()
                    .ok_or_else(|| HiError::codegen(SourcePos::default(), "continue 只能用在循环内"))?;
                let _ = self.builder.build_unconditional_branch(cond_bb);
                Ok(())
            }
            Stmt::For { var, iter, body, .. } => { self.gen_for(var, iter, body) }
            Stmt::ParallelFor { var, end, body, .. } => { self.gen_parallel_for(var, end, body) }
            Stmt::Assign { target, value, op, .. } => {
                let mut rhs = self.gen_value(value)?;
                match target {
                    AssignTarget::Var(name) => {
                        let slot = self.lookup_slot(name).ok_or_else(|| HiError::codegen(SourcePos::default(), format!("未定义变量 '{}'", name)))?;
                        let final_val = if *op == AssignOp::Assign {
                            if slot.ty == Type::Float && rhs.is_int_value() {
                                rhs = self.builder.build_signed_int_to_float(rhs.into_int_value(), self.context.f64_type(), "asg.i2f").unwrap().into();
                            }
                            rhs
                        } else {
                            let lhs = self.builder.build_load(slot.llvm_ty(self)?, slot.ptr, "lhs").unwrap();
                            self.gen_compound(&slot.ty, lhs, rhs, *op)?
                        };
                        let _ = self.builder.build_store(slot.ptr, final_val);
                        Ok(())
                    }
                    AssignTarget::Field(obj, field) => {
                        let base = self.gen_expr_ptr(obj)?;
                        let obj_ty = obj.ty.clone().unwrap_or(Type::Unknown);
                        let sname = match obj_ty { Type::Named(n) => n, _ => return Err(HiError::codegen(SourcePos::default(), "字段赋值目标不是 struct")) };
                        let (st, fields) = self.structs.get(&sname).cloned().ok_or_else(|| HiError::codegen(SourcePos::default(), "未知 struct"))?;
                        let idx = fields.iter().position(|f| f.name == *field).ok_or_else(|| HiError::codegen(SourcePos::default(), "无此字段"))?;
                        let gep = self.builder.build_struct_gep(st, base, idx as u32, "fld").map_err(|e| HiError::codegen(SourcePos::default(), format!("字段寻址失败: {}", e)))?;
                        if fields[idx].ty == Type::Float && rhs.is_int_value() {
                            rhs = self.builder.build_signed_int_to_float(rhs.into_int_value(), self.context.f64_type(), "fld.i2f").unwrap().into();
                        }
                        let final_val = if *op == AssignOp::Assign {
                            rhs
                        } else {
                            let lhs = self.builder.build_load(self.llvm_type(&fields[idx].ty)?, gep, "lhs").unwrap();
                            self.gen_compound(&fields[idx].ty, lhs, rhs, *op)?
                        };
                        let _ = self.builder.build_store(gep, final_val);
                        Ok(())
                    }
                    AssignTarget::Index(obj, index) => {
                        let idx = self.gen_expr(index)?;
                        let idx_int = self.as_i64(idx)?;
                        let ep = self.indexed_ptr(obj, idx_int)?;
                        // v1.9.8: list/array 元素复合赋值（st[i] += 1）此前忽略 op，
                        // 直接 build_store(ep, rhs)，导致退化为 st[i] = rhs。
                        // 与 Var/Field 分支对齐：先取元素 Hi 类型，load 左值，gen_compound 后再存。
                        let obj_ty = obj.ty.clone().unwrap_or(Type::Unknown);
                        let elem_ty = match &obj_ty {
                            Type::Array(elem, _) | Type::List(elem) => (**elem).clone(),
                            _ => Type::Int,
                        };
                        if elem_ty == Type::Float && rhs.is_int_value() {
                            rhs = self.builder.build_signed_int_to_float(rhs.into_int_value(), self.context.f64_type(), "idx.i2f").unwrap().into();
                        }
                        let final_val = if *op == AssignOp::Assign {
                            rhs
                        } else {
                            let lhs = self.builder.build_load(self.llvm_type(&elem_ty)?, ep, "lhs").unwrap();
                            self.gen_compound(&elem_ty, lhs, rhs, *op)?
                        };
                        let _ = self.builder.build_store(ep, final_val);
                        Ok(())
                    }
                }
            }
        }
    }

    fn gen_for(&mut self, var: &str, iter: &Expr, body: &Block) -> HiResult<()> {
        let iter_val = self.gen_expr(iter)?;
        let iter_ty = iter.ty.clone().unwrap_or(Type::List(Box::new(Type::Int)));
        let (elem_ty, len_val, base_ptr, elem_llvm) = match &iter_ty {
            Type::Array(elem, n) => {
                let et = self.llvm_type(elem)?;
                let arr_llvm = self.llvm_type(&iter_ty)?;
                let ptr = self.alloca(arr_llvm, "for_iter");
                let _ = self.builder.build_store(ptr, iter_val);
                let first = unsafe { self.gep_array(arr_llvm, ptr, self.context.i64_type().const_zero(), "first")? };
                let len = self.context.i64_type().const_int(*n as u64, false);
                ((**elem).clone(), len, first, et)
            }
            Type::List(elem) => {
                let et = self.llvm_type(elem)?;
                let ptr = self.alloca(self.list_struct_type().into(), "for_iter");
                let _ = self.builder.build_store(ptr, iter_val);
                let dp = self.builder.build_struct_gep(self.list_struct_type(), ptr, 0, "dp").unwrap();
                let lp = self.builder.build_struct_gep(self.list_struct_type(), ptr, 1, "lp").unwrap();
                let data = self.builder.build_load(self.context.i8_type().ptr_type(addr()), dp, "data").unwrap().into_pointer_value();
                let len = self.builder.build_load(self.context.i64_type(), lp, "len").unwrap().into_int_value();
                ((**elem).clone(), len, data, et)
            }
            _ => return Err(HiError::codegen(iter.pos, "for 只能遍历数组或列表")),
        };

        let fv = self.current_fn()?;
        let cond_bb = self.context.append_basic_block(fv, "for.cond");
        let body_bb = self.context.append_basic_block(fv, "for.body");
        let inc_bb = self.context.append_basic_block(fv, "for.inc");
        let merge_bb = self.context.append_basic_block(fv, "for.end");

        let idx_ptr = self.alloca(self.context.i64_type().into(), "for_idx");
        let _ = self.builder.build_store(idx_ptr, self.context.i64_type().const_zero());
        let _ = self.builder.build_unconditional_branch(cond_bb);

        self.builder.position_at_end(cond_bb);
        let idx = self.builder.build_load(self.context.i64_type(), idx_ptr, "idx").unwrap().into_int_value();
        let cmp = self.builder.build_int_compare(IntPredicate::ULT, idx, len_val, "cmp").unwrap();
        let _ = self.builder.build_conditional_branch(cmp, body_bb, merge_bb);

        self.builder.position_at_end(body_bb);
        let ep = unsafe { self.gep_elem(elem_llvm, base_ptr, idx, "ep")? };
        let elem_val = self.builder.build_load(elem_llvm, ep, "elem").unwrap();
        let var_ptr = self.alloca(elem_llvm, var);
        let _ = self.builder.build_store(var_ptr, elem_val);
        self.scopes.push(HashMap::new());
        let loop_owned = !self.needs_drop(&elem_ty);
        self.scopes.last_mut().unwrap().insert(var.to_string(), VarSlot { ptr: var_ptr, ty: elem_ty, owned: loop_owned, heap: false });
        // v1.9.4: for 循环的 continue 目标为 inc_bb（递增），break 目标为 merge_bb
        self.loop_stack.push((inc_bb, merge_bb));
        self.gen_block(body)?;
        self.loop_stack.pop();
        self.scopes.pop();
        if self.builder.get_insert_block().unwrap().get_terminator().is_none() {
            let _ = self.builder.build_unconditional_branch(inc_bb);
        }

        self.builder.position_at_end(inc_bb);
        let idx = self.builder.build_load(self.context.i64_type(), idx_ptr, "idx").unwrap().into_int_value();
        let next = self.builder.build_int_add(idx, self.context.i64_type().const_int(1, false), "next").unwrap();
        let _ = self.builder.build_store(idx_ptr, next);
        let _ = self.builder.build_unconditional_branch(cond_bb);

        self.builder.position_at_end(merge_bb);
        Ok(())
    }

    /// 并行 for：parallel for i in n: body
    /// 生成 worker(start,end,捕获变量...)，把 [0,n) 分成固定 8 片，spawn 全部再 join。
    /// 调用方作用域中的 int 标量变量按值捕获（传参），故 body 可访问原子句柄等局部变量。
    fn gen_parallel_for(&mut self, var: &str, end: &Expr, body: &Block) -> HiResult<()> {
        let i64t = self.context.i64_type();
        let end_val = self.gen_expr(end)?.into_int_value();

        // ---- 收集捕获变量：当前所有作用域中的 int 变量（排除循环变量）----
        // 在主函数当前位置 load 出它们的值，作为参数传给 worker。
        let mut caps: Vec<(String, IntValue<'ctx>)> = Vec::new();
        for scope in &self.scopes {
            for (name, slot) in scope.iter() {
                if name == var { continue; }
                if slot.ty == Type::Int {
                    let v = self.builder.build_load(i64t, slot.ptr, "pf.cap").unwrap().into_int_value();
                    caps.push((name.clone(), v));
                }
            }
        }
        let ncap = caps.len();
        let nargs = 2 + ncap;

        // ---- 生成 worker 函数 ----
        let wid = self.pfor_count;
        self.pfor_count += 1;
        let fname = format!("hi_pfor_{}", wid);
        let param_tys: Vec<BasicMetadataTypeEnum<'ctx>> = (0..nargs).map(|_| i64t.into()).collect();
        let fn_ty = i64t.fn_type(&param_tys, false);
        let worker = self.module.add_function(&fname, fn_ty, None);
        let wentry = self.context.append_basic_block(worker, "pf.entry");

        let saved_bb = self.builder.get_insert_block();
        let saved_entry = self.current_entry;
        let saved_ret = self.current_ret.clone();

        self.current_entry = Some(wentry);
        self.current_ret = Type::Int;
        self.builder.position_at_end(wentry);

        self.scopes.push(HashMap::new());
        let start_ptr = self.alloca(i64t.into(), "pf.start");
        let _ = self.builder.build_store(start_ptr, worker.get_nth_param(0).unwrap());
        let end_ptr = self.alloca(i64t.into(), "pf.end");
        let _ = self.builder.build_store(end_ptr, worker.get_nth_param(1).unwrap());
        let var_ptr = self.alloca(i64t.into(), var);
        let _ = self.builder.build_store(var_ptr, worker.get_nth_param(0).unwrap());
        {
            // 捕获变量：用 worker 的参数 (2+i) 初始化同名 slot
            let mut cap_slots: Vec<(String, PointerValue<'ctx>)> = Vec::new();
            for (i, (name, _)) in caps.iter().enumerate() {
                let cp = self.alloca(i64t.into(), name);
                let cv = worker.get_nth_param((2 + i) as u32).unwrap();
                let _ = self.builder.build_store(cp, cv);
                cap_slots.push((name.clone(), cp));
            }
            let sc = self.scopes.last_mut().unwrap();
            sc.insert(var.to_string(), VarSlot { ptr: var_ptr, ty: Type::Int, owned: true, heap: false });
            for (name, cp) in cap_slots {
                sc.insert(name, VarSlot { ptr: cp, ty: Type::Int, owned: true, heap: false });
            }
        }

        let cond_bb = self.context.append_basic_block(worker, "pf.cond");
        let body_bb = self.context.append_basic_block(worker, "pf.body");
        let inc_bb = self.context.append_basic_block(worker, "pf.inc");
        let done_bb = self.context.append_basic_block(worker, "pf.done");
        let _ = self.builder.build_unconditional_branch(cond_bb);

        self.builder.position_at_end(cond_bb);
        let iv = self.builder.build_load(i64t, var_ptr, "pf.i").unwrap().into_int_value();
        let ev = self.builder.build_load(i64t, end_ptr, "pf.e").unwrap().into_int_value();
        let cmp = self.builder.build_int_compare(IntPredicate::ULT, iv, ev, "pf.cmp").unwrap();
        let _ = self.builder.build_conditional_branch(cmp, body_bb, done_bb);

        self.builder.position_at_end(body_bb);
        self.scopes.push(HashMap::new());
        self.gen_block(body)?;
        self.scopes.pop();
        if self.builder.get_insert_block().unwrap().get_terminator().is_none() {
            let _ = self.builder.build_unconditional_branch(inc_bb);
        }

        self.builder.position_at_end(inc_bb);
        let iv = self.builder.build_load(i64t, var_ptr, "pf.i").unwrap().into_int_value();
        let next = self.builder.build_int_add(iv, i64t.const_int(1, false), "pf.next").unwrap();
        let _ = self.builder.build_store(var_ptr, next);
        let _ = self.builder.build_unconditional_branch(cond_bb);

        self.builder.position_at_end(done_bb);
        let _ = self.builder.build_return(Some(&i64t.const_zero()));
        self.scopes.pop();

        self.current_entry = saved_entry;
        self.current_ret = saved_ret;
        if let Some(bb) = saved_bb {
            self.builder.position_at_end(bb);
        }

        self.func_sigs.insert(fname.clone(), (vec![Type::Int; nargs], Type::Int));
        self.functions.insert(fname.clone(), worker);

        // ---- 主函数：8 分片 spawn + join（每片带相同捕获参数）----
        const NTHREADS: i64 = 8;
        let nt = i64t.const_int(NTHREADS as u64, false);
        let mut handles: Vec<IntValue<'ctx>> = Vec::new();
        for t in 0..NTHREADS {
            let tval = i64t.const_int(t as u64, false);
            let tnext = i64t.const_int((t + 1) as u64, false);
            let lo = self.builder.build_int_signed_div(self.builder.build_int_mul(tval, end_val, "pf.lo0").unwrap(), nt, "pf.lo").unwrap();
            let hi = self.builder.build_int_signed_div(self.builder.build_int_mul(tnext, end_val, "pf.hi0").unwrap(), nt, "pf.hi").unwrap();
            let mut argv = vec![lo, hi];
            argv.extend(caps.iter().map(|(_, v)| *v));
            let h = self.spawn_worker(&fname, &argv)?;
            handles.push(h);
        }
        for h in handles {
            let _ = self.gen_join(h, &Type::Int, end.pos)?;
        }
        Ok(())
    }

    /// 以一组 i64 参数 spawn 一个函数（parallel for worker 用）
    fn spawn_worker(&mut self, name: &str, args: &[IntValue<'ctx>]) -> HiResult<IntValue<'ctx>> {
        let i64t = self.context.i64_type();
        let i8_ptr = self.context.i8_type().ptr_type(addr());
        let total = i64t.const_int(((2 + args.len()) * 8) as u64, false);
        let raw = self.builder.build_call(self.malloc_fn, &[total.into()], "pf.malloc")
            .unwrap().try_as_basic_value().left().unwrap().into_pointer_value();
        let t0 = unsafe { self.gep_elem(i64t.into(), raw, i64t.const_zero(), "pf.tid") }?;
        let _ = self.builder.build_store(t0, i64t.const_zero());
        for (i, v) in args.iter().enumerate() {
            let slot = unsafe { self.gep_elem(i64t.into(), raw, i64t.const_int((2 + i) as u64, false), "pf.arg") }?;
            let _ = self.builder.build_store(slot, *v);
        }
        let thunk = self.get_or_build_thunk(name)?;
        let thunk_ptr = thunk.as_global_value().as_pointer_value();
        let _ = self.builder.build_call(self.pthread_create_fn,
            &[t0.into(), i8_ptr.const_null().into(), thunk_ptr.into(), raw.into()], "pf.create");
        Ok(self.builder.build_ptr_to_int(raw, i64t, "pf.handle").unwrap())
    }

    fn gen_compound(&mut self, ty: &Type, lhs: BasicValueEnum<'ctx>, rhs: BasicValueEnum<'ctx>, op: AssignOp) -> HiResult<BasicValueEnum<'ctx>> {
        if *ty == Type::Str && op == AssignOp::Add {
            return self.concat_strings(lhs.into_pointer_value(), rhs.into_pointer_value());
        }
        if *ty == Type::Float {
            let a = lhs.into_float_value();
            // rhs 可能是 int（如 result *= i），需隐式提升为 float
            let b = if rhs.is_float_value() { rhs.into_float_value() }
                    else { self.builder.build_signed_int_to_float(rhs.into_int_value(), self.context.f64_type(), "ci2f").unwrap() };
            Ok(match op {
                AssignOp::Add => self.builder.build_float_add(a, b, "f").unwrap().into(),
                AssignOp::Sub => self.builder.build_float_sub(a, b, "f").unwrap().into(),
                AssignOp::Mul => self.builder.build_float_mul(a, b, "f").unwrap().into(),
                AssignOp::Div => self.builder.build_float_div(a, b, "f").unwrap().into(),
                AssignOp::Mod => self.builder.build_float_rem(a, b, "f").unwrap().into(),
                _ => rhs,
            })
        } else {
            let a = lhs.into_int_value(); let b = rhs.into_int_value();
            // v1.9.3: 复合赋值除零守卫（/=、%=）
            if matches!(op, AssignOp::Div | AssignOp::Mod) {
                let zero = b.get_type().const_zero();
                let is_zero = self.builder.build_int_compare(IntPredicate::EQ, b, zero, "divzero.compound").unwrap();
                self.emit_guard(is_zero, "[Hi 运行时错误] 整数除零（复合赋值）\n", SourcePos::default())?;
            }
            Ok(match op {
                AssignOp::Add => self.builder.build_int_add(a, b, "i").unwrap().into(),
                AssignOp::Sub => self.builder.build_int_sub(a, b, "i").unwrap().into(),
                AssignOp::Mul => self.builder.build_int_mul(a, b, "i").unwrap().into(),
                AssignOp::Div => self.builder.build_int_signed_div(a, b, "i").unwrap().into(),
                AssignOp::Mod => self.builder.build_int_signed_rem(a, b, "i").unwrap().into(),
                AssignOp::Shl => self.builder.build_left_shift(a, b, "shl").unwrap().into(),
                AssignOp::Shr => self.builder.build_right_shift(a, b, true, "shr").unwrap().into(),
                AssignOp::BitAnd => self.builder.build_and(a, b, "band").unwrap().into(),
                AssignOp::BitOr => self.builder.build_or(a, b, "bor").unwrap().into(),
                AssignOp::BitXor => self.builder.build_xor(a, b, "bxor").unwrap().into(),
                AssignOp::Assign => rhs,
            })
        }
    }

    // ============ 表达式生成 ============

    fn gen_expr(&mut self, expr: &Expr) -> HiResult<BasicValueEnum<'ctx>> {
        let ty = expr.ty.clone().unwrap_or(Type::Int);
        match &expr.kind {
            ExprKind::IntLit(v) => Ok(self.context.i64_type().const_int(*v as u64, true).into()),
            ExprKind::FloatLit(v) => Ok(self.context.f64_type().const_float(*v).into()),
            ExprKind::BoolLit(v) => Ok(self.context.bool_type().const_int(*v as u64, false).into()),
            ExprKind::StrLit(s) => Ok(self.builder.build_global_string_ptr(s, "str").unwrap().as_pointer_value().into()),
            ExprKind::Var(name) => {
                if let Some(slot) = self.lookup_slot(name) {
                    return Ok(self.builder.build_load(slot.llvm_ty(self)?, slot.ptr, name).unwrap());
                }
                // 0.2 #9：函数名作为一等值 → 生成统一 ABI thunk 的闭包对象
                if self.functions.contains_key(name) && !self.externs.contains_key(name)
                    && !name.starts_with("__hi_lam_") {
                    if let Some(ty) = &expr.ty {
                        if matches!(ty, Type::Callback(_, _) | Type::Func(_, _)) {
                            return self.gen_fn_value(name, expr.pos);
                        }
                    }
                }
                Err(HiError::codegen(expr.pos, format!("未定义的变量 '{}'", name)))
            }
            ExprKind::Binary { op, left, right } => self.gen_binary(op, left, right, &ty),
            ExprKind::Unary { op, operand } => {
                let v = self.gen_expr(operand)?;
                match op {
                    UnaryOp::Neg => {
                        if ty == Type::Float { Ok(self.builder.build_float_neg(v.into_float_value(), "fneg").unwrap().into()) }
                        else { Ok(self.builder.build_int_neg(v.into_int_value(), "ineg").unwrap().into()) }
                    }
                    UnaryOp::Not => {
                        let b = self.as_bool(v, &operand.ty.clone().unwrap_or(Type::Bool))?;
                        Ok(self.builder.build_not(b, "not").unwrap().into())
                    }
                    UnaryOp::BitNot => {
                        Ok(self.builder.build_not(v.into_int_value(), "bitnot").unwrap().into())
                    }
                }
            }
            ExprKind::Call { callee, args } => self.gen_call(expr, callee, args),
            ExprKind::FieldAccess { object, field } => {
                let base = self.gen_expr_ptr(object)?;
                let obj_ty = object.ty.clone().unwrap_or(Type::Unknown);
                let sname = match obj_ty { Type::Named(n) => n, _ => return Err(HiError::codegen(expr.pos, "字段访问目标不是 struct")) };
                let (st, fields) = self.structs.get(&sname).cloned().ok_or_else(|| HiError::codegen(expr.pos, "未知 struct"))?;
                let idx = fields.iter().position(|f| f.name == *field).ok_or_else(|| HiError::codegen(expr.pos, format!("struct '{}' 没有字段 '{}'", sname, field)))?;
                let gep = self.builder.build_struct_gep(st, base, idx as u32, "fld").map_err(|e| HiError::codegen(expr.pos, format!("字段寻址失败: {}", e)))?;
                Ok(self.builder.build_load(self.llvm_type(&fields[idx].ty)?, gep, "val").unwrap())
            }
            ExprKind::Index { object, index } => {
                let idx = self.gen_expr(index)?;
                let idx_int = self.as_i64(idx)?;
                // 0.1.5 FIX-INDEX-PROMOTE: 不能用 expr.ty 作为 load 类型。
                // typeck 数值提升（int op float）会把子表达式 xs[0] 的 ty 改标为 Float，
                // 但 xs 元素实际存 i64；用 f64 load i64 槽会读到 0/垃圾值。
                // 元素类型必须从对象（数组/列表）的真实类型取，不受提升标记污染。
                let obj_ty = object.ty.clone().unwrap_or(Type::Unknown);
                let elem_ty = match &obj_ty {
                    Type::Array(e, _) | Type::List(e) => ((**e).clone()),
                    _ => ty.clone(),
                };
                let ep = self.indexed_ptr(object, idx_int)?;
                Ok(self.builder.build_load(self.llvm_type(&elem_ty)?, ep, "val").unwrap())
            }
            ExprKind::StructLit { name, args } => self.gen_struct_lit(expr, name, args),
            ExprKind::ArrayLit(elems) => {
                // Parser 统一产出 ArrayLit；根据推断类型决定生成固定数组还是动态列表
                match &ty {
                    Type::Array(_, _) => {
                        let arr_ty = self.llvm_type(&ty)?;
                        let arr_ptr = self.alloca(arr_ty, "arr");
                        for (i, e) in elems.iter().enumerate() {
                            let v = self.gen_value(e)?;
                            let iv = self.context.i64_type().const_int(i as u64, false);
                            let ep = unsafe { self.gep_array(arr_ty, arr_ptr, iv, "e")? };
                            let _ = self.builder.build_store(ep, v);
                        }
                        Ok(self.builder.build_load(arr_ty, arr_ptr, "arrval").unwrap())
                    }
                    _ => self.gen_list_lit(&ty, elems),
                }
            }
            ExprKind::ListLit(elems) => self.gen_list_lit(&ty, elems),
            ExprKind::Clone(inner) => {
                let v = self.gen_expr(inner)?;
                let ity = inner.ty.clone().unwrap_or(Type::Int);
                self.clone_value(v, &ity)
            }
            ExprKind::Spawn { name, args } => self.gen_spawn(name, args, expr.pos),
            ExprKind::Lambda { name, .. } => self.gen_lambda_value(name, expr.pos),
            ExprKind::Join(task) => {
                let tv = self.gen_expr(task)?;
                let tid = self.as_i64(tv)?;
                let ret_ty = expr.ty.clone().unwrap_or(Type::Int);
                self.gen_join(tid, &ret_ty, expr.pos)
            }
        }
    }

    // ============ 并发：pthread 线程原语 ============
    //
    // 任务块（malloc 得到的 [N x i64]，句柄即该块地址转为 i64）：
    //   slot 0      : pthread_t（线程 ID）
    //   slot 1      : 返回值（按位保存 i64）
    //   slot 2..    : 参数（按位保存 i64）
    // thunk: i8* (i8*) —— 解包参数 -> 调用真实函数 -> 写回返回值。
    // 跨线程传值（0.2 第四步 #11）：
    //   int/float/bool 按位打包；
    //   str 在调用点复制为新堆串（dup_cstr），thunk 用完后 free；
    //   列表/数组/struct 在调用点深拷贝（clone_value）后装箱到堆（box_value），
    //   thunk 解箱调用，用完后按 drop 规则释放内部资源并 free 箱子；
    //   返回值同理：str 复制、聚合值克隆后装箱回传，join 解箱并释放箱子。

    /// 复制一个 C 字符串到新分配的堆缓冲（跨线程传参/返回用）
    fn dup_cstr(&self, p: PointerValue<'ctx>) -> HiResult<PointerValue<'ctx>> {
        let strlen = self.module.get_function("strlen").unwrap();
        let memcpy = self.module.get_function("memcpy").unwrap();
        let i64t = self.context.i64_type();
        let len = self.builder.build_call(strlen, &[p.into()], "dup.len").unwrap()
            .try_as_basic_value().left().unwrap().into_int_value();
        let n1 = self.builder.build_int_add(len, i64t.const_int(1, false), "dup.n1").unwrap();
        let buf = self.builder.build_call(self.malloc_fn, &[n1.into()], "dup.buf").unwrap()
            .try_as_basic_value().left().unwrap().into_pointer_value();
        let _ = self.builder.build_call(memcpy, &[buf.into(), p.into(), n1.into()], "dup.cp");
        Ok(buf)
    }

    /// 把聚合值（列表/数组/struct）装箱到堆上，返回指针（跨线程值载体）
    fn box_value(&mut self, v: BasicValueEnum<'ctx>, ty: &Type) -> HiResult<PointerValue<'ctx>> {
        let llty = self.llvm_type(ty)?;
        let size = llty.size_of().ok_or_else(|| HiError::codegen(SourcePos::default(), "无法计算装箱大小"))?;
        let raw = self.builder.build_call(self.malloc_fn, &[size.into()], "box.malloc").unwrap()
            .try_as_basic_value().left().unwrap().into_pointer_value();
        let _ = self.builder.build_store(raw, v);
        Ok(raw)
    }

    /// 从堆箱中取出聚合值
    fn unbox_value(&mut self, raw: PointerValue<'ctx>, ty: &Type) -> HiResult<BasicValueEnum<'ctx>> {
        let llty = self.llvm_type(ty)?;
        Ok(self.builder.build_load(llty, raw, "unbox").unwrap())
    }

    fn is_agg_ty(ty: &Type) -> bool {
        matches!(ty, Type::List(_) | Type::Array(..) | Type::Named(_))
    }

    /// 把标量值按位打包成 i64（用于任务块传参/回写）
    fn pack_scalar(&self, v: BasicValueEnum<'ctx>, ty: &Type) -> HiResult<IntValue<'ctx>> {
        let i64t = self.context.i64_type();
        match ty {
            Type::Int => Ok(v.into_int_value()),
            Type::Bool => Ok(self.builder.build_int_z_extend(v.into_int_value(), i64t, "pack.bool").unwrap()),
            Type::Float => Ok(self.builder.build_bit_cast(v.into_float_value(), i64t, "pack.f64").unwrap().into_int_value()),
            _ => Err(HiError::codegen(SourcePos::default(), "并发仅支持 int/float/bool 标量")),
        }
    }

    /// 把 i64 按位解包回标量类型（用于 thunk 内还原参数、join 取返回值）
    fn unpack_scalar(&self, bits: IntValue<'ctx>, ty: &Type) -> HiResult<BasicValueEnum<'ctx>> {
        match ty {
            Type::Int => Ok(bits.into()),
            Type::Bool => Ok(self.builder.build_int_truncate(bits, self.context.bool_type(), "unpack.bool").unwrap().into()),
            Type::Float => Ok(self.builder.build_bit_cast(bits, self.context.f64_type(), "unpack.f64").unwrap()),
            _ => Err(HiError::codegen(SourcePos::default(), "并发仅支持 int/float/bool 标量")),
        }
    }

    /// 取/生成某函数的线程 thunk：i8* @hi_thunk_<name>(i8* %task)
    fn get_or_build_thunk(&mut self, name: &str) -> HiResult<FunctionValue<'ctx>> {
        if let Some(fv) = self.thunks.get(name) {
            return Ok(*fv);
        }
        let (params, ret) = self.func_sigs.get(name).cloned()
            .ok_or_else(|| HiError::codegen(SourcePos::default(), format!("并发函数 '{}' 无签名", name)))?;
        let real_fn = *self.functions.get(name)
            .ok_or_else(|| HiError::codegen(SourcePos::default(), format!("并发函数 '{}' 未定义", name)))?;

        let i8_ptr = self.context.i8_type().ptr_type(addr());
        let i64t = self.context.i64_type();
        let thunk_ty = i8_ptr.fn_type(&[i8_ptr.into()], false);
        let thunk = self.module.add_function(&format!("hi_thunk_{}", name), thunk_ty, None);
        let entry = self.context.append_basic_block(thunk, "entry");

        // 保存 builder 位置与当前函数 entry（alloca 需要指向 thunk 的入口块），生成后恢复
        let saved = self.builder.get_insert_block();
        let saved_entry = self.current_entry;
        self.current_entry = Some(entry);
        self.builder.position_at_end(entry);

        let task_ptr = thunk.get_nth_param(0).unwrap().into_pointer_value();
        // 任务块视为 i64*（opaque pointer 下 bitcast 可省略，这里用 GEP with i64 type）
        let mut call_args: Vec<BasicMetadataValueEnum<'ctx>> = Vec::new();
        // 参数副本：str 直接 free；聚合值按 drop 规则释放内部资源后 free 箱子
        let mut owned_strs: Vec<PointerValue<'ctx>> = Vec::new();
        let mut owned_aggs: Vec<(PointerValue<'ctx>, Option<PointerValue<'ctx>>, Type)> = Vec::new();
        for (i, pty) in params.iter().enumerate() {
            let idx = i64t.const_int((2 + i) as u64, false);
            let slot = unsafe { self.gep_elem(i64t.into(), task_ptr, idx, "arg.slot") }?;
            let bits = self.builder.build_load(i64t, slot, "arg.bits").unwrap().into_int_value();
            if *pty == Type::Str {
                let p = self.builder.build_int_to_ptr(bits, i8_ptr, "arg.str").unwrap();
                owned_strs.push(p);
                call_args.push(p.into());
            } else if Self::is_agg_ty(pty) {
                let p = self.builder.build_int_to_ptr(bits, i8_ptr, "arg.box").unwrap();
                let val = self.unbox_value(p, pty)?;
                let tmp = if self.needs_drop(pty) {
                    let tp = self.alloca(self.llvm_type(pty)?, "arg.tmp");
                    let _ = self.builder.build_store(tp, val);
                    Some(tp)
                } else {
                    None
                };
                owned_aggs.push((p, tmp, pty.clone()));
                call_args.push(val.into());
            } else {
                let val = self.unpack_scalar(bits, pty)?;
                call_args.push(val.into());
            }
        }
        let call_res = self.builder.build_call(real_fn, &call_args, "thunk.call").unwrap();

        // 写回返回值到 slot 1（void 返回写 0）
        // str 返回复制为新堆串；聚合返回克隆后装箱；标量按位
        let ret_slot = unsafe { self.gep_elem(i64t.into(), task_ptr, i64t.const_int(1, false), "ret.slot") }?;
        if ret == Type::Void {
            let _ = self.builder.build_store(ret_slot, i64t.const_zero());
        } else {
            let rv = call_res.try_as_basic_value().left()
                .ok_or_else(|| HiError::codegen(SourcePos::default(), "并发函数返回值读取失败"))?;
            let bits = if ret == Type::Str {
                let copy = self.dup_cstr(rv.into_pointer_value())?;
                self.builder.build_ptr_to_int(copy, i64t, "ret.strbits").unwrap()
            } else if Self::is_agg_ty(&ret) {
                let cloned = self.clone_value(rv, &ret)?;
                let boxed = self.box_value(cloned, &ret)?;
                self.builder.build_ptr_to_int(boxed, i64t, "ret.boxbits").unwrap()
            } else {
                self.pack_scalar(rv, &ret)?
            };
            let _ = self.builder.build_store(ret_slot, bits);
        }
        // 释放参数副本。
        // 聚合返回值的克隆是浅层的（str 字段/元素共享指针），返回值可能引用参数字符串，
        // 故聚合返回时不释放 str 副本（Hi 的字符串模型本就不自动回收，与 concat 结果一致）。
        if !Self::is_agg_ty(&ret) {
            for p in owned_strs {
                let _ = self.builder.build_call(self.free_fn, &[p.into()], "thunk.free");
            }
        }
        for (bx, tmp, ty) in owned_aggs {
            if let Some(tp) = tmp {
                self.emit_drop(tp, &ty)?;
            }
            let _ = self.builder.build_call(self.free_fn, &[bx.into()], "thunk.free");
        }
        let null_ptr = i8_ptr.const_null();
        let _ = self.builder.build_return(Some(&null_ptr));

        self.current_entry = saved_entry;
        if let Some(bb) = saved {
            self.builder.position_at_end(bb);
        }
        self.thunks.insert(name.to_string(), thunk);
        Ok(thunk)
    }

    /// spawn f(args...) -> 任务句柄(i64)
    fn gen_spawn(&mut self, name: &str, args: &[Expr], pos: SourcePos) -> HiResult<BasicValueEnum<'ctx>> {
        let (params, _ret) = self.func_sigs.get(name).cloned()
            .ok_or_else(|| HiError::codegen(pos, format!("spawn 目标 '{}' 未定义", name)))?;
        let n = params.len();
        let i64t = self.context.i64_type();
        let i8_ptr = self.context.i8_type().ptr_type(addr());

        // malloc (2 + n) * 8 字节
        let total = i64t.const_int(((2 + n) * 8) as u64, false);
        let raw = self.builder.build_call(self.malloc_fn, &[total.into()], "task.malloc")
            .unwrap().try_as_basic_value().left().unwrap().into_pointer_value();

        // slot 0 = pthread_t 占位（pthread_create 会写入），先置 0
        let t0 = unsafe { self.gep_elem(i64t.into(), raw, i64t.const_zero(), "task.tid") }?;
        let _ = self.builder.build_store(t0, i64t.const_zero());

        // slot 2.. = 打包参数：标量按位；str 复制；列表/数组/struct 深拷贝后装箱
        for (i, arg) in args.iter().enumerate() {
            let v = self.gen_expr(arg)?;
            let pty = params.get(i).cloned().unwrap_or(Type::Int);
            let bits = if pty == Type::Str {
                let copy = self.dup_cstr(v.into_pointer_value())?;
                self.builder.build_ptr_to_int(copy, i64t, "arg.strbits").unwrap()
            } else if Self::is_agg_ty(&pty) {
                let cloned = self.clone_value(v, &pty)?;
                let boxed = self.box_value(cloned, &pty)?;
                self.builder.build_ptr_to_int(boxed, i64t, "arg.boxbits").unwrap()
            } else {
                self.pack_scalar(v, &pty)?
            };
            let slot = unsafe { self.gep_elem(i64t.into(), raw, i64t.const_int((2 + i) as u64, false), "task.arg") }?;
            let _ = self.builder.build_store(slot, bits);
        }

        // 取 thunk，调用 pthread_create(task.tid, null, thunk, task)
        let thunk = self.get_or_build_thunk(name)?;
        let thunk_ptr = thunk.as_global_value().as_pointer_value();
        let _ = self.builder.build_call(
            self.pthread_create_fn,
            &[t0.into(), i8_ptr.const_null().into(), thunk_ptr.into(), raw.into()],
            "task.create",
        );
        // 句柄 = task 块地址（转为 i64）
        let handle = self.builder.build_ptr_to_int(raw, i64t, "task.handle").unwrap();
        Ok(handle.into())
    }

    /// join(task_handle) -> 返回值（按 expr.ty 决定类型）
    fn gen_join(&mut self, handle: IntValue<'ctx>, ret_ty: &Type, pos: SourcePos) -> HiResult<BasicValueEnum<'ctx>> {
        let i64t = self.context.i64_type();
        let i8_ptr = self.context.i8_type().ptr_type(addr());
        let task_ptr = self.builder.build_int_to_ptr(handle, i8_ptr, "task.ptr").unwrap();

        // slot 0 = pthread_t
        let t0 = unsafe { self.gep_elem(i64t.into(), task_ptr, i64t.const_zero(), "join.tid") }?;
        let tid = self.builder.build_load(i64t, t0, "join.tidv").unwrap().into_int_value();
        // pthread_join(tid, null)
        let _ = self.builder.build_call(self.pthread_join_fn, &[tid.into(), i8_ptr.const_null().into()], "join.wait");

        // slot 1 = 返回值，按当前 join 表达式推断类型解包
        let ret_slot = unsafe { self.gep_elem(i64t.into(), task_ptr, i64t.const_int(1, false), "join.ret") }?;
        let bits = self.builder.build_load(i64t, ret_slot, "join.bits").unwrap().into_int_value();

        // 返回类型由上层 join 表达式的推断类型（Task<T> 的 T）传入
        let _ = pos;
        let val = if *ret_ty == Type::Void {
            bits.into()
        } else if *ret_ty == Type::Str {
            self.builder.build_int_to_ptr(bits, i8_ptr, "join.str").unwrap().into()
        } else if Self::is_agg_ty(ret_ty) {
            let box_ptr = self.builder.build_int_to_ptr(bits, i8_ptr, "join.box").unwrap();
            let v = self.unbox_value(box_ptr, ret_ty)?;
            let _ = self.builder.build_call(self.free_fn, &[box_ptr.into()], "join.boxfree");
            v
        } else {
            self.unpack_scalar(bits, ret_ty)?
        };
        // free(task)
        let _ = self.builder.build_call(self.free_fn, &[task_ptr.into()], "join.free");
        Ok(val)
    }

    fn gen_expr_ptr(&mut self, expr: &Expr) -> HiResult<PointerValue<'ctx>> {
        match &expr.kind {
            ExprKind::Var(name) => {
                let slot = self.lookup_slot(name).ok_or_else(|| HiError::codegen(expr.pos, format!("未定义变量 '{}'", name)))?;
                Ok(slot.ptr)
            }
            ExprKind::FieldAccess { object, field } => {
                let base = self.gen_expr_ptr(object)?;
                let obj_ty = object.ty.clone().unwrap_or(Type::Unknown);
                let sname = match obj_ty { Type::Named(n) => n, _ => return Err(HiError::codegen(expr.pos, "字段访问目标不是 struct")) };
                let (st, fields) = self.structs.get(&sname).cloned().ok_or_else(|| HiError::codegen(expr.pos, "未知 struct"))?;
                let idx = fields.iter().position(|f| f.name == *field).ok_or_else(|| HiError::codegen(expr.pos, "无此字段"))?;
                self.builder.build_struct_gep(st, base, idx as u32, "fld").map_err(|e| HiError::codegen(expr.pos, format!("字段寻址失败: {}", e)))
            }
            ExprKind::Index { object, index } => {
                let idx = self.gen_expr(index)?;
                let idx_int = self.as_i64(idx)?;
                self.indexed_ptr(object, idx_int)
            }
            _ => {
                let v = self.gen_expr(expr)?;
                let ty = expr.ty.clone().unwrap_or(Type::Int);
                let ptr = self.alloca(self.llvm_type(&ty)?, "tmp");
                let _ = self.builder.build_store(ptr, v);
                Ok(ptr)
            }
        }
    }

    /// 运行时守卫：若 `bad` 为真则打印错误并 exit(1)，否则继续到 merge 块。
    /// 用于把「静默 UB」（除零、数组越界）变为明确的运行时错误。
    fn emit_guard(&mut self, bad: IntValue<'ctx>, msg: &str, pos: SourcePos) -> HiResult<()> {
        let func = self.builder.get_insert_block()
            .and_then(|b| b.get_parent())
            .ok_or_else(|| HiError::codegen(pos, "运行时守卫：无当前函数"))?;
        let ok_bb = self.context.append_basic_block(func, "guard.ok");
        let fail_bb = self.context.append_basic_block(func, "guard.fail");
        let _ = self.builder.build_conditional_branch(bad, fail_bb, ok_bb);

        self.builder.position_at_end(fail_bb);
        let gv = self.builder.build_global_string_ptr(msg, "guard.msg").unwrap();
        let _ = self.builder.build_call(self.printf_fn, &[gv.as_pointer_value().into()], "guard.print");
        let exit_fn = self.module.get_function("exit").unwrap();
        let _ = self.builder.build_call(exit_fn, &[self.context.i32_type().const_int(1, false).into()], "guard.exit");
        let _ = self.builder.build_unreachable();

        self.builder.position_at_end(ok_bb);
        Ok(())
    }

    fn gen_binary(&mut self, op: &BinaryOp, left: &Expr, right: &Expr, result_ty: &Type) -> HiResult<BasicValueEnum<'ctx>> {
        // v1.9.3: 逻辑运算实现真正的短路语义（对齐 Python）。
        // 旧实现先无条件求值两侧再按位与/或：既不符合 Python 的 and/or，
        // 也会在 `k >= 0 and out[k] > key` 这类守卫表达式中越界读到邻近内存（静默 UB）。
        if *op == BinaryOp::And || *op == BinaryOp::Or {
            let l = self.gen_expr(left)?;
            let lb = self.as_bool(l, &left.ty.clone().unwrap_or(Type::Bool))?;
            let bool_ty = self.context.bool_type();
            let lhs_bb = self.builder.get_insert_block().unwrap();
            let func = lhs_bb.get_parent().unwrap();
            let rhs_bb = self.context.append_basic_block(func, "logic.rhs");
            let merge_bb = self.context.append_basic_block(func, "logic.merge");
            let zero = bool_ty.const_zero();
            let one = bool_ty.const_all_ones(); // i1 的 true = 全 1
            // and: lb==0 短路为 false；or: lb!=0 短路为 true
            let skip = if *op == BinaryOp::And {
                self.builder.build_int_compare(IntPredicate::EQ, lb, zero, "logic.skip").unwrap()
            } else {
                self.builder.build_int_compare(IntPredicate::NE, lb, zero, "logic.skip").unwrap()
            };
            let short_val = if *op == BinaryOp::And { zero } else { one };
            let _ = self.builder.build_conditional_branch(skip, merge_bb, rhs_bb);

            self.builder.position_at_end(rhs_bb);
            let r = self.gen_expr(right)?;
            let rb = self.as_bool(r, &right.ty.clone().unwrap_or(Type::Bool))?;
            let rhs_end = self.builder.get_insert_block().unwrap();
            let _ = self.builder.build_unconditional_branch(merge_bb);

            self.builder.position_at_end(merge_bb);
            let phi = self.builder.build_phi(bool_ty, "logic.res").unwrap();
            phi.add_incoming(&[(&short_val, lhs_bb), (&rb, rhs_end)]);
            return Ok(phi.as_basic_value().into());
        }

        let l = self.gen_expr(left)?;
        let r = self.gen_expr(right)?;
        let is_float = *result_ty == Type::Float || left.ty == Some(Type::Float) || right.ty == Some(Type::Float);

        // v1.9.4: 字符串拼接 str + str -> str。str 在 LLVM 层是 i8*（PointerValue），
        // 复用 concat 的 malloc+memcpy 逻辑，返回新分配字符串（由作用域 drop 释放）。
        if *op == BinaryOp::Add && l.is_pointer_value() && r.is_pointer_value() {
            return self.concat_strings(l.into_pointer_value(), r.into_pointer_value());
        }

        // 位运算只作用于整数
        if op.is_bitwise() {
            let a = l.into_int_value(); let b = r.into_int_value();
            return Ok(match op {
                BinaryOp::BitAnd => self.builder.build_and(a, b, "band").unwrap().into(),
                BinaryOp::BitOr  => self.builder.build_or(a, b, "bor").unwrap().into(),
                BinaryOp::BitXor => self.builder.build_xor(a, b, "bxor").unwrap().into(),
                BinaryOp::Shl    => self.builder.build_left_shift(a, b, "shl").unwrap().into(),
                BinaryOp::Shr    => self.builder.build_right_shift(a, b, true, "shr").unwrap().into(),
                _ => unreachable!(),
            });
        }

        if op.is_comparison() {
            // ptr 与 ptr / int 地址比较：按地址整数比较，不走 strcmp。
            let is_ptr_cmp = left.ty == Some(Type::Ptr) || right.ty == Some(Type::Ptr)
                || (matches!(left.ty, Some(Type::Str)) && right.ty == Some(Type::Int))
                || (matches!(right.ty, Some(Type::Str)) && left.ty == Some(Type::Int));
            if is_ptr_cmp {
                let i64t = self.context.i64_type();
                let a = if l.is_pointer_value() { self.builder.build_ptr_to_int(l.into_pointer_value(), i64t, "pc.a").unwrap() } else { self.as_i64(l)? };
                let b = if r.is_pointer_value() { self.builder.build_ptr_to_int(r.into_pointer_value(), i64t, "pc.b").unwrap() } else { self.as_i64(r)? };
                let pred = match op {
                    BinaryOp::Eq => IntPredicate::EQ, BinaryOp::Ne => IntPredicate::NE,
                    BinaryOp::Lt => IntPredicate::ULT, BinaryOp::Le => IntPredicate::ULE,
                    BinaryOp::Gt => IntPredicate::UGT, BinaryOp::Ge => IntPredicate::UGE,
                    _ => unreachable!(),
                };
                return Ok(self.builder.build_int_compare(pred, a, b, "picmp").unwrap().into());
            }
            // v1.9.3: 字符串比较。str 在 LLVM 层是 i8*（PointerValue），
            // 旧实现直接 into_int_value() 会触发 inkwell panic。改用 libc strcmp：
            // strcmp 返回 0/负/正，映射到 == != < <= > >= 的字典序语义。
            if l.is_pointer_value() && r.is_pointer_value() {
                let strcmp_fn = self.module.get_function("strcmp").unwrap();
                let cmp = self.builder.build_call(
                    strcmp_fn,
                    &[l.into(), r.into()],
                    "strcmp.cmp",
                ).unwrap().try_as_basic_value().left().unwrap().into_int_value(); // i32
                let zero = cmp.get_type().const_zero();
                let pred = match op {
                    BinaryOp::Eq => IntPredicate::EQ, BinaryOp::Ne => IntPredicate::NE,
                    BinaryOp::Lt => IntPredicate::SLT, BinaryOp::Le => IntPredicate::SLE,
                    BinaryOp::Gt => IntPredicate::SGT, BinaryOp::Ge => IntPredicate::SGE,
                    _ => unreachable!(),
                };
                return Ok(self.builder.build_int_compare(pred, cmp, zero, "scmp").unwrap().into());
            }
            if is_float {
                let a = self.to_float(l, &left.ty.clone().unwrap_or(Type::Int))?;
                let b = self.to_float(r, &right.ty.clone().unwrap_or(Type::Int))?;
                let pred = match op {
                    BinaryOp::Eq => FloatPredicate::OEQ, BinaryOp::Ne => FloatPredicate::ONE,
                    BinaryOp::Lt => FloatPredicate::OLT, BinaryOp::Le => FloatPredicate::OLE,
                    BinaryOp::Gt => FloatPredicate::OGT, BinaryOp::Ge => FloatPredicate::OGE,
                    _ => unreachable!(),
                };
                Ok(self.builder.build_float_compare(pred, a, b, "fcmp").unwrap().into())
            } else {
                let a = l.into_int_value(); let b = r.into_int_value();
                let pred = match op {
                    BinaryOp::Eq => IntPredicate::EQ, BinaryOp::Ne => IntPredicate::NE,
                    BinaryOp::Lt => IntPredicate::SLT, BinaryOp::Le => IntPredicate::SLE,
                    BinaryOp::Gt => IntPredicate::SGT, BinaryOp::Ge => IntPredicate::SGE,
                    _ => unreachable!(),
                };
                Ok(self.builder.build_int_compare(pred, a, b, "icmp").unwrap().into())
            }
        } else if is_float {
            let a = self.to_float(l, &left.ty.clone().unwrap_or(Type::Int))?;
            let b = self.to_float(r, &right.ty.clone().unwrap_or(Type::Int))?;
            if *op == BinaryOp::Pow {
                let pow_fn = self.module.get_function("pow").unwrap();
                let res = self.builder.build_call(pow_fn, &[a.into(), b.into()], "pow.f")
                    .unwrap().try_as_basic_value().left().unwrap().into_float_value();
                return Ok(res.into());
            }
            Ok(match op {
                BinaryOp::Add => self.builder.build_float_add(a, b, "f").unwrap().into(),
                BinaryOp::Sub => self.builder.build_float_sub(a, b, "f").unwrap().into(),
                BinaryOp::Mul => self.builder.build_float_mul(a, b, "f").unwrap().into(),
                BinaryOp::Div => self.builder.build_float_div(a, b, "f").unwrap().into(),
                BinaryOp::Mod => self.builder.build_float_rem(a, b, "f").unwrap().into(),
                _ => unreachable!(),
            })
        } else {
            let a = l.into_int_value(); let b = r.into_int_value();
            // v1.9.3: 整数除零守卫（原为静默 UB，返回随机大数）
            if matches!(op, BinaryOp::Div | BinaryOp::Mod) {
                let zero = b.get_type().const_zero();
                let is_zero = self.builder.build_int_compare(IntPredicate::EQ, b, zero, "divzero.chk").unwrap();
                self.emit_guard(is_zero, "[Hi 运行时错误] 整数除零\n", left.pos)?;
            }
            // v1.9.3: ** 幂运算。整数幂提升到 double 用 pow 计算再转回 i64。
            // 负指数的整数幂（如 2**-1）按整数语义得 0；需要小数请用浮点操作数。
            if *op == BinaryOp::Pow {
                let f64t = self.context.f64_type();
                let af = self.builder.build_signed_int_to_float(a, f64t, "pow.i2f.a").unwrap();
                let bf = self.builder.build_signed_int_to_float(b, f64t, "pow.i2f.b").unwrap();
                let pow_fn = self.module.get_function("pow").unwrap();
                let res = self.builder.build_call(pow_fn, &[af.into(), bf.into()], "pow.i")
                    .unwrap().try_as_basic_value().left().unwrap().into_float_value();
                let back = self.builder.build_float_to_signed_int(res, self.context.i64_type(), "pow.f2i").unwrap();
                return Ok(back.into());
            }
            Ok(match op {
                BinaryOp::Add => self.builder.build_int_add(a, b, "i").unwrap().into(),
                BinaryOp::Sub => self.builder.build_int_sub(a, b, "i").unwrap().into(),
                BinaryOp::Mul => self.builder.build_int_mul(a, b, "i").unwrap().into(),
                BinaryOp::Div => self.builder.build_int_signed_div(a, b, "i").unwrap().into(),
                BinaryOp::Mod => self.builder.build_int_signed_rem(a, b, "i").unwrap().into(),
                _ => unreachable!(),
            })
        }
    }

    /// 拼接两个 i8* 字符串，返回 malloc 的新缓冲（v1.9.4，供 str + str 与 concat 复用）
    fn concat_strings(&self, a: PointerValue<'ctx>, b: PointerValue<'ctx>) -> HiResult<BasicValueEnum<'ctx>> {
        let strlen = self.module.get_function("strlen").unwrap();
        let memcpy = self.module.get_function("memcpy").unwrap();
        let la = self.builder.build_call(strlen, &[a.into()], "ca").unwrap().try_as_basic_value().left().unwrap().into_int_value();
        let lb = self.builder.build_call(strlen, &[b.into()], "cb").unwrap().try_as_basic_value().left().unwrap().into_int_value();
        let total = self.builder.build_int_add(la, lb, "clen").unwrap();
        let size = self.builder.build_int_add(total, self.context.i64_type().const_int(1, false), "csize").unwrap();
        let buf = self.builder.build_call(self.malloc_fn, &[size.into()], "cbuf").unwrap().try_as_basic_value().left().unwrap().into_pointer_value();
        let _ = self.builder.build_call(memcpy, &[buf.into(), a.into(), la.into()], "cma");
        let bdst = unsafe { self.gep_elem(self.context.i8_type().into(), buf, la, "cbd")? };
        let _ = self.builder.build_call(memcpy, &[bdst.into(), b.into(), lb.into()], "cmb");
        let endp = unsafe { self.gep_elem(self.context.i8_type().into(), buf, total, "cend")? };
        let _ = self.builder.build_store(endp, self.context.i8_type().const_zero());
        Ok(buf.into())
    }

    fn to_float(&self, v: BasicValueEnum<'ctx>, _src: &Type) -> HiResult<FloatValue<'ctx>> {
        // 依据值的实际 LLVM 变体判断，而非类型标注：类型检查器会把 int 操作数的
        // ty 改标为 Float 以提示提升，但该值本身仍是 IntValue，盲信标注会 panic。
        match v {
            BasicValueEnum::FloatValue(f) => Ok(f),
            BasicValueEnum::IntValue(i) => {
                Ok(self.builder.build_signed_int_to_float(i, self.context.f64_type(), "i2f").unwrap())
            }
            _ => Err(HiError::codegen(SourcePos::default(), "无法转换为浮点")),
        }
    }

    fn as_bool(&self, v: BasicValueEnum<'ctx>, _ty: &Type) -> HiResult<IntValue<'ctx>> {
        match v {
            BasicValueEnum::IntValue(i) => {
                // i1（bool 或比较结果）直接用；更宽的整数归一化为 i1（!= 0）
                if i.get_type().get_bit_width() == 1 {
                    Ok(i)
                } else {
                    Ok(self.builder.build_int_compare(IntPredicate::NE, i, i.get_type().const_zero(), "bool").unwrap())
                }
            }
            BasicValueEnum::FloatValue(f) => {
                let z = self.context.f64_type().const_zero();
                Ok(self.builder.build_float_compare(FloatPredicate::ONE, f, z, "fbool").unwrap())
            }
            _ => Err(HiError::codegen(SourcePos::default(), "无法转换为布尔")),
        }
    }

    fn as_i64(&self, v: BasicValueEnum<'ctx>) -> HiResult<IntValue<'ctx>> { Ok(v.into_int_value()) }

    /// 对数组指针求下标元素指针：pointee 是 [N x T]，索引为 [0, idx]
    unsafe fn gep_array(&self, arr_llvm: BasicTypeEnum<'ctx>, ptr: PointerValue<'ctx>, idx: IntValue<'ctx>, name: &str) -> HiResult<PointerValue<'ctx>> {
        self.builder.build_in_bounds_gep(
            arr_llvm, ptr,
            &[self.context.i64_type().const_zero(), idx], name,
        ).map_err(|e| HiError::codegen(SourcePos::default(), format!("GEP 失败: {}", e)))
    }

    /// 对元素指针求下标：pointee 是 T，索引为 [idx]
    unsafe fn gep_elem(&self, elem_llvm: BasicTypeEnum<'ctx>, ptr: PointerValue<'ctx>, idx: IntValue<'ctx>, name: &str) -> HiResult<PointerValue<'ctx>> {
        self.builder.build_in_bounds_gep(elem_llvm, ptr, &[idx], name)
            .map_err(|e| HiError::codegen(SourcePos::default(), format!("GEP 失败: {}", e)))
    }

    /// 根据对象类型求下标元素指针（统一数组/列表）
    fn indexed_ptr(&mut self, obj: &Expr, idx_int: IntValue<'ctx>) -> HiResult<PointerValue<'ctx>> {
        let obj_ty = obj.ty.clone().unwrap_or(Type::Unknown);
        let i64t = self.context.i64_type();
        let zero = i64t.const_zero();
        match &obj_ty {
            Type::Array(_, n) => {
                let base = self.gen_expr_ptr(obj)?;
                let arr_llvm = self.llvm_type(&obj_ty)?;
                // v1.9.3: 固定数组越界守卫（原为静默 UB，读到邻近内存）
                let neg = self.builder.build_int_compare(IntPredicate::SLT, idx_int, zero, "idx.neg").unwrap();
                let hi = i64t.const_int(*n as u64, false);
                let over = self.builder.build_int_compare(IntPredicate::SGE, idx_int, hi, "idx.over").unwrap();
                let bad = self.builder.build_or(neg, over, "idx.bad").unwrap();
                self.emit_guard(bad, "[Hi 运行时错误] 数组下标越界\n", obj.pos)?;
                unsafe { self.gep_array(arr_llvm, base, idx_int, "idx") }
            }
            Type::List(elem) => {
                let elem_llvm = self.llvm_type(elem)?;
                let base = self.gen_expr_ptr(obj)?; // 指向 list struct
                let dp = self.builder.build_struct_gep(self.list_struct_type(), base, 0, "dp")
                    .map_err(|e| HiError::codegen(obj.pos, format!("字段寻址失败: {}", e)))?;
                let lp = self.builder.build_struct_gep(self.list_struct_type(), base, 1, "lp").unwrap();
                let len = self.builder.build_load(i64t, lp, "idx.len").unwrap().into_int_value();
                // v1.9.3: 动态列表越界守卫
                let neg = self.builder.build_int_compare(IntPredicate::SLT, idx_int, zero, "idx.neg").unwrap();
                let over = self.builder.build_int_compare(IntPredicate::SGE, idx_int, len, "idx.over").unwrap();
                let bad = self.builder.build_or(neg, over, "idx.bad").unwrap();
                self.emit_guard(bad, "[Hi 运行时错误] 列表下标越界\n", obj.pos)?;
                let data = self.builder.build_load(self.context.i8_type().ptr_type(addr()), dp, "data").unwrap().into_pointer_value();
                unsafe { self.gep_elem(elem_llvm, data, idx_int, "idx") }
            }
            _ => Err(HiError::codegen(obj.pos, "下标访问只能用于数组或列表")),
        }
    }

    /// 用 insertvalue 指令构造含动态值的 struct（常量 struct 不能引用指令结果）
    fn build_struct_value(&self, st: StructType<'ctx>, vals: &[BasicValueEnum<'ctx>]) -> BasicValueEnum<'ctx> {
        let mut agg = inkwell::values::AggregateValueEnum::StructValue(st.get_undef());
        for (i, v) in vals.iter().enumerate() {
            agg = self.builder.build_insert_value(agg, *v, i as u32, "field").unwrap();
        }
        match agg {
            inkwell::values::AggregateValueEnum::StructValue(sv) => sv.into(),
            _ => unreachable!(),
        }
    }

    fn gen_struct_lit(&mut self, expr: &Expr, name: &str, args: &[Expr]) -> HiResult<BasicValueEnum<'ctx>> {
        let (st, fields) = self.structs.get(name).cloned().ok_or_else(|| HiError::codegen(expr.pos, format!("未知 struct '{}'", name)))?;
        if args.len() != fields.len() { return Err(HiError::codegen(expr.pos, "struct 构造参数数量不匹配")); }
        let mut vals = Vec::new();
        for (arg, ft) in args.iter().zip(fields.iter()) {
            // K9：实参若是借用来源（形参 / 别名槽），它的堆指针不能直接塞进新 struct。
            // 否则形参与字段共持同一块内存：调用方释放一次、接收方再释放一次 → double free。
            // 这类字段先深拷贝；局部 owned 变量走 gen_value 的移动语义（源槽清零）。
            let borrowed = match &arg.kind {
                ExprKind::Var(n) => self.lookup_slot(n).map(|sl| !sl.owned).unwrap_or(false),
                _ => false,
            };
            let mut v = if borrowed && self.needs_drop(&ft.ty) {
                let raw = self.gen_expr(arg)?;
                self.clone_value(raw, &ft.ty)?
            } else {
                self.gen_value(arg)?
            };
            if ft.ty == Type::Float && arg.ty == Some(Type::Int) { v = self.to_float(v, &Type::Int)?.into(); }
            vals.push(v);
        }
        Ok(self.build_struct_value(st, &vals))
    }

    fn gen_list_lit(&mut self, ty: &Type, elems: &[Expr]) -> HiResult<BasicValueEnum<'ctx>> {
        let elem_hi = match ty { Type::List(t) => (**t).clone(), _ => Type::Int };
        let elem_llvm = self.llvm_type(&elem_hi)?;
        let n = elems.len() as u64;
        let elem_size = elem_llvm.size_of().ok_or_else(|| HiError::codegen(SourcePos::default(), "无法计算列表元素大小"))?;
        let count = self.context.i64_type().const_int(n.max(1), false);
        let size = self.builder.build_int_mul(elem_size, count, "list.bytes").unwrap();
        let raw = self.builder.build_call(self.malloc_fn, &[size.into()], "malloc").unwrap().try_as_basic_value().left().unwrap().into_pointer_value();
        // LLVM 18 opaque pointer：malloc 返回的 ptr 可直接视作元素指针，无需 bitcast
        let data = raw;
        for (i, e) in elems.iter().enumerate() {
            let v = self.gen_value(e)?;
            let iv = self.context.i64_type().const_int(i as u64, false);
            let p = unsafe { self.gep_elem(elem_llvm, data, iv, "e")? };
            let _ = self.builder.build_store(p, v);
        }
        let nval = self.context.i64_type().const_int(n, false);
        Ok(self.build_struct_value(self.list_ty, &[data.into(), nval.into(), nval.into()]))
    }

    /// 取原子槽指针 &hi_atomics[handle]（handle 已由调用方保证在范围内）
    fn atomic_slot(&self, handle: IntValue<'ctx>) -> HiResult<PointerValue<'ctx>> {
        // hi_atomics 是 [1024 x i64] 全局；以 i64 为 elem 类型、handle 为索引做 GEP。
        unsafe {
            self.gep_elem(
                self.context.i64_type().into(),
                self.atomics,
                handle,
                "atomic.slot",
            )
        }
    }

    fn gen_call(&mut self, expr: &Expr, callee: &Expr, args: &[Expr]) -> HiResult<BasicValueEnum<'ctx>> {
        let name = match &callee.kind { ExprKind::Var(n) => n.clone(), _ => return Err(HiError::codegen(expr.pos, "不支持的调用目标")) };

        // 结构体构造：Point(1, 2)
        if self.structs.contains_key(&name) {
            return self.gen_struct_lit(expr, &name, args);
        }
        // 0.2 #9：间接调用——槽里存的是函数值（fn(...) 变量/参数/返回值）
        if !self.functions.contains_key(&name) {
            if let Some(slot) = self.lookup_slot(&name) {
                if matches!(slot.ty, Type::Callback(_, _) | Type::Func(_, _)) {
                    return self.gen_closure_call(&name, &slot.ty, args, expr.pos);
                }
            }
        }

        // ===== 原子计数原语（全局槽 + atomicrmw seq_cst）=====
        if name == "atomic_new" {
            // 原子分配一个槽：old = atomicrmw(add, counter, 1)，句柄 = old
            let one = self.context.i64_type().const_int(1, false);
            let old = self.builder.build_atomicrmw(
                AtomicRMWBinOp::Add, self.atomic_counter, one, AtomicOrdering::SequentiallyConsistent,
            ).unwrap();
            // 初始化该槽为初值
            let init = self.gen_expr(args.first().ok_or_else(|| HiError::codegen(expr.pos, "atomic_new 需要初值"))?)?.into_int_value();
            let slot = self.atomic_slot(old)?;
            let _ = self.builder.build_store(slot, init);
            return Ok(old.into());
        }
        if name == "atomic_add" {
            let h = self.gen_expr(&args[0])?.into_int_value();
            let delta = self.gen_expr(&args[1])?.into_int_value();
            let slot = self.atomic_slot(h)?;
            let newv = self.builder.build_atomicrmw(AtomicRMWBinOp::Add, slot, delta, AtomicOrdering::SequentiallyConsistent).unwrap();
            let newv = self.builder.build_int_add(newv, delta, "atomic.add.ret").unwrap();
            return Ok(newv.into());
        }
        if name == "atomic_load" {
            let h = self.gen_expr(&args[0])?.into_int_value();
            let slot = self.atomic_slot(h)?;
            let v = self.builder.build_load(self.context.i64_type(), slot, "atomic.load").unwrap();
            return Ok(v);
        }
        if name == "atomic_store" {
            let h = self.gen_expr(&args[0])?.into_int_value();
            let val = self.gen_expr(&args[1])?.into_int_value();
            let slot = self.atomic_slot(h)?;
            let _ = self.builder.build_atomicrmw(AtomicRMWBinOp::Xchg, slot, val, AtomicOrdering::SequentiallyConsistent).unwrap();
            return Ok(self.context.i64_type().const_zero().into());
        }

        if name == "print" || name == "println" {
            for (i, arg) in args.iter().enumerate() {
                if i > 0 { self.print_str(" ")?; }
                let v = self.gen_expr(arg)?;
                self.print_value(v, &arg.ty.clone().unwrap_or(Type::Int))?;
            }
            self.print_str("\n")?;
            return Ok(self.context.i64_type().const_zero().into());
        }
        // range(n) / range(a, b) / range(a, b, step) → 动态 int 列表；空区间（含负 n 的 1 参形式）返回空列表
        if name == "range" {
            let i64t = self.context.i64_type();
            let zero = i64t.const_zero();
            let one = i64t.const_int(1, false);
            let (start, stop, step) = match args.len() {
                1 => (zero, self.gen_expr(&args[0])?.into_int_value(), one),
                2 => (self.gen_expr(&args[0])?.into_int_value(), self.gen_expr(&args[1])?.into_int_value(), one),
                _ => {
                    let a0 = self.gen_expr(&args[0])?.into_int_value();
                    let a1 = self.gen_expr(&args[1])?.into_int_value();
                    let a2 = self.gen_expr(&args[2])?.into_int_value();
                    (a0, a1, a2)
                }
            };
            let step_zero = self.builder.build_int_compare(IntPredicate::EQ, step, zero, "range.step0").unwrap();
            self.emit_guard(step_zero, "[Hi 运行时错误] range 步长不能为 0\n", expr.pos)?;
            let step_neg = self.builder.build_int_compare(IntPredicate::SLT, step, zero, "range.sneg").unwrap();
            // 正步长有效条件 stop > start；负步长有效条件 start > stop
            let valid_pos = self.builder.build_int_compare(IntPredicate::SGT, stop, start, "range.vpos").unwrap();
            let valid_neg = self.builder.build_int_compare(IntPredicate::SGT, start, stop, "range.vneg").unwrap();
            let valid = self.builder.build_select(step_neg, valid_neg, valid_pos, "range.valid").unwrap().into_int_value();
            let span_pos = self.builder.build_int_sub(stop, start, "range.spanp").unwrap();
            let span_neg = self.builder.build_int_sub(start, stop, "range.spann").unwrap();
            let span = self.builder.build_select(step_neg, span_neg, span_pos, "range.span").unwrap().into_int_value();
            let step_abs_neg = self.builder.build_int_sub(zero, step, "range.san").unwrap();
            let step_abs = self.builder.build_select(step_neg, step_abs_neg, step, "range.sabs").unwrap().into_int_value();
            // n = (span + step_abs - 1) / step_abs（仅 valid 时使用）
            let numer = self.builder.build_int_sub(self.builder.build_int_add(span, step_abs, "range.num0").unwrap(), one, "range.num1").unwrap();
            let n_pos = self.builder.build_int_signed_div(numer, step_abs, "range.np").unwrap();
            let n_val = self.builder.build_select(valid, n_pos, zero, "range.n").unwrap().into_int_value();
            let alloc_n = self.builder.build_select(
                self.builder.build_int_compare(IntPredicate::SGT, n_val, zero, "range.npos").unwrap(),
                n_val, one, "range.an",
            ).unwrap().into_int_value();
            let elem_size = i64t.size_of();
            let bytes = self.builder.build_int_mul(elem_size, alloc_n, "bytes").unwrap();
            let raw = self.builder.build_call(self.malloc_fn, &[bytes.into()], "range_malloc").unwrap()
                .try_as_basic_value().left().unwrap().into_pointer_value();
            let i_ptr = self.alloca(i64t.into(), "range_i");
            let _ = self.builder.build_store(i_ptr, zero);
            let fv = self.current_fn()?;
            let cond_bb = self.context.append_basic_block(fv, "range.cond");
            let body_bb = self.context.append_basic_block(fv, "range.body");
            let end_bb = self.context.append_basic_block(fv, "range.end");
            let _ = self.builder.build_unconditional_branch(cond_bb);
            // cond
            self.builder.position_at_end(cond_bb);
            let ri = self.builder.build_load(i64t, i_ptr, "ri").unwrap().into_int_value();
            let cond = self.builder.build_int_compare(IntPredicate::ULT, ri, n_val, "rcmp").unwrap();
            let _ = self.builder.build_conditional_branch(cond, body_bb, end_bb);
            // body: data[i] = start + i * step
            self.builder.position_at_end(body_bb);
            let ri = self.builder.build_load(i64t, i_ptr, "ri").unwrap().into_int_value();
            let ep = unsafe { self.gep_elem(i64t.into(), raw, ri, "slot")? };
            let val = self.builder.build_int_add(start, self.builder.build_int_mul(ri, step, "rstep").unwrap(), "rval").unwrap();
            let _ = self.builder.build_store(ep, val);
            let next = self.builder.build_int_add(ri, one, "next").unwrap();
            let _ = self.builder.build_store(i_ptr, next);
            let _ = self.builder.build_unconditional_branch(cond_bb);
            // end
            self.builder.position_at_end(end_bb);
            return Ok(self.build_struct_value(self.list_ty, &[raw.into(), n_val.into(), n_val.into()]));
        }
        if name == "len" {
            let arg = args.first().ok_or_else(|| HiError::codegen(expr.pos, "len 需要参数"))?;
            match arg.ty.clone() {
                Some(Type::Str) => {
                    let v = self.gen_expr(arg)?;
                    if self.module.get_function("strlen").is_none() {
                        let ft = self.context.i64_type().fn_type(&[self.context.i8_type().ptr_type(addr()).into()], false);
                        self.module.add_function("strlen", ft, None);
                    }
                    let sf = self.module.get_function("strlen").unwrap();
                    return Ok(self.builder.build_call(sf, &[v.into()], "len").unwrap().try_as_basic_value().left().unwrap());
                }
                Some(Type::List(_)) => {
                    let ptr = self.alloca(self.list_struct_type().into(), "lp");
                    let lv = self.gen_expr(arg)?;
                    let _ = self.builder.build_store(ptr, lv);
                    let lp = self.builder.build_struct_gep(self.list_struct_type(), ptr, 1, "len").unwrap();
                    return Ok(self.builder.build_load(self.context.i64_type(), lp, "len").unwrap());
                }
                Some(Type::Array(_, n)) => return Ok(self.context.i64_type().const_int(n as u64, false).into()),
                _ => return Err(HiError::codegen(expr.pos, "len 只支持 str/list/array")),
            }
        }
        if name == "clone" {
            let arg = args.first().ok_or_else(|| HiError::codegen(expr.pos, "clone 需要参数"))?;
            let v = self.gen_expr(arg)?;
            let ity = arg.ty.clone().unwrap_or(Type::Int);
            return self.clone_value(v, &ity);
        }
        // byte(s, i) → 取字符串第 i 个字节（0..255）作为 int
        if name == "byte" {
            let s = self.gen_expr(&args[0])?.into_pointer_value();
            let i = self.gen_expr(&args[1])?.into_int_value();
            let p = unsafe { self.gep_elem(self.context.i8_type().into(), s, i, "byte.p")? };
            let b = self.builder.build_load(self.context.i8_type(), p, "byte.b").unwrap().into_int_value();
            return Ok(self.builder.build_int_z_extend(b, self.context.i64_type(), "byte.i").unwrap().into());
        }
        // concat(a, b) → 拼接两个字符串，返回新分配的字符串
        if name == "concat" {
            let a = self.gen_expr(&args[0])?.into_pointer_value();
            let b = self.gen_expr(&args[1])?.into_pointer_value();
            let strlen = self.module.get_function("strlen").unwrap();
            let memcpy = self.module.get_function("memcpy").unwrap();
            let la = self.builder.build_call(strlen, &[a.into()], "ca").unwrap().try_as_basic_value().left().unwrap().into_int_value();
            let lb = self.builder.build_call(strlen, &[b.into()], "cb").unwrap().try_as_basic_value().left().unwrap().into_int_value();
            let total = self.builder.build_int_add(la, lb, "clen").unwrap();
            let size = self.builder.build_int_add(total, self.context.i64_type().const_int(1, false), "csize").unwrap();
            let buf = self.builder.build_call(self.malloc_fn, &[size.into()], "cbuf").unwrap().try_as_basic_value().left().unwrap().into_pointer_value();
            let _ = self.builder.build_call(memcpy, &[buf.into(), a.into(), la.into()], "cma");
            let bdst = unsafe { self.gep_elem(self.context.i8_type().into(), buf, la, "cbd")? };
            let _ = self.builder.build_call(memcpy, &[bdst.into(), b.into(), lb.into()], "cmb");
            let endp = unsafe { self.gep_elem(self.context.i8_type().into(), buf, total, "cend")? };
            let _ = self.builder.build_store(endp, self.context.i8_type().const_zero());
            return Ok(buf.into());
        }
        // char(n) → 把字节值 n 转为单字符字符串
        if name == "char" {
            let n = self.gen_expr(&args[0])?.into_int_value();
            let buf = self.builder.build_call(self.malloc_fn, &[self.context.i64_type().const_int(2, false).into()], "charbuf").unwrap()
                .try_as_basic_value().left().unwrap().into_pointer_value();
            let b = self.builder.build_int_truncate(n, self.context.i8_type(), "charb").unwrap();
            let _ = self.builder.build_store(buf, b);
            let endp = unsafe { self.gep_elem(self.context.i8_type().into(), buf, self.context.i64_type().const_int(1, false), "charend")? };
            let _ = self.builder.build_store(endp, self.context.i8_type().const_zero());
            return Ok(buf.into());
        }
        // free_str(s) → 释放动态分配的字符串（concat/read_file 的返回值）
        if name == "free_str" {
            // K4：`str` 在 0.1.8 里不区分 .rodata 常量与堆缓冲。只有来源可静态追溯到
            // alloc_bytes / concat / i2s / read_file 的值才真正 free；字面量、列表元素、
            // 函数返回值等无法证明是堆，按 no-op 处理。hic 端的 free_str 同样不发射 free，
            // 两端行为因此对齐，也不会再出现 `free(): invalid pointer`。
            let releasable = self.is_heap_str_expr(&args[0]);
            let s = self.gen_value(&args[0])?.into_pointer_value();
            if releasable {
                let _ = self.builder.build_call(self.free_fn, &[s.into()], "free_str");
            }
            if let ExprKind::Var(n) = &args[0].kind {
                self.update_slot(n, |sl| {
                    sl.heap = false;
                    sl.owned = false;
                });
            }
            return Ok(self.context.i64_type().const_zero().into());
        }
        // read_file(path) → 读取整个文件为字符串（文件不存在/打开失败返回空串，不崩溃）
        if name == "read_file" {
            let path = self.gen_expr(&args[0])?.into_pointer_value();
            // v0.1.5-r3: 文本模式 "r" 在 Windows 会把 CRLF 压成 LF（读回字节数少、内容被改写），
            // 与写端 "wb" 不对称；统一用二进制模式 "rb"。
            let mode = self.builder.build_global_string_ptr("rb", "rmode").unwrap().as_pointer_value();
            let fopen = self.module.get_function("fopen").unwrap();
            let fseek = self.module.get_function("fseek").unwrap();
            let ftell = self.module.get_function("ftell").unwrap();
            let fread = self.module.get_function("fread").unwrap();
            let fclose = self.module.get_function("fclose").unwrap();
            let fp = self.builder.build_call(fopen, &[path.into(), mode.into()], "fp").unwrap().try_as_basic_value().left().unwrap().into_pointer_value();
            let fv = self.current_fn()?;
            let ok_bb = self.context.append_basic_block(fv, "read.ok");
            let null_bb = self.context.append_basic_block(fv, "read.null");
            let cont_bb = self.context.append_basic_block(fv, "read.cont");
            let is_null = self.builder.build_is_null(fp, "fpnull").unwrap();
            let _ = self.builder.build_conditional_branch(is_null, null_bb, ok_bb);
            // 打开失败：返回 malloc 的 1 字节空串（调用方 free_str 安全），与 hic 行为一致
            self.builder.position_at_end(null_bb);
            let empty = self.builder.build_call(self.malloc_fn, &[self.context.i64_type().const_int(1, false).into()], "rempty").unwrap().try_as_basic_value().left().unwrap().into_pointer_value();
            let _ = self.builder.build_store(empty, self.context.i8_type().const_zero());
            let _ = self.builder.build_unconditional_branch(cont_bb);
            let null_end_bb = self.builder.get_insert_block().unwrap();
            // 正常读取
            self.builder.position_at_end(ok_bb);
            // fseek(fp, 0, SEEK_END=2)
            let _ = self.builder.build_call(fseek, &[fp.into(), self.context.i64_type().const_zero().into(), self.context.i32_type().const_int(2, false).into()], "seek_end");
            let size = self.builder.build_call(ftell, &[fp.into()], "fsize").unwrap().try_as_basic_value().left().unwrap().into_int_value();
            // fseek(fp, 0, SEEK_SET=0)
            let _ = self.builder.build_call(fseek, &[fp.into(), self.context.i64_type().const_zero().into(), self.context.i32_type().const_zero().into()], "seek_set");
            let bufsize = self.builder.build_int_add(size, self.context.i64_type().const_int(1, false), "rbufsize").unwrap();
            let buf = self.builder.build_call(self.malloc_fn, &[bufsize.into()], "rbuf").unwrap().try_as_basic_value().left().unwrap().into_pointer_value();
            let _ = self.builder.build_call(fread, &[buf.into(), self.context.i64_type().const_int(1, false).into(), size.into(), fp.into()], "read");
            let _ = self.builder.build_call(fclose, &[fp.into()], "close");
            let endp = unsafe { self.gep_elem(self.context.i8_type().into(), buf, size, "rend")? };
            let _ = self.builder.build_store(endp, self.context.i8_type().const_zero());
            let _ = self.builder.build_unconditional_branch(cont_bb);
            let ok_end_bb = self.builder.get_insert_block().unwrap();
            self.builder.position_at_end(cont_bb);
            let phi = self.builder.build_phi(self.context.i8_type().ptr_type(addr()), "readres").unwrap();
            phi.add_incoming(&[(&empty, null_end_bb), (&buf, ok_end_bb)]);
            return Ok(phi.as_basic_value());
        }
        // write_file(path, content) → 把字符串内容写入文件（覆盖），返回写入字节数；打开失败返回 0
        if name == "write_file" {
            let path = self.gen_expr(&args[0])?.into_pointer_value();
            let content = self.gen_expr(&args[1])?.into_pointer_value();
            let mode = self.builder.build_global_string_ptr("wb", "wmode").unwrap().as_pointer_value();
            let fopen = self.module.get_function("fopen").unwrap();
            let fwrite = self.module.get_function("fwrite").unwrap();
            let fclose = self.module.get_function("fclose").unwrap();
            let strlen = self.module.get_function("strlen").unwrap();
            let fp = self.builder.build_call(fopen, &[path.into(), mode.into()], "wfp").unwrap().try_as_basic_value().left().unwrap().into_pointer_value();
            let fv = self.current_fn()?;
            let ok_bb = self.context.append_basic_block(fv, "write.ok");
            let null_bb = self.context.append_basic_block(fv, "write.null");
            let cont_bb = self.context.append_basic_block(fv, "write.cont");
            let is_null = self.builder.build_is_null(fp, "fpnull").unwrap();
            let _ = self.builder.build_conditional_branch(is_null, null_bb, ok_bb);
            self.builder.position_at_end(null_bb);
            let zero = self.context.i64_type().const_zero();
            let _ = self.builder.build_unconditional_branch(cont_bb);
            let null_end_bb = self.builder.get_insert_block().unwrap();
            self.builder.position_at_end(ok_bb);
            let clen = self.builder.build_call(strlen, &[content.into()], "wlen").unwrap().try_as_basic_value().left().unwrap().into_int_value();
            let written = self.builder.build_call(fwrite, &[content.into(), self.context.i64_type().const_int(1, false).into(), clen.into(), fp.into()], "wrote").unwrap().try_as_basic_value().left().unwrap().into_int_value();
            let _ = self.builder.build_call(fclose, &[fp.into()], "wclose");
            let _ = self.builder.build_unconditional_branch(cont_bb);
            let ok_end_bb = self.builder.get_insert_block().unwrap();
            self.builder.position_at_end(cont_bb);
            let phi = self.builder.build_phi(self.context.i64_type(), "writeres").unwrap();
            phi.add_incoming(&[(&zero, null_end_bb), (&written, ok_end_bb)]);
            return Ok(phi.as_basic_value());
        }
        // list_new(n) → 按变量标注的元素类型动态分配长度为 n 的列表，元素清零
        // 元素类型来自 expr.ty（由类型检查阶段根据变量标注写入）；未标注时默认 int
        if name == "list_new" {
            let n = self.gen_expr(&args[0])?.into_int_value();
            let elem_hi = match expr.ty.clone().unwrap_or(Type::Int) {
                Type::List(t) | Type::Array(t, _) => *t,
                _ => Type::Int,
            };
            let elem_llvm = self.llvm_type(&elem_hi)?;
            let elem_size = elem_llvm.size_of().ok_or_else(|| HiError::codegen(expr.pos, "无法计算列表元素大小"))?;
            let bytes = self.builder.build_int_mul(elem_size, n, "ln.bytes").unwrap();
            let alloc_n = self.builder.build_select(
                self.builder.build_int_compare(IntPredicate::UGT, n, self.context.i64_type().const_zero(), "ln.pos").unwrap(),
                n, self.context.i64_type().const_int(1, false), "ln.n",
            ).unwrap().into_int_value();
            let alloc_bytes = self.builder.build_int_mul(elem_size, alloc_n, "ln.alloc").unwrap();
            let raw = self.builder.build_call(self.malloc_fn, &[alloc_bytes.into()], "ln.malloc").unwrap().try_as_basic_value().left().unwrap().into_pointer_value();
            let memset = self.module.get_function("memset").unwrap();
            let _ = self.builder.build_call(memset, &[raw.into(), self.context.i32_type().const_zero().into(), alloc_bytes.into()], "ln.zero");
            let count = self.builder.build_select(
                self.builder.build_int_compare(IntPredicate::SGT, n, self.context.i64_type().const_zero(), "ln.spos").unwrap(),
                n, self.context.i64_type().const_zero(), "ln.count",
            ).unwrap().into_int_value();
            // [str] 列表的零值应为 ""（空串），不能留 NULL 指针，否则 print(xs[0]) 输出 (null) 或崩溃。
            if elem_hi == Type::Str {
                let empty_s = self.builder.build_global_string_ptr("", "ln.empty").unwrap().as_pointer_value();
                let cnt_ptr = self.alloca(self.context.i64_type().into(), "ln.fi");
                let _ = self.builder.build_store(cnt_ptr, self.context.i64_type().const_zero());
                let fv = self.current_fn()?;
                let fc_bb = self.context.append_basic_block(fv, "ln.fc");
                let fb_bb = self.context.append_basic_block(fv, "ln.fb");
                let fe_bb = self.context.append_basic_block(fv, "ln.fe");
                let _ = self.builder.build_unconditional_branch(fc_bb);
                self.builder.position_at_end(fc_bb);
                let fi = self.builder.build_load(self.context.i64_type(), cnt_ptr, "ln.fiv").unwrap().into_int_value();
                let fcmp = self.builder.build_int_compare(IntPredicate::ULT, fi, count, "ln.fcmp").unwrap();
                let _ = self.builder.build_conditional_branch(fcmp, fb_bb, fe_bb);
                self.builder.position_at_end(fb_bb);
                let ep = unsafe { self.gep_elem(elem_llvm, raw, fi, "ln.ep")? };
                let _ = self.builder.build_store(ep, empty_s);
                let fi_next = self.builder.build_int_add(fi, self.context.i64_type().const_int(1, false), "ln.fin").unwrap();
                let _ = self.builder.build_store(cnt_ptr, fi_next);
                let _ = self.builder.build_unconditional_branch(fc_bb);
                self.builder.position_at_end(fe_bb);
            }
            return Ok(self.build_struct_value(self.list_ty, &[raw.into(), count.into(), count.into()]));
        }
        // alloc_bytes(n) → 分配 n 字节的字节缓冲（当作 str 指针使用），调用方用 free_str 释放
        if name == "alloc_bytes" {
            let n = self.gen_expr(&args[0])?.into_int_value();
            let buf = self.builder.build_call(self.malloc_fn, &[n.into()], "abyte").unwrap().try_as_basic_value().left().unwrap().into_pointer_value();
            return Ok(buf.into());
        }
        // byte_put(buf, i, v) → 在字节缓冲第 i 位置写入 v(0..255)
        if name == "byte_put" {
            let buf = self.gen_expr(&args[0])?.into_pointer_value();
            let i = self.gen_expr(&args[1])?.into_int_value();
            let v = self.gen_expr(&args[2])?.into_int_value();
            let p = unsafe { self.gep_elem(self.context.i8_type().into(), buf, i, "bp.p")? };
            let b = self.builder.build_int_truncate(v, self.context.i8_type(), "bp.b").unwrap();
            let _ = self.builder.build_store(p, b);
            return Ok(self.context.i64_type().const_zero().into());
        }
        // i2s(n) → 整数转字符串（十进制）
        if name == "i2s" {
            let v = self.gen_expr(&args[0])?.into_int_value();
            // 跨平台: Hi 的 int 是 i64。%ld 在 Windows(LLP64) 下 long 仅 32 位会截断，
            // 统一用 %lld（long long 在 LP64/LLP64 下均为 64 位），IR 保持平台中立。
            let fmt = self.builder.build_global_string_ptr("%lld", "i2s.fmt").unwrap().as_pointer_value();
            let buf = self.builder.build_call(self.malloc_fn, &[self.context.i64_type().const_int(32, false).into()], "i2s.buf").unwrap().try_as_basic_value().left().unwrap().into_pointer_value();
            let sprintf = self.module.get_function("sprintf").unwrap();
            let _ = self.builder.build_call(sprintf, &[buf.into(), fmt.into(), v.into()], "i2s.call");
            return Ok(buf.into());
        }
        // s2i(s) → 字符串转整数（十进制，strtoll）
        if name == "s2i" {
            let s = self.gen_expr(&args[0])?.into_pointer_value();
            let null = self.context.i8_type().ptr_type(addr()).const_null();
            let strtoll = self.module.get_function("strtoll").unwrap();
            let v = self.builder.build_call(strtoll, &[s.into(), null.into(), self.context.i32_type().const_int(10, false).into()], "s2i.v").unwrap().try_as_basic_value().left().unwrap().into_int_value();
            return Ok(v.into());
        }
        if name == "i32" {
            let v = self.gen_expr(&args[0])?;
            let f = self.to_float(v, &args[0].ty.clone().unwrap_or(Type::Float))?;
            return Ok(self.builder.build_float_to_signed_int(f, self.context.i64_type(), "f2i").unwrap().into());
        }
        if name == "f64" {
            let v = self.gen_expr(&args[0])?;
            let f = self.to_float(v, &args[0].ty.clone().unwrap_or(Type::Int))?;
            return Ok(f.into());
        }
        // 0.2 #10：fbits/fval —— double 与 i64 的位模式互转（与 hic 内置对齐）
        if name == "fbits" {
            let v = self.gen_expr(&args[0])?;
            let f = self.to_float(v, &args[0].ty.clone().unwrap_or(Type::Float))?;
            let r = self.builder.build_bit_cast(BasicValueEnum::FloatValue(f), self.context.i64_type(), "fbits").unwrap().into_int_value();
            return Ok(r.into());
        }
        if name == "fval" {
            let v = self.gen_expr(&args[0])?.into_int_value();
            let r = self.builder.build_bit_cast(BasicValueEnum::IntValue(v), self.context.f64_type(), "fval").unwrap().into_float_value();
            return Ok(r.into());
        }

        // v1.9.0 数学内置（libm）：float -> float。int 实参先提升为 float。
        let libm_unary: Option<&str> = match name.as_str() {
            "sqrt" | "sin" | "cos" | "tan" | "log" | "log2" | "exp" | "floor" | "ceil" | "round" => Some(name.as_str()),
            "absf" => Some("fabs"),
            _ => None,
        };
        if let Some(libname) = libm_unary {
            let v = self.gen_expr(&args[0])?;
            let f = self.to_float(v, &args[0].ty.clone().unwrap_or(Type::Float))?;
            let fun = self.module.get_function(libname).unwrap();
            let r = self.builder.build_call(fun, &[f.into()], "math").unwrap()
                .try_as_basic_value().left().unwrap();
            return Ok(r);
        }
        if name == "powf" {
            let va = self.gen_expr(&args[0])?;
            let ta = args[0].ty.clone().unwrap_or(Type::Float);
            let a = self.to_float(va, &ta)?;
            let vb = self.gen_expr(&args[1])?;
            let tb = args[1].ty.clone().unwrap_or(Type::Float);
            let b = self.to_float(vb, &tb)?;
            let fun = self.module.get_function("pow").unwrap();
            let r = self.builder.build_call(fun, &[a.into(), b.into()], "pow").unwrap()
                .try_as_basic_value().left().unwrap();
            return Ok(r);
        }
        // v1.9.0 命令行参数与系统命令（自举编译器基础设施）
        if name == "argc" {
            let g = self.module.get_global("hi_argc").ok_or_else(|| HiError::codegen(expr.pos, "argc 全局未初始化"))?;
            let v = self.builder.build_load(self.context.i32_type(), g.as_pointer_value(), "argc").unwrap().into_int_value();
            return Ok(self.builder.build_int_s_extend(v, self.context.i64_type(), "argc.i64").unwrap().into());
        }
        if name == "argv" {
            let idx = self.gen_expr(&args[0])?.into_int_value();
            let argc_g = self.module.get_global("hi_argc").unwrap();
            let argv_g = self.module.get_global("hi_argv").unwrap();
            let argc32 = self.builder.build_load(self.context.i32_type(), argc_g.as_pointer_value(), "argc.chk").unwrap().into_int_value();
            let argc = self.builder.build_int_s_extend(argc32, self.context.i64_type(), "argc.i64b").unwrap();
            let in_range = self.builder.build_int_compare(IntPredicate::ULT, idx, argc, "argv.inrange").unwrap();
            // hi_argv 全局类型 = ptr<ptr<i8>>；加载用具体 PointerType
            let argv_ty = self.context.i8_type().ptr_type(addr()).ptr_type(addr());
            let argv = self.builder.build_load(argv_ty, argv_g.as_pointer_value(), "argv.base").unwrap().into_pointer_value();
            // 越界返回 argv[0]（安全）
            let zero = self.context.i64_type().const_zero();
            let safe_idx = self.builder.build_select(in_range, idx, zero, "argv.safeidx").unwrap().into_int_value();
            let slot = unsafe { self.gep_elem(self.context.i8_type().ptr_type(addr()).into(), argv, safe_idx, "argv.slot")? };
            let s = self.builder.build_load(self.context.i8_type().ptr_type(addr()), slot, "argv.s").unwrap().into_pointer_value();
            // 0.1.19 BUG-005: 返回独立副本，避免指向 C argv 共享缓冲区被后续调用覆盖
            let dup = self.builder.build_call(self.strdup_fn, &[s.into()], "argv.dup").unwrap()
                .try_as_basic_value().left().unwrap().into_pointer_value();
            return Ok(dup.into());
        }
        if name == "exit" {
            let code = self.gen_expr(&args[0])?.into_int_value();
            let c32 = self.builder.build_int_truncate(code, self.context.i32_type(), "exit.code").unwrap();
            let fun = self.module.get_function("exit").unwrap();
            let _ = self.builder.build_call(fun, &[c32.into()], "exit.call");
            return Ok(self.context.i64_type().const_zero().into());
        }
        if name == "system" {
            let cmd = self.gen_expr(&args[0])?.into_pointer_value();
            let fun = self.module.get_function("system").unwrap();
            let r32 = self.builder.build_call(fun, &[cmd.into()], "system.ret").unwrap()
                .try_as_basic_value().left().unwrap().into_int_value();
            let r = self.builder.build_int_s_extend(r32, self.context.i64_type(), "system.i64").unwrap();
            return Ok(r.into());
        }

        // v1.9.30 网络内置：net_get(url, path) / net_post(url, body, path) -> int
        // 使用 libcurl easy API，把响应体直接 fwrite 到 path 文件，返回 HTTP 状态码
        // （网络层失败返回 0，可由 net_status 读取更细的 CURLcode 负值）。
        if name == "net_get" || name == "net_post" {
            let is_post = name == "net_post";
            let url = self.gen_expr(&args[0])?.into_pointer_value();
            let (body, path) = if is_post {
                (Some(self.gen_expr(&args[1])?.into_pointer_value()),
                 self.gen_expr(&args[2])?.into_pointer_value())
            } else {
                (None, self.gen_expr(&args[1])?.into_pointer_value())
            };

            let i32t = self.context.i32_type();
            let i64t = self.context.i64_type();
            let curl = self.builder.build_call(
                self.module.get_function("curl_easy_init").unwrap(), &[], "net.handle").unwrap()
                .try_as_basic_value().left().unwrap().into_pointer_value();
            let wmode = self.builder.build_global_string_ptr("wb", "net.wmode").unwrap().as_pointer_value();
            let fp = self.builder.build_call(
                self.module.get_function("fopen").unwrap(), &[path.into(), wmode.into()], "net.fp").unwrap()
                .try_as_basic_value().left().unwrap().into_pointer_value();

            let setopt = self.module.get_function("curl_easy_setopt").unwrap();
            // CURLOPT_URL = 10002
            self.builder.build_call(setopt, &[curl.into(), i32t.const_int(10002, false).into(), url.into()], "net.s1").unwrap();
            // CURLOPT_WRITEFUNCTION = 20011, fwrite
            let fwrite = self.module.get_function("fwrite").unwrap().as_global_value().as_pointer_value();
            self.builder.build_call(setopt, &[curl.into(), i32t.const_int(20011, false).into(), fwrite.into()], "net.s2").unwrap();
            // CURLOPT_WRITEDATA = 10001, fp
            self.builder.build_call(setopt, &[curl.into(), i32t.const_int(10001, false).into(), fp.into()], "net.s3").unwrap();
            // CURLOPT_FOLLOWLOCATION = 52, 1
            self.builder.build_call(setopt, &[curl.into(), i32t.const_int(52, false).into(), i64t.const_int(1, false).into()], "net.s4").unwrap();
            // CURLOPT_TIMEOUT = 13, 30s
            self.builder.build_call(setopt, &[curl.into(), i32t.const_int(13, false).into(), i64t.const_int(30, false).into()], "net.s5").unwrap();
            // CURLOPT_NOSIGNAL = 99, 1
            self.builder.build_call(setopt, &[curl.into(), i32t.const_int(99, false).into(), i64t.const_int(1, false).into()], "net.s6").unwrap();
            // CURLOPT_USERAGENT = 10018
            let ua = self.builder.build_global_string_ptr("HiLang/1.9", "net.ua").unwrap().as_pointer_value();
            self.builder.build_call(setopt, &[curl.into(), i32t.const_int(10018, false).into(), ua.into()], "net.s7").unwrap();

            if let Some(body) = body {
                // CURLOPT_POSTFIELDS = 10015
                self.builder.build_call(setopt, &[curl.into(), i32t.const_int(10015, false).into(), body.into()], "net.s8").unwrap();
                // CURLOPT_POSTFIELDSIZE = 60
                let blen = self.builder.build_call(self.module.get_function("strlen").unwrap(), &[body.into()], "net.blen").unwrap()
                    .try_as_basic_value().left().unwrap().into_int_value();
                self.builder.build_call(setopt, &[curl.into(), i32t.const_int(60, false).into(), blen.into()], "net.s9").unwrap();
            }

            let rc = self.builder.build_call(
                self.module.get_function("curl_easy_perform").unwrap(), &[curl.into()], "net.perform").unwrap()
                .try_as_basic_value().left().unwrap().into_int_value();

            // CURLINFO_RESPONSE_CODE = 2097154
            let statusp = self.builder.build_alloca(i64t, "net.statusp").unwrap();
            self.builder.build_store(statusp, i64t.const_zero()).unwrap();
            self.builder.build_call(
                self.module.get_function("curl_easy_getinfo").unwrap(),
                &[curl.into(), i32t.const_int(2097154, false).into(), statusp.into()], "net.getinfo").unwrap();
            let status = self.builder.build_load(i64t, statusp, "net.status").unwrap().into_int_value();

            self.builder.build_call(self.module.get_function("fclose").unwrap(), &[fp.into()], "net.close").unwrap();
            self.builder.build_call(self.module.get_function("curl_easy_cleanup").unwrap(), &[curl.into()], "net.cleanup").unwrap();

            // 保存状态码到全局；perform 失败(rc!=0)且无 HTTP 状态时返回 -rc 的负值
            let status_g = self.module.get_global("hi_net_status").unwrap();
            self.builder.build_store(status_g.as_pointer_value(), status).unwrap();
            let rc_zero = i32t.const_zero();
            let ok = self.builder.build_int_compare(IntPredicate::EQ, rc, rc_zero, "net.ok").unwrap();
            let neg_rc = self.builder.build_int_s_extend(
                self.builder.build_int_neg(rc, "net.negrc").unwrap(), i64t, "net.negrc64").unwrap();
            let result = self.builder.build_select(ok, status, neg_rc, "net.ret").unwrap().into_int_value();
            return Ok(result.into());
        }

        if name == "net_status" {
            let g = self.module.get_global("hi_net_status").unwrap();
            let v = self.builder.build_load(self.context.i64_type(), g.as_pointer_value(), "net.status.val").unwrap().into_int_value();
            return Ok(v.into());
        }

        // v2.0 网络服务端内置（POSIX socket）
        // net_listen(port) -> fd：socket(AF_INET,SOCK_STREAM,0) + bind(INADDR_ANY,port) + listen(fd,8)
        if name == "net_listen" {
            let i32t = self.context.i32_type();
            let i16t = self.context.i16_type();
            let i64t = self.context.i64_type();
            let port = self.gen_expr(&args[0])?.into_int_value();
            let port16 = self.builder.build_int_truncate(port, i16t, "net.port16").unwrap();
            let netport = self.builder.build_call(self.module.get_function("htons").unwrap(), &[port16.into()], "net.netport").unwrap()
                .try_as_basic_value().left().unwrap().into_int_value();
            // sockaddr_in: {i16 family, i16 port, i32 addr, [8 x i8] zero} = 16 bytes
            let sa_ty = self.context.struct_type(
                &[i16t.into(), i16t.into(), i32t.into(), self.context.i8_type().array_type(8).into()], false);
            let sa = self.builder.build_alloca(sa_ty, "net.sa").unwrap();
            self.builder.build_call(self.module.get_function("memset").unwrap(),
                &[sa.into(), i32t.const_zero().into(), i64t.const_int(16, false).into()], "net.sazero").unwrap();
            let fam_p = self.builder.build_struct_gep(sa_ty, sa, 0, "net.famp").unwrap();
            self.builder.build_store(fam_p, i16t.const_int(2, false)).unwrap();
            let port_p = self.builder.build_struct_gep(sa_ty, sa, 1, "net.portp").unwrap();
            self.builder.build_store(port_p, netport).unwrap();
            let addr_p = self.builder.build_struct_gep(sa_ty, sa, 2, "net.addrp").unwrap();
            self.builder.build_store(addr_p, i32t.const_zero()).unwrap(); // INADDR_ANY
            let sa_cast = self.builder.build_bit_cast(sa, self.context.i8_type().ptr_type(addr()), "net.saptr").unwrap();
            let fd = self.builder.build_call(self.module.get_function("socket").unwrap(),
                &[i32t.const_int(2, false).into(), i32t.const_int(1, false).into(), i32t.const_zero().into()], "net.fd").unwrap()
                .try_as_basic_value().left().unwrap().into_int_value();
            // 0.2 #12：SO_REUSEADDR，避免服务重启时 TIME_WAIT 占端口
            if self.module.get_function("setsockopt").is_none() {
                self.module.add_function("setsockopt",
                    i32t.fn_type(&[i32t.into(), i32t.into(), i32t.into(),
                        self.context.i8_type().ptr_type(addr()).into(), i32t.into()], false), None);
            }
            let optp = self.builder.build_alloca(i32t, "net.opt").unwrap();
            self.builder.build_store(optp, i32t.const_int(1, false)).unwrap();
            self.builder.build_call(self.module.get_function("setsockopt").unwrap(),
                &[fd.into(), i32t.const_int(1, false).into(), i32t.const_int(2, false).into(),
                  optp.into(), i32t.const_int(4, false).into()], "net.setsockopt").unwrap();
            let brc = self.builder.build_call(self.module.get_function("bind").unwrap(),
                &[fd.into(), sa_cast.into(), i32t.const_int(16, false).into()], "net.bind").unwrap()
                .try_as_basic_value().left().unwrap().into_int_value();
            let lrc = self.builder.build_call(self.module.get_function("listen").unwrap(),
                &[fd.into(), i32t.const_int(128, false).into()], "net.listen").unwrap()
                .try_as_basic_value().left().unwrap().into_int_value();
            let fd64 = self.builder.build_int_s_extend(fd, i64t, "net.fd64").unwrap();
            let bbad = self.builder.build_int_compare(IntPredicate::NE, brc, i32t.const_zero(), "net.bbad").unwrap();
            let lbad = self.builder.build_int_compare(IntPredicate::NE, lrc, i32t.const_zero(), "net.lbad").unwrap();
            let bad = self.builder.build_or(bbad, lbad, "net.bad").unwrap();
            let res = self.builder.build_select(bad, i64t.const_int(u64::MAX, false), fd64, "net.fdsel").unwrap();
            return Ok(res.into());
        }
        // net_accept(fd) -> client fd（失败 -1）
        if name == "net_accept" {
            let i32t = self.context.i32_type();
            let fd64 = self.gen_expr(&args[0])?.into_int_value();
            let fd = self.builder.build_int_truncate(fd64, i32t, "net.fd32").unwrap();
            let null = self.context.i8_type().ptr_type(addr()).const_null();
            let cfd = self.builder.build_call(self.module.get_function("accept").unwrap(),
                &[fd.into(), null.into(), null.into()], "net.cfd").unwrap()
                .try_as_basic_value().left().unwrap().into_int_value();
            let cfd64 = self.builder.build_int_s_extend(cfd, self.context.i64_type(), "net.cfd64").unwrap();
            return Ok(cfd64.into());
        }
        // net_recv(fd, maxlen) -> str：malloc(maxlen+1)，recv 后补 '\\0'
        if name == "net_recv" {
            let i32t = self.context.i32_type();
            let i64t = self.context.i64_type();
            let fd64 = self.gen_expr(&args[0])?.into_int_value();
            let fd = self.builder.build_int_truncate(fd64, i32t, "net.fd32").unwrap();
            let maxlen = self.gen_expr(&args[1])?.into_int_value();
            let bufsize = self.builder.build_int_add(maxlen, i64t.const_int(1, false), "net.rbs").unwrap();
            let buf = self.builder.build_call(self.malloc_fn, &[bufsize.into()], "net.rbuf").unwrap()
                .try_as_basic_value().left().unwrap().into_pointer_value();
            let n = self.builder.build_call(self.module.get_function("recv").unwrap(),
                &[fd.into(), buf.into(), maxlen.into(), i32t.const_zero().into()], "net.rn").unwrap()
                .try_as_basic_value().left().unwrap().into_int_value();
            // 0.2 #12：recv 出错/超时返回 -1，收敛为 0，避免负偏移写坏堆
            let neg = self.builder.build_int_compare(IntPredicate::SLT, n, i64t.const_zero(), "net.rneg").unwrap();
            let ncl = self.builder.build_select(neg, i64t.const_zero(), n, "net.rncl").unwrap().into_int_value();
            let endp = unsafe { self.gep_elem(self.context.i8_type().into(), buf, ncl, "net.rend")? };
            self.builder.build_store(endp, self.context.i8_type().const_zero()).unwrap();
            return Ok(buf.into());
        }
        // net_send(fd, s) -> int（返回发送字节数）
        if name == "net_send" {
            let i32t = self.context.i32_type();
            let fd64 = self.gen_expr(&args[0])?.into_int_value();
            let fd = self.builder.build_int_truncate(fd64, i32t, "net.fd32").unwrap();
            let s = self.gen_expr(&args[1])?.into_pointer_value();
            let len = self.builder.build_call(self.module.get_function("strlen").unwrap(), &[s.into()], "net.slen").unwrap()
                .try_as_basic_value().left().unwrap().into_int_value();
            let n = self.builder.build_call(self.module.get_function("send").unwrap(),
                &[fd.into(), s.into(), len.into(), i32t.const_zero().into()], "net.sn").unwrap()
                .try_as_basic_value().left().unwrap().into_int_value();
            return Ok(n.into());
        }
        // 0.2 #12：安装 SIGTERM(15)/SIGINT(2) 处理器，将 @hi_atomics[1023] 置 1
        if name == "sig_stop_install" {
            let i32t = self.context.i32_type();
            let void_ty = self.context.void_type();
            let i8_ptr = self.context.i8_type().ptr_type(addr());
            let handler = if let Some(h) = self.sig_handler {
                h
            } else {
                let f = self.module.add_function(
                    "hi_sig_stop_handler",
                    void_ty.fn_type(&[i32t.into()], false),
                    None,
                );
                let saved_bb = self.builder.get_insert_block();
                let entry = self.context.append_basic_block(f, "entry");
                self.builder.position_at_end(entry);
                let slot = self.atomic_slot(self.context.i64_type().const_int(1023, false))?;
                let _ = self.builder.build_atomicrmw(
                    AtomicRMWBinOp::Xchg, slot, self.context.i64_type().const_int(1, false),
                    AtomicOrdering::SequentiallyConsistent,
                ).unwrap();
                let _ = self.builder.build_return(None);
                if let Some(bb) = saved_bb {
                    self.builder.position_at_end(bb);
                }
                self.sig_handler = Some(f);
                f
            };
            if self.module.get_function("signal").is_none() {
                self.module.add_function("signal",
                    i8_ptr.fn_type(&[i32t.into(), i8_ptr.into()], false), None);
            }
            let sigfn = self.module.get_function("signal").unwrap();
            let hptr = handler.as_global_value().as_pointer_value();
            let _ = self.builder.build_call(sigfn, &[i32t.const_int(15, false).into(), hptr.into()], "sig.term").unwrap();
            let _ = self.builder.build_call(sigfn, &[i32t.const_int(2, false).into(), hptr.into()], "sig.int").unwrap();
            return Ok(self.context.i64_type().const_zero().into());
        }

        // net_close(fd) -> int
        if name == "net_close" {
            let i32t = self.context.i32_type();
            let fd64 = self.gen_expr(&args[0])?.into_int_value();
            let fd = self.builder.build_int_truncate(fd64, i32t, "net.fd32").unwrap();
            let rc = self.builder.build_call(self.module.get_function("close").unwrap(), &[fd.into()], "net.cl").unwrap()
                .try_as_basic_value().left().unwrap().into_int_value();
            let rc64 = self.builder.build_int_s_extend(rc, self.context.i64_type(), "net.cl64").unwrap();
            return Ok(rc64.into());
        }

        let fv = *self.functions.get(&name).ok_or_else(|| HiError::codegen(expr.pos, format!("未知函数 '{}'", name)))?;
        // v4.0 FFI：取 Hi 层形参类型，用于识别回调参数与句柄转换
        let hitypes: Option<Vec<Type>> = self.func_sigs.get(&name).map(|(p, _)| p.clone());
        let mut call_args: Vec<BasicMetadataValueEnum<'ctx>> = Vec::new();
        // 0.1.8 BORROW-ARG：非 Var 的 List 实参是临时量（list_new/range/字面量结果），
        // 借用后无人释放，调用返回后由调用点回收，避免编译大程序时累积泄漏。
        let steal_idx = self.steals.get(&name).cloned().unwrap_or_default();
        let mut temp_lists: Vec<BasicValueEnum<'ctx>> = Vec::new();
        for (i, arg) in args.iter().enumerate() {
            let formal = hitypes.as_ref().and_then(|v| v.get(i)).cloned().unwrap_or(Type::Unknown);
            // 回调参数：仅 extern（C ABI）形参为 C 函数指针；Hi 函数间的 fn(...) 形参
            // 0.2 #9 起是闭包对象（{fn, env}），由普通 gen_expr 生成，不能再传裸函数地址
            if self.externs.contains_key(&name) && matches!(formal, Type::Callback(_, _)) {
                if let ExprKind::Var(ref fname) = arg.kind {
                    if let Some(cbfv) = self.functions.get(fname).copied() {
                        let cbptr = cbfv.as_global_value().as_pointer_value();
                        call_args.push(cbptr.into());
                        continue;
                    }
                }
            }
            // 普通函数借用实参（不清零，c14_stats 与 hic 对齐）；steals 函数清零移交所有权。
            let is_var_arg = matches!(&arg.kind, ExprKind::Var(_));
            let steal = steal_idx.contains(&i);
            let mut v = if steal { self.gen_value(arg)? } else { self.gen_expr(arg)? };
            if !steal && !is_var_arg {
                if let Some(Type::List(_)) = &arg.ty {
                    temp_lists.push(v);
                }
            }
            let pty = fv.get_params()[i].get_type();
            if pty.is_float_type() && arg.ty == Some(Type::Int) { v = self.to_float(v, &Type::Int)?.into(); }
            // v7.1: extern 的 bool 形参为 i64（C ABI），Hi 内部 bool 值为 i1，需零扩展。
            // 用 pty 位宽判断：形参是 i64 而实参是 i1 时 zext（普通 Hi 函数 bool 形参是 i1，不会触发）。
            if pty.is_int_type() && pty.into_int_type().get_bit_width() == 64 && v.is_int_value()
               && v.into_int_value().get_type().get_bit_width() == 1 {
                v = self.builder.build_int_z_extend(v.into_int_value(), self.context.i64_type(), "bool2i64").unwrap().into();
            }
            // ptr 形参接受 int 实参（Win32 句柄常以整数表示）
            if matches!(formal, Type::Ptr) && v.is_int_value() {
                let iptr = self.context.i64_type().ptr_type(addr());
                v = self.builder.build_int_to_ptr(v.into_int_value(), iptr, "int2ptr").unwrap().into();
            }
            call_args.push(v.into());
        }
        let call = self.builder.build_call(fv, &call_args, "call").unwrap();
        for t in temp_lists {
            let data = self.builder.build_extract_value(t.into_struct_value(), 0, "tmp.data").unwrap().into_pointer_value();
            let _ = self.builder.build_call(self.free_fn, &[data.into()], "tmp.free");
        }
        let mut res = call.try_as_basic_value().left().unwrap_or_else(|| self.context.i64_type().const_zero().into());
        // v7.1: extern 的 bool 返回在 ABI 层是 i64，Hi 内部 bool 是 i1，需截断回 i1。
        // 仅对 extern 生效：externs 里的函数名即 extern；普通 Hi 函数 bool 返回本就是 i1，不会触发。
        if self.externs.contains_key(&name) {
            let ret_ty = self.func_sigs.get(&name).map(|(_, r)| r.clone());
            if ret_ty == Some(Type::Bool) && res.is_int_value()
               && res.into_int_value().get_type().get_bit_width() == 64 {
                res = self.builder.build_int_truncate(res.into_int_value(), self.context.bool_type(), "i64tobool").unwrap().into();
            }
        }
        Ok(res)
    }

    // ============ 0.2 #9：闭包 / 一等函数 ============

    /// 把一个值按统一闭包 ABI 打包为 i64 位模式。
    fn pack_bits(&self, v: BasicValueEnum<'ctx>) -> HiResult<BasicValueEnum<'ctx>> {
        let i64t = self.context.i64_type();
        match v {
            BasicValueEnum::IntValue(i) => {
                if i.get_type().get_bit_width() == 1 {
                    Ok(self.builder.build_int_z_extend(i, i64t, "pack.b").unwrap().into())
                } else if i.get_type().get_bit_width() == 64 {
                    Ok(i.into())
                } else {
                    Ok(self.builder.build_int_z_extend(i, i64t, "pack.i").unwrap().into())
                }
            }
            BasicValueEnum::FloatValue(f) => {
                Ok(self.builder.build_bit_cast(f, i64t, "pack.f").unwrap().into())
            }
            BasicValueEnum::PointerValue(p) => {
                Ok(self.builder.build_ptr_to_int(p, i64t, "pack.p").unwrap().into())
            }
            _ => Err(HiError::codegen(SourcePos::default(), "闭包 ABI 不支持该类型的值")),
        }
    }

    /// 把 i64 位模式按目标类型解包为真实值。
    fn unpack_bits(&self, bits: BasicValueEnum<'ctx>, ty: &Type) -> HiResult<BasicValueEnum<'ctx>> {
        let i64t = self.context.i64_type();
        let iv = bits.into_int_value();
        let i8ptr = self.context.i8_type().ptr_type(addr());
        match ty {
            Type::Int => Ok(iv.into()),
            Type::Bool => Ok(self.builder.build_int_truncate(iv, self.context.bool_type(), "unp.b").unwrap().into()),
            Type::Float => Ok(self.builder.build_bit_cast(iv, self.context.f64_type(), "unp.f").unwrap().into()),
            Type::Str | Type::Ptr | Type::Callback(_, _) | Type::Func(_, _) => {
                Ok(self.builder.build_int_to_ptr(iv, i8ptr, "unp.p").unwrap().into())
            }
            Type::Void => Ok(i64t.const_zero().into()),
            _ => Err(HiError::codegen(SourcePos::default(), format!(
                "闭包 ABI 不支持类型 {}（仅支持 int/float/bool/str/函数值）", ty))),
        }
    }

    fn check_closure_sig(&self, params: &[Type], ret: &Type, pos: SourcePos) -> HiResult<()> {
        let ok = |t: &Type| matches!(t, Type::Int | Type::Float | Type::Bool | Type::Str | Type::Ptr | Type::Callback(_, _) | Type::Func(_, _) | Type::Void | Type::Unknown);
        for p in params {
            if !ok(p) {
                return Err(HiError::codegen(pos, format!(
                    "函数值/闭包暂不支持以 {} 为参数类型（支持 int/float/bool/str/函数值）", p)));
            }
        }
        if !ok(ret) {
            return Err(HiError::codegen(pos, format!(
                "函数值/闭包暂不支持返回 {}（支持 int/float/bool/str/函数值/void）", ret)));
        }
        Ok(())
    }

    /// 构造闭包对象 { fn, env }（malloc 16 字节）。
    fn emit_make_closure(&mut self, fn_ptr: PointerValue<'ctx>, env_ptr: PointerValue<'ctx>) -> HiResult<PointerValue<'ctx>> {
        let i64t = self.context.i64_type();
        let i8ptr = self.context.i8_type().ptr_type(addr());
        let sz = i64t.const_int(16, false);
        let mem = self.builder.build_call(self.malloc_fn, &[sz.into()], "clo.malloc").unwrap()
            .try_as_basic_value().left().unwrap().into_pointer_value();
        let p0 = self.builder.build_struct_gep(self.closure_ty, mem, 0, "clo.fnp").unwrap();
        let _ = self.builder.build_store(p0, fn_ptr);
        let p1 = self.builder.build_struct_gep(self.closure_ty, mem, 1, "clo.envp").unwrap();
        let _ = self.builder.build_store(p1, env_ptr);
        let _ = i8ptr;
        Ok(mem)
    }

    /// 函数名作为值：生成统一 ABI thunk 并包装为闭包对象（env = null）。
    fn gen_fn_value(&mut self, name: &str, pos: SourcePos) -> HiResult<BasicValueEnum<'ctx>> {
        let (params, ret) = self.func_sigs.get(name).cloned()
            .ok_or_else(|| HiError::codegen(pos, format!("函数 '{}' 缺少签名", name)))?;
        self.check_closure_sig(&params, &ret, pos)?;
        let thunk = self.get_or_build_fn_thunk(name, &params, &ret, pos)?;
        let null_env = self.context.i8_type().ptr_type(addr()).const_null();
        let clo = self.emit_make_closure(thunk, null_env)?;
        Ok(clo.into())
    }

    fn get_or_build_fn_thunk(&mut self, name: &str, params: &[Type], ret: &Type, pos: SourcePos) -> HiResult<PointerValue<'ctx>> {
        if let Some(fv) = self.fn_thunks.get(name) {
            return Ok(fv.as_global_value().as_pointer_value());
        }
        let i64t = self.context.i64_type();
        let i8ptr = self.context.i8_type().ptr_type(addr());
        let mut ptypes: Vec<BasicMetadataTypeEnum<'ctx>> = vec![i8ptr.into()];
        for _ in params {
            ptypes.push(i64t.into());
        }
        let fn_type = i64t.fn_type(&ptypes, false);
        let tname = format!("__hi_fthunk_{}", name);
        let thunk = match self.module.get_function(&tname) {
            Some(f) => f,
            None => self.module.add_function(&tname, fn_type, None),
        };
        self.fn_thunks.insert(name.to_string(), thunk);
        let real = *self.functions.get(name)
            .ok_or_else(|| HiError::codegen(pos, format!("未知函数 '{}'", name)))?;
        let saved = self.builder.get_insert_block();
        let entry = self.context.append_basic_block(thunk, "entry");
        self.builder.position_at_end(entry);
        let mut cargs: Vec<BasicMetadataValueEnum<'ctx>> = Vec::new();
        for (i, pty) in params.iter().enumerate() {
            let raw = thunk.get_nth_param((i + 1) as u32).unwrap();
            let v = self.unpack_bits(raw, pty)?;
            cargs.push(v.into());
        }
        let call = self.builder.build_call(real, &cargs, "thunk.call").unwrap();
        let res = call.try_as_basic_value().left();
        let out: BasicValueEnum<'ctx> = if *ret == Type::Void {
            i64t.const_zero().into()
        } else {
            match res {
                Some(v) => self.pack_bits(v)?,
                None => i64t.const_zero().into(),
            }
        };
        let _ = self.builder.build_return(Some(&out));
        if let Some(bb) = saved {
            self.builder.position_at_end(bb);
        }
        Ok(thunk.as_global_value().as_pointer_value())
    }

    /// 闭包字面量 → 构造环境并分配闭包对象。
    fn gen_lambda_value(&mut self, name: &str, pos: SourcePos) -> HiResult<BasicValueEnum<'ctx>> {
        let caps = self.lambda_captures.get(name).cloned().unwrap_or_default();
        let i64t = self.context.i64_type();
        let i8ptr = self.context.i8_type().ptr_type(addr());
        let env_ptr: PointerValue<'ctx> = if caps.is_empty() {
            i8ptr.const_null()
        } else {
            let bytes = i64t.const_int((caps.len() * 8) as u64, false);
            let raw = self.builder.build_call(self.malloc_fn, &[bytes.into()], "env.malloc").unwrap()
                .try_as_basic_value().left().unwrap().into_pointer_value();
            for (i, (cname, cty)) in caps.iter().enumerate() {
                let slot = self.lookup_slot(cname).ok_or_else(|| {
                    HiError::codegen(pos, format!("闭包捕获的变量 '{}' 当前不可用", cname))
                })?;
                let v = self.builder.build_load(slot.llvm_ty(self)?, slot.ptr, "cap.v").unwrap();
                let bits = self.pack_bits(v)?;
                let iv = i64t.const_int(i as u64, false);
                let ep = unsafe { self.gep_elem(i64t.into(), raw, iv, "cap.p")? };
                let _ = self.builder.build_store(ep, bits);
            }
            raw
        };
        let fv = *self.functions.get(name)
            .ok_or_else(|| HiError::codegen(pos, format!("未找到隐藏函数 '{}'", name)))?;
        let fn_ptr = fv.as_global_value().as_pointer_value();
        let clo = self.emit_make_closure(fn_ptr, env_ptr)?;
        Ok(clo.into())
    }

    /// 生成隐藏 lambda 函数：i64 @__hi_lam_N(ptr env, i64 a0, ...)。
    fn gen_lambda_function(&mut self, f: &Function) -> HiResult<()> {
        let fv = *self.functions.get(&f.name)
            .ok_or_else(|| HiError::codegen(f.pos, format!("函数 '{}' 未声明", f.name)))?;
        let ret_ty = f.ret_type.clone().unwrap_or(Type::Void);
        let entry = self.context.append_basic_block(fv, "entry");
        self.current_entry = Some(entry);
        self.builder.position_at_end(entry);
        self.current_ret = ret_ty.clone();
        let saved_lambda_ret = self.lambda_ret.replace(ret_ty.clone());
        self.current_params = f.params.iter().map(|p| p.name.clone()).collect();
        self.scopes.push(HashMap::new());
        let i64t = self.context.i64_type();
        // env 捕获
        let env_param = fv.get_nth_param(0).unwrap().into_pointer_value();
        for (i, (cname, cty)) in f.captures.iter().enumerate() {
            let iv = i64t.const_int(i as u64, false);
            let ep = unsafe { self.gep_elem(i64t.into(), env_param, iv, "env.p")? };
            let bits = self.builder.build_load(i64t, ep, "env.v").unwrap();
            let v = self.unpack_bits(bits, cty)?;
            let ptr = self.alloca(self.llvm_type(cty)?, cname);
            let _ = self.builder.build_store(ptr, v);
            self.scopes.last_mut().unwrap().insert(cname.clone(), VarSlot { ptr, ty: cty.clone(), owned: false, heap: false });
        }
        // 参数
        for (i, p) in f.params.iter().enumerate() {
            let pty = p.ty.clone().unwrap_or(Type::Int);
            let raw = fv.get_nth_param((i + 1) as u32).unwrap();
            let v = self.unpack_bits(raw, &pty)?;
            let ptr = self.alloca(self.llvm_type(&pty)?, &p.name);
            let _ = self.builder.build_store(ptr, v);
            self.scopes.last_mut().unwrap().insert(p.name.clone(), VarSlot { ptr, ty: pty, owned: false, heap: false });
        }
        self.gen_block(&f.body)?;
        let bb = self.builder.get_insert_block().unwrap();
        if bb.get_terminator().is_none() {
            self.drop_all_scopes()?;
            let z = i64t.const_zero();
            let _ = self.builder.build_return(Some(&z));
        }
        self.scopes.pop();
        self.current_entry = None;
        self.current_params.clear();
        self.lambda_ret = saved_lambda_ret;
        Ok(())
    }

    /// 通过函数值变量间接调用：读闭包对象 → 打包实参 → call fn(env, args...) → 解包返回。
    fn gen_closure_call(&mut self, name: &str, ty: &Type, args: &[Expr], pos: SourcePos) -> HiResult<BasicValueEnum<'ctx>> {
        let (params, ret) = match ty {
            Type::Callback(p, r) | Type::Func(p, r) => (p.clone(), (**r).clone()),
            _ => return Err(HiError::codegen(pos, "调用目标不是函数值")),
        };
        if params.len() != args.len() {
            return Err(HiError::codegen(pos, format!(
                "函数值调用参数数量不匹配：期望 {}，实际 {}", params.len(), args.len())));
        }
        self.check_closure_sig(&params, &ret, pos)?;
        let slot = self.lookup_slot(name).ok_or_else(|| HiError::codegen(pos, format!("未定义的变量 '{}'", name)))?;
        let clo_v = self.builder.build_load(slot.llvm_ty(self)?, slot.ptr, "clo").unwrap().into_pointer_value();
        let fnp = self.builder.build_struct_gep(self.closure_ty, clo_v, 0, "clo.fnp").unwrap();
        let envp = self.builder.build_struct_gep(self.closure_ty, clo_v, 1, "clo.envp").unwrap();
        let i8ptr = self.context.i8_type().ptr_type(addr());
        let fn_ptr = self.builder.build_load(i8ptr, fnp, "clo.fn").unwrap().into_pointer_value();
        let env_ptr = self.builder.build_load(i8ptr, envp, "clo.env").unwrap();
        let i64t = self.context.i64_type();
        let mut cargs: Vec<BasicMetadataValueEnum<'ctx>> = vec![env_ptr.into()];
        for (i, arg) in args.iter().enumerate() {
            let mut av = self.gen_expr(arg)?;
            let formal = params.get(i).cloned().unwrap_or(Type::Unknown);
            if formal == Type::Float && av.is_int_value() {
                av = self.to_float(av, &Type::Int)?.into();
            }
            let bits = self.pack_bits(av)?;
            cargs.push(bits.into());
        }
        let mut ptypes: Vec<BasicMetadataTypeEnum<'ctx>> = vec![i8ptr.into()];
        for _ in &params {
            ptypes.push(i64t.into());
        }
        let fn_type = i64t.fn_type(&ptypes, false);
        let call = self.builder.build_indirect_call(fn_type, fn_ptr, &cargs, "clo.call").unwrap();
        let raw = call.try_as_basic_value().left();
        match ret {
            Type::Void => Ok(i64t.const_zero().into()),
            _ => {
                let bits = raw.unwrap_or_else(|| i64t.const_zero().into());
                self.unpack_bits(bits, &ret).map_err(|e| HiError::codegen(pos, e.to_string()))
            }
        }
    }

    fn print_str(&mut self, s: &str) -> HiResult<()> {
        let gv = self.builder.build_global_string_ptr(s, "fmt").unwrap();
        let _ = self.builder.build_call(self.printf_fn, &[gv.as_pointer_value().into()], "printf");
        Ok(())
    }

    fn print_value(&mut self, v: BasicValueEnum<'ctx>, ty: &Type) -> HiResult<()> {
        let fmt = match ty {
            // Hi 的 int 是 i64。%ld 在 Windows(LLP64) 下 long 仅 32 位会截断大整数
            // （如 5000000000→705032704）。统一用 %lld，两平台均为 64 位，IR 平台中立。
            Type::Int => "%lld",
            Type::Float => "%.6g",
            Type::Str => "%s",
            Type::Bool => {
                let b = v.into_int_value();
                let t = self.builder.build_global_string_ptr("True", "bt").unwrap();
                let f = self.builder.build_global_string_ptr("False", "bf").unwrap();
                let sel = self.builder.build_select(b, t.as_pointer_value(), f.as_pointer_value(), "sel").unwrap();
                let fmt = self.builder.build_global_string_ptr("%s", "fmtb").unwrap();
                let _ = self.builder.build_call(self.printf_fn, &[fmt.as_pointer_value().into(), sel.into()], "printf");
                return Ok(());
            }
            _ => {
                return Err(HiError::codegen(
                    SourcePos::new(0, 0),
                    "print 内部错误：不支持的参数类型（仅支持 int/float/bool/str）",
                ));
            }
        };
        let gv = self.builder.build_global_string_ptr(fmt, "fmt").unwrap();
        let _ = self.builder.build_call(self.printf_fn, &[gv.as_pointer_value().into(), v.into()], "printf");
        Ok(())
    }

    fn current_fn(&self) -> HiResult<FunctionValue<'ctx>> {
        self.builder.get_insert_block()
            .and_then(|bb| bb.get_parent())
            .ok_or_else(|| HiError::codegen(SourcePos::default(), "没有当前函数"))
    }

    fn lookup_slot(&self, name: &str) -> Option<VarSlot<'ctx>> {
        self.scopes.iter().rev().find_map(|s| s.get(name).cloned())
    }

    /// 就地修改最近作用域里的同名槽（用于重新赋值时更新 heap/owned 标记）
    fn update_slot<F: FnOnce(&mut VarSlot<'ctx>)>(&mut self, name: &str, f: F) {
        for scope in self.scopes.iter_mut().rev() {
            if let Some(s) = scope.get_mut(name) {
                f(s);
                return;
            }
        }
    }

    /// K4：静态判定一个 `str` 表达式是否指向 hi 自己 malloc 的堆缓冲。
    /// 只有「可追溯到堆生产函数」的值才允许 `free_str` 真正释放；
    /// 字面量、形参、函数返回、列表元素等一律按不可释放处理（no-op）。
    fn is_heap_str_expr(&self, e: &Expr) -> bool {
        match &e.kind {
            // 别名：跟随定义处的标记
            ExprKind::Var(n) => self.lookup_slot(n).map(|s| s.heap).unwrap_or(false),
            // clone 在 0.1.8 是共享指针（不做深拷贝），标记随源
            ExprKind::Clone(inner) => self.is_heap_str_expr(inner),
            ExprKind::Call { callee, .. } => match &callee.kind {
                ExprKind::Var(n) => Self::is_heap_producer(n),
                _ => false,
            },
            _ => false,
        }
    }

    /// 返回堆字符串的内置函数（实现里都是 malloc 出来的）
    fn is_heap_producer(name: &str) -> bool {
        matches!(name, "alloc_bytes" | "concat" | "i2s" | "read_file" | "substr_new")
    }
}

/// 函数是否会「窃取」实参（0.1.8 steals 分析，带别名传递）。
/// 命中条件：某条 return 返回的变量可沿 Let 别名链追溯到形参。
/// 返回可能被返回并需要所有权移交的形参下标（调用点仅清零这些实参槽）。
fn block_steals(b: &Block, params: &[String]) -> Vec<usize> {
    let mut derived: Vec<(String, usize)> = params
        .iter()
        .enumerate()
        .map(|(i, p)| (p.clone(), i))
        .collect();
    let mut hits: Vec<usize> = Vec::new();
    block_steals_inner(b, &mut derived, &mut hits);
    hits.sort();
    hits.dedup();
    hits
}

fn block_steals_inner(b: &Block, derived: &mut Vec<(String, usize)>, hits: &mut Vec<usize>) {
    for st in &b.stmts {
        match st {
            Stmt::Let { name, init, .. } => {
                if let ExprKind::Var(src) = &init.kind {
                    let origin = derived.iter().find(|(d, _)| d == src).map(|(_, i)| *i);
                    if let Some(oi) = origin {
                        if !derived.iter().any(|(d, _)| d == name) {
                            derived.push((name.clone(), oi));
                        }
                    }
                }
            }
            Stmt::Return { value: Some(e), .. } => {
                if let ExprKind::Var(n) = &e.kind {
                    if let Some((_, oi)) = derived.iter().find(|(d, _)| d == n) {
                        hits.push(*oi);
                    }
                }
            }
            Stmt::If { then_block, else_block, .. } => {
                let mut d1 = derived.clone();
                block_steals_inner(then_block, &mut d1, hits);
                if let Some(eb) = else_block {
                    let mut d2 = derived.clone();
                    block_steals_inner(eb, &mut d2, hits);
                }
                for x in d1 {
                    if !derived.iter().any(|(d, _)| d == &x.0) {
                        derived.push(x);
                    }
                }
            }
            Stmt::While { body, .. } | Stmt::For { body, .. } | Stmt::ParallelFor { body, .. } => {
                block_steals_inner(body, derived, hits);
            }
            _ => {}
        }
    }
}

pub fn generate_ir(program: &Program) -> HiResult<String> {
    let context = Context::create();
    let mut cg = CodeGen::new(&context, "hi_module")?;
    cg.generate(program)?;
    Ok(cg.module.print_to_string().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::Lexer;
    use crate::parser::parse;
    use crate::typeck::typecheck;
    use crate::borrowck::borrow_check;

    fn compile(src: &str) -> HiResult<String> {
        let toks = Lexer::new(src).tokenize()?;
        let mut p = parse(toks)?;
        typecheck(&mut p)?;
        borrow_check(&mut p)?;
        generate_ir(&p)
    }

    #[test]
    fn test_hello_ir() {
        let ir = compile("def main():\n    print(\"Hello, Hi!\")\n").unwrap();
        assert!(ir.contains("hi_main"));
        assert!(ir.contains("Hello, Hi!"));
        assert!(ir.contains("printf"));
    }

    #[test]
    fn test_fib_ir() {
        let ir = compile("def fib(n: int) -> int:\n    if n < 2:\n        return n\n    return fib(n - 1) + fib(n - 2)\n\ndef main():\n    print(fib(10))\n").unwrap();
        assert!(ir.contains("define i64 @fib"));
        assert!(ir.contains("icmp"));
    }

    #[test]
    fn test_struct_ir() {
        let ir = compile("struct Point:\n    x: int\n    y: int\n\ndef main():\n    p = Point(1, 2)\n    print(p.x + p.y)\n").unwrap();
        assert!(ir.contains("struct.Point"));
    }

    #[test]
    fn test_loop_ir() {
        let ir = compile("def main():\n    i = 0\n    while i < 10:\n        i += 1\n    print(i)\n").unwrap();
        assert!(ir.contains("while.cond"));
    }

    #[test]
    fn test_auto_drop_emits_free() {
        // 作用域退出时应生成 malloc + free 配对
        let ir = compile("def main():\n    xs = [1, 2, 3]\n    print(len(xs))\n").unwrap();
        assert!(ir.contains("call ptr @malloc"), "应分配列表");
        assert!(ir.contains("call void @free"), "作用域退出应释放列表");
    }

    #[test]
    fn test_scalars_emit_no_free() {
        // 纯标量程序不应产生任何 free
        let ir = compile("def main():\n    x = 1\n    y = x + 2\n    print(y)\n").unwrap();
        assert!(!ir.contains("call void @free"), "标量不需要释放");
    }

    #[test]
    fn test_clone_emits_two_mallocs() {
        // clone 深拷贝：原值与副本各一次 malloc
        let ir = compile("def main():\n    a = [1, 2]\n    b = clone(a)\n    print(len(b))\n").unwrap();
        let mallocs = ir.matches("call ptr @malloc").count();
        assert!(mallocs >= 2, "clone 应深拷贝，产生至少两次 malloc，实际 {}", mallocs);
    }

    #[test]
    fn test_nested_list_drop() {
        // 嵌套列表应能生成正确 IR（元素大小用 size_of 计算，非写死 8 字节）
        let ir = compile("def main():\n    xs = [[1, 2], [3, 4]]\n    print(len(xs))\n").unwrap();
        assert!(ir.contains("@free"));
        assert!(ir.contains("drop.cond"), "嵌套列表元素应递归释放");
    }

    #[test]
    fn test_bitwise_ops() {
        // 用参数（非常量）避免 LLVM 常量折叠，确保指令真正生成
        let ir = compile("def ops(a: int, b: int) -> int:\n    x = a & b\n    y = a | b\n    z = a ^ b\n    s = a << b\n    t = a >> b\n    n = ~a\n    return x + y + z + s + t + n\n\ndef main():\n    print(ops(6, 3))\n").unwrap();
        assert!(ir.contains(" and "), "应有按位与");
        assert!(ir.contains(" or "), "应有按位或");
        assert!(ir.contains(" xor "), "应有按位异或");
        assert!(ir.contains("shl"), "应有左移");
        assert!(ir.contains("shr"), "应有右移");
    }

    #[test]
    fn test_new_primitives() {
        let ir = compile("def main():\n    s = i2s(42)\n    n = s2i(\"7\")\n    b = alloc_bytes(4)\n    byte_put(b, 0, 65)\n    write_file(\"/tmp/x\", b)\n    print(n)\n    free_str(s)\n    free_str(b)\n").unwrap();
        assert!(ir.contains("@sprintf"), "i2s 应调用 sprintf");
        assert!(ir.contains("@strtoll"), "s2i 应调用 strtoll");
        assert!(ir.contains("@fwrite"), "write_file 应调用 fwrite");
    }

    #[test]
    fn test_bitwise_type_error() {
        let r = compile("def main():\n    x = 1.5 & 3\n");
        assert!(r.is_err(), "位运算作用于 float 应报错");
        assert!(r.unwrap_err().to_string().contains("位运算"));
    }
}
