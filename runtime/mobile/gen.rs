//! 移动端 APP 宿主工程生成（0.1.12 / #16 交叉编译与移动端打包）。
//!
//! 由 `hi`（Rust）与 `hic`（启动器）共用：两个 crate 各自以
//! `#[path = "../../../runtime/mobile/gen.rs"] mod mobile_gen;` 引入。
//! 模板位于 runtime/mobile/，生成 Android Gradle 工程与 iOS Xcode 工程，
//! 应用包（manifest.json + index.html + app.wasm + hi_runtime.js）原样复制进
//! 宿主资源目录；同时写入 hi_app_bridge.js 并在 index.html 中注入其引用。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const BRIDGE_JS: &str = include_str!("hi_app_bridge.js");

const ANDROID_README: &str = include_str!("android/README.md");
const ANDROID_SETTINGS: &str = include_str!("android/settings.gradle");
const ANDROID_TOP_GRADLE: &str = include_str!("android/build.gradle");
const ANDROID_APP_GRADLE: &str = include_str!("android/app/build.gradle.tmpl");
const ANDROID_MANIFEST: &str = include_str!("android/app/src/main/AndroidManifest.xml");
const ANDROID_STRINGS: &str = include_str!("android/app/src/main/res/values/strings.xml.tmpl");
const ANDROID_MAIN_ACTIVITY: &str = include_str!("android/app/src/main/java/dev/hi/app/MainActivity.java");
const ANDROID_NATIVE_BRIDGE: &str = include_str!("android/app/src/main/java/dev/hi/app/NativeBridge.java");

const IOS_README: &str = include_str!("ios/README.md");
const IOS_APP_DELEGATE: &str = include_str!("ios/HiApp/AppDelegate.swift");
const IOS_VIEW_CONTROLLER: &str = include_str!("ios/HiApp/ViewController.swift");
const IOS_SCHEME_HANDLER: &str = include_str!("ios/HiApp/SchemeHandler.swift");
const IOS_NATIVE_BRIDGE: &str = include_str!("ios/HiApp/NativeBridge.swift");
const IOS_INFO_PLIST: &str = include_str!("ios/HiApp/Info.plist.tmpl");
const IOS_PBXPROJ: &str = include_str!("ios/project.pbxproj.tmpl");

/// XML 文本转义（& < > " '）。
pub fn xml_escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

/// 把应用 id 变成合法的包名片段：仅保留 ASCII 字母数字与下划线。
pub fn pkg_component(id: &str) -> String {
    let mut out = String::new();
    for c in id.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else {
            out.push('_');
        }
    }
    let first_ok = out
        .chars()
        .next()
        .map(|c| c.is_ascii_alphabetic())
        .unwrap_or(false);
    if !first_ok {
        out.insert(0, 'a');
    }
    if out.is_empty() {
        "app".to_string()
    } else {
        out
    }
}

/// 把应用 id 变成可用的 iOS Bundle Identifier 片段（字母数字与连字符）。
pub fn bundle_component(id: &str) -> String {
    let mut out = String::new();
    for c in id.chars() {
        if c.is_ascii_alphanumeric() || c == '-' {
            out.push(c);
        } else {
            out.push('-');
        }
    }
    let first_ok = out
        .chars()
        .next()
        .map(|c| c.is_ascii_alphabetic())
        .unwrap_or(false);
    if !first_ok {
        out.insert(0, 'a');
    }
    if out.is_empty() {
        "app".to_string()
    } else {
        out
    }
}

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

/// 在 index.html 开头（首个 script 之前）注入桥接脚本引用；幂等。
pub fn patch_index_html(html: &str) -> String {
    if html.contains("hi_app_bridge.js") {
        return html.to_string();
    }
    let tag = "<script src=\"hi_app_bridge.js\"></script>";
    if let Some(i) = html.find("<script") {
        let mut out = String::new();
        out.push_str(&html[..i]);
        out.push_str(tag);
        out.push('\n');
        out.push_str(&html[i..]);
        return out;
    }
    if let Some(i) = html.to_ascii_lowercase().find("</head>") {
        let mut out = String::new();
        out.push_str(&html[..i]);
        out.push_str(tag);
        out.push('\n');
        out.push_str(&html[i..]);
        return out;
    }
    format!("{}\n{}", tag, html)
}

/// 把移动端桥接脚本写入应用包并修补 index.html。
pub fn prepare_mobile_payload(out_dir: &Path) -> Result<(), String> {
    let bridge_path = out_dir.join("hi_app_bridge.js");
    fs::write(&bridge_path, BRIDGE_JS)
        .map_err(|e| format!("写入 {} 失败: {}", bridge_path.display(), e))?;
    let index_path = out_dir.join("index.html");
    if let Ok(html) = fs::read_to_string(&index_path) {
        let patched = patch_index_html(&html);
        if patched != html {
            fs::write(&index_path, patched)
                .map_err(|e| format!("写入 {} 失败: {}", index_path.display(), e))?;
        }
    }
    Ok(())
}

fn write_file(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("创建目录 {} 失败: {}", parent.display(), e))?;
    }
    fs::write(path, content).map_err(|e| format!("写入 {} 失败: {}", path.display(), e))
}

fn copy_payload_to_www(out_dir: &Path, www: &Path) -> Result<(), String> {
    fs::create_dir_all(www).map_err(|e| format!("创建 {} 失败: {}", www.display(), e))?;
    for name in [
        "manifest.json",
        "index.html",
        "app.wasm",
        "hi_runtime.js",
        "hi_app_bridge.js",
    ] {
        let from = out_dir.join(name);
        if from.exists() {
            fs::copy(&from, www.join(name))
                .map_err(|e| format!("复制 {} 失败: {}", from.display(), e))?;
        }
    }
    Ok(())
}

fn generate_android(out_dir: &Path, name: &str, version: &str, id: &str) -> Result<PathBuf, String> {
    let proj = out_dir.join("android");
    write_file(&proj.join("README.md"), ANDROID_README)?;
    write_file(&proj.join("settings.gradle"), ANDROID_SETTINGS)?;
    write_file(&proj.join("build.gradle"), ANDROID_TOP_GRADLE)?;
    let app_gradle = ANDROID_APP_GRADLE
        .replace("__ANDROID_ID__", &format!("dev.hi.{}", pkg_component(id)))
        .replace("__APP_VERSION__", version);
    write_file(&proj.join("app/build.gradle"), &app_gradle)?;
    write_file(&proj.join("app/src/main/AndroidManifest.xml"), ANDROID_MANIFEST)?;
    let strings = ANDROID_STRINGS.replace("__APP_NAME_XML__", &xml_escape(name));
    write_file(&proj.join("app/src/main/res/values/strings.xml"), &strings)?;
    let java_dir = proj.join("app/src/main/java/dev/hi/app");
    write_file(&java_dir.join("MainActivity.java"), ANDROID_MAIN_ACTIVITY)?;
    write_file(&java_dir.join("NativeBridge.java"), ANDROID_NATIVE_BRIDGE)?;
    copy_payload_to_www(out_dir, &proj.join("app/src/main/assets/www"))?;
    Ok(proj)
}

fn generate_ios(out_dir: &Path, name: &str, version: &str, id: &str) -> Result<PathBuf, String> {
    let proj = out_dir.join("ios");
    write_file(&proj.join("README.md"), IOS_README)?;
    let app_dir = proj.join("HiApp");
    write_file(&app_dir.join("AppDelegate.swift"), IOS_APP_DELEGATE)?;
    write_file(&app_dir.join("ViewController.swift"), IOS_VIEW_CONTROLLER)?;
    write_file(&app_dir.join("SchemeHandler.swift"), IOS_SCHEME_HANDLER)?;
    write_file(&app_dir.join("NativeBridge.swift"), IOS_NATIVE_BRIDGE)?;
    let plist = IOS_INFO_PLIST
        .replace("__APP_NAME_XML__", &xml_escape(name))
        .replace("__APP_VERSION_XML__", &xml_escape(version));
    write_file(&app_dir.join("Info.plist"), &plist)?;
    let bundle_id = format!("dev.hi.{}", bundle_component(id));
    let pbx = IOS_PBXPROJ.replace("__BUNDLE_ID__", &bundle_id);
    write_file(&proj.join("HiApp.xcodeproj/project.pbxproj"), &pbx)?;
    copy_payload_to_www(out_dir, &app_dir.join("www"))?;
    Ok(proj)
}

/// 为已生成的 web 应用包追加 Android 或 iOS 宿主工程。
/// target 取 "android" / "ios"；返回宿主工程目录。
pub fn generate_mobile_project(
    target: &str,
    out_dir: &Path,
    name: &str,
    version: &str,
    id: &str,
) -> Result<PathBuf, String> {
    prepare_mobile_payload(out_dir)?;
    match target {
        "android" => generate_android(out_dir, name, version, id),
        "ios" => generate_ios(out_dir, name, version, id),
        other => Err(format!(
            "未知移动端目标 '{}'（可用: android / ios）",
            other
        )),
    }
}

/// 供测试/工具判断某目标是否为移动端宿主。
pub fn is_mobile_target(target: &str) -> bool {
    target == "android" || target == "ios"
}

// ---------------------------------------------------------------------------
// 交叉编译公共工具（0.1.12 / #16）：clang 目标三元组、NDK / iOS SDK 探测
// ---------------------------------------------------------------------------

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

/// iOS SDK 探测：HI_IOS_SDK，或 macOS 上 xcrun --sdk iphoneos --show-sdk-path。
pub fn detect_ios_sdk() -> Option<String> {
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

#[allow(dead_code)]
fn _keep_copy_dir_all() {
    let _ = copy_dir_all;
}
