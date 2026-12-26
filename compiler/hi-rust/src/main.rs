//! Hi 编译器命令行驱动
//!
//! 用法：
//!   hi build <file.hi> [-o <out>]   编译为原生可执行文件（默认同名无后缀）
//!   hi run <file.hi>                编译并立即运行
//!   hi web build/run ...            编译为 WASM Web 产物 / Node 运行
//!   hi app build/run ...            编译为 APP 包 / 用 WebView 壳运行（0.1.11 / #15）
//!   hi build --target ...           交叉编译 Android NDK / iOS 目标（0.1.12 / #16）
//!   hi ir <file.hi>                 打印 LLVM IR
//!   hi check <file.hi>              只做前端检查（词法/语法/类型/所有权）
//!   hi --version                    显示版本

use std::process::{Command, Stdio};

// 版本统一规范（见根目录 VERSION.md）：编译器 = 字节码链 = Hi 语言 = 0.1.18。
// 两个编译器（hi / hic）的版本号恒相同，共享此值。
const VERSION: &str = "0.1.18";

// 移动端宿主工程生成（0.1.12 / #16）：与 hic 启动器共用 runtime/mobile/gen.rs。
#[path = "../../../runtime/mobile/gen.rs"]
mod mobile_gen;

// APP 壳脚本（0.1.11 / #15）：`hi app run` 时写到临时文件交给 node 执行。
const APP_SHELL_JS: &str = include_str!("../../../runtime/app/hi_app_shell.js");
const DEFAULT_APP_PERMISSIONS: [&str; 5] = ["app", "store", "clipboard", "fs", "notify"];

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        print_help();
        return;
    }
    let result = match args[1].as_str() {
        "build" => cmd_build(&args[2..]),
        "run" => cmd_run(&args[2..]),
        "web" => cmd_web(&args[2..]),
        "app" => cmd_app(&args[2..]),
        "ir" => cmd_ir(&args[2..]),
        "check" => cmd_check(&args[2..]),
        "--version" | "-V" => {
            println!("hi {}", VERSION);
            Ok(())
        }
        "-h" | "--help" => {
            print_help();
            Ok(())
        }
        other => Err(hi::error::HiError::io(format!("未知命令 '{}'，使用 hi --help 查看帮助", other))),
    };
    if let Err(e) = result {
        eprintln!("{}", e);
        std::process::exit(1);
    }
}

fn read_source(path: &str) -> Result<String, hi::error::HiError> {
    std::fs::read_to_string(path)
        .map_err(|e| hi::error::HiError::io(format!("读取文件 '{}' 失败: {}", path, e)))
}

/// 跨平台临时可执行文件路径。
/// 优先 HI_TMPDIR 环境变量；否则用 std::env::temp_dir()（Linux/macOS 为 /tmp，Windows 为 %TEMP%）。
/// Windows 下自动加 .exe 后缀。
fn run_temp_path() -> std::path::PathBuf {
    let base = std::env::var_os("HI_TMPDIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let mut p = base.join(format!("hi_run_{}", std::process::id()));
    if cfg!(windows) {
        p.set_extension("exe");
    }
    p
}

fn default_out(path: &str) -> String {
    Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("a_out")
        .to_string()
}

fn cmd_build(args: &[String]) -> Result<(), hi::error::HiError> {
    let file = args.first().ok_or_else(|| hi::error::HiError::io("用法: hi build <file.hi> [-o <out>] [--target <triple>] [--sysroot <dir>] [--emit-obj]"))?;
    let _ = read_source(file)?; // 预检：文件存在且可读
    let mut out = default_out(file);
    let mut out_given = false;
    let mut target: Option<String> = None;
    let mut sysroot: Option<String> = None;
    let mut emit_obj = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "-o" if i + 1 < args.len() => {
                out = args[i + 1].clone();
                out_given = true;
                i += 2;
            }
            "--target" if i + 1 < args.len() => {
                target = Some(args[i + 1].clone());
                i += 2;
            }
            "--sysroot" if i + 1 < args.len() => {
                sysroot = Some(args[i + 1].clone());
                i += 2;
            }
            "--emit-obj" => {
                emit_obj = true;
                i += 1;
            }
            _ => i += 1,
        }
    }
    if let Ok(v) = std::env::var("HI_TARGET") {
        if target.is_none() && !v.trim().is_empty() {
            target = Some(v.trim().to_string());
        }
    }
    // Windows 缺省输出按惯例补 .exe（显式 -o 原样保留；--emit-obj 仍为 .o/原样）
    if cfg!(windows) && !out_given && !emit_obj && target.is_none()
        && !out.to_ascii_lowercase().ends_with(".exe")
    {
        out.push_str(".exe");
    }
    hi::driver::build_file_target(
        file,
        &out,
        target.as_deref(),
        sysroot.as_deref(),
        emit_obj,
    )?;
    if emit_obj {
        let t = target.as_deref().unwrap_or("host");
        eprintln!("[hi] 目标文件 → {}（target={}）", out, t);
    } else if let Some(t) = target.as_deref() {
        eprintln!("[hi] 交叉编译成功 → {}（target={}）", out, t);
    } else {
        eprintln!("[hi] 编译成功 → {}", out);
    }
    Ok(())
}

fn cmd_run(args: &[String]) -> Result<(), hi::error::HiError> {
    let file = args.first().ok_or_else(|| hi::error::HiError::io("用法: hi run <file.hi>"))?;
    let _ = read_source(file)?; // 预检：文件存在且可读
    // 开发迭代场景：run 默认关闭 LLVM 目标码优化以加速编译（实测运行性能影响在噪声内）。
    // 用户可用 HI_OPT=aggressive 覆盖，或用 hi build 生成优化发布产物。
    if std::env::var("HI_OPT").is_err() {
        std::env::set_var("HI_OPT", "none");
    }
    let tmp = run_temp_path();
    hi::driver::build_file(file, tmp.to_str().unwrap_or("hi_run_tmp"))?;
    let status = Command::new(&tmp)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
        .map_err(|e| hi::error::HiError::io(format!("运行失败: {}", e)))?;
    let _ = std::fs::remove_file(&tmp);
    // 链接器产生的中间 .o 文件（driver 会自行清理，这里兜底）
    let _ = std::fs::remove_file(format!("{}.o", tmp.to_string_lossy()));
    if !status.success() {
        return Err(hi::error::HiError::io(format!("程序退出码: {}", status)));
    }
    Ok(())
}

fn cmd_web(args: &[String]) -> Result<(), hi::error::HiError> {
    if args.is_empty() {
        return Err(hi::error::HiError::io(
            "用法: hi web <build|run> <file.hi> [-o <outdir>]",
        ));
    }
    match args[0].as_str() {
        "build" => {
            let file = args
                .get(1)
                .ok_or_else(|| hi::error::HiError::io("用法: hi web build <file.hi> [-o <outdir>]"))?;
            let _ = read_source(file)?;
            let out = if args.len() >= 4 && args[2] == "-o" {
                args[3].clone()
            } else {
                "dist".to_string()
            };
            hi::driver::build_wasm_file(file, &out, "hi_main")?;
            eprintln!(
                "[hi] web 构建成功 → {}/app.wasm（同目录含 hi_runtime.js / run.js / index.html）",
                out
            );
            Ok(())
        }
        "run" => {
            let file = args
                .get(1)
                .ok_or_else(|| hi::error::HiError::io("用法: hi web run <file.hi>"))?;
            let _ = read_source(file)?;
            let tmp = std::env::temp_dir().join(format!("hi_web_run_{}", std::process::id()));
            let tmp_s = tmp.to_string_lossy().to_string();
            hi::driver::build_wasm_file(file, &tmp_s, "hi_main")?;
            let node = std::env::var("NODE").unwrap_or_else(|_| "node".to_string());
            let status = Command::new(&node)
                .arg(tmp.join("run.js"))
                .stdin(Stdio::inherit())
                .stdout(Stdio::inherit())
                .stderr(Stdio::inherit())
                .status()
                .map_err(|e| {
                    hi::error::HiError::io(format!(
                        "启动 {} 失败: {}（WASM 运行需要 Node.js）",
                        node, e
                    ))
                })?;
            let _ = std::fs::remove_dir_all(&tmp);
            if !status.success() {
                return Err(hi::error::HiError::io(format!("wasm 程序退出码: {}", status)));
            }
            Ok(())
        }
        other => Err(hi::error::HiError::io(format!(
            "未知 web 子命令 '{}'（可用: build / run）",
            other
        ))),
    }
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

fn app_id_from_path(file: &str) -> String {
    let stem = std::path::Path::new(file)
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

fn default_app_permissions() -> Vec<String> {
    DEFAULT_APP_PERMISSIONS.iter().map(|s| s.to_string()).collect()
}

fn cmd_app(args: &[String]) -> Result<(), hi::error::HiError> {
    if args.is_empty() {
        return Err(hi::error::HiError::io(
            "用法: hi app <build|run> <file.hi|app_dir> [-o dir] [--name N] [--version V] [--permissions a,b]",
        ));
    }
    match args[0].as_str() {
        "build" => {
            let file = args
                .get(1)
                .ok_or_else(|| hi::error::HiError::io("用法: hi app build <file.hi> [-o dir] [--name N] [--version V] [--permissions a,b]"))?;
            let _ = read_source(file)?;
            let mut out = "dist_app".to_string();
            let mut name = String::new();
            let mut version = "0.1.0".to_string();
            let mut id = app_id_from_path(file);
            let mut perms = default_app_permissions();
            let mut mobile_target: Option<String> = None;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "-o" if i + 1 < args.len() => {
                        out = args[i + 1].clone();
                        i += 2;
                    }
                    "--name" if i + 1 < args.len() => {
                        name = args[i + 1].clone();
                        i += 2;
                    }
                    "--version" if i + 1 < args.len() => {
                        version = args[i + 1].clone();
                        i += 2;
                    }
                    "--id" if i + 1 < args.len() => {
                        id = args[i + 1].clone();
                        i += 2;
                    }
                    "--permissions" if i + 1 < args.len() => {
                        perms = parse_perm_list(&args[i + 1]);
                        i += 2;
                    }
                    "--target" if i + 1 < args.len() => {
                        let t = args[i + 1].clone();
                        if mobile_gen::is_mobile_target(&t) {
                            mobile_target = Some(t);
                        } else if t != "web" {
                            return Err(hi::error::HiError::io(format!(
                                "未知 app 目标 '{}'（可用: web / android / ios）",
                                t
                            )));
                        }
                        i += 2;
                    }
                    _ => i += 1,
                }
            }
            if name.is_empty() {
                name = id.clone();
            }
            hi::driver::build_wasm_file(file, &out, "hi_main")?;
            let mf = app_manifest_json(&id, &name, &version, &perms);
            let mf_path = std::path::Path::new(&out).join("manifest.json");
            std::fs::write(&mf_path, &mf)
                .map_err(|e| hi::error::HiError::io(format!("写入 '{}' 失败: {}", mf_path.display(), e)))?;
            if let Some(t) = mobile_target.as_deref() {
                let proj = mobile_gen::generate_mobile_project(
                    t,
                    std::path::Path::new(&out),
                    &name,
                    &version,
                    &id,
                )
                .map_err(hi::error::HiError::io)?;
                eprintln!(
                    "[hi] app 构建成功 → {}（{} 宿主工程 + Web 应用包）",
                    out,
                    t
                );
                eprintln!("[hi] 移动端宿主工程 → {}", proj.display());
            } else {
                eprintln!(
                    "[hi] app 构建成功 → {}（manifest.json + app.wasm + hi_runtime.js + index.html）",
                    out
                );
            }
            Ok(())
        }
        "run" => {
            let target = args
                .get(1)
                .ok_or_else(|| hi::error::HiError::io("用法: hi app run <file.hi|app_dir> [--no-open] [--port N] [--data-dir D]"))?;
            let mut no_open = false;
            let mut port: Option<String> = None;
            let mut data_dir: Option<String> = None;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--no-open" => {
                        no_open = true;
                        i += 1;
                    }
                    "--port" if i + 1 < args.len() => {
                        port = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--data-dir" if i + 1 < args.len() => {
                        data_dir = Some(args[i + 1].clone());
                        i += 2;
                    }
                    _ => i += 1,
                }
            }
            let given = std::path::Path::new(target);
            let (app_dir, tmp_owned) = if given.is_dir() && given.join("manifest.json").exists() {
                (given.to_path_buf(), None)
            } else {
                let _ = read_source(target)?;
                let tmp = std::env::temp_dir().join(format!("hi_app_run_{}", std::process::id()));
                let tmp_s = tmp.to_string_lossy().to_string();
                hi::driver::build_wasm_file(target, &tmp_s, "hi_main")?;
                let id = app_id_from_path(target);
                let mf = app_manifest_json(&id, &id, "0.1.0", &default_app_permissions());
                std::fs::write(tmp.join("manifest.json"), &mf)
                    .map_err(|e| hi::error::HiError::io(format!("写入 manifest.json 失败: {}", e)))?;
                (tmp.clone(), Some(tmp))
            };
            let shell = std::env::temp_dir().join(format!("hi_app_shell_{}.js", std::process::id()));
            std::fs::write(&shell, APP_SHELL_JS)
                .map_err(|e| hi::error::HiError::io(format!("写入 APP 壳脚本失败: {}", e)))?;
            let node = std::env::var("NODE").unwrap_or_else(|_| "node".to_string());
            let mut c = Command::new(&node);
            c.arg(&shell).arg(&app_dir);
            if no_open {
                c.arg("--no-open");
            }
            if let Some(p) = &port {
                c.arg("--port").arg(p);
            }
            if let Some(d) = &data_dir {
                c.arg("--data-dir").arg(d);
            }
            let status = c.status().map_err(|e| {
                hi::error::HiError::io(format!(
                    "启动 {} 失败: {}（APP 壳需要 Node.js）",
                    node, e
                ))
            });
            let _ = std::fs::remove_file(&shell);
            if let Some(t) = tmp_owned {
                let _ = std::fs::remove_dir_all(t);
            }
            let status = status?;
            if !status.success() {
                return Err(hi::error::HiError::io(format!("APP 壳退出码: {}", status)));
            }
            Ok(())
        }
        other => Err(hi::error::HiError::io(format!(
            "未知 app 子命令 '{}'（可用: build / run）",
            other
        ))),
    }
}

fn cmd_ir(args: &[String]) -> Result<(), hi::error::HiError> {
    let file = args.first().ok_or_else(|| hi::error::HiError::io("用法: hi ir <file.hi>"))?;
    print!("{}", hi::driver::compile_file_to_ir(file, "hi_module")?);
    Ok(())
}

fn cmd_check(args: &[String]) -> Result<(), hi::error::HiError> {
    let file = args.first().ok_or_else(|| hi::error::HiError::io("用法: hi check <file.hi>"))?;
    let mut program = hi::loader::load_file(std::path::Path::new(file))?;
    hi::typeck::typecheck(&mut program)?;
    hi::borrowck::borrow_check(&mut program)?;
    eprintln!("[hi] 检查通过：{}", file);
    Ok(())
}

fn print_help() {
    println!("hi {} - Python 语法、C 速度、简化所有权的静态编译语言", VERSION);
    println!();
    println!("用法:");
    println!("  hi build <file.hi> [-o <out>] [--target <triple>] [--sysroot <dir>] [--emit-obj]");
    println!("                                  编译为原生可执行文件（--target 交叉编译 Android NDK / iOS）");
    println!("  hi run <file.hi>                编译并运行");
    println!("  hi web build <file.hi> [-o dir] 编译为 WASM Web 产物（app.wasm + JS 胶水）");
    println!("  hi web run <file.hi>            编译为 WASM 并用 Node 运行");
    println!("  hi app build <file.hi> [-o dir] [--name N] [--version V] [--permissions a,b]");
    println!("               [--target web|android|ios]");
    println!("                                  编译为 APP 包（--target android/ios 追加宿主工程）");
    println!("  hi app run <file.hi|app_dir> [--no-open] [--port N] [--data-dir D]");
    println!("                                  构建并用 WebView 壳（Node + Chromium --app）运行");
    println!("  hi ir <file.hi>                 打印 LLVM IR");
    println!("  hi check <file.hi>              只做前端检查");
    println!("  hi --version                    显示版本");
}

use std::path::Path;
