#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""0.2 第九步 #16 / 0.1.12：交叉编译（Android NDK / iOS）+ 移动端 APP 宿主工程验证。

覆盖（双端 hi / hic）：
  1. 版本输出与 VERSION.md 当前版本一致（0.1.12 引入的交叉编译能力）
  2. 原生交叉编译 `--target <triple> --emit-obj`：Android arm64 / armv7 产出 ELF 正确架构，
     iOS arm64 / 模拟器 x86_64 产出 Mach-O 正确架构
  3. NDK sysroot 探测（假 NDK 树 + HI_LINKER 记录参数）：-target 补 API 级别、--sysroot、
     -fuse-ld=lld、-lm；--sysroot 显式指定与 HI_ANDROID_API 覆盖
  4. iOS 无 SDK 时报清晰错误；提供假 SDK（--sysroot）时 -target 补 13.0、-isysroot
  5. `app build --target android`：Gradle 工程 / Manifest / Java 宿主 / assets/www 应用包、
     桥脚本注入顺序、XML 与占位符、Java 源码经 Android API 桩编译
  6. `app build --target ios`：Xcode 工程 / Swift 宿主 / Info.plist（plistlib 校验）/
     www 资源；hi 与 hic 生成的宿主源码一致
  7. hi_app_bridge.js 双平台分支（Node vm）：Android hiNative.call、iOS prompt 同步桥
  8. 非法目标与 web build --target 拒绝

用法: python3 tests/verify_cross_0.1.12.py [--hi bin/hi_v0.1.19] [--hic bin/hic_v0.1.19] [-v]
"""
import argparse
import json
import os
import plistlib
import shutil
import struct
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FIXTURE = ROOT / "tests" / "fixtures" / "cross_hello.hi"
APP_SRC = ROOT / "examples" / "app_notes.hi"
BRIDGE_JS = ROOT / "runtime" / "mobile" / "hi_app_bridge.js"

VERBOSE = False
RESULTS = []


def check(name, cond, detail=""):
    RESULTS.append((name, bool(cond), detail))
    mark = "OK " if cond else "FAIL"
    if VERBOSE or not cond:
        print(f"  [{mark}] {name}" + (f" — {detail}" if detail else ""))
    return bool(cond)


def run(cmd, env=None, cwd=None, timeout=120):
    e = os.environ.copy()
    for k in ("HI_TARGET", "HI_SYSROOT", "HI_NDK_SYSROOT", "HI_IOS_SDK",
              "HI_ANDROID_API", "HI_LINKER", "HI_LINK_FLAGS", "CC",
              "ANDROID_NDK_HOME", "ANDROID_NDK_ROOT", "ANDROID_HOME", "ANDROID_SDK_ROOT"):
        e.pop(k, None)
    e["HI_STDLIB"] = str(ROOT / "stdlib")
    if env:
        e.update(env)
    return subprocess.run([str(c) for c in cmd], cwd=str(cwd or ROOT), env=e,
                          stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                          text=True, timeout=timeout)


def obj_kind(path):
    data = Path(path).read_bytes()[:64]
    if len(data) < 32:
        return ("short", len(data))
    if data[:4] == b"\x7fELF":
        return ("elf", 64 if data[4] == 2 else 32, struct.unpack_from("<H", data, 18)[0])
    magic = struct.unpack_from("<I", data, 0)[0]
    if magic in (0xfeedfacf, 0xfeedface):
        cputype = struct.unpack_from("<I", data, 4)[0]
        return ("macho", 64 if magic == 0xfeedfacf else 32, cputype)
    return ("other", data[:4].hex())


def fake_linker(tmp):
    if os.name == "nt":
        # Windows 下无法直接执行 #!/bin/sh 脚本，改用 .cmd（Rust Command 支持 .cmd）
        script = tmp / "fake_linker.cmd"
        log = str(tmp / "args.log")
        script.write_text(
            "@echo off\r\n"
            "setlocal EnableDelayedExpansion\r\n"
            'set "OUT="\r\n'
            f'>>"{log}" echo(%*\r\n'
            ":loop\r\n"
            'if "%~1"=="" goto done\r\n'
            'if /I "%~1"=="-o" set "OUT=%~2"\r\n'
            "shift\r\n"
            "goto loop\r\n"
            ":done\r\n"
            'if defined OUT >"%OUT%" echo fake\r\n'
            "exit /b 0\r\n",
            encoding="utf-8",
        )
        return script
    script = tmp / "fake_linker.sh"
    script.write_text(
        "#!/bin/sh\n"
        f'echo "$@" >> "{tmp}/args.log"\n'
        'out=""; prev=""\n'
        'for a in "$@"; do if [ "$prev" = "-o" ]; then out="$a"; fi; prev="$a"; done\n'
        'echo fake > "$out"\n'
        "exit 0\n",
        encoding="utf-8",
    )
    script.chmod(0o755)
    return script


def main():
    global VERBOSE
    ap = argparse.ArgumentParser()
    ap.add_argument("--hi", default=str(ROOT / "bin" / ("hi_v0.1.19" + (".exe" if sys.platform == "win32" else ""))))
    ap.add_argument("--hic", default=str(ROOT / "bin" / ("hic_v0.1.19" + (".exe" if sys.platform == "win32" else ""))))
    ap.add_argument("-v", "--verbose", action="store_true")
    args = ap.parse_args()
    VERBOSE = args.verbose
    hi = Path(args.hi)
    hic = Path(args.hic)
    tmp = Path(tempfile.mkdtemp(prefix="hi_cross_"))

    try:
        # 1. 版本
        v1 = run([hi, "--version"]).stdout.strip()
        v2 = run([hic, "--version"]).stdout.strip()
        import re
        ver_txt = (ROOT / "VERSION.md").read_text(encoding="utf-8")
        m = re.search(r"当前版本（(\d+\.\d+\.\d+)）", ver_txt)
        cur_ver = m.group(1) if m else "0.1.19"
        check(f"version/{cur_ver}", cur_ver in v1 and cur_ver in v2, f"{v1} | {v2}")

        # 2. 双端 --emit-obj 架构（Android ELF / iOS Mach-O）
        targets = [
            ("android-arm64", "aarch64-linux-android", ("elf", 64, 183)),
            ("android-armv7", "armv7a-linux-androideabi", ("elf", 32, 40)),
            ("ios-arm64", "arm64-apple-ios", ("macho", 64, 0x0100000C)),
            ("ios-sim-x64", "x86_64-apple-ios-simulator", ("macho", 64, 0x01000007)),
        ]
        for tag, triple, expect in targets:
            for who, exe in (("hi", hi), ("hic", hic)):
                out = tmp / f"{who}_{tag}.o"
                r = run([exe, "build", FIXTURE, "--target", triple, "--emit-obj", "-o", out])
                got = obj_kind(out) if out.exists() else None
                check(f"emit-obj/{who}/{tag}", r.returncode == 0 and got == expect,
                      f"rc={r.returncode} kind={got} expect={expect} out={r.stdout.strip()[-160:]}")

        # 3. NDK 探测 + 交叉链接参数（假 NDK 树 + 假链接器）
        ndk = tmp / "ndk"
        host_tag = {"nt": "windows-x86_64", "darwin": "darwin-x86_64"}.get(os.name, "linux-x86_64")
        sysroot = ndk / "toolchains" / "llvm" / "prebuilt" / host_tag / "sysroot"
        sysroot.mkdir(parents=True)
        fl = fake_linker(tmp)

        for who, exe in (("hi", hi), ("hic", hic)):
            logf = tmp / "args.log"
            if logf.exists():
                logf.unlink()
            out = tmp / f"{who}_android_link"
            r = run([exe, "build", FIXTURE, "--target", "aarch64-linux-android", "-o", out],
                    env={"ANDROID_NDK_HOME": str(ndk), "CC": str(fl)})
            argv = logf.read_text(encoding="utf-8") if logf.exists() else ""
            argv_cmp = argv.replace('"', "").replace("\\", "/")
            ok = (r.returncode == 0 and out.exists()
                  and "-target aarch64-linux-android24" in argv_cmp
                  and f"--sysroot={sysroot.as_posix()}" in argv_cmp
                  and "-fuse-ld=lld" in argv_cmp and "-lm" in argv_cmp)
            check(f"ndk-detect/{who}", ok, f"rc={r.returncode} args={argv.strip()} out={r.stdout.strip()[-120:]}")

        # 显式 --sysroot + HI_ANDROID_API 覆盖（hi）
        logf = tmp / "args.log"
        if logf.exists():
            logf.unlink()
        custom = tmp / "my_sysroot"
        custom.mkdir()
        r = run([hi, "build", FIXTURE, "--target", "aarch64-linux-android",
                 "--sysroot", custom, "--emit-obj", "-o", tmp / "explicit_api.o"],
                env={"HI_ANDROID_API": "29"})
        # emit-obj 不链接；改为链接检查显式 sysroot + API
        if logf.exists():
            logf.unlink()
        r = run([hi, "build", FIXTURE, "--target", "aarch64-linux-android",
                 "--sysroot", custom, "-o", tmp / "explicit_link"],
                env={"HI_ANDROID_API": "29", "CC": str(fl)})
        argv = logf.read_text(encoding="utf-8") if logf.exists() else ""
        argv_cmp = argv.replace('"', "").replace("\\", "/")
        check("ndk-sysroot-explicit/api",
              r.returncode == 0 and "-target aarch64-linux-android29" in argv_cmp
              and f"--sysroot={custom.as_posix()}" in argv_cmp,
              f"rc={r.returncode} args={argv.strip()}")

        # 4. iOS 无 SDK 报错 + 假 SDK 链接参数
        r = run([hi, "build", FIXTURE, "--target", "arm64-apple-ios", "-o", tmp / "ios_hi"])
        r2 = run([hic, "build", FIXTURE, "--target", "arm64-apple-ios", "-o", tmp / "ios_hic"])
        check("ios-no-sdk/error",
              r.returncode != 0 and r2.returncode != 0
              and "iOS 链接需要 macOS + Xcode SDK" in (r.stdout + r2.stdout),
              (r.stdout + r2.stdout).strip()[-160:])

        fake_sdk = tmp / "iPhoneOS.sdk"
        fake_sdk.mkdir()
        for who, exe in (("hi", hi), ("hic", hic)):
            logf = tmp / "args.log"
            if logf.exists():
                logf.unlink()
            out = tmp / f"{who}_ios_link"
            r = run([exe, "build", FIXTURE, "--target", "arm64-apple-ios",
                     "--sysroot", fake_sdk, "-o", out],
                    env={"CC": str(fl)})
            argv = logf.read_text(encoding="utf-8") if logf.exists() else ""
            argv_cmp = argv.replace('"', "").replace("\\", "/")
            ok = (r.returncode == 0 and out.exists()
                  and "-target arm64-apple-ios13.0" in argv_cmp
                  and f"-isysroot {fake_sdk.as_posix()}" in argv_cmp
                  and "-lm" in argv_cmp and "-pthread" in argv_cmp)
            check(f"ios-sdk-link/{who}", ok, f"rc={r.returncode} args={argv.strip()}")

        # 5. app build --target android（双端）
        and_dirs = {}
        for who, exe in (("hi", hi), ("hic", hic)):
            out = tmp / f"app_and_{who}"
            r = run([exe, "app", "build", APP_SRC, "--target", "android", "-o", out,
                     "--name", "Hi Notes", "--version", "1.2.3", "--id", "app_notes"])
            proj = out / "android"
            www = proj / "app" / "src" / "main" / "assets" / "www"
            needed = [
                proj / "settings.gradle", proj / "build.gradle", proj / "README.md",
                proj / "app" / "build.gradle", proj / "app" / "src" / "main" / "AndroidManifest.xml",
                proj / "app" / "src" / "main" / "res" / "values" / "strings.xml",
                proj / "app" / "src" / "main" / "java" / "dev" / "hi" / "app" / "MainActivity.java",
                proj / "app" / "src" / "main" / "java" / "dev" / "hi" / "app" / "NativeBridge.java",
                www / "index.html", www / "app.wasm", www / "hi_runtime.js",
                www / "hi_app_bridge.js", www / "manifest.json",
            ]
            r2 = run([exe, "app", "build", APP_SRC, "--target", "android", "-o", out,
                      "--name", "Hi Notes", "--version", "1.2.3", "--id", "app_notes"])  # idempotent?
            missing = [str(p.relative_to(out)) for p in needed if not p.exists()]
            gradle = (proj / "app" / "build.gradle").read_text(encoding="utf-8") if (proj / "app" / "build.gradle").exists() else ""
            xml_ok = True
            app_name = ""
            try:
                ET.parse(str(proj / "app" / "src" / "main" / "AndroidManifest.xml"))
                t = ET.parse(str(proj / "app" / "src" / "main" / "res" / "values" / "strings.xml"))
                for el in t.iter("string"):
                    if el.attrib.get("name") == "app_name":
                        app_name = el.text or ""
            except Exception:
                xml_ok = False
            html = (www / "index.html").read_text(encoding="utf-8") if (www / "index.html").exists() else ""
            ib = html.find("hi_app_bridge.js")
            ir = html.find("hi_runtime.js")
            mf = json.loads((www / "manifest.json").read_text(encoding="utf-8")) if (www / "manifest.json").exists() else {}
            wasm_ok = (www / "app.wasm").exists() and (www / "app.wasm").read_bytes()[:4] == b"\x00asm"
            ok = (r.returncode == 0 and not missing and xml_ok and app_name == "Hi Notes"
                  and "applicationId 'dev.hi.app_notes'" in gradle
                  and "versionName '1.2.3'" in gradle
                  and 0 <= ib < ir and wasm_ok and mf.get("id") == "app_notes"
                  and mf.get("permissions") == ["app", "store", "clipboard", "fs", "notify"])
            check(f"app-android/{who}", ok,
                  f"rc={r.returncode} missing={missing} xml={xml_ok} name={app_name!r} ib={ib} ir={ir}")
            and_dirs[who] = proj

        # hi / hic 宿主工程源码一致性（排除 www/app.wasm 等编译产物）
        if and_dirs.get("hi") and and_dirs.get("hic"):
            diffs = []
            for rel in [
                "settings.gradle", "build.gradle", "README.md", "app/build.gradle",
                "app/src/main/AndroidManifest.xml", "app/src/main/res/values/strings.xml",
                "app/src/main/java/dev/hi/app/MainActivity.java",
                "app/src/main/java/dev/hi/app/NativeBridge.java",
                "app/src/main/assets/www/index.html",
                "app/src/main/assets/www/hi_app_bridge.js",
                "app/src/main/assets/www/hi_runtime.js",
                "app/src/main/assets/www/manifest.json",
            ]:
                a = (and_dirs["hi"] / rel).read_text(encoding="utf-8")
                b = (and_dirs["hic"] / rel).read_text(encoding="utf-8")
                if a != b:
                    diffs.append(rel)
            check("app-android/hi-hic-identical", not diffs, f"diffs={diffs}")

        # Java 宿主源码用 Android API 桩 javac 编译
        javac = shutil.which("javac")
        if javac and and_dirs.get("hi"):
            stub_src = tmp / "jstub" / "src"
            stub_files = {
                "android/content/Context.java": """package android.content;
import java.io.File; import android.content.res.AssetManager;
public class Context { public static final String CLIPBOARD_SERVICE="clipboard"; public static final int MODE_PRIVATE=0;
 public AssetManager getAssets(){return null;} public File getFilesDir(){return null;}
 public SharedPreferences getSharedPreferences(String n,int m){return null;} public Object getSystemService(String n){return null;} }""",
                "android/content/res/AssetManager.java": """package android.content.res;
import java.io.*; public class AssetManager { public InputStream open(String n) throws IOException { return null; } }""",
                "android/content/SharedPreferences.java": """package android.content;
public interface SharedPreferences { String getString(String k,String d); Editor edit();
 interface Editor { Editor putString(String k,String v); Editor remove(String k); Editor clear(); boolean commit(); } }""",
                "android/content/ClipData.java": """package android.content;
public class ClipData { public static ClipData newPlainText(CharSequence a,CharSequence b){return null;}
 public int getItemCount(){return 0;} public Item getItemAt(int i){return null;}
 public static class Item { public CharSequence coerceToText(Context c){return null;} } }""",
                "android/content/ClipboardManager.java": """package android.content;
public class ClipboardManager { public boolean hasPrimaryClip(){return false;} public ClipData getPrimaryClip(){return null;} public void setPrimaryClip(ClipData d){} }""",
                "android/app/Activity.java": """package android.app;
import android.content.Context; import android.os.Bundle; import android.view.View;
public class Activity extends Context { protected void onCreate(Bundle b){} public void setContentView(View v){} public void onBackPressed(){} protected void onDestroy(){} }""",
                "android/view/View.java": "package android.view; public class View {}",
                "android/os/Bundle.java": "package android.os; public class Bundle {}",
                "android/net/Uri.java": "package android.net; public class Uri { public String getHost(){return null;} public String getPath(){return null;} }",
                "android/webkit/WebView.java": """package android.webkit; import android.content.Context; import android.view.View;
public class WebView extends View { public WebView(Context c){} public WebSettings getSettings(){return null;}
 public void addJavascriptInterface(Object o,String n){} public void setWebChromeClient(WebChromeClient c){}
 public void setWebViewClient(WebViewClient c){} public void loadUrl(String u){} public boolean canGoBack(){return false;}
 public void goBack(){} public void destroy(){} }""",
                "android/webkit/WebSettings.java": """package android.webkit;
public class WebSettings { public void setJavaScriptEnabled(boolean b){} public void setDomStorageEnabled(boolean b){}
 public void setAllowFileAccess(boolean b){} public void setAllowContentAccess(boolean b){}
 public void setMediaPlaybackRequiresUserGesture(boolean b){} }""",
                "android/webkit/WebChromeClient.java": "package android.webkit; public class WebChromeClient {}",
                "android/webkit/WebViewClient.java": "package android.webkit; public class WebViewClient { public WebResourceResponse shouldInterceptRequest(WebView v, WebResourceRequest r){return null;} }",
                "android/webkit/WebResourceRequest.java": "package android.webkit; import android.net.Uri; public class WebResourceRequest { public Uri getUrl(){return null;} }",
                "android/webkit/WebResourceResponse.java": """package android.webkit; import java.io.InputStream; import java.util.Map;
public class WebResourceResponse { public WebResourceResponse(String m,String e,int s,String r,Map<String,String> h,InputStream d){} }""",
                "android/webkit/JavascriptInterface.java": "package android.webkit; public @interface JavascriptInterface {}",
                "android/util/Log.java": "package android.util; public class Log { public static int i(String t,String m){return 0;} }",
                "org/json/JSONObject.java": """package org.json;
public class JSONObject { public JSONObject(){} public JSONObject(String s){} public JSONObject put(String k,Object v){return this;}
 public JSONObject put(String k,boolean v){return this;} public String optString(String k,String d){return d;}
 public boolean has(String k){return false;} public JSONArray optJSONArray(String k){return null;} public String toString(){return "{}";} }""",
                "org/json/JSONArray.java": "package org.json; public class JSONArray { public int length(){return 0;} public String optString(int i,String d){return d;} }",
            }
            jfiles = []
            for rel, text in stub_files.items():
                p = stub_src / rel
                p.parent.mkdir(parents=True, exist_ok=True)
                p.write_text(text, encoding="utf-8")
                jfiles.append(p)
            jdir = and_dirs["hi"] / "app" / "src" / "main" / "java" / "dev" / "hi" / "app"
            jfiles += [jdir / "MainActivity.java", jdir / "NativeBridge.java"]
            outd = tmp / "jstub" / "out"
            outd.mkdir(parents=True, exist_ok=True)
            r = subprocess.run([javac, "-d", str(outd)] + [str(p) for p in jfiles],
                               stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=60)
            check("app-android/javac-stub-compile", r.returncode == 0,
                  r.stdout.strip()[-300:])

        # 6. app build --target ios（双端）
        ios_dirs = {}
        for who, exe in (("hi", hi), ("hic", hic)):
            out = tmp / f"app_ios_{who}"
            r = run([exe, "app", "build", APP_SRC, "--target", "ios", "-o", out,
                     "--name", "Hi Notes", "--version", "1.2.3", "--id", "app_notes"])
            proj = out / "ios"
            www = proj / "HiApp" / "www"
            needed = [
                proj / "README.md",
                proj / "HiApp.xcodeproj" / "project.pbxproj",
                proj / "HiApp" / "AppDelegate.swift",
                proj / "HiApp" / "ViewController.swift",
                proj / "HiApp" / "SchemeHandler.swift",
                proj / "HiApp" / "NativeBridge.swift",
                proj / "HiApp" / "Info.plist",
                www / "index.html", www / "app.wasm", www / "hi_runtime.js",
                www / "hi_app_bridge.js", www / "manifest.json",
            ]
            missing = [str(p.relative_to(out)) for p in needed if not p.exists()]
            plist = {}
            try:
                plist = plistlib.loads((proj / "HiApp" / "Info.plist").read_bytes())
            except Exception:
                pass
            pbx = (proj / "HiApp.xcodeproj" / "project.pbxproj").read_text(encoding="utf-8") if (proj / "HiApp.xcodeproj" / "project.pbxproj").exists() else ""
            html = (www / "index.html").read_text(encoding="utf-8") if (www / "index.html").exists() else ""
            swift_ok = True
            for sf in ["AppDelegate.swift", "ViewController.swift", "SchemeHandler.swift", "NativeBridge.swift"]:
                t = (proj / "HiApp" / sf).read_text(encoding="utf-8")
                if t.count("{") != t.count("}"):
                    swift_ok = False
            ok = (r.returncode == 0 and not missing and plist.get("CFBundleDisplayName") == "Hi Notes"
                  and plist.get("CFBundleShortVersionString") == "1.2.3"
                  and "PRODUCT_BUNDLE_IDENTIFIER = dev.hi.app-notes;" in pbx
                  and pbx.count("{") == pbx.count("}")
                  and "hi_app_bridge.js" in html
                  and (www / "app.wasm").read_bytes()[:4] == b"\x00asm"
                  and swift_ok and "__APP_" not in plist.get("CFBundleName", ""))
            check(f"app-ios/{who}", ok,
                  f"rc={r.returncode} missing={missing} plist={plist.get('CFBundleDisplayName')!r} swift={swift_ok}")
            ios_dirs[who] = proj

        if ios_dirs.get("hi") and ios_dirs.get("hic"):
            diffs = []
            for rel in [
                "README.md", "HiApp.xcodeproj/project.pbxproj", "HiApp/AppDelegate.swift",
                "HiApp/ViewController.swift", "HiApp/SchemeHandler.swift", "HiApp/NativeBridge.swift",
                "HiApp/Info.plist", "HiApp/www/index.html", "HiApp/www/hi_app_bridge.js",
                "HiApp/www/hi_runtime.js", "HiApp/www/manifest.json",
            ]:
                a = (ios_dirs["hi"] / rel).read_text(encoding="utf-8")
                b = (ios_dirs["hic"] / rel).read_text(encoding="utf-8")
                if a != b:
                    diffs.append(rel)
            check("app-ios/hi-hic-identical", not diffs, f"diffs={diffs}")

        # 7. hi_app_bridge.js 双平台分支（Node vm）
        node = shutil.which("node")
        if node:
            js = (
                "const fs=require('fs'),vm=require('vm');"
                f"const src=fs.readFileSync({json.dumps(str(BRIDGE_JS))},'utf8');"
                "let c1={window:{},hiNative:{call:(n,a)=>JSON.stringify({ok:true,value:n+':'+a})}};"
                "vm.createContext(c1);vm.runInContext(src,c1);"
                "const a=c1.window.__HI_APP__;"
                "let seen='';let c2={window:{webkit:{messageHandlers:{hi:{}}},prompt:(s)=>{seen=s;return JSON.stringify({ok:true,value:'ios-ok'});}}};"
                "vm.createContext(c2);vm.runInContext(src,c2);"
                "const b=c2.window.__HI_APP__;"
                "console.log(JSON.stringify({a_plat:a.platform,a_shell:a.shell,a_call:a.call('store.set','k'),"
                "b_plat:b.platform,b_shell:b.shell,b_call:b.call('app.platform',''),prefix:seen.slice(0,13)}));"
            )
            r = subprocess.run([node, "-e", js], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=30)
            try:
                j = json.loads(r.stdout.strip().splitlines()[-1])
            except Exception:
                j = {}
            check("bridge-js/android-ios",
                  j.get("a_plat") == "android" and j.get("a_shell") == "android-webview"
                  and (j.get("a_call") or {}).get("value") == "store.set:k"
                  and j.get("b_plat") == "ios" and j.get("b_shell") == "ios-wkwebview"
                  and (j.get("b_call") or {}).get("value") == "ios-ok"
                  and j.get("prefix") == "__HI_NATIVE__",
                  f"out={r.stdout.strip()[-200:]}")
        else:
            check("bridge-js/android-ios", False, "node not found")

        # 8. 非法目标 / web build --target 拒绝
        r = run([hi, "app", "build", APP_SRC, "--target", "windows", "-o", tmp / "bad1"])
        r2 = run([hic, "web", "build", APP_SRC, "--target", "android", "-o", tmp / "bad2"])
        check("errors/invalid-target",
              r.returncode != 0 and r2.returncode != 0
              and "未知 app 目标" in r.stdout and "web build 不支持" in r2.stdout,
              f"hi={r.stdout.strip()[-100:]} hic={r2.stdout.strip()[-100:]}")

        # 附加：默认 web 目标不受影响（不生成 android/ios 目录，不注入桥脚本）
        out_web = tmp / "app_web"
        r = run([hic, "app", "build", APP_SRC, "-o", out_web])
        html = (out_web / "index.html").read_text(encoding="utf-8") if (out_web / "index.html").exists() else ""
        check("web-target-unchanged",
              r.returncode == 0 and not (out_web / "android").exists()
              and not (out_web / "ios").exists() and "hi_app_bridge.js" not in html
              and (out_web / "manifest.json").exists(),
              r.stdout.strip()[-120:])

    finally:
        shutil.rmtree(tmp, ignore_errors=True)

    passed = sum(1 for _, ok, _ in RESULTS if ok)
    total = len(RESULTS)
    print(f"[CROSS] {passed}/{total} 通过")
    if passed != total:
        for name, ok, detail in RESULTS:
            if not ok:
                print(f"  FAIL {name}: {detail}")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
