//! hic —— Hi 语言自举编译器的命令行启动器//!
//! 替代原 Python 版：产物是单个本地可执行文件，目标机不需要 Python 或任何运行时。
//!
//! 职责：定位后端二进制 → 准备工作目录（源码 + stdlib）→ 泛型推断 → 调后端出 IR
//! → IR 加固 / 源码静态检查 → 平台感知链接 → 执行或落盘。
//!
//! 用法:
//!     hic build <file.hi> [-o <out>]   编译为原生可执行文件
//!     hic run <file.hi>                编译并立即运行
//!     hic ir <file.hi> [-o <out.ll>]   输出 LLVM IR（默认 stdout）
//!     hic check <file.hi>              只做类型检查
//!     hic --version                    显示版本

mod infer;
mod irharden;
mod staticcheck;

// 移动端宿主工程生成（0.1.12 / #16）：与 hi 编译器共用 runtime/mobile/gen.rs。
#[path = "../../../runtime/mobile/gen.rs"]
mod mobile_gen;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{SystemTime, UNIX_EPOCH};

const VERSION: &str = "0.1.18";

/// Windows 原生运行时兼容层（与 Rust hi 共用同一份 C 源，内嵌到启动器二进制）。
const WIN32_COMPAT_C: &str = include_str!("../../../runtime/win32_compat.c");
/// Windows 上 libcurl easy API 的 WinHTTP 兼容实现。
const WIN32_CURL_C: &str = include_str!("../../../runtime/win32_curl.c");
/// 跨平台运行时垫片（标准库 dir/env/io/toml 与工具使用，见 runtime/hi_shim.c）。
const HI_SHIM_C: &str = include_str!("../../../runtime/hi_shim.c");

const HELP: &str = "\
hic —— Hi 语言自举编译器（Hi 写 LLVM 后端）的命令行启动器 (0.1.18)

用法:
    hic build <file.hi> [-o <out>] [--target <triple>] [--sysroot <dir>] [--emit-obj]
                                     编译为原生可执行文件（--target 交叉编译 Android NDK / iOS）
    hic run <file.hi>                编译并立即运行
    hic web build <file.hi> [-o dir] 编译为 WASM Web 产物（app.wasm + JS 胶水）
    hic web run <file.hi>            编译为 WASM 并用 Node 运行
    hic app build <file.hi> [-o dir] [--name N] [--version V] [--permissions a,b]
                             [--target web|android|ios]
                                     编译为 APP 包（--target android/ios 追加宿主工程）
    hic app run <file.hi|app_dir> [--no-open] [--port N] [--data-dir D]
                                     构建并用 WebView 壳（Node + Chromium --app）运行
    hic ir <file.hi> [-o <out.ll>]   输出 LLVM IR（默认 stdout）
    hic check <file.hi>              只做类型检查
    hic --version                    显示版本

说明:
  - 后端需要 stdlib（use 语句）。启动器会把源码复制到临时工作目录并放入 stdlib。
  - 生成的 IR 用 clang + -lm -pthread 链接（数学内置需 libm，并发需 pthread）。
  - 交叉目标（如 aarch64-linux-android / arm64-apple-ios）自动接入 NDK / iOS SDK sysroot。";

const TYPECK_MARK: &str = "[TYPECK] 编译中止";
const MODMISS_MARK: &str = "[hic] 缺少模块";

fn log(msg: &str) {
    println!("{}", msg);
}

fn die(msg: &str) -> ! {
    println!("[hic] 错误: {}", msg);
    std::process::exit(1);
}

fn exe_suffix() -> &'static str {
    if cfg!(windows) {
        ".exe"
    } else {
        ""
    }
}

/// 启动器所在目录。
fn exe_dir() -> PathBuf {
    env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// 后端本体候选名（新→旧）。
fn find_backend(dir: &Path) -> Option<PathBuf> {
    let cands = [
        "hic_v0.1.18_body",
        "hic_v0.1.17_body",
        "hic_v0.1.16_body",
        "hic_v0.1.15_body",
        "hic_v0.1.14_body",
        "hic_v7.2_body",
        "hic_v7.1_body",
        "hic_v7.0_body",
        "hic_v6.0_body",
        "hic_B_v1.9.30",
        "hic_A_v1.9.30",
        "hic_llvm",
    ];
    for name in cands {
        let p = dir.join(format!("{}{}", name, exe_suffix()));
        if p.exists() {
            return Some(p);
        }
    }
    let alt = dir.join(format!("hic_llvm{}", exe_suffix()));
    if alt.exists() {
        return Some(alt);
    }
    None
}

/// 解析 HI_STDLIB（多目录，平台分隔符）；为空则回退到启动器上级的 stdlib。
fn std_dirs(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(v) = env::var("HI_STDLIB") {
        let sep = if cfg!(windows) { ';' } else { ':' };
        for part in v.split(sep) {
            let p = part.trim();
            if p.is_empty() {
                continue;
            }
            let pb = PathBuf::from(p);
            if pb.exists() {
                out.push(pb);
            }
        }
    }
    if out.is_empty() {
        if let Some(parent) = dir.parent() {
            out.push(parent.join("stdlib"));
        }
    }
    out
}

fn temp_work_dir() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    env::temp_dir().join(format!("hic_{}_{}", std::process::id(), nanos))
}

/// 递归复制目录内容到 dst（dst 不存在则创建，存在则合并）。
fn copy_dir_all(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_dir_all(&from, &to)?;
        } else {
            fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

fn base_name(p: &Path) -> String {
    p.file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| "a_out".to_string())
}

fn typec_failed(text: &str) -> bool {
    text.contains(TYPECK_MARK) || text.contains(MODMISS_MARK)
}

/// typecheck 失败时，后端 stdout 可能混入继续 emit 产生的杂散值；
/// 只保留到中止标记那一行，避免误导用户以为程序运行了。
fn typec_log(text: &str) -> String {
    let mut keep = String::new();
    for line in text.split('\n') {
        keep.push_str(line);
        keep.push('\n');
        if line.contains(TYPECK_MARK) {
            break;
        }
    }
    keep.trim_end().to_string()
}

/// 平台感知链接参数。
fn link_flags() -> Vec<String> {
    let no_curl = env::var("HI_NO_CURL").map(|v| v == "1").unwrap_or(false);
    let mut flags: Vec<String> = Vec::new();

    if cfg!(windows) {
        if let Ok(over) = env::var("HI_LINK_FLAGS") {
            if !over.trim().is_empty() {
                // 调用方完整指定：本函数不追加
                flags.extend(over.split_whitespace().map(|s| s.to_string()));
                return flags;
            }
        }
        // Windows（MSVC ABI）：pthread / curl 由内嵌兼容层提供，系统库显式列出
        flags.push("-lws2_32".into());
        flags.push("-lwinhttp".into());
        flags.push("-ladvapi32".into());
        flags.push("-luser32".into());
        let _ = no_curl;
    } else {
        flags.push("-lm".into());
        flags.push("-pthread".into());
        if !no_curl {
            flags.push("-lcurl".into());
        }
        if let Ok(extra) = env::var("HI_LINK_FLAGS") {
            flags.extend(extra.split_whitespace().map(|s| s.to_string()));
        }
    }
    flags
}

/// 把 IR 链接成可执行文件，返回 (退出码, 合并输出)。
/// 0.1.12 / #16：支持交叉目标（clang -target + 可选 sysroot）与仅出目标文件（emit_obj）。
fn build_link_cmd(
    ll: &Path,
    dest: &Path,
    target: Option<&str>,
    sysroot: Option<&str>,
    emit_obj: bool,
) -> Result<(Command, u8), String> {
    let linker_env = env::var("HI_LINKER").ok();
    let linker = linker_env
        .clone()
        .or_else(|| env::var("CC").ok())
        .unwrap_or_else(|| "clang".to_string());
    let mut cmd = Command::new(&linker);
    if emit_obj {
        cmd.arg("-O2").arg("-Wno-override-module").arg("-c").arg(ll);
    } else {
        cmd.arg("-O2").arg("-Wno-override-module").arg(ll);
    }

    if let Some(t) = target {
        let is_android = t.contains("android");
        let is_apple = t.contains("apple");
        cmd.arg("-target").arg(mobile_gen::clang_triple_for(t));
        if !emit_obj {
            let mut sys: Option<String> = sysroot.map(|s| s.to_string());
            if sys.is_none() {
                if let Ok(v) = env::var("HI_SYSROOT") {
                    if !v.trim().is_empty() {
                        sys = Some(v.trim().to_string());
                    }
                }
            }
            if sys.is_none() && is_android {
                sys = mobile_gen::detect_ndk_sysroot();
            }
            if sys.is_none() && is_apple {
                sys = mobile_gen::detect_ios_sdk();
            }
            if let Some(s) = &sys {
                if is_apple {
                    cmd.arg("-isysroot").arg(s);
                } else {
                    cmd.arg(format!("--sysroot={}", s));
                }
            } else if is_apple {
                return Err("iOS 链接需要 macOS + Xcode SDK：请设置 HI_IOS_SDK 或用 --sysroot 指定 SDK；Linux 上可用 --emit-obj 仅生成目标文件".to_string());
            } else if is_android {
                return Err("Android 链接未找到 NDK sysroot：请设置 ANDROID_NDK_HOME / ANDROID_HOME 或用 --sysroot 指定；也可用 --emit-obj 仅生成目标文件".to_string());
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
            if let Ok(extra) = env::var("HI_LINK_FLAGS") {
                for part in extra.split_whitespace() {
                    cmd.arg(part);
                }
            }
        }
    } else if !emit_obj {
        // 原生平台（POSIX）同样附带跨平台运行时垫片（固定 pid 临时文件，避免堆积）
        let shim = env::temp_dir().join(format!("hic_shim_{}.c", std::process::id()));
        if fs::write(&shim, HI_SHIM_C).is_ok() {
            cmd.arg(&shim);
        }
        for f in link_flags() {
            cmd.arg(f);
        }
    } else {
        // emit_obj：仅出目标文件，不链接垫片
    }
    cmd.arg("-o").arg(dest);
    Ok((cmd, 0))
}

fn link_ir(
    ll: &Path,
    dest: &Path,
    target: Option<&str>,
    sysroot: Option<&str>,
    emit_obj: bool,
) -> (i32, String) {
    if cfg!(windows) && target.is_none() && !emit_obj {
        return link_ir_native_win(ll, dest);
    }
    let (mut cmd, _) = match build_link_cmd(ll, dest, target, sysroot, emit_obj) {
        Ok(c) => c,
        Err(msg) => return (1, format!("[hic] {}", msg)),
    };

    match cmd.output() {
        Ok(out) => {
            let mut text = String::from_utf8_lossy(&out.stdout).to_string();
            text.push_str(&String::from_utf8_lossy(&out.stderr));
            (out.status.code().unwrap_or(-1), text)
        }
        Err(e) => (-1, format!("[hic] 无法启动链接器 {}: {}", cmd.get_program().to_string_lossy(), e)),
    }
}

/// Windows 宿主链接：IR + 内嵌兼容层 C 源 → clang → MSVC 链接。
fn link_ir_native_win(ll: &Path, dest: &Path) -> (i32, String) {
    let linker = env::var("HI_LINKER")
        .ok()
        .or_else(|| env::var("CC").ok())
        .unwrap_or_else(|| "clang".to_string());
    let no_curl = env::var("HI_NO_CURL").map(|v| v == "1").unwrap_or(false);
    let over = env::var("HI_LINK_FLAGS").ok().filter(|v| !v.trim().is_empty());
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmpdir = env::temp_dir();
    let compat = tmpdir.join(format!("hic_compat_{}_{}.c", std::process::id(), nanos));
    if let Err(e) = fs::write(&compat, WIN32_COMPAT_C) {
        return (1, format!("[hic] 写入 Windows 兼容层失败: {}", e));
    }
    let mut curlp: Option<PathBuf> = None;
    let mut cmd = Command::new(&linker);
    // 绝对路径：避免 "/tmp/x.ll" 这类路径被 clang/link.exe 当成选项
    let ll_abs = std::path::absolute(ll).unwrap_or_else(|_| ll.to_path_buf());
    let dest_abs = std::path::absolute(dest).unwrap_or_else(|_| dest.to_path_buf());
    cmd.arg("-O2").arg("-w").arg("-Wno-override-module").arg(&ll_abs).arg(&compat);
    let shim = tmpdir.join(format!("hic_shim_{}_{}.c", std::process::id(), nanos));
    if fs::write(&shim, HI_SHIM_C).is_ok() {
        cmd.arg(&shim);
    } else {
        return (1, "[hic] 写入运行时垫片失败".to_string());
    }
    if over.is_none() && !no_curl {
        let cp = tmpdir.join(format!("hic_curl_{}_{}.c", std::process::id(), nanos));
        if fs::write(&cp, WIN32_CURL_C).is_ok() {
            cmd.arg(&cp);
            curlp = Some(cp);
        }
    }
    if let Some(ref extra) = over {
        for part in extra.split_whitespace() {
            cmd.arg(part);
        }
    } else {
        cmd.arg("-lws2_32").arg("-lwinhttp").arg("-ladvapi32").arg("-luser32");
    }
    cmd.arg("-o").arg(&dest_abs);
    let res = cmd.output();
    let _ = fs::remove_file(&compat);
    let _ = fs::remove_file(&shim);
    if let Some(cp) = curlp {
        let _ = fs::remove_file(cp);
    }
    match res {
        Ok(out) => {
            let mut text = String::from_utf8_lossy(&out.stdout).to_string();
            text.push_str(&String::from_utf8_lossy(&out.stderr));
            (out.status.code().unwrap_or(-1), text)
        }
        Err(e) => (
            -1,
            format!(
                "[hic] 无法启动链接器 {}: {}",
                cmd.get_program().to_string_lossy(),
                e
            ),
        ),
    }
}

/// Windows 上把 IR 的文件接口符号重命名到兼容层包装（/tmp 映射与目录创建）。
fn win32_rewrite_ir(ir: &str) -> String {
    ir.replace("@fopen", "@hi_win32_fopen")
        .replace("@access", "@hi_win32_access")
        .replace("@open", "@hi_win32_open")
        .replace("@setsockopt", "@hi_win32_setsockopt")
        .replace("@signal", "@hi_win32_signal")
        .replace("@recv", "@hi_win32_recv")
        .replace("@send", "@hi_win32_send")
        .replace("@accept(", "@hi_win32_accept(")
}

/// 调后端，返回 (退出码, stdout+stderr 合并文本)。
fn call_backend(hic: &Path, args: &[&str], cwd: &Path) -> (i32, String) {
    match Command::new(hic).args(args).current_dir(cwd).output() {
        Ok(out) => {
            let mut text = String::from_utf8_lossy(&out.stdout).to_string();
            text.push_str(&String::from_utf8_lossy(&out.stderr));
            (out.status.code().unwrap_or(-1), text)
        }
        Err(e) => (-1, format!("[hic] 无法启动后端 {}: {}", hic.display(), e)),
    }
}


// ---------------------------------------------------------------------------
// WASM 目标（0.2 第六步 #13 / 0.1.9）：`hic web build` / `hic web run`
// 后端仍只产出目标无关的 LLVM IR（hic 本体无需改动），由启动器切换目标三元组
// wasm32-unknown-unknown，链接共享的 runtime/wasm_pal.c 并写出 JS 胶水。
// ---------------------------------------------------------------------------
const WASM_PAL_C: &str = include_str!("../../../runtime/wasm_pal.c");
const WEB_BRIDGE_C: &str = include_str!("../../../runtime/web_bridge.c");
const WEB_RUNTIME_JS: &str = include_str!("../../../runtime/web/hi_runtime.js");
const WEB_RUN_JS: &str = include_str!("../../../runtime/web/run.js");
const WEB_INDEX_HTML: &str = include_str!("../../../runtime/web/index.html");
// APP 壳脚本（0.1.11 / #15）
const APP_SHELL_JS: &str = include_str!("../../../runtime/app/hi_app_shell.js");
const DEFAULT_APP_PERMISSIONS: [&str; 5] = ["app", "store", "clipboard", "fs", "notify"];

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

fn filter_clang_noise(text: &str) -> String {
    text.split('\n')
        .filter(|l| !l.contains("not a recognized"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn write_web_assets(dir: &Path) -> bool {
    fs::write(dir.join("hi_runtime.js"), WEB_RUNTIME_JS).is_ok()
        && fs::write(dir.join("run.js"), WEB_RUN_JS).is_ok()
        && fs::write(dir.join("index.html"), WEB_INDEX_HTML).is_ok()
}

fn json_escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn app_id_from_path(file: &Path) -> String {
    let stem = file
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("app");
    let mut id = String::new();
    for c in stem.chars() {
        if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
            id.push(c);
        } else {
            id.push('_');
        }
    }
    if id.is_empty() {
        "app".to_string()
    } else {
        id
    }
}

fn parse_perm_list(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for p in s.split(',') {
        let t = p.trim();
        if !t.is_empty() && !out.iter().any(|x| x == t) {
            out.push(t.to_string());
        }
    }
    out
}

fn app_manifest_json(id: &str, name: &str, version: &str, perms: &[String]) -> String {
    let mut ps: Vec<String> = Vec::new();
    for p in perms {
        ps.push(format!("\"{}\"", json_escape(p)));
    }
    format!(
        "{{\n  \"id\": \"{}\",\n  \"name\": \"{}\",\n  \"version\": \"{}\",\n  \"entry\": \"index.html\",\n  \"wasm\": \"app.wasm\",\n  \"runtime\": \"hi_runtime.js\",\n  \"shell\": \"webview\",\n  \"permissions\": [{}]\n}}\n",
        json_escape(id),
        json_escape(name),
        json_escape(version),
        ps.join(", ")
    )
}

struct AppOpts {
    is_app: bool,
    name: Option<String>,
    version: Option<String>,
    id: Option<String>,
    permissions: Option<String>,
    no_open: bool,
    port: Option<String>,
    data_dir: Option<String>,
    mobile_target: Option<String>,
}

fn launch_shell(
    app_dir: &Path,
    no_open: bool,
    port: Option<&str>,
    data_dir: Option<&str>,
    work: Option<&Path>,
) -> i32 {
    let shell_path = match work {
        Some(w) => w.join("hi_app_shell.js"),
        None => env::temp_dir().join(format!("hic_app_shell_{}.js", std::process::id())),
    };
    if fs::write(&shell_path, APP_SHELL_JS).is_err() {
        log("[hic] 写入 APP 壳脚本失败");
        return 1;
    }
    let node = env::var("NODE").unwrap_or_else(|_| "node".to_string());
    let mut cmd = Command::new(&node);
    cmd.arg(&shell_path).arg(app_dir);
    if no_open {
        cmd.arg("--no-open");
    }
    if let Some(p) = port {
        cmd.arg("--port").arg(p);
    }
    if let Some(d) = data_dir {
        cmd.arg("--data-dir").arg(d);
    }
    let code = match cmd.status() {
        Ok(st) => st.code().unwrap_or(1),
        Err(e) => {
            log(&format!(
                "启动 {} 失败: {}（APP 壳需要 Node.js）",
                node, e
            ));
            1
        }
    };
    if work.is_none() {
        let _ = fs::remove_file(&shell_path);
    }
    code
}

fn run_web(args: &[String], is_app: bool) -> i32 {
    let tool = if is_app { "app" } else { "web" };
    let sub = match args.get(2) {
        Some(s) => s.as_str(),
        None => {
            log(&format!(
                "用法: hic {} <build|run> <file.hi|app_dir> [-o <outdir>]",
                tool
            ));
            return 1;
        }
    };
    if !matches!(sub, "build" | "run") {
        die(&format!(
            "未知 {} 子命令 '{}'（可用: build / run）",
            tool, sub
        ));
    }
    let src_arg = match args.get(3) {
        Some(s) => s,
        None => {
            log(&format!(
                "用法: hic {} <build|run> <file.hi|app_dir> [-o <outdir>]",
                tool
            ));
            return 1;
        }
    };
    let mut out_opt: Option<String> = None;
    let mut opts = AppOpts {
        is_app,
        name: None,
        version: None,
        id: None,
        permissions: None,
        no_open: false,
        port: None,
        data_dir: None,
        mobile_target: None,
    };
    let mut i = 4;
    while i < args.len() {
        match args[i].as_str() {
            "-o" if i + 1 < args.len() => {
                out_opt = Some(args[i + 1].clone());
                i += 2;
            }
            "--name" if i + 1 < args.len() => {
                opts.name = Some(args[i + 1].clone());
                i += 2;
            }
            "--version" if i + 1 < args.len() => {
                opts.version = Some(args[i + 1].clone());
                i += 2;
            }
            "--id" if i + 1 < args.len() => {
                opts.id = Some(args[i + 1].clone());
                i += 2;
            }
            "--permissions" if i + 1 < args.len() => {
                opts.permissions = Some(args[i + 1].clone());
                i += 2;
            }
            "--target" if i + 1 < args.len() => {
                let t = args[i + 1].clone();
                if mobile_gen::is_mobile_target(&t) {
                    opts.mobile_target = Some(t);
                } else if t != "web" {
                    die(&format!(
                        "未知 {} 目标 '{}'（可用: web / android / ios）",
                        tool, t
                    ));
                }
                i += 2;
            }
            "--no-open" => {
                opts.no_open = true;
                i += 1;
            }
            "--port" if i + 1 < args.len() => {
                opts.port = Some(args[i + 1].clone());
                i += 2;
            }
            "--data-dir" if i + 1 < args.len() => {
                opts.data_dir = Some(args[i + 1].clone());
                i += 2;
            }
            _ => i += 1,
        }
    }

    if !is_app && opts.mobile_target.is_some() {
        die("web build 不支持 --target android/ios，请使用 app build");
    }

    // app run 传已构建目录：直接启动壳
    if is_app && sub == "run" {
        let given = PathBuf::from(src_arg);
        if given.is_dir() && given.join("manifest.json").exists() {
            return launch_shell(
                &given,
                opts.no_open,
                opts.port.as_deref(),
                opts.data_dir.as_deref(),
                None,
            );
        }
    }

    let src = PathBuf::from(src_arg);
    let src = fs::canonicalize(&src).unwrap_or(src);
    if !src.exists() {
        die(&format!("文件不存在: {}", src.display()));
    }

    let dir = exe_dir();
    let hic = match find_backend(&dir) {
        Some(p) => p,
        None => die("未找到 hic 后端二进制（hic_v0.1.17_body），请先构建"),
    };

    let work = temp_work_dir();
    if let Err(e) = fs::create_dir_all(&work) {
        die(&format!("无法创建临时目录 {}: {}", work.display(), e));
    }
    let code = run_web_inner(sub, &src, out_opt.as_deref(), &opts, &hic, &work, &dir);
    let _ = fs::remove_dir_all(&work);
    code
}

fn run_web_inner(
    sub: &str,
    src: &Path,
    out_opt: Option<&str>,
    opts: &AppOpts,
    hic: &Path,
    work: &Path,
    exe_dir: &Path,
) -> i32 {
    let file_name = src
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("input.hi");
    let local_in = work.join(file_name);
    let src_text = match fs::read_to_string(src) {
        Ok(t) => {
            let inferred = infer::infer_generics(&t);
            if let Err(e) = fs::write(&local_in, &inferred) {
                die(&format!("写入工作副本失败: {}", e));
            }
            inferred
        }
        Err(_) => {
            let _ = fs::copy(src, &local_in);
            String::new()
        }
    };
    for d in std_dirs(exe_dir) {
        if d.exists() {
            let _ = copy_dir_all(&d, &work.join("stdlib"));
        }
    }

    let tmp_ll = work.join("out.ll");
    let (_code, out) = call_backend(hic, &["ir", file_name, "out.ll"], work);
    if typec_failed(&out) {
        log(&typec_log(&out));
        return 1;
    }
    if !tmp_ll.exists() {
        log(out.trim_end());
        die("后端未生成 IR");
    }
    let sc = staticcheck::check(&src_text, exe_dir, &std_dirs(exe_dir));
    if !sc.is_empty() {
        for e in &sc {
            log(e);
        }
        return 1;
    }
    let ll_text = fs::read_to_string(&tmp_ll).unwrap_or_default();
    let _ = fs::write(&tmp_ll, irharden::harden(&ll_text));

    let out_dir: PathBuf = if sub == "build" {
        match out_opt {
            Some(o) => PathBuf::from(o),
            None => {
                if opts.is_app {
                    PathBuf::from("dist_app")
                } else {
                    PathBuf::from("dist")
                }
            }
        }
    } else {
        work.join("web_out")
    };
    if let Err(e) = fs::create_dir_all(&out_dir) {
        die(&format!("创建输出目录 {} 失败: {}", out_dir.display(), e));
    }
    let pal = work.join("wasm_pal.c");
    let _ = fs::write(&pal, WASM_PAL_C);
    let bridge = work.join("web_bridge.c");
    let _ = fs::write(&bridge, WEB_BRIDGE_C);
    let export_defs = collect_hi_defs(&src_text);
    let wasm_path = out_dir.join("app.wasm");

    let clang = env::var("CLANG").unwrap_or_else(|_| "clang".to_string());
    let mut cmd = Command::new(&clang);
    cmd.arg("--target=wasm32-unknown-unknown")
        .arg("-O2")
        .arg("-mbulk-memory")
        .arg("-fno-builtin")
        .arg("-ffreestanding")
        .arg("-nostdlib")
        .arg("-Wno-override-module")
        .arg("-DHI_COMPILER_HIC")
        .arg("-Wl,--no-entry")
        .arg("-Wl,--export=main")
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
    cmd.arg(&tmp_ll)
        .arg(&pal)
        .arg(&bridge)
        .arg("-o")
        .arg(&wasm_path);
    let (lrc, lout) = match cmd.output() {
        Ok(o) => {
            let mut t = String::from_utf8_lossy(&o.stdout).to_string();
            t.push_str(&String::from_utf8_lossy(&o.stderr));
            (o.status.code().unwrap_or(-1), t)
        }
        Err(e) => (-1, format!("[hic] 无法启动 {}: {}", clang, e)),
    };
    if lrc != 0 {
        let msg = filter_clang_noise(&lout);
        if msg.contains("undefined symbol") {
            log(&format!(
                "{}\n提示：WASM 目标只支持纯计算 + 字符串/列表/dict/strbuf，不支持文件 IO、网络与线程。",
                msg.trim_end()
            ));
        } else if !msg.trim().is_empty() {
            log(msg.trim_end());
        } else {
            log("[hic] WASM 链接失败");
        }
        return lrc;
    }
    if !write_web_assets(&out_dir) {
        log("[hic] 写入 web 胶水文件失败");
        return 1;
    }
    // 若源文件旁有同名 .html，优先作为页面模板
    let custom_html = src.with_extension("html");
    if custom_html.exists() {
        let _ = fs::copy(&custom_html, out_dir.join("index.html"));
    }

    // app：写 manifest.json（权限清单 + 应用信息）
    let mut app_id = String::new();
    let mut app_name = String::new();
    let mut app_version = String::new();
    if opts.is_app {
        let id = opts.id.clone().unwrap_or_else(|| app_id_from_path(src));
        let name = opts.name.clone().unwrap_or_else(|| id.clone());
        let version = opts.version.clone().unwrap_or_else(|| "0.1.0".to_string());
        let perms: Vec<String> = match &opts.permissions {
            Some(p) => parse_perm_list(p),
            None => DEFAULT_APP_PERMISSIONS.iter().map(|s| s.to_string()).collect(),
        };
        let mf = app_manifest_json(&id, &name, &version, &perms);
        if let Err(e) = fs::write(out_dir.join("manifest.json"), &mf) {
            log(&format!("[hic] 写入 manifest.json 失败: {}", e));
            return 1;
        }
        app_id = id;
        app_name = name;
        app_version = version;
    }

    if sub == "build" {
        if opts.is_app {
            if let Some(t) = opts.mobile_target.as_deref() {
                match mobile_gen::generate_mobile_project(
                    t,
                    &out_dir,
                    &app_name,
                    &app_version,
                    &app_id,
                ) {
                    Ok(proj) => {
                        log(&format!(
                            "[hic] app 构建成功 → {}（{} 宿主工程 + Web 应用包）",
                            out_dir.display(),
                            t
                        ));
                        log(&format!("[hic] 移动端宿主工程 → {}", proj.display()));
                    }
                    Err(e) => {
                        log(&format!("[hic] {}", e));
                        return 1;
                    }
                }
            } else {
                log(&format!(
                    "[hic] app 构建成功 → {}（manifest.json + app.wasm + hi_runtime.js + index.html）",
                    out_dir.display()
                ));
            }
        } else {
            log(&format!(
                "[hic] web 构建成功 → {}/app.wasm（同目录含 hi_runtime.js / run.js / index.html）",
                out_dir.display()
            ));
        }
        return 0;
    }

    if opts.is_app {
        return launch_shell(
            &out_dir,
            opts.no_open,
            opts.port.as_deref(),
            opts.data_dir.as_deref(),
            Some(work),
        );
    }

    let node = env::var("NODE").unwrap_or_else(|_| "node".to_string());
    match Command::new(&node)
        .arg(out_dir.join("run.js"))
        .status()
    {
        Ok(st) => st.code().unwrap_or(1),
        Err(e) => {
            log(&format!(
                "启动 {} 失败: {}（WASM 运行需要 Node.js）",
                node, e
            ));
            1
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    ExitCode::from(run(&args) as u8)
}

fn run(args: &[String]) -> i32 {
    if args.len() < 2 {
        log("用法: hic <build|run|ir|check> <file.hi> [-o <out>]");
        log("      hic --version");
        return 0;
    }

    let cmd = args[1].as_str();
    if cmd == "--version" || cmd == "-V" {
        log(&format!("hic {} (Hi-written LLVM backend)", VERSION));
        return 0;
    }
    if cmd == "-h" || cmd == "--help" {
        log(HELP);
        return 0;
    }
    if !matches!(cmd, "build" | "run" | "ir" | "check" | "web" | "app") {
        die(&format!("未知命令 '{}'", cmd));
    }
    if cmd == "web" {
        return run_web(&args, false);
    }
    if cmd == "app" {
        return run_web(&args, true);
    }
    if args.len() < 3 {
        die("缺少输入文件");
    }

    let src = PathBuf::from(&args[2]);
    let src = fs::canonicalize(&src).unwrap_or(src);
    if !src.exists() {
        die(&format!("文件不存在: {}", src.display()));
    }

    // 参数解析：-o <out>、--target <triple>、--sysroot <dir>、--emit-obj，
    // 兼容旧的位置形式（hic build src.ir out.ll EXE）。
    let mut out_opt: Option<String> = None;
    let mut target_opt: Option<String> = None;
    let mut sysroot_opt: Option<String> = None;
    let mut emit_obj = false;
    let mut i = 3;
    while i < args.len() {
        match args[i].as_str() {
            "-o" if i + 1 < args.len() => {
                out_opt = Some(args[i + 1].clone());
                i += 2;
            }
            "--target" if i + 1 < args.len() => {
                target_opt = Some(args[i + 1].clone());
                i += 2;
            }
            "--sysroot" if i + 1 < args.len() => {
                sysroot_opt = Some(args[i + 1].clone());
                i += 2;
            }
            "--emit-obj" => {
                emit_obj = true;
                i += 1;
            }
            other if other.ends_with(".ll") && i + 1 < args.len() && out_opt.is_none() => {
                out_opt = Some(args[i + 1].clone());
                i += 2;
            }
            _ => i += 1,
        }
    }
    if target_opt.is_none() {
        if let Ok(v) = env::var("HI_TARGET") {
            if !v.trim().is_empty() {
                target_opt = Some(v.trim().to_string());
            }
        }
    }

    let dir = exe_dir();
    let hic = match find_backend(&dir) {
        Some(p) => p,
        None => die("未找到 hic 后端二进制（hic_v0.1.17_body），请先构建"),
    };

    let work = temp_work_dir();
    if let Err(e) = fs::create_dir_all(&work) {
        die(&format!("无法创建临时目录 {}: {}", work.display(), e));
    }

    let result = compile_and_maybe_run(
        cmd,
        &src,
        out_opt.as_deref(),
        target_opt.as_deref(),
        sysroot_opt.as_deref(),
        emit_obj,
        &hic,
        &work,
        &dir,
    );

    let _ = fs::remove_dir_all(&work);
    result
}

fn compile_and_maybe_run(
    cmd: &str,
    src: &Path,
    out_opt: Option<&str>,
    target_opt: Option<&str>,
    sysroot_opt: Option<&str>,
    emit_obj: bool,
    hic: &Path,
    work: &Path,
    exe_dir: &Path,
) -> i32 {
    let file_name = src
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("input.hi");
    let local_in = work.join(file_name);

    // 读源码 → 泛型推断 → 写回工作目录
    let src_text = match fs::read_to_string(src) {
        Ok(t) => {
            let inferred = infer::infer_generics(&t);
            if let Err(e) = fs::write(&local_in, &inferred) {
                die(&format!("写入工作副本失败: {}", e));
            }
            inferred
        }
        Err(_) => {
            // 非 UTF-8 等情况：原样复制，后端自行报错
            let _ = fs::copy(src, &local_in);
            String::new()
        }
    };

    // 合并 HI_STDLIB（后写覆盖同名）
    for d in std_dirs(exe_dir) {
        if d.exists() {
            let _ = copy_dir_all(&d, &work.join("stdlib"));
        }
    }

    if cmd == "check" {
        let (code, out) = call_backend(hic, &["check", file_name, "check.ll"], work);
        log(out.trim_end());
        if typec_failed(&out) {
            return 1;
        }
        return code;
    }

    if cmd == "ir" {
        let tmp_ll = work.join("out.ll");
        let (code, out) = call_backend(hic, &["ir", file_name, "out.ll"], work);
        if typec_failed(&out) {
            log(out.trim_end());
            return 1;
        }
        if tmp_ll.exists() {
            let content = fs::read_to_string(&tmp_ll).unwrap_or_default();
            let hardened = irharden::harden(&content);
            match out_opt {
                Some(o) => {
                    let out_ll = PathBuf::from(o);
                    if let Some(parent) = out_ll.parent() {
                        if !parent.as_os_str().is_empty() {
                            let _ = fs::create_dir_all(parent);
                        }
                    }
                    if let Err(e) = fs::write(&out_ll, &hardened) {
                        die(&format!("写入 {} 失败: {}", out_ll.display(), e));
                    }
                }
                None => print!("{}", hardened),
            }
        } else {
            log(out.trim_end());
        }
        return code;
    }

    // build / run：后端出 IR → 静态检查 → 加固 → 链接
    let tmp_ll = work.join("out.ll");
    let (_code, out) = call_backend(hic, &["ir", file_name, "out.ll"], work);
    if typec_failed(&out) {
        log(&typec_log(&out));
        return 1;
    }
    if !tmp_ll.exists() {
        log(out.trim_end());
        die("后端未生成 IR");
    }

    // 源码静态检查：Rust hi 会报错的写法，不让 hic 静默放过
    let sc = staticcheck::check(&src_text, exe_dir, &std_dirs(exe_dir));
    if !sc.is_empty() {
        for e in &sc {
            log(e);
        }
        return 1;
    }

    let ll_text = fs::read_to_string(&tmp_ll).unwrap_or_default();
    let mut hardened = irharden::harden(&ll_text);
    if cfg!(windows) && target_opt.is_none() && !emit_obj {
        hardened = win32_rewrite_ir(&hardened);
    }
    let _ = fs::write(&tmp_ll, hardened);

    if cmd == "run" && (target_opt.is_some() || emit_obj) {
        log("[hic] run 不支持交叉目标或 --emit-obj，请使用 build");
        return 1;
    }

    let dest: PathBuf = if cmd == "build" {
        match out_opt {
            Some(o) => PathBuf::from(o),
            None => {
                if emit_obj {
                    PathBuf::from(format!("{}.o", base_name(src)))
                } else if cfg!(windows) {
                    PathBuf::from(format!("{}.exe", base_name(src)))
                } else {
                    PathBuf::from(base_name(src))
                }
            }
        }
    } else if cfg!(windows) {
        work.join(format!("_hic_run_{}.exe", base_name(src)))
    } else {
        work.join(format!("_hic_run_{}", base_name(src)))
    };

    let (lrc, lout) = link_ir(&tmp_ll, &dest, target_opt, sysroot_opt, emit_obj);
    if lrc != 0 {
        if lout.trim().is_empty() {
            log("[hic] 链接失败");
        } else {
            log(lout.trim_end());
        }
        return lrc;
    }

    if cmd == "build" {
        if dest.exists() {
            if emit_obj {
                let t = target_opt.unwrap_or("host");
                log(&format!(
                    "[hic] 目标文件 → {}（target={}）",
                    dest.display(),
                    t
                ));
                return 0;
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&dest, fs::Permissions::from_mode(0o755));
            }
            if let Some(t) = target_opt {
                log(&format!(
                    "[hic] 交叉编译成功 → {}（target={}）",
                    dest.display(),
                    t
                ));
            } else {
                log(&format!("[hic] 编译成功 → {}", dest.display()));
            }
            return 0;
        }
        die(&format!("编译未生成可执行文件: {}", dest.display()));
    }

    // run：直接输出程序结果，执行后清理临时产物
    // 保持调用者当前工作目录：hic run 的行为要与 `hic build && ./out`、`hi run` 一致，
    // 不能让程序在临时构建目录里运行（相对路径读写会全部错位）。
    let run_cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let status = Command::new(&dest).current_dir(&run_cwd).status();
    let _ = fs::remove_file(&dest);
    match status {
        Ok(s) => s.code().unwrap_or(-1),
        Err(e) => {
            log(&format!("[hic] 无法运行产物: {}", e));
            1
        }
    }
}
