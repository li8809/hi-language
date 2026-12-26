//! 类型检查器：双向类型推断 + 类型标注校验 + 符号表。

use crate::error::{HiError, HiResult, SourcePos};
use crate::parser::ast::*;
use std::collections::HashMap;

/// 结构体信息
#[derive(Debug, Clone)]
pub struct StructInfo {
    pub fields: Vec<Field>,
}

/// 函数信息
#[derive(Debug, Clone)]
pub struct FuncInfo {
    pub params: Vec<Type>,
    pub ret: Type,
}

/// 类型检查器
pub struct TypeChecker {
    /// 全局函数签名
    functions: HashMap<String, FuncInfo>,
    /// 结构体定义
    structs: HashMap<String, StructInfo>,
    /// 局部变量作用域栈
    scopes: Vec<HashMap<String, Type>>,
    /// 0.1.18：与 scopes 同步的「字面量数组常量长度」表，用于常量下标越界编译期拒绝（与 hic E13 对齐）
    const_arr_lens: Vec<HashMap<String, Option<i64>>>,
    /// 当前函数的返回类型
    current_ret: Type,
    /// v2.0 FREEGUARD: 当前函数的参数名集合，用于拒绝 free_str(参数)
    current_params: Vec<String>,
    /// 0.2 #9：隐藏 lambda 函数表（name -> 函数定义，含捕获列表），由 check_expr 的 Lambda 分支检查并回填
    lambdas: HashMap<String, Function>,
}

impl TypeChecker {
    pub fn new() -> Self {
        Self {
            functions: HashMap::new(),
            structs: HashMap::new(),
            scopes: Vec::new(),
            const_arr_lens: Vec::new(),
            current_ret: Type::Void,
            current_params: Vec::new(),
            lambdas: HashMap::new(),
        }
    }

    pub fn check(&mut self, program: &mut Program) -> HiResult<()> {
        // 第一趟：收集全局符号（函数、结构体），支持前向引用
        self.collect(program)?;
        // 0.2 #9：收集隐藏 lambda 函数，函数体在出现 Lambda 表达式的词法位置检查（需要外层作用域）
        for item in &program.items {
            if let Item::Function(f) = item {
                if f.name.starts_with("__hi_lam_") {
                    self.lambdas.insert(f.name.clone(), f.clone());
                }
            }
        }
        // 第二趟：逐个检查函数体（隐藏 lambda 跳过，ret 已由声明显式给出）
        for item in &mut program.items {
            if let Item::Function(f) = item {
                if f.name.starts_with("__hi_lam_") {
                    f.inferred_ret = Some(f.ret_type.clone().unwrap_or(Type::Void));
                    continue;
                }
                self.check_function(f)?;
            }
        }
        // 回填 lambda 的捕获列表与返回类型到 Program，供 borrowck/codegen 使用
        for item in &mut program.items {
            if let Item::Function(f) = item {
                if let Some(lf) = self.lambdas.get(&f.name) {
                    f.captures = lf.captures.clone();
                    f.inferred_ret = lf.inferred_ret.clone();
                    // 关键：body 的表达式类型（expr.ty）在检查克隆体时写入，必须回填给 codegen
                    f.body = lf.body.clone();
                }
            }
        }
        Ok(())
    }

    /// 第一趟：收集函数签名与结构体
    fn collect(&mut self, program: &mut Program) -> HiResult<()> {
        // 先收集结构体
        for item in &program.items {
            if let Item::Struct(s) = item {
                self.structs.insert(
                    s.name.clone(),
                    StructInfo { fields: s.fields.clone() },
                );
            }
        }
        // 内置函数
        self.functions.insert("print".into(), FuncInfo { params: vec![Type::Unknown], ret: Type::Void });
        self.functions.insert("println".into(), FuncInfo { params: vec![Type::Unknown], ret: Type::Void });
        self.functions.insert("range".into(), FuncInfo { params: vec![Type::Int], ret: Type::List(Box::new(Type::Int)) });
        self.functions.insert("len".into(), FuncInfo { params: vec![Type::Unknown], ret: Type::Int });
        self.functions.insert("clone".into(), FuncInfo { params: vec![Type::Unknown], ret: Type::Unknown });
        self.functions.insert("i32".into(), FuncInfo { params: vec![Type::Float], ret: Type::Int });
        self.functions.insert("f64".into(), FuncInfo { params: vec![Type::Int], ret: Type::Float });
        // 0.2 #10：float ↔ i64 位模式（与 hic 同名内置对齐，供 Result 负载打包等源码级 pass 使用）
        self.functions.insert("fbits".into(), FuncInfo { params: vec![Type::Float], ret: Type::Int });
        self.functions.insert("fval".into(), FuncInfo { params: vec![Type::Int], ret: Type::Float });
        // 文本处理原语（自举基础设施）
        self.functions.insert("byte".into(), FuncInfo { params: vec![Type::Str, Type::Int], ret: Type::Int });
        self.functions.insert("read_file".into(), FuncInfo { params: vec![Type::Str], ret: Type::Str });
        self.functions.insert("concat".into(), FuncInfo { params: vec![Type::Str, Type::Str], ret: Type::Str });
        self.functions.insert("free_str".into(), FuncInfo { params: vec![Type::Str], ret: Type::Void });
        self.functions.insert("char".into(), FuncInfo { params: vec![Type::Int], ret: Type::Str });
        // v0.10.0 底层原语：自举与标准库基础设施
        self.functions.insert("write_file".into(), FuncInfo { params: vec![Type::Str, Type::Str], ret: Type::Int });
        self.functions.insert("alloc_bytes".into(), FuncInfo { params: vec![Type::Int], ret: Type::Str });
        self.functions.insert("byte_put".into(), FuncInfo { params: vec![Type::Str, Type::Int, Type::Int], ret: Type::Void });
        self.functions.insert("i2s".into(), FuncInfo { params: vec![Type::Int], ret: Type::Str });
        self.functions.insert("s2i".into(), FuncInfo { params: vec![Type::Str], ret: Type::Int });
        // 动态列表分配：元素类型由变量标注决定，故返回 Unknown
        self.functions.insert("list_new".into(), FuncInfo { params: vec![Type::Int], ret: Type::Unknown });
        // 并发原语：spawn/join 在 check_expr 中特殊处理，此处仅占位以防"未定义"误报
        self.functions.insert("spawn".into(), FuncInfo { params: vec![Type::Unknown], ret: Type::Task(Box::new(Type::Unknown)) });
        self.functions.insert("join".into(), FuncInfo { params: vec![Type::Unknown], ret: Type::Unknown });
        // 原子计数：全局原子槽，句柄为 int（标量，可跨线程按值传递）
        self.functions.insert("atomic_new".into(), FuncInfo { params: vec![Type::Int], ret: Type::Int });
        self.functions.insert("atomic_add".into(), FuncInfo { params: vec![Type::Int, Type::Int], ret: Type::Int });
        self.functions.insert("atomic_load".into(), FuncInfo { params: vec![Type::Int], ret: Type::Int });
        self.functions.insert("atomic_store".into(), FuncInfo { params: vec![Type::Int, Type::Int], ret: Type::Void });
        // v1.9.0 数学内置：链接 libm。全部 float -> float（int 实参可由 assignable_from 隐式提升）。
        for name in ["sqrt", "sin", "cos", "tan", "log", "exp", "floor", "ceil", "round", "absf"].iter() {
            self.functions.insert((*name).into(), FuncInfo { params: vec![Type::Float], ret: Type::Float });
        }
        // 双参数数学内置
        self.functions.insert("powf".into(), FuncInfo { params: vec![Type::Float, Type::Float], ret: Type::Float });
        self.functions.insert("log2".into(), FuncInfo { params: vec![Type::Float], ret: Type::Float });
        // v1.9.0 命令行/系统内置（自举编译器基础设施）
        self.functions.insert("argc".into(), FuncInfo { params: vec![], ret: Type::Int });
        self.functions.insert("argv".into(), FuncInfo { params: vec![Type::Int], ret: Type::Str });
        self.functions.insert("system".into(), FuncInfo { params: vec![Type::Str], ret: Type::Int });
        self.functions.insert("exit".into(), FuncInfo { params: vec![Type::Int], ret: Type::Void });
        // v1.9.30 网络内置（libcurl easy API）：下载到文件，返回 HTTP 状态码（0=网络层失败）
        self.functions.insert("net_get".into(), FuncInfo { params: vec![Type::Str, Type::Str], ret: Type::Int });
        self.functions.insert("net_post".into(), FuncInfo { params: vec![Type::Str, Type::Str, Type::Str], ret: Type::Int });
        self.functions.insert("net_status".into(), FuncInfo { params: vec![], ret: Type::Int });
        // v2.0 网络服务端内置（POSIX socket）
        self.functions.insert("net_listen".into(), FuncInfo { params: vec![Type::Int], ret: Type::Int });
        self.functions.insert("net_accept".into(), FuncInfo { params: vec![Type::Int], ret: Type::Int });
        self.functions.insert("net_recv".into(), FuncInfo { params: vec![Type::Int, Type::Int], ret: Type::Str });
        self.functions.insert("net_send".into(), FuncInfo { params: vec![Type::Int, Type::Str], ret: Type::Int });
        self.functions.insert("net_close".into(), FuncInfo { params: vec![Type::Int], ret: Type::Int });
        self.functions.insert("sig_stop_install".into(), FuncInfo { params: vec![], ret: Type::Int });

        // v4.0 FFI：收集外部 C 函数签名
        for item in &program.items {
            if let Item::Extern(e) = item {
                // 0.1.9 ABI：带位宽的 C 整数在 Hi 层一律按 int 参与类型检查
                let norm = |t: Type| match t {
                    Type::FfiInt { .. } => Type::Int,
                    x => x,
                };
                let params: Vec<Type> = e.params.iter().map(|p| {
                    norm(p.ty.clone().unwrap_or(Type::Unknown))
                }).collect();
                let ret = norm(e.ret_type.clone().unwrap_or(Type::Void));
                self.functions.insert(e.name.clone(), FuncInfo { params, ret });
            }
        }
        // 收集用户函数：先用声明的返回类型，未声明的暂用 Unknown
        for item in &program.items {
            if let Item::Function(f) = item {
                let params: Vec<Type> = f.params.iter().map(|p| {
                    p.ty.clone().unwrap_or(Type::Unknown)
                }).collect();
                let ret = f.ret_type.clone().unwrap_or(Type::Unknown);
                self.functions.insert(f.name.clone(), FuncInfo { params, ret });
            }
        }
        Ok(())
    }

    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
        self.const_arr_lens.push(HashMap::new());
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
        self.const_arr_lens.pop();
    }

    fn declare(&mut self, name: &str, ty: Type, pos: SourcePos) -> HiResult<()> {
        if let Some(scope) = self.scopes.last_mut() {
            if let Some(existing) = scope.get(name) {
                // 同一作用域内同名绑定视为重新赋值（Python 语义：x=1 后再 x=2 是赋值而非重复声明）。
                // 要求类型兼容；CodeGen 会复用已有槽位，BorrowCheck 会重置所有权状态。
                if !existing.assignable_from(&ty) && !ty.assignable_from(existing) && ty != Type::Unknown {
                    return Err(HiError::type_err(pos, format!(
                        "变量 '{}' 重新赋值类型不匹配：原为 {}，现为 {}", name, existing, ty)));
                }
                // 若新类型更精确（原为 Unknown），更新之
                if *existing == Type::Unknown {
                    scope.insert(name.to_string(), ty);
                }
                if let Some(cm) = self.const_arr_lens.last_mut() {
                    cm.entry(name.to_string()).or_insert(None);
                }
                return Ok(());
            }
            scope.insert(name.to_string(), ty);
        }
        if let Some(cm) = self.const_arr_lens.last_mut() {
            cm.entry(name.to_string()).or_insert(None);
        }
        Ok(())
    }

    fn lookup(&self, name: &str) -> Option<Type> {
        for scope in self.scopes.iter().rev() {
            if let Some(t) = scope.get(name) {
                return Some(t.clone());
            }
        }
        None
    }

    fn const_int_of(e: &Expr) -> Option<i64> {
        match &e.kind {
            ExprKind::IntLit(v) => Some(*v),
            ExprKind::Unary { op: UnaryOp::Neg, operand } => Self::const_int_of(operand).map(|v| -v),
            _ => None,
        }
    }

    /// 检查单个函数
    fn check_function(&mut self, f: &mut Function) -> HiResult<()> {
        self.push_scope();

        // v2.0 FREEGUARD: 记录当前函数参数名，供 free_str() 检查。
        self.current_params = f.params.iter().map(|p| p.name.clone()).collect();

        // 参数入作用域
        for p in &f.params {
            let ty = p.ty.clone().unwrap_or(Type::Unknown);
            self.declare(&p.name, ty, p.pos)?;
        }

        // 确定返回类型
        let declared_ret = f.ret_type.clone().unwrap_or(Type::Unknown);
        self.current_ret = declared_ret.clone();

        let body_ty = self.check_block(&mut f.body)?;

        // 推断返回类型（若无标注）
        let ret = if let Some(ref t) = f.ret_type {
            t.clone()
        } else if body_ty != Type::Unknown && body_ty != Type::Void {
            body_ty
        } else {
            Type::Void
        };
        f.inferred_ret = Some(ret.clone());

        // 更新函数表（供后续函数前向调用）
        let params: Vec<Type> = f.params.iter().map(|p| p.ty.clone().unwrap_or(Type::Unknown)).collect();
        self.functions.insert(f.name.clone(), FuncInfo { params, ret });

        self.pop_scope();
        Ok(())
    }

    /// 检查语句块，返回块的类型（最后一条表达式语句的类型，或 void）
    fn check_block(&mut self, block: &mut Block) -> HiResult<Type> {
        self.push_scope();
        let mut last_ty = Type::Void;
        for stmt in &mut block.stmts {
            let t = self.check_stmt(stmt)?;
            if t != Type::Void {
                last_ty = t;
            }
        }
        self.pop_scope();
        Ok(last_ty)
    }

    /// 检查语句，返回该语句产生的类型（非表达式语句返回 Void）
    fn check_stmt(&mut self, stmt: &mut Stmt) -> HiResult<Type> {
        match stmt {
            Stmt::Let { name, ty, init, pos } => {
                let init_ty = self.check_expr(init)?;
                let final_ty = if let Some(declared) = ty {
                    let declared_ref: &Type = declared;
                    // 数组字面量被推断为 List，但允许标注为 Array（元素类型一致即可）
                    let list_array_compatible = match (declared_ref, &init_ty) {
                        (Type::Array(et, _), Type::List(it)) | (Type::List(et), Type::Array(it, _)) => et == it,
                        _ => false,
                    };
                    if !declared.assignable_from(&init_ty) && !list_array_compatible && !matches!(init_ty, Type::Unknown) {
                        return Err(HiError::type_err(
                            *pos,
                            format!("类型不匹配：变量 '{}' 声明为 {}，但初始化值是 {}", name, declared, init_ty),
                        ));
                    }
                    declared.clone()
                } else {
                    if init_ty == Type::Unknown {
                        return Err(HiError::type_err(
                            *pos,
                            format!("无法推断变量 '{}' 的类型，请添加类型标注", name),
                        ));
                    }
                    init_ty
                };
                init.ty = Some(final_ty.clone());
                self.declare(name, final_ty, *pos)?;
                if let Some(scope) = self.const_arr_lens.last_mut() {
                    match &init.kind {
                        ExprKind::ListLit(elems) | ExprKind::ArrayLit(elems) => {
                            scope.insert(name.clone(), Some(elems.len() as i64));
                        }
                        _ => {
                            scope.insert(name.clone(), None);
                        }
                    }
                }
                Ok(Type::Void)
            }
            Stmt::Expr(e) => {
                let t = self.check_expr(e)?;
                Ok(t)
            }
            Stmt::Return { value, pos } => {
                let actual = match value {
                    Some(e) => self.check_expr(e)?,
                    None => Type::Void,
                };
                if self.current_ret != Type::Unknown && self.current_ret != Type::Void {
                    if !self.current_ret.assignable_from(&actual) && actual != Type::Unknown {
                        return Err(HiError::type_err(
                            *pos,
                            format!("返回类型不匹配：期望 {}，实际 {}", self.current_ret, actual),
                        ));
                    }
                }
                // v1.9.14: 带值 return 的类型必须向上传递，否则无标注返回类型的函数
                // （如 `def main(): ... return 0`）会被推断为 void，codegen 却生成 ret i64，
                // 触发 LLVM 模块验证失败。无值 return 保持 Void。
                Ok(actual)
            }
            Stmt::If { cond, then_block, else_block, .. } => {
                let ct = self.check_expr(cond)?;
                if ct != Type::Bool && ct != Type::Unknown {
                    return Err(HiError::type_err(cond.pos, format!("if 条件必须是 bool，实际是 {}", ct)));
                }
                self.check_block(then_block)?;
                if let Some(eb) = else_block {
                    self.check_block(eb)?;
                }
                Ok(Type::Void)
            }
            Stmt::While { cond, body, .. } => {
                let ct = self.check_expr(cond)?;
                if ct != Type::Bool && ct != Type::Unknown {
                    return Err(HiError::type_err(cond.pos, format!("while 条件必须是 bool，实际是 {}", ct)));
                }
                self.check_block(body)?;
                Ok(Type::Void)
            }
            Stmt::For { var, iter, body, pos } => {
                let iter_ty = self.check_expr(iter)?;
                let elem_ty = match iter_ty {
                    Type::List(t) => *t,
                    Type::Array(t, _) => *t,
                    _ => return Err(HiError::type_err(
                        *pos,
                        format!("for 循环只能遍历数组或列表，实际是 {}", iter_ty),
                    )),
                };
                self.push_scope();
                self.declare(var, elem_ty, *pos)?;
                self.check_block(body)?;
                self.pop_scope();
                Ok(Type::Void)
            }
            Stmt::ParallelFor { var, end, body, pos } => {
                let end_ty = self.check_expr(end)?;
                if end_ty != Type::Int {
                    return Err(HiError::type_err(*pos, format!("parallel for 的界必须是 int，实际是 {}", end_ty)));
                }
                self.push_scope();
                self.declare(var, Type::Int, *pos)?;
                self.check_block(body)?;
                self.pop_scope();
                Ok(Type::Void)
            }
            // v1.9.4: break/continue 不改变类型；是否在循环内由 codegen 检查
            Stmt::Break { .. } | Stmt::Continue { .. } => Ok(Type::Void),
            Stmt::Assign { target, op, value, pos } => {
                let tgt_ty = self.check_target(target)?;
                let val_ty = self.check_expr(value)?;
                if *op == AssignOp::Assign {
                    if let AssignTarget::Var(name) = target {
                        let new_len = match &value.kind {
                            ExprKind::ListLit(elems) | ExprKind::ArrayLit(elems) => Some(elems.len() as i64),
                            _ => None,
                        };
                        let mut hit = false;
                        for cm in self.const_arr_lens.iter_mut().rev() {
                            if cm.contains_key(name) {
                                cm.insert(name.clone(), new_len);
                                hit = true;
                                break;
                            }
                        }
                        if !hit {
                            if let Some(cm) = self.const_arr_lens.last_mut() {
                                cm.insert(name.clone(), new_len);
                            }
                        }
                    }
                }
                if *op != AssignOp::Assign {
                    // 字符串拼接支持 s += "..."（与 str + str 对齐）
                    if !(*op == AssignOp::Add && tgt_ty == Type::Str && val_ty == Type::Str) {
                        if !tgt_ty.is_numeric() {
                            return Err(HiError::type_err(*pos, "复合赋值只能用于数值类型或 str +="));
                        }
                        if matches!(op, AssignOp::Shl | AssignOp::Shr | AssignOp::BitAnd | AssignOp::BitOr | AssignOp::BitXor)
                            && (tgt_ty != Type::Int || val_ty != Type::Int)
                        {
                            return Err(HiError::type_err(*pos, "移位与位运算复合赋值要求 int 操作数"));
                        }
                    }
                }
                if !tgt_ty.assignable_from(&val_ty) && val_ty != Type::Unknown {
                    return Err(HiError::type_err(
                        *pos,
                        format!("赋值类型不匹配：目标 {}，值 {}", tgt_ty, val_ty),
                    ));
                }
                Ok(Type::Void)
            }
        }
    }

    fn check_target(&mut self, target: &mut AssignTarget) -> HiResult<Type> {
        match target {
            AssignTarget::Var(name) => {
                let ty = self.lookup(name).ok_or_else(|| {
                    HiError::type_err(SourcePos::default(), format!("未定义的变量 '{}'", name))
                })?;
                Ok(ty)
            }
            AssignTarget::Field(obj, field) => {
                let obj_ty = self.check_expr(obj)?;
                self.field_type(&obj_ty, field, obj.pos)
            }
            AssignTarget::Index(obj, index) => {
                let obj_ty = self.check_expr(obj)?;
                self.check_expr(index)?;
                match obj_ty {
                    Type::Array(t, _) | Type::List(t) => Ok(*t),
                    _ => Err(HiError::type_err(obj.pos, "下标访问只能用于数组或列表")),
                }
            }
        }
    }

    /// 检查表达式，返回其类型并写入 expr.ty
    fn check_expr(&mut self, expr: &mut Expr) -> HiResult<Type> {
        let ty = self.check_expr_inner(expr)?;
        expr.ty = Some(ty.clone());
        Ok(ty)
    }

    fn check_expr_inner(&mut self, expr: &mut Expr) -> HiResult<Type> {
        match &mut expr.kind {
            ExprKind::IntLit(_) => Ok(Type::Int),
            ExprKind::FloatLit(_) => Ok(Type::Float),
            ExprKind::StrLit(_) => Ok(Type::Str),
            ExprKind::BoolLit(_) => Ok(Type::Bool),
            ExprKind::Var(name) => {
                // 先查局部变量，再查函数名（函数作为值），最后是结构体构造器
                if let Some(t) = self.lookup(name) {
                    return Ok(t);
                }
                if let Some(fi) = self.functions.get(name) {
                    return Ok(Type::Func(fi.params.clone(), Box::new(fi.ret.clone())));
                }
                if self.structs.contains_key(name) {
                    return Ok(Type::Named(name.clone()));
                }
                Err(HiError::type_err(expr.pos, format!("未定义的变量或函数 '{}'", name)))
            }
            ExprKind::Binary { op, left, right } => {
                let lt = self.check_expr(left)?;
                let rt = self.check_expr(right)?;
                if op.is_comparison() {
                    let ptr_int = matches!((&lt, &rt), (Type::Ptr, Type::Int) | (Type::Int, Type::Ptr));
                    // 0.1.17: alloc_bytes 返回 str（底层是 i8*），允许与整数 0 做 NULL 指针比较
                    let str_null = matches!((&lt, &rt), (Type::Str, Type::Int) | (Type::Int, Type::Str))
                        && (matches!(op, BinaryOp::Eq | BinaryOp::Ne))
                        && (matches!(&left.kind, ExprKind::IntLit(0)) || matches!(&right.kind, ExprKind::IntLit(0)));
                    if lt != rt && !(lt.is_numeric() && rt.is_numeric()) && !ptr_int && !str_null {
                        return Err(HiError::type_err(expr.pos, format!("比较运算两侧类型不匹配：{} 与 {}", lt, rt)));
                    }
                    return Ok(Type::Bool);
                }
                if op.is_logic() {
                    if lt != Type::Bool || rt != Type::Bool {
                        return Err(HiError::type_err(expr.pos, "逻辑运算要求 bool 操作数"));
                    }
                    return Ok(Type::Bool);
                }
                if op.is_bitwise() {
                    if lt != Type::Int || rt != Type::Int {
                        return Err(HiError::type_err(expr.pos, format!(
                            "位运算要求 int 操作数，实际是 {} 和 {}", lt, rt)));
                    }
                    return Ok(Type::Int);
                }
                // v1.9.4: 字符串拼接 str + str -> str（基础功能）
                if *op == BinaryOp::Add && lt == Type::Str && rt == Type::Str {
                    return Ok(Type::Str);
                }
                // 算术运算
                if !lt.is_numeric() || !rt.is_numeric() {
                    return Err(HiError::type_err(expr.pos, format!("算术运算要求数值类型，实际是 {} 和 {}", lt, rt)));
                }
                // 数值提升：任一为 float 则结果为 float
                if lt == Type::Float || rt == Type::Float {
                    // 标记需要转换的一侧
                    if lt == Type::Int { left.ty = Some(Type::Float); }
                    if rt == Type::Int { right.ty = Some(Type::Float); }
                    Ok(Type::Float)
                } else {
                    Ok(Type::Int)
                }
            }
            ExprKind::Unary { op, operand } => {
                let t = self.check_expr(operand)?;
                match op {
                    UnaryOp::Neg => {
                        if !t.is_numeric() {
                            return Err(HiError::type_err(expr.pos, "一元负号要求数值类型"));
                        }
                        Ok(t)
                    }
                    UnaryOp::Not => {
                        if t != Type::Bool {
                            return Err(HiError::type_err(expr.pos, "not 要求 bool 类型"));
                        }
                        Ok(Type::Bool)
                    }
                    UnaryOp::BitNot => {
                        if t != Type::Int {
                            return Err(HiError::type_err(expr.pos, "~ 要求 int 类型"));
                        }
                        Ok(Type::Int)
                    }
                }
            }
            ExprKind::Call { callee, args } => {
                // 判断是结构体构造还是函数调用
                let callee_ty = self.check_expr(callee)?;

                // 结构体构造：callee 是标识符且与 struct 名匹配
                if let ExprKind::Var(name) = &callee.kind {
                    let fields = self.structs.get(name).map(|si| si.fields.clone());
                    if let Some(fields) = fields {
                        if args.len() != fields.len() {
                            return Err(HiError::type_err(expr.pos, format!(
                                "结构体 '{}' 需要 {} 个字段，实际提供了 {} 个",
                                name, fields.len(), args.len()
                            )));
                        }
                        for (arg, field) in args.iter_mut().zip(fields.iter()) {
                            let at = self.check_expr(arg)?;
                            if !field.ty.assignable_from(&at) && at != Type::Unknown {
                                return Err(HiError::type_err(expr.pos, format!(
                                    "结构体 '{}' 的字段 '{}' 期望 {}，实际 {}",
                                    name, field.name, field.ty, at
                                )));
                            }
                        }
                        return Ok(Type::Named(name.clone()));
                    }
                }

                // 普通函数调用；0.2 #9：函数类型变量/参数（Callback）同样可调用
                let (params, ret) = match callee_ty {
                    Type::Func(p, r) | Type::Callback(p, r) => (p, *r),
                    _ => return Err(HiError::type_err(expr.pos, format!("'{}' 不可调用", callee_ty))),
                };

                // 内置函数特殊处理：print/println 支持任意数量标量/字符串参数
                if let ExprKind::Var(name) = &callee.kind {
                    if name == "print" || name == "println" {
                        for arg in args.iter_mut() {
                            let at = self.check_expr(arg)?;
                            if !matches!(at, Type::Int | Type::Float | Type::Bool | Type::Str) {
                                return Err(HiError::type_err(arg.pos, format!(
                                    "{} 不支持直接打印该类型的值（仅支持 int/float/bool/str），请逐元素打印或先转换为字符串",
                                    name
                                )));
                            }
                        }
                        // 把参数类型编码进返回值供 CodeGen 使用（借助 Typer 辅助）
                        return Ok(Type::Void);
                    }
                    if name == "len" {
                        if args.len() != 1 {
                            return Err(HiError::type_err(expr.pos, "len 需要 1 个参数"));
                        }
                        let at = self.check_expr(&mut args[0])?;
                        if !matches!(at, Type::List(_) | Type::Array(_, _) | Type::Str) {
                            return Err(HiError::type_err(expr.pos, "len 参数必须是列表/数组/字符串"));
                        }
                        return Ok(Type::Int);
                    }
                    if name == "clone" {
                        if args.len() != 1 {
                            return Err(HiError::type_err(expr.pos, "clone 需要 1 个参数"));
                        }
                        return self.check_expr(&mut args[0]);
                    }
                    // v2.0 FREEGUARD: free_str 不能释放字符串字面量或函数参数。
                    if name == "free_str" {
                        if args.len() != 1 {
                            return Err(HiError::type_err(expr.pos, "free_str 需要 1 个参数"));
                        }
                        match &args[0].kind {
                            ExprKind::StrLit(_) => {
                                return Err(HiError::type_err(expr.pos,
                                    "free_str 不能释放字符串字面量（静态存储）"));
                            }
                            ExprKind::Var(v) => {
                                if self.current_params.iter().any(|p| p == v) {
                                    return Err(HiError::type_err(expr.pos,
                                        "free_str 不能释放函数参数（借用，由调用方管理）"));
                                }
                            }
                            _ => {}
                        }
                    }
                    if name == "byte_put" {
                        if args.len() == 3 {
                            if matches!(args[0].kind, ExprKind::StrLit(_)) {
                                return Err(HiError::type_err(expr.pos,
                                    "byte_put 不能写入字符串字面量（只读存储），请先用 alloc_bytes 分配缓冲区"));
                            }
                        }
                    }
                    if name == "range" {
                        if args.len() < 1 || args.len() > 3 {
                            return Err(HiError::type_err(expr.pos, "range 需要 1~3 个参数（range(n) / range(a,b) / range(a,b,step)）"));
                        }
                        for a in args.iter_mut() {
                            let at = self.check_expr(a)?;
                            if at != Type::Int {
                                return Err(HiError::type_err(expr.pos, "range 参数必须是 int"));
                            }
                        }
                        return Ok(Type::List(Box::new(Type::Int)));
                    }
                }

                if params.len() != args.len() {
                    return Err(HiError::type_err(expr.pos, format!(
                        "参数数量不匹配：期望 {} 个，实际 {} 个", params.len(), args.len()
                    )));
                }
                for (arg, pty) in args.iter_mut().zip(params.iter()) {
                    let at = self.check_expr(arg)?;
                    if !pty.assignable_from(&at) && at != Type::Unknown && *pty != Type::Unknown {
                        return Err(HiError::type_err(expr.pos, format!("参数类型不匹配：期望 {}，实际 {}", pty, at)));
                    }
                }
                Ok(ret)
            }
            ExprKind::FieldAccess { object, field } => {
                let obj_ty = self.check_expr(object)?;
                self.field_type(&obj_ty, field, expr.pos)
            }
            ExprKind::Index { object, index } => {
                let obj_ty = self.check_expr(object)?;
                let idx_ty = self.check_expr(index)?;
                if idx_ty != Type::Int && idx_ty != Type::Unknown {
                    return Err(HiError::type_err(expr.pos, "下标必须是 int"));
                }
                // 0.1.18：字面量数组的常量下标越界在编译期拒绝（与 hic E13 阶段一致）
                if let ExprKind::Var(nm) = &object.kind {
                    if let Some(k) = Self::const_int_of(index) {
                        let mut found_n: Option<i64> = None;
                        for m in self.const_arr_lens.iter().rev() {
                            if let Some(entry) = m.get(nm) {
                                found_n = *entry;
                                break;
                            }
                        }
                        if let Some(n) = found_n {
                            if k < 0 || k >= n {
                                return Err(HiError::type_err(expr.pos,
                                    format!("数组 '{}' 下标越界：下标 {} 不在 [0, {}) 内", nm, k, n)));
                            }
                        }
                    }
                }
                match obj_ty {
                    Type::Array(t, _) | Type::List(t) => Ok(*t),
                    _ => Err(HiError::type_err(expr.pos, "下标访问只能用于数组或列表")),
                }
            }
            ExprKind::StructLit { name, args } => {
                let exists = self.structs.contains_key(name);
                if exists {
                    for arg in args.iter_mut() {
                        self.check_expr(arg)?;
                    }
                    Ok(Type::Named(name.clone()))
                } else {
                    Err(HiError::type_err(expr.pos, format!("未知的结构体 '{}'", name)))
                }
            }
            ExprKind::ArrayLit(elems) | ExprKind::ListLit(elems) => {
                if elems.is_empty() {
                    return Ok(Type::List(Box::new(Type::Unknown)));
                }
                let first = self.check_expr(&mut elems[0])?;
                for e in elems.iter_mut().skip(1) {
                    let t = self.check_expr(e)?;
                    if t != first && t != Type::Unknown {
                        return Err(HiError::type_err(expr.pos, "数组/列表元素类型不一致"));
                    }
                }
                // 默认视为列表（动态），若上下文需要固定数组由标注决定
                Ok(Type::List(Box::new(first)))
            }
            ExprKind::Clone(inner) => {
                let t = self.check_expr(inner)?;
                Ok(t)
            }
            ExprKind::Spawn { name, args } => {
                // 查目标函数签名
                let fi = self.functions.get(name).cloned().ok_or_else(|| {
                    HiError::type_err(expr.pos, format!("spawn 的目标函数 '{}' 未定义", name))
                })?;
                // 参数数量校验
                if fi.params.len() != args.len() {
                    return Err(HiError::type_err(expr.pos, format!(
                        "spawn '{}' 参数数量不匹配：期望 {}，实际 {}", name, fi.params.len(), args.len())));
                }
                // 逐个检查参数：标量按位传递；str 在调用点复制；列表/数组/struct 在调用点深拷贝后跨线程按值传递
                for (arg, pty) in args.iter_mut().zip(fi.params.iter()) {
                    let at = self.check_expr(arg)?;
                    if !pty.assignable_from(&at) && at != Type::Unknown && *pty != Type::Unknown {
                        return Err(HiError::type_err(expr.pos, format!(
                            "spawn '{}' 参数类型不匹配：期望 {}，实际 {}", name, pty, at)));
                    }
                    let is_struct = match &at { Type::Named(n) => self.structs.contains_key(n), _ => false };
                    let ok = is_scalar(&at)
                        || matches!(&at, Type::Str | Type::List(_) | Type::Array(..))
                        || is_struct;
                    if !ok && at != Type::Unknown {
                        return Err(HiError::type_err(expr.pos, format!(
                            "spawn 参数类型 {} 不支持跨线程传递（支持 int/float/bool/str/[T]/struct）", at)));
                    }
                }
                let ret = if fi.ret == Type::Unknown { Type::Int } else { fi.ret.clone() };
                let ret_ok = is_scalar(&ret) || ret == Type::Void || ret == Type::Str;
                if !ret_ok {
                    return Err(HiError::type_err(expr.pos, format!(
                        "spawn 并发函数 '{}' 的返回类型 {} 不支持跨线程传递（第一版支持标量/void/str）", name, ret)));
                }
                Ok(Type::Task(Box::new(ret)))
            }
            ExprKind::Join(inner) => {
                let t = self.check_expr(inner)?;
                match t {
                    Type::Task(ret) => Ok(*ret),
                    Type::Unknown => Ok(Type::Int),
                    _ => Err(HiError::type_err(expr.pos, format!(
                        "join 的参数必须是 spawn 返回的任务句柄，实际是 {}", t))),
                }
            }
            // 0.2 #9：匿名函数/闭包
            ExprKind::Lambda { name, params, ret } => {
                let name = name.clone();
                let ret = ret.clone();
                let param_tys: Vec<Type> = params
                    .iter()
                    .map(|p| p.ty.clone().unwrap_or(Type::Int))
                    .collect();
                let mut lf = self.lambdas.get(&name).cloned().ok_or_else(|| {
                    HiError::type_err(expr.pos, format!("内部错误：未找到匿名函数 '{}'", name))
                })?;
                // 自由变量分析：在 body 中出现、不是参数/局部定义/全局名的标识符
                let mut bound: Vec<String> = params.iter().map(|p| p.name.clone()).collect();
                let mut fv: Vec<String> = Vec::new();
                self.free_vars_block(&lf.body, &mut bound, &mut fv);
                let mut captures: Vec<(String, Type)> = Vec::new();
                for v in fv {
                    if let Some(t) = self.lookup(&v) {
                        if !can_capture(&t) {
                            return Err(HiError::type_err(expr.pos, format!(
                                "闭包暂不支持按值捕获类型为 {} 的变量 '{}'（支持 int/float/bool/str/函数值）", t, v)));
                        }
                        captures.push((v, t));
                    }
                    // 外层也没有的标识符，留给 body 检查时报「未定义」
                }
                lf.captures = captures.clone();
                // 在独立作用域内检查 lambda 函数体（参数 + 捕获变量）
                self.push_scope();
                for (i, p) in params.iter().enumerate() {
                    let pt = param_tys.get(i).cloned().unwrap_or(Type::Int);
                    self.declare(&p.name, pt, p.pos)?;
                }
                for (cname, cty) in &captures {
                    self.declare(cname, cty.clone(), expr.pos)?;
                }
                let saved_ret = std::mem::replace(&mut self.current_ret, ret.clone());
                let saved_params = std::mem::take(&mut self.current_params);
                self.current_params = params.iter().map(|p| p.name.clone()).collect();
                let body_res = self.check_block(&mut lf.body);
                self.current_ret = saved_ret;
                self.current_params = saved_params;
                self.pop_scope();
                body_res?;
                lf.inferred_ret = Some(ret.clone());
                self.lambdas.insert(name, lf);
                Ok(Type::Callback(param_tys, Box::new(ret)))
            }
        }
    }

    // ============ 0.2 #9：闭包自由变量分析 ============

    fn free_vars_block(&self, block: &Block, bound: &mut Vec<String>, out: &mut Vec<String>) {
        for stmt in &block.stmts {
            self.free_vars_stmt(stmt, bound, out);
        }
    }

    fn free_vars_stmt(&self, stmt: &Stmt, bound: &mut Vec<String>, out: &mut Vec<String>) {
        match stmt {
            Stmt::Let { name, init, .. } => {
                self.free_vars_expr(init, bound, out);
                if !bound.contains(name) {
                    bound.push(name.clone());
                }
            }
            Stmt::Expr(e) => self.free_vars_expr(e, bound, out),
            Stmt::Return { value, .. } => {
                if let Some(e) = value {
                    self.free_vars_expr(e, bound, out);
                }
            }
            Stmt::If { cond, then_block, else_block, .. } => {
                self.free_vars_expr(cond, bound, out);
                let mut b1 = bound.clone();
                self.free_vars_block(then_block, &mut b1, out);
                if let Some(eb) = else_block {
                    let mut b2 = bound.clone();
                    self.free_vars_block(eb, &mut b2, out);
                }
            }
            Stmt::While { cond, body, .. } => {
                self.free_vars_expr(cond, bound, out);
                let mut b = bound.clone();
                self.free_vars_block(body, &mut b, out);
            }
            Stmt::For { var, iter, body, .. } => {
                self.free_vars_expr(iter, bound, out);
                let mut b = bound.clone();
                if !b.contains(var) { b.push(var.clone()); }
                self.free_vars_block(body, &mut b, out);
            }
            Stmt::ParallelFor { var, end, body, .. } => {
                self.free_vars_expr(end, bound, out);
                let mut b = bound.clone();
                if !b.contains(var) { b.push(var.clone()); }
                self.free_vars_block(body, &mut b, out);
            }
            Stmt::Assign { target, value, .. } => {
                match target {
                    AssignTarget::Var(n) => self.free_vars_ref(n, bound, out),
                    AssignTarget::Field(obj, _) => self.free_vars_expr(obj, bound, out),
                    AssignTarget::Index(obj, idx) => {
                        self.free_vars_expr(obj, bound, out);
                        self.free_vars_expr(idx, bound, out);
                    }
                }
                self.free_vars_expr(value, bound, out);
            }
            Stmt::Break { .. } | Stmt::Continue { .. } => {}
        }
    }

    fn free_vars_ref(&self, name: &str, bound: &[String], out: &mut Vec<String>) {
        if bound.iter().any(|b| b == name) {
            return;
        }
        if self.functions.contains_key(name) || self.structs.contains_key(name) {
            return;
        }
        if !out.iter().any(|x| x == name) {
            out.push(name.to_string());
        }
    }

    fn free_vars_expr(&self, expr: &Expr, bound: &mut Vec<String>, out: &mut Vec<String>) {
        match &expr.kind {
            ExprKind::Var(n) => self.free_vars_ref(n, bound, out),
            ExprKind::IntLit(_) | ExprKind::FloatLit(_) | ExprKind::StrLit(_) | ExprKind::BoolLit(_) => {}
            ExprKind::Binary { left, right, .. } => {
                self.free_vars_expr(left, bound, out);
                self.free_vars_expr(right, bound, out);
            }
            ExprKind::Unary { operand, .. } => self.free_vars_expr(operand, bound, out),
            ExprKind::Call { callee, args } => {
                self.free_vars_expr(callee, bound, out);
                for a in args {
                    self.free_vars_expr(a, bound, out);
                }
            }
            ExprKind::FieldAccess { object, .. } => self.free_vars_expr(object, bound, out),
            ExprKind::Index { object, index } => {
                self.free_vars_expr(object, bound, out);
                self.free_vars_expr(index, bound, out);
            }
            ExprKind::StructLit { name: _, args } => {
                for a in args {
                    self.free_vars_expr(a, bound, out);
                }
            }
            ExprKind::ArrayLit(elems) | ExprKind::ListLit(elems) => {
                for e in elems {
                    self.free_vars_expr(e, bound, out);
                }
            }
            ExprKind::Clone(inner) => self.free_vars_expr(inner, bound, out),
            ExprKind::Spawn { args, .. } => {
                for a in args {
                    self.free_vars_expr(a, bound, out);
                }
            }
            ExprKind::Join(inner) => self.free_vars_expr(inner, bound, out),
            ExprKind::Lambda { name, params, .. } => {
                // 嵌套 lambda：其参数与内部定义是它的局部名；其自由变量若在本层不可见，
                // 本层也需要捕获后再传入（沿 out 冒泡）。
                if let Some(lf) = self.lambdas.get(name) {
                    let mut b = bound.clone();
                    for p in params {
                        if !b.contains(&p.name) {
                            b.push(p.name.clone());
                        }
                    }
                    self.free_vars_block(&lf.body, &mut b, out);
                }
            }
        }
    }

    /// 查找结构体字段类型
    fn field_type(&self, obj_ty: &Type, field: &str, pos: SourcePos) -> HiResult<Type> {
        if let Type::Named(name) = obj_ty {
            if let Some(si) = self.structs.get(name) {
                for f in &si.fields {
                    if f.name == field {
                        return Ok(f.ty.clone());
                    }
                }
                return Err(HiError::type_err(pos, format!("结构体 '{}' 没有字段 '{}'", name, field)));
            }
        }
        Err(HiError::type_err(pos, format!("类型 '{}' 没有字段 '{}'", obj_ty, field)))
    }
}

/// 0.2 #9：闭包可按值捕获的类型（ABI 统一为单个 i64 位模式）。
fn can_capture(t: &Type) -> bool {
    matches!(
        t,
        Type::Int | Type::Float | Type::Bool | Type::Str | Type::Ptr | Type::Callback(_, _) | Type::Func(_, _) | Type::Unknown
    )
}

/// 可跨线程按值安全传递的纯值标量。
/// 刻意排除 str：Hi 的 str 是 malloc 缓冲、由作用域自动释放，
/// 传指针给线程会在源作用域 drop 后变成悬垂指针（use-after-free）。
fn is_scalar(t: &Type) -> bool {
    matches!(t, Type::Int | Type::Float | Type::Bool)
}

pub fn typecheck(program: &mut Program) -> HiResult<()> {
    TypeChecker::new().check(program)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::Lexer;
    use crate::parser::parse;

    fn check(src: &str) -> HiResult<Program> {
        let toks = Lexer::new(src).tokenize()?;
        let mut p = parse(toks)?;
        typecheck(&mut p)?;
        Ok(p)
    }

    #[test]
    fn test_simple_inference() {
        let p = check("def main():\n    x = 42\n    y: float = 3.14\n").unwrap();
        assert!(p.items.len() == 1);
    }

    #[test]
    fn test_type_mismatch() {
        let r = check("def main():\n    x: int = 3.14\n");
        assert!(r.is_err());
    }

    #[test]
    fn test_struct_field() {
        let r = check("struct Point:\n    x: int\n    y: int\n\ndef main():\n    p = Point(1, 2)\n    z = p.x + p.y\n");
        assert!(r.is_ok());
    }

    #[test]
    fn test_recursive_function() {
        let r = check("def fib(n: int) -> int:\n    if n < 2:\n        return n\n    return fib(n - 1) + fib(n - 2)\n");
        assert!(r.is_ok());
    }
}
