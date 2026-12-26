//! 编译驱动：源码 → 各阶段 → LLVM IR → 可执行文件。
//! 支持：
//!   - compile_to_ir(src) : 返回 LLVM IR 字符串
//!   - build(src, out)    : 生成 IR，经 clang 编译为原生可执行文件

use crate::borrowck::borrow_check;
use crate::codegen::CodeGen;
use crate::error::{HiError, HiResult};
use crate::loader;
use crate::native_rt;
use inkwell::memory_buffer::MemoryBuffer;
use crate::typeck::typecheck;
use inkwell::context::Context;
use inkwell::targets::{
    InitializationConfig, Target, TargetMachine, RelocMode, FileType, CodeModel, TargetTriple,
};
use inkwell::OptimizationLevel;
use std::path::{Path, PathBuf};
use std::process::Command;

/// 解析 LLVM 目标码优化级别。
/// 通过环境变量 HI_OPT 覆盖：none / less / default / aggressive（大小写不敏感）。
/// 未设置时返回传入的默认值。用于「编译速度 vs 运行性能」的权衡：
///   - `hi build` 默认 aggressive（发布产物，运行最快）
///   - `hi run`  默认 less（开发迭代，编译更快）
pub fn opt_level(default: OptimizationLevel) -> OptimizationLevel {
    match std::env::var("HI_OPT") {
        Ok(v) => match v.trim().to_ascii_lowercase().as_str() {
            "none" | "0" | "o0" => OptimizationLevel::None,
            "less" | "1" | "o1" => OptimizationLevel::Less,
            "default" | "2" | "o2" => OptimizationLevel::Default,
            "aggressive" | "3" | "o3" => OptimizationLevel::Aggressive,
            _ => default,
        },
        Err(_) => default,
    }
}

/// Windows 原生运行时兼容层（内嵌，clang 编译链接时随目标文件一起编译）：
/// 提供 pthread_create/pthread_join、usleep、access、arc4random_buf、close 与进程初始化。
const WIN32_COMPAT_C: &str = include_str!("../../../runtime/win32_compat.c");
/// Windows 上 libcurl easy API 的 WinHTTP 兼容实现（net_get / net_post 使用）。
const WIN32_CURL_C: &str = include_str!("../../../runtime/win32_curl.c");
/// 跨平台运行时垫片（环境变量 / 文件系统 / 子进程 / SHA-256 / ZIP）：
/// 标准库 dir/env/io/toml 与工具 hip/HiIDE 不再依赖 POSIX shell；各平台原生链接时附带。
const HI_SHIM_C: &str = include_str!("../../../runtime/hi_shim.c");

/// 跨平台把目标文件链接为可执行文件。
/// - Linux/macOS: 用 cc（clang/gcc）+ -pthread（pthread 由 libc 或 winpthreads 提供）
/// - Windows: HI_LINKER / CC / clang；自动附带内嵌的 Windows 兼容层（pthread、WinHTTP curl），
///   并链接系统库 ws2_32 / winhttp（MSVC ABI，不再需要 -lm -pthread -lcurl）。
///   HI_LINK_FLAGS 存在时视为完整覆盖库参数（此时不附带 WinHTTP curl 兼容层）。
pub fn link_object(obj_path: &str, out_path: &str) -> HiResult<()> {
    let linker = std::env::var("HI_LINKER").unwrap_or_else(|_| {
        std::env::var("CC").unwrap_or_else(|_| {
            if cfg!(windows) { "clang".to_string() } else { "cc".to_string() }
        })
    });
    // 转为绝对路径：Windows 下以 "/" 开头的路径（如 "/tmp/x.o"）会被 clang/link.exe 当成选项
    let obj_abs = std::path::absolute(obj_path).unwrap_or_else(|_| PathBuf::from(obj_path));
    let out_abs = std::path::absolute(out_path).unwrap_or_else(|_| PathBuf::from(out_path));
    let mut cmd = Command::new(&linker);
    cmd.arg(&obj_abs).arg("-o").arg(&out_abs);

    // v2.0 P3d: 平台感知链接，HI_LINK_FLAGS 存在时视为完整覆盖（MSVC/link.exe
    // 不接受 GNU 风格参数，由调用方显式列出 libcurl 等全部库）。
    let override_flags = std::env::var("HI_LINK_FLAGS").ok();
    let no_curl = std::env::var("HI_NO_CURL").ok().as_deref() == Some("1");

    if cfg!(windows) {
        // Windows（MSVC ABI）：附带兼容层 C 源，clang 会把它们与目标文件一起编译链接
        let compat_path = tmp_file("win32_compat", ".c");
        std::fs::write(&compat_path, WIN32_COMPAT_C)
            .map_err(|e| HiError::io(format!("写入 Windows 兼容层失败: {}", e)))?;
        cmd.arg(&compat_path);
        let shim_path = tmp_file("hi_shim", ".c");
        std::fs::write(&shim_path, HI_SHIM_C)
            .map_err(|e| HiError::io(format!("写入运行时垫片失败: {}", e)))?;
        cmd.arg(&shim_path);

        let mut curl_path: Option<std::path::PathBuf> = None;
        if !no_curl && override_flags.is_none() {
            let cp = tmp_file("win32_curl", ".c");
            std::fs::write(&cp, WIN32_CURL_C)
                .map_err(|e| HiError::io(format!("写入 Windows 网络兼容层失败: {}", e)))?;
            cmd.arg(&cp);
            curl_path = Some(cp);
        }
        cmd.arg("-w");
        if let Some(ref extra) = override_flags {
            for part in extra.split_whitespace() {
                cmd.arg(part);
            }
        } else {
            cmd.arg("-lws2_32").arg("-lwinhttp").arg("-ladvapi32").arg("-luser32");
        }

        let link = cmd.output()
            .map_err(|e| HiError::io(format!("调用链接器 '{}' 失败: {}", linker, e)))?;
        let _ = std::fs::remove_file(&compat_path);
        let _ = std::fs::remove_file(&shim_path);
        if let Some(cp) = curl_path {
            let _ = std::fs::remove_file(cp);
        }
        if !link.status.success() {
            return Err(HiError::io(format!(
                "链接失败: {}{}",
                String::from_utf8_lossy(&link.stdout),
                String::from_utf8_lossy(&link.stderr)
            )));
        }
        return Ok(());
    }

    let shim_path = tmp_file("hi_shim", ".c");
    std::fs::write(&shim_path, HI_SHIM_C)
        .map_err(|e| HiError::io(format!("写入运行时垫片失败: {}", e)))?;
    cmd.arg(&shim_path);

    if let Some(ref extra) = override_flags {
        for part in extra.split_whitespace() {
            cmd.arg(part);
        }
    } else {
        // GNU 风格（MinGW-w64 / Linux / macOS）：libm + pthread + libcurl。
        cmd.arg("-lm").arg("-pthread");
        if !no_curl {
            // HI_CURL_LIB 可覆盖（Windows MinGW 下指定 libcurl_a.dll.a 等）。
            let curl_lib = std::env::var("HI_CURL_LIB").unwrap_or_else(|_| "-lcurl".to_string());
            for part in curl_lib.split_whitespace() {
                cmd.arg(part);
            }
        }
    }

    let link = cmd.output()
        .map_err(|e| HiError::io(format!("调用链接器 '{}' 失败: {}", linker, e)))?;
    let _ = std::fs::remove_file(&shim_path);
    if !link.status.success() {
        return Err(HiError::io(format!(
            "链接失败: {}{}",
            String::from_utf8_lossy(&link.stdout),
            String::from_utf8_lossy(&link.stderr)
        )));
    }
    Ok(())
}


/// Windows 上把 IR 的文件接口符号重命名到兼容层包装：
/// /tmp 路径映射、临时目录自动创建由 runtime/win32_compat.c 里的
/// hi_win32_fopen / hi_win32_open / hi_win32_access 完成。
fn win32_rewrite_symbols(cg: &CodeGen) {
    if !cfg!(windows) {
        return;
    }
    for (from, to) in [
        ("fopen", "hi_win32_fopen"),
        ("open", "hi_win32_open"),
        ("access", "hi_win32_access"),
        ("setsockopt", "hi_win32_setsockopt"),
        ("signal", "hi_win32_signal"),
        ("recv", "hi_win32_recv"),
        ("send", "hi_win32_send"),
        ("accept", "hi_win32_accept"),
    ] {
        if let Some(f) = cg.module.get_function(from) {
            f.as_global_value().set_name(to);
        }
    }
}

/// 若程序用了原生运行时（dict / strbuf），把 native_rt.ll 追加进模块文并重新解析。
/// 没用到时返回 None（调用方继续用原模块，IR 一字不变）。
fn rebuild_with_rt<'ctx>(
    context: &'ctx Context,
    cg: &crate::codegen::CodeGen<'ctx>,
    program: &crate::parser::ast::Program,
) -> HiResult<Option<inkwell::module::Module<'ctx>>> {
    if !native_rt::program_uses_rt(program) {
        return Ok(None);
    }
    let text = native_rt::append_rt(&cg.module.print_to_string().to_string());
    let buf = MemoryBuffer::create_from_memory_range_copy(text.as_bytes(), "hi_native_rt");
    let m = context
        .create_module_from_ir(buf)
        .map_err(|e| HiError::io(format!("解析原生运行时 IR 失败: {}", e)))?;
    Ok(Some(m))
}

/// 完整前端：源码字符串 → 带类型的 AST（已通过所有检查）→ IR 字符串
pub fn compile_to_ir(src: &str, module_name: &str) -> HiResult<String> {
    let mut program = loader::load_source(src)?;
    typecheck(&mut program)?;
    borrow_check(&mut program)?;

    let context = Context::create();
    let mut cg = CodeGen::new(&context, module_name)?;
    cg.generate(&program)?;
    win32_rewrite_symbols(&cg);
    let mut ir = cg.module.print_to_string().to_string();
    if native_rt::program_uses_rt(&program) {
        ir = native_rt::append_rt(&ir);
    }
    Ok(ir)
}

/// 生成可执行文件：源码 → IR → 目标文件 → 链接
pub fn build(src: &str, out_path: &str) -> HiResult<()> {
    // 初始化 native target（进程内只需一次，重复调用无害）
    Target::initialize_native(&InitializationConfig::default()).map_err(|e| {
        HiError::io(format!("初始化 LLVM target 失败: {}", e))
    })?;

    let mut program = loader::load_source(src)?;
    typecheck(&mut program)?;
    borrow_check(&mut program)?;

    let context = Context::create();
    let mut cg = CodeGen::new(&context, "hi_module")?;
    cg.generate(&program)?;
    win32_rewrite_symbols(&cg);

    // 生成目标文件
    let triple = TargetMachine::get_default_triple();
    let target = Target::from_triple(&triple).map_err(|e| HiError::io(format!("获取 target 失败: {}", e)))?;
    let cpu = TargetMachine::get_host_cpu_name();
    let features = TargetMachine::get_host_cpu_features();
    let tm = target.create_target_machine(
        &triple, cpu.to_str().unwrap_or(""), features.to_str().unwrap_or(""),
        opt_level(OptimizationLevel::Aggressive), RelocMode::PIC, CodeModel::Default,
    ).ok_or_else(|| HiError::io("创建 TargetMachine 失败"))?;

    let obj_path = format!("{}.o", out_path);
    if let Some(m) = rebuild_with_rt(&context, &cg, &program)? {
        tm.write_to_file(&m, FileType::Object, Path::new(&obj_path))
            .map_err(|e| HiError::io(format!("写出目标文件失败: {}", e)))?;
    } else {
        tm.write_to_file(&cg.module, FileType::Object, Path::new(&obj_path))
            .map_err(|e| HiError::io(format!("写出目标文件失败: {}", e)))?;
    }

    // 链接（cc 链接 libc + pthread，支持 spawn/join 真并发）
    link_object(&obj_path, out_path)?;
    let _ = std::fs::remove_file(&obj_path);
    Ok(())
}

/// 生成发射汇编（用于调试）
pub fn emit_asm(src: &str, out_path: &str) -> HiResult<()> {
    Target::initialize_native(&InitializationConfig::default())
        .map_err(|e| HiError::io(format!("初始化 target 失败: {}", e)))?;
    let mut program = loader::load_source(src)?;
    typecheck(&mut program)?;
    borrow_check(&mut program)?;
    let context = Context::create();
    let mut cg = CodeGen::new(&context, "hi_module")?;
    cg.generate(&program)?;
    win32_rewrite_symbols(&cg);
    let triple = TargetMachine::get_default_triple();
    let target = Target::from_triple(&triple).map_err(|e| HiError::io(e.to_string()))?;
    let tm = target.create_target_machine(
        &triple,
        TargetMachine::get_host_cpu_name().to_str().unwrap_or(""),
        TargetMachine::get_host_cpu_features().to_str().unwrap_or(""),
        OptimizationLevel::None, RelocMode::PIC, CodeModel::Default,
    ).ok_or_else(|| HiError::io("创建 TargetMachine 失败"))?;
    if let Some(m) = rebuild_with_rt(&context, &cg, &program)? {
        tm.write_to_file(&m, FileType::Assembly, Path::new(out_path))
            .map_err(|e| HiError::io(format!("生成汇编失败: {}", e)))?;
    } else {
        tm.write_to_file(&cg.module, FileType::Assembly, Path::new(out_path))
            .map_err(|e| HiError::io(format!("生成汇编失败: {}", e)))?;
    }
    Ok(())
}

/// 基于文件路径编译（会用文件所在目录解析 use 的相对路径与 stdlib）
pub fn build_file(src_path: &str, out_path: &str) -> HiResult<()> {
    build_file_target(src_path, out_path, None, None, false)
}

/// 目标三元组 → clang -target 参数（补 Android API 级别 / iOS 版本号）。
pub fn clang_triple_for(triple: &str) -> String {
    let t = triple.trim();
    if t.contains("android") {
        let last = t.rsplit('-').next().unwrap_or("");
        if last == "android" || last == "androideabi" {
            let api = std::env::var("HI_ANDROID_API").unwrap_or_else(|_| "24".to_string());
            return format!("{}{}", t, api);
        }
        return t.to_string();
    }
    if t.contains("-apple-ios") {
        let after = t.split("-apple-ios").nth(1).unwrap_or("");
        let seg = after.trim_start_matches('-');
        let has_ver = seg
            .chars()
            .next()
            .map(|c| c.is_ascii_digit())
            .unwrap_or(false);
        if has_ver {
            return t.to_string();
        }
        return t.replacen("-apple-ios", "-apple-ios13.0", 1);
    }
    t.to_string()
}

fn ndk_host_tag() -> &'static str {
    if cfg!(target_os = "linux") {
        "linux-x86_64"
    } else if cfg!(target_os = "macos") {
        "darwin-x86_64"
    } else {
        "windows-x86_64"
    }
}

/// 自动探测 Android NDK sysroot：
/// HI_NDK_SYSROOT → ANDROID_NDK_HOME / ANDROID_NDK_ROOT
/// → ANDROID_HOME / ANDROID_SDK_ROOT 下 ndk/<最高版本>。
pub fn detect_ndk_sysroot() -> Option<String> {
    if let Ok(v) = std::env::var("HI_NDK_SYSROOT") {
        if Path::new(&v).is_dir() {
            return Some(v);
        }
    }
    let mut roots: Vec<PathBuf> = Vec::new();
    for k in ["ANDROID_NDK_HOME", "ANDROID_NDK_ROOT"] {
        if let Ok(v) = std::env::var(k) {
            if !v.trim().is_empty() {
                roots.push(PathBuf::from(v.trim()));
            }
        }
    }
    for k in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
        if let Ok(v) = std::env::var(k) {
            if v.trim().is_empty() {
                continue;
            }
            let ndk = PathBuf::from(v.trim()).join("ndk");
            if let Ok(rd) = std::fs::read_dir(&ndk) {
                let mut dirs: Vec<PathBuf> = rd
                    .filter_map(|e| e.ok().map(|x| x.path()))
                    .filter(|p| p.is_dir())
                    .collect();
                dirs.sort();
                if let Some(last) = dirs.pop() {
                    roots.push(last);
                }
            }
        }
    }
    for r in roots {
        let s = r
            .join("toolchains/llvm/prebuilt")
            .join(ndk_host_tag())
            .join("sysroot");
        if s.is_dir() {
            return Some(s.to_string_lossy().to_string());
        }
    }
    None
}

fn detect_ios_sdk() -> Option<String> {
    if let Ok(v) = std::env::var("HI_IOS_SDK") {
        if !v.trim().is_empty() && Path::new(v.trim()).is_dir() {
            return Some(v.trim().to_string());
        }
    }
    if cfg!(target_os = "macos") {
        let out = Command::new("xcrun")
            .args(["--sdk", "iphoneos", "--show-sdk-path"])
            .output();
        if let Ok(o) = out {
            if o.status.success() {
                let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
                if !s.is_empty() {
                    return Some(s);
                }
            }
        }
    }
    None
}

/// 交叉链接：clang -target <triple> + sysroot（Android NDK / iOS SDK）。
fn link_object_cross(
    obj_path: &str,
    out_path: &str,
    target: &str,
    sysroot: Option<&str>,
) -> HiResult<()> {
    let is_android = target.contains("android");
    let is_apple = target.contains("apple");
    let linker_env = std::env::var("HI_LINKER").ok();
    let linker = linker_env
        .clone()
        .or_else(|| std::env::var("CC").ok())
        .unwrap_or_else(|| "clang".to_string());
    let mut cmd = Command::new(&linker);
    cmd.arg(obj_path).arg("-o").arg(out_path);
    cmd.arg("-target").arg(clang_triple_for(target));

    let mut sys: Option<String> = sysroot.map(|s| s.to_string());
    if sys.is_none() {
        if let Ok(v) = std::env::var("HI_SYSROOT") {
            if !v.trim().is_empty() {
                sys = Some(v.trim().to_string());
            }
        }
    }
    if sys.is_none() && is_android {
        sys = detect_ndk_sysroot();
    }
    if sys.is_none() && is_apple {
        sys = detect_ios_sdk();
    }
    if let Some(s) = &sys {
        if is_apple {
            cmd.arg("-isysroot").arg(s);
        } else {
            cmd.arg(format!("--sysroot={}", s));
        }
    } else if is_apple {
        return Err(HiError::io(
            "iOS 链接需要 macOS + Xcode SDK：请设置 HI_IOS_SDK 或用 --sysroot 指定 SDK；Linux 上可用 --emit-obj 仅生成目标文件".to_string(),
        ));
    } else if is_android {
        return Err(HiError::io(
            "Android 链接未找到 NDK sysroot：请设置 ANDROID_NDK_HOME / ANDROID_HOME 或用 --sysroot 指定；也可用 --emit-obj 仅生成目标文件".to_string(),
        ));
    }

    if is_android {
        if linker_env.is_none() {
            cmd.arg("-fuse-ld=lld");
        }
        cmd.arg("-lm");
    } else if is_apple {
        cmd.arg("-lm").arg("-pthread");
    } else {
        cmd.arg("-lm").arg("-pthread");
    }
    if let Ok(extra) = std::env::var("HI_LINK_FLAGS") {
        for part in extra.split_whitespace() {
            cmd.arg(part);
        }
    }

    let link = cmd
        .output()
        .map_err(|e| HiError::io(format!("调用交叉链接器 '{}' 失败: {}", linker, e)))?;
    if !link.status.success() {
        return Err(HiError::io(format!(
            "交叉链接失败: {}",
            String::from_utf8_lossy(&link.stderr)
        )));
    }
    Ok(())
}

/// 可指定目标三元组的编译入口（0.1.12 / #16 交叉编译）。
/// - target=None：宿主目标，行为与旧版一致；
/// - target=Some("aarch64-linux-android") 等：切换 LLVM 目标三元组与数据布局，
///   使用通用 CPU/特性，链接时接入 NDK/iOS SDK sysroot；
/// - emit_obj=true：只写出目标文件（不链接），用于无 SDK 环境/后续自行链接。
pub fn build_file_target(
    src_path: &str,
    out_path: &str,
    target: Option<&str>,
    sysroot: Option<&str>,
    emit_obj: bool,
) -> HiResult<()> {
    Target::initialize_all(&InitializationConfig::default());
    let mut program = loader::load_file(Path::new(src_path))?;
    typecheck(&mut program)?;
    borrow_check(&mut program)?;

    let context = Context::create();
    let mut cg = CodeGen::new(&context, "hi_module")?;
    cg.generate(&program)?;
    win32_rewrite_symbols(&cg);

    let triple = match target {
        Some(t) => TargetTriple::create(t.trim()),
        None => TargetMachine::get_default_triple(),
    };
    let target_obj = Target::from_triple(&triple)
        .map_err(|e| HiError::io(format!("获取 target 失败: {}", e)))?;
    let cross = target.is_some();
    let cpu = if cross {
        String::new()
    } else {
        TargetMachine::get_host_cpu_name()
            .to_str()
            .unwrap_or("")
            .to_string()
    };
    let features = if cross {
        String::new()
    } else {
        TargetMachine::get_host_cpu_features()
            .to_str()
            .unwrap_or("")
            .to_string()
    };
    let tm = target_obj
        .create_target_machine(
            &triple,
            &cpu,
            &features,
            opt_level(OptimizationLevel::Aggressive),
            RelocMode::PIC,
            CodeModel::Default,
        )
        .ok_or_else(|| HiError::io("创建 TargetMachine 失败"))?;

    // 模块声明目标三元组与数据布局（long 宽度 / 指针宽度由 LLVM 按三元组决定）
    cg.module.set_triple(&triple);
    cg.module.set_data_layout(&tm.get_target_data().get_data_layout());

    let obj_path = if emit_obj {
        out_path.to_string()
    } else {
        format!("{}.o", out_path)
    };
    if let Some(m) = rebuild_with_rt(&context, &cg, &program)? {
        tm.write_to_file(&m, FileType::Object, Path::new(&obj_path))
            .map_err(|e| HiError::io(format!("写出目标文件失败: {}", e)))?;
    } else {
        tm.write_to_file(&cg.module, FileType::Object, Path::new(&obj_path))
            .map_err(|e| HiError::io(format!("写出目标文件失败: {}", e)))?;
    }
    if emit_obj {
        return Ok(());
    }
    match target {
        Some(t) => link_object_cross(&obj_path, out_path, t, sysroot)?,
        None => link_object(&obj_path, out_path)?,
    }
    let _ = std::fs::remove_file(&obj_path);
    Ok(())
}

/// 基于文件路径生成 IR
pub fn compile_file_to_ir(src_path: &str, module_name: &str) -> HiResult<String> {
    let mut program = loader::load_file(Path::new(src_path))?;
    typecheck(&mut program)?;
    borrow_check(&mut program)?;
    let context = Context::create();
    let mut cg = CodeGen::new(&context, module_name)?;
    cg.generate(&program)?;
    win32_rewrite_symbols(&cg);
    let mut ir = cg.module.print_to_string().to_string();
    if native_rt::program_uses_rt(&program) {
        ir = native_rt::append_rt(&ir);
    }
    Ok(ir)
}

// ---------------------------------------------------------------------------
// WASM 目标（0.2 第六步 #13 / 0.1.9）：`hi web build` / `hi web run`
//
// 目标三元组：wasm32-unknown-unknown（无 OS，零系统依赖）。
// Hi 生成的目标无关 LLVM IR 直接交给 clang 的 wasm32 后端，链接期追加
// runtime/wasm_pal.c（PAL 的 wasm 实现：i64 签名的 malloc/printf/字符串/数学）
// 与 --allow-undefined，env.hi_wasm_write 由 JS 胶水提供。
// 产物：app.wasm + hi_runtime.js + run.js + index.html。
// ---------------------------------------------------------------------------

const WASM_PAL_C: &str = include_str!("../../../runtime/wasm_pal.c");
const WEB_BRIDGE_C: &str = include_str!("../../../runtime/web_bridge.c");
const WEB_RUNTIME_JS: &str = include_str!("../../../runtime/web/hi_runtime.js");
const WEB_RUN_JS: &str = include_str!("../../../runtime/web/run.js");
const WEB_INDEX_HTML: &str = include_str!("../../../runtime/web/index.html");

/// 收集主文件里顶层 def 名，供 wasm 链接期 `--export=<name>` 导出给 JS 调用。
fn collect_hi_defs(src: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in src.lines() {
        let t = line.trim_start();
        let rest = if let Some(r) = t.strip_prefix("async def ") {
            r
        } else if let Some(r) = t.strip_prefix("def ") {
            r
        } else {
            continue;
        };
        let name = match rest.find('(') {
            Some(i) => rest[..i].trim(),
            None => continue,
        };
        if name.is_empty() || name == "main" || out.iter().any(|x| x == name) {
            continue;
        }
        let first_ok = name
            .chars()
            .next()
            .map(|c| c.is_ascii_alphabetic() || c == '_')
            .unwrap_or(false);
        let all_ok = name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_');
        if first_ok && all_ok {
            out.push(name.to_string());
        }
    }
    out
}

fn tmp_file(tag: &str, ext: &str) -> std::path::PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("hi_{}_{}_{}{}", tag, std::process::id(), nanos, ext))
}

fn filter_clang_noise(text: &str) -> String {
    text.lines()
        .filter(|l| !l.contains("not a recognized"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// 把源码编译为 WASM Web 产物（app.wasm + JS 胶水 + 运行入口 + 演示页）。
/// entry_export：hi 导出 `hi_main`，hic 导出 `main`。
pub fn build_wasm_file(src_path: &str, out_dir: &str, entry_export: &str) -> HiResult<()> {
    let ir = compile_file_to_ir(src_path, "hi_module")?;
    let out = Path::new(out_dir);
    std::fs::create_dir_all(out)
        .map_err(|e| HiError::io(format!("创建输出目录 '{}' 失败: {}", out_dir, e)))?;

    let ir_path = tmp_file("wasm", ".ll");
    let pal_path = tmp_file("pal", ".c");
    let bridge_path = tmp_file("bridge", ".c");
    std::fs::write(&ir_path, &ir)
        .map_err(|e| HiError::io(format!("写入临时 IR 失败: {}", e)))?;
    std::fs::write(&pal_path, WASM_PAL_C)
        .map_err(|e| HiError::io(format!("写入临时 PAL 失败: {}", e)))?;
    std::fs::write(&bridge_path, WEB_BRIDGE_C)
        .map_err(|e| HiError::io(format!("写入临时 Web 桥失败: {}", e)))?;
    let src_text = std::fs::read_to_string(src_path).unwrap_or_default();
    let export_defs = collect_hi_defs(&src_text);

    let wasm_path = out.join("app.wasm");
    let clang = std::env::var("CLANG").unwrap_or_else(|_| "clang".to_string());
    let mut cmd = Command::new(&clang);
    cmd.arg("--target=wasm32-unknown-unknown")
        .arg("-O2")
        .arg("-mbulk-memory")
        .arg("-fno-builtin")
        .arg("-ffreestanding")
        .arg("-nostdlib")
        .arg("-Wno-override-module")
        .arg("-Wl,--no-entry")
        .arg(format!("-Wl,--export={}", entry_export))
        .arg("-Wl,--export-memory")
        .arg("-Wl,--export=hi_web_alloc")
        .arg("-Wl,--export=hi_web_free")
        .arg("-Wl,--export=hi_web_dispatch_i64")
        .arg("-Wl,--export=hi_web_dispatch_str")
        .arg("-Wl,--allow-undefined")
        .arg("-Wl,-z,stack-size=1048576");
    for name in &export_defs {
        cmd.arg(format!("-Wl,--export={}", name));
    }
    cmd.arg(&ir_path)
        .arg(&pal_path)
        .arg(&bridge_path)
        .arg("-o")
        .arg(&wasm_path);
    let output = cmd.output().map_err(|e| {
        HiError::io(format!("调用 '{}' 编译 WASM 失败: {}（需要 clang 18+ 的 wasm32 后端）", clang, e))
    })?;
    let _ = std::fs::remove_file(&ir_path);
    let _ = std::fs::remove_file(&pal_path);
    let _ = std::fs::remove_file(&bridge_path);
    if !output.status.success() {
        let msg = filter_clang_noise(&format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ));
        let hint = if msg.contains("undefined symbol") {
            "\n提示：WASM 目标只支持纯计算 + 字符串/列表/dict/strbuf，不支持文件 IO、网络与线程。"
        } else {
            ""
        };
        return Err(HiError::io(format!("WASM 链接失败: {}{}", msg.trim(), hint)));
    }

    let write = |name: &str, content: &str| -> HiResult<()> {
        std::fs::write(out.join(name), content)
            .map_err(|e| HiError::io(format!("写入 '{}' 失败: {}", out.join(name).display(), e)))
    };
    write("hi_runtime.js", WEB_RUNTIME_JS)?;
    write("run.js", WEB_RUN_JS)?;
    // 若源文件旁有同名 .html（如 examples/web_todo.hi + web_todo.html），优先作为页面模板
    let custom_html = Path::new(src_path).with_extension("html");
    if custom_html.exists() {
        let html = std::fs::read_to_string(&custom_html).unwrap_or_else(|_| WEB_INDEX_HTML.to_string());
        write("index.html", &html)?;
    } else {
        write("index.html", WEB_INDEX_HTML)?;
    }
    Ok(())
}
