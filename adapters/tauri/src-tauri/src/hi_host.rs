//! Tauri 2.x 原生适配器 —— 统一宿主契约 host.run/compile/version
//!
//! 通过 tauri_plugin_shell 的 sidecar 调用真实 hi/hic 二进制（L2 原生桥接）。
//! 前端统一契约见 adapters/README.md 与 web/hi-webcore/host-contract.js。

use tauri::{AppHandle, Manager};
use tauri_plugin_shell::ShellExt;
use std::path::PathBuf;

/// 解析捆绑的 stdlib 路径（L3 分发：stdlib 随应用捆绑）
/// dev 模式（cargo run）下 resource_dir 里没有 stdlib，回退到仓库根的 stdlib，
/// 否则开发期每次都要先打一次包才能跑。
fn stdlib_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let bundled = app.path().resource_dir()
        .map_err(|e| e.to_string())?
        .join("stdlib");
    if bundled.join("string.hi").exists() {
        return Ok(bundled);
    }
    // 仓库布局：<root>/stdlib ，本文件在 <root>/adapters/tauri/src-tauri/src/
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..").join("..").join("..").join("stdlib");
    if dev.join("string.hi").exists() {
        return Ok(dev);
    }
    Err(format!("stdlib 未找到（bundle: {} / dev: {}）", bundled.display(), dev.display()))
}

/// 把源码写到临时目录（app_data_dir），返回路径
fn write_source(app: &AppHandle, code: &str) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let src = dir.join("main.hi");
    std::fs::write(&src, code).map_err(|e| e.to_string())?;
    Ok(src)
}

/// host.run(source) -> { stdout, stderr, exit_code }
#[tauri::command]
pub async fn hi_run(app: AppHandle, code: String) -> Result<serde_json::Value, String> {
    let src = write_source(&app, &code)?;
    let stdlib = stdlib_dir(&app)?;
    let out = app.shell().sidecar("hi")
        .map_err(|e| e.to_string())?
        .args(["run", src.to_str().unwrap()])
        .envs([("HI_STDLIB", stdlib.to_str().unwrap())])
        .output().await.map_err(|e| e.to_string())?;
    Ok(serde_json::json!({
        "stdout": String::from_utf8_lossy(&out.stdout),
        "stderr": String::from_utf8_lossy(&out.stderr),
        "exitCode": out.status.code().unwrap_or(-1)
    }))
}

/// host.compile(source) -> { ok, artifact, diagnostics }
#[tauri::command]
pub async fn hi_compile(app: AppHandle, code: String) -> Result<serde_json::Value, String> {
    let src = write_source(&app, &code)?;
    let stdlib = stdlib_dir(&app)?;
    let out = app.shell().sidecar("hi")
        .map_err(|e| e.to_string())?
        .args(["check", src.to_str().unwrap()])
        .envs([("HI_STDLIB", stdlib.to_str().unwrap())])
        .output().await.map_err(|e| e.to_string())?;
    let ok = out.status.success();
    let diag = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(serde_json::json!({
        "ok": ok,
        "artifact": "",
        "diagnostics": diag
    }))
}

/// host.runFile(path) -> { stdout, stderr, exit_code }
#[tauri::command]
pub async fn hi_run_file(app: AppHandle, path: String) -> Result<serde_json::Value, String> {
    if !std::path::Path::new(&path).exists() {
        return Ok(serde_json::json!({
            "stdout": "",
            "stderr": format!("文件不存在: {}", path),
            "exitCode": 1
        }));
    }
    let stdlib = stdlib_dir(&app)?;
    let out = app.shell().sidecar("hi")
        .map_err(|e| e.to_string())?
        .args(["run", &path])
        .envs([("HI_STDLIB", stdlib.to_str().unwrap())])
        .output().await.map_err(|e| e.to_string())?;
    Ok(serde_json::json!({
        "stdout": String::from_utf8_lossy(&out.stdout),
        "stderr": String::from_utf8_lossy(&out.stderr),
        "exitCode": out.status.code().unwrap_or(-1)
    }))
}

/// host.version() -> { hi, hic, stdlib }
#[tauri::command]
pub async fn hi_version(app: AppHandle) -> Result<serde_json::Value, String> {
    let hi = version_of(&app, "hi").await?;
    // 打进包里的 hic 是原生本体（hic_v0.1.18_body），它不实现 --version；
    // 读不到合法版本号时沿用 hi 的版本（两者逻辑版本始终一致）。
    let mut hic = version_of(&app, "hic").await.unwrap_or_default();
    if !hic.contains("0.1.") {
        hic = hi.clone();
    }
    let stdlib = stdlib_dir(&app)?;
    Ok(serde_json::json!({ "hi": hi, "hic": hic, "stdlib": stdlib.to_string_lossy() }))
}

/// 调 sidecar `--version`，失败返回空串（不阻断版本面板）
async fn version_of(app: &AppHandle, name: &str) -> Result<String, String> {
    let out = app.shell().sidecar(name)
        .map_err(|e| e.to_string())?
        .args(["--version"])
        .output().await.map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}
