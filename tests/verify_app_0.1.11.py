#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""0.2 第八步 #15 / 0.1.11：APP 壳（WebView）+ 原生桥验证。

覆盖（双端 hi / hic）：
  1. `app build` 产物：manifest.json 字段、自定义同名 .html 模板、wasm 魔数与体积预算
  2. 原生桥全量方法（tests/fixtures/app_probe.hi）：app.info / platform / shell /
     permission、store、clipboard、fs 沙箱（读/写/存在/列表/路径穿越拒绝）、notify、
     log、未知方法报错；导出 Hi 函数仍可经 __ready.exports 调用
  3. 壳侧真实落盘：store.json / files/a/b.txt / clipboard.txt / notifications.log
  4. manifest 权限最小化（--permissions app）：store/clipboard/fs/notify 全部被拒绝
  5. 无壳降级：同一程序 `web build` 在普通静态页里打开，app_platform()=="web"、
     app_has_shell()==0、原生调用失败并给出「没有 APP 壳」错误
  6. examples/app_notes.hi 端到端：保存 / 导出 / 读取 / 复制 / 通知 / 刷新持久化 /
     壳重启后仍能读回 / 清空
  7. `hi app run <file.hi>`、`hic app run <app_dir>` 从命令行启动（--no-open），
     HTTP 入口注入 __HI_APP__ shim、原生端点 app.info 可用

用法: python3 tests/verify_app_0.1.11.py [--hi bin/hi_v0.1.18] [--hic bin/hic_v0.1.18] [-v]
"""
import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FIXTURES = ROOT / "tests" / "fixtures"
APP_SHELL = ROOT / "runtime" / "app" / "hi_app_shell.js"

PROBE_EXPECT_FULL = {
    "has_shell": "1",
    "platform": "desktop",
    "shell": "node-http",
    "perm_store": "1",
    "perm_camera": "0",
    "store_missing": "",
    "store_set": "1",
    "store_get": "v1",
    "store_remove": "1",
    "store_after_remove": "",
    "clip_set": "1",
    "clip_get": "clip-1",
    "file_write": "1",
    "file_exists": "1",
    "file_read": "hi-line2",
    "file_list": "b.txt",
    "file_exists_missing": "0",
    "trav_write": "0",
    "abs_read_len": "0",
    "unknown_len": "0",
    "notify": "1",
    "log": "1",
    "ready": "1",
}

PROBE_EXPECT_LIMITED = dict(
    PROBE_EXPECT_FULL,
    perm_store="0",
    store_set="0",
    store_get="",
    store_remove="0",
    clip_set="0",
    clip_get="",
    file_write="0",
    file_exists="0",
    file_read="",
    file_list="",
    notify="0",
)


def run(cmd, env, cwd=None, timeout=180):
    return subprocess.run([str(c) for c in cmd], cwd=str(cwd) if cwd else None, env=env,
                          capture_output=True, text=True, timeout=timeout)


def start_shell(app_dir, data_dir, extra=None, timeout=20):
    """启动 Node APP 壳，返回 (Popen, url)。"""
    cmd = ["node", str(APP_SHELL), str(app_dir), "--no-open", "--data-dir", str(data_dir)]
    if extra:
        cmd += list(extra)
    p = subprocess.Popen(cmd, cwd=str(ROOT), stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                         text=True, bufsize=1)
    url = None
    lines = []
    deadline = time.time() + timeout
    while time.time() < deadline:
        line = p.stdout.readline()
        if not line:
            break
        lines.append(line.rstrip())
        if line.startswith("HI_APP_URL="):
            url = line.strip().split("=", 1)[1]
            break
    if not url:
        stop_proc(p)
        raise RuntimeError("壳未输出 HI_APP_URL: " + " | ".join(lines[-5:]))
    return p, url


def stop_proc(p):
    if p and p.poll() is None:
        try:
            p.terminate()
        except Exception:
            pass
        try:
            p.wait(timeout=5)
        except Exception:
            p.kill()
            try:
                p.wait(timeout=3)
            except Exception:
                pass


def with_browser(url, fn):
    """打开页面，等 __ready/__err，把 page 交给 fn(pg, boot_err)；自动收集 pageerror/console.error。"""
    from playwright.sync_api import sync_playwright
    with sync_playwright() as pw:
        b = pw.chromium.launch()
        pg = b.new_page()
        errs = []
        pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.on("console", lambda m: errs.append("console:" + m.text) if m.type == "error" else None)
        try:
            pg.goto(url)
            pg.wait_for_function("window.__ready || window.__err", timeout=15000)
            boot_err = pg.evaluate("window.__err")
            res = fn(pg, boot_err)
        finally:
            b.close()
    res = dict(res or {})
    res["errs"] = errs
    return res


def parse_log(lines):
    d = {}
    for ln in lines or []:
        if "=" in ln:
            k, v = ln.split("=", 1)
            d[k] = v
    return d


def check_app_artifacts(d: Path, expect_html=None, expect_manifest=None):
    names = ["manifest.json", "app.wasm", "hi_runtime.js", "index.html"]
    missing = [n for n in names if not (d / n).is_file()]
    if missing:
        return False, f"缺少产物: {missing}"
    if (d / "app.wasm").read_bytes()[:4] != b"\x00asm":
        return False, "app.wasm 魔数不是 \\0asm"
    try:
        mf = json.loads((d / "manifest.json").read_text(encoding="utf-8"))
    except Exception as e:
        return False, f"manifest.json 解析失败: {e}"
    for k in ("id", "name", "version", "entry", "wasm", "runtime", "permissions"):
        if k not in mf:
            return False, f"manifest.json 缺字段 {k}"
    if expect_manifest:
        for k, v in expect_manifest.items():
            if mf.get(k) != v:
                return False, f"manifest.{k}={mf.get(k)!r} != {v!r}"
    html = (d / "index.html").read_text(encoding="utf-8")
    if "HiWeb.run" not in html or "app.wasm" not in html:
        return False, "index.html 未引用 HiWeb.run/app.wasm"
    if expect_html is not None and html != expect_html:
        return False, "index.html 未使用自定义同名 .html 模板"
    if (d / "app.wasm").stat().st_size > 200 * 1024:
        return False, f"wasm 过大: {(d / 'app.wasm').stat().st_size}"
    return True, ""


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--hi", default=str(ROOT / "bin" / ("hi_v0.1.18" + (".exe" if sys.platform == "win32" else ""))))
    ap.add_argument("--hic", default=str(ROOT / "bin" / ("hic_v0.1.18" + (".exe" if sys.platform == "win32" else ""))))
    ap.add_argument("-v", "--verbose", action="store_true")
    a = ap.parse_args()

    hi, hic = Path(a.hi).resolve(), Path(a.hic).resolve()
    for p in (hi, hic):
        if not p.exists():
            print(f"[错误] 编译器不存在: {p}")
            return 2
    node = os.environ.get("NODE") or shutil.which("node")
    if not node:
        print("[错误] 未找到 node（APP 壳需要 Node.js）")
        return 2
    try:
        import playwright  # noqa: F401
    except Exception as e:
        print(f"[错误] 缺少 playwright: {e}")
        return 2
    if not APP_SHELL.is_file():
        print(f"[错误] 缺少壳脚本: {APP_SHELL}")
        return 2

    env = dict(os.environ, HI_STDLIB=str(ROOT / "stdlib"))
    work = Path(tempfile.mkdtemp(prefix="hi_app_test_"))
    ok = 0
    total = 0
    bad = []

    def report(name, good, detail="", extra=""):
        nonlocal ok, total
        total += 1
        if good:
            ok += 1
            if a.verbose:
                print(f"  [OK] {name}" + (f"  ({extra})" if extra else ""))
        else:
            bad.append(name)
            print(f"  [FAIL] {name}: {detail}")

    probe_src = FIXTURES / "app_probe.hi"
    probe_html = (FIXTURES / "app_probe.html").read_text(encoding="utf-8")
    notes_src = ROOT / "examples" / "app_notes.hi"
    notes_html = (ROOT / "examples" / "app_notes.html").read_text(encoding="utf-8")

    try:
        # ---------- 1. app build 产物（双端） ----------
        probe_dirs = {}
        for tag, comp in (("hi", hi), ("hic", hic)):
            out = work / f"probe_{tag}"
            rb = run([comp, "app", "build", probe_src, "-o", out,
                      "--name", "Probe App", "--version", "2.0.0",
                      "--permissions", "app,store,clipboard,fs,notify"], env)
            if rb.returncode != 0:
                report(f"build/{tag}/artifacts", False, f"rc={rb.returncode} out={rb.stdout[-300:]!r} err={rb.stderr[-300:]!r}")
                continue
            good, msg = check_app_artifacts(out, expect_html=probe_html, expect_manifest={
                "id": "app_probe", "name": "Probe App", "version": "2.0.0",
                "entry": "index.html", "shell": "webview",
                "permissions": ["app", "store", "clipboard", "fs", "notify"],
            })
            report(f"build/{tag}/artifacts", good, msg,
                   extra=f"wasm={(out / 'app.wasm').stat().st_size} B")
            probe_dirs[tag] = out

        # ---------- 2. 原生桥全量（壳 + Chromium，双端） ----------
        probe_res = {}
        for tag in ("hi", "hic"):
            if tag not in probe_dirs:
                continue
            out, ddir = probe_dirs[tag], work / f"probe_data_{tag}"
            try:
                p, url = start_shell(out, ddir)

                def fn(pg, boot_err, tag=tag):
                    log = pg.evaluate("window.__log")
                    ping = pg.evaluate(
                        "() => { const r = window.__ready; if (!r) return null;"
                        " return r.readString(r.exports.bridge_ping(r.allocString('ab'))); }")
                    return {"err": boot_err, "log": log, "ping": ping}
                res = with_browser(url, fn)
                stop_proc(p)
                logs = parse_log(res.get("log"))
                info = logs.get("info", "")
                good = (
                    res.get("err") is None
                    and res.get("errs") == []
                    and res.get("ping") == "pong:ab"
                    and all(logs.get(k) == v for k, v in PROBE_EXPECT_FULL.items())
                    and "name=Probe App" in info and "id=app_probe" in info
                    and "version=2.0.0" in info and "platform=desktop" in info
                    and "shell=node-http" in info and "permissions=app,store,clipboard,fs,notify" in info
                    and "非法路径" in logs.get("trav_err", "")
                    and "非法路径" in logs.get("abs_err", "")
                    and "未知原生方法" in logs.get("unknown_err", "")
                )
                diff = {k: (logs.get(k), v) for k, v in PROBE_EXPECT_FULL.items() if logs.get(k) != v}
                report(f"probe/{tag}/native", good,
                       f"err={res.get('err')!r} errs={res.get('errs')!r} ping={res.get('ping')!r} "
                       f"diff={diff} trav={logs.get('trav_err')!r} abs={logs.get('abs_err')!r} "
                       f"unknown={logs.get('unknown_err')!r} info={info!r}")
                probe_res[tag] = {k: v for k, v in res.items() if k != "errs"}
            except Exception as e:
                stop_proc(p)
                report(f"probe/{tag}/native", False, repr(e))

        if len(probe_res) == 2:
            report("probe/hi-hic-identical", probe_res["hi"] == probe_res["hic"],
                   f"hi={probe_res['hi']!r} hic={probe_res['hic']!r}")

        # ---------- 3. 壳侧真实落盘 ----------
        disk_ok = True
        disk_msg = ""
        for tag in ("hi", "hic"):
            ddir = work / f"probe_data_{tag}"
            try:
                store = json.loads((ddir / "store.json").read_text(encoding="utf-8"))
                f = (ddir / "files" / "a" / "b.txt").read_text(encoding="utf-8")
                clip = (ddir / "clipboard.txt").read_text(encoding="utf-8")
                notif = (ddir / "notifications.log").read_text(encoding="utf-8")
                if store != {}:
                    disk_ok, disk_msg = False, f"{tag} store.json={store!r}（k1 已被 remove，应为空对象）"
                if f != "hi-line2":
                    disk_ok, disk_msg = False, f"{tag} files/a/b.txt={f!r}"
                if not (ddir / "files" / "evil.txt").exists() and not (ddir / "evil.txt").exists():
                    pass
                else:
                    disk_ok, disk_msg = False, f"{tag} 路径穿越写入了沙箱外文件"
                if clip != "clip-1":
                    disk_ok, disk_msg = False, f"{tag} clipboard.txt={clip!r}"
                if "Ping" not in notif or "hello" not in notif:
                    disk_ok, disk_msg = False, f"{tag} notifications.log={notif!r}"
            except Exception as e:
                disk_ok, disk_msg = False, f"{tag}: {e!r}"
        report("shell/disk-files", disk_ok, disk_msg)

        # ---------- 4. 权限最小化（--permissions app） ----------
        for tag, comp in (("hi", hi), ("hic", hic)):
            out = work / f"limited_{tag}"
            rb = run([comp, "app", "build", probe_src, "-o", out,
                      "--name", "Limited", "--permissions", "app"], env)
            if rb.returncode != 0:
                report(f"limited/{tag}", False, f"build rc={rb.returncode}")
                continue
            ddir = work / f"limited_data_{tag}"
            p = None
            try:
                p, url = start_shell(out, ddir)
                res = with_browser(url, lambda pg, be: {"err": be, "log": pg.evaluate("window.__log")})
                stop_proc(p)
                logs = parse_log(res.get("log"))
                good = (
                    res.get("err") is None
                    and res.get("errs") == []
                    and all(logs.get(k) == v for k, v in PROBE_EXPECT_LIMITED.items())
                    and "权限不足" in logs.get("trav_err", "")
                    and "权限不足" in logs.get("abs_err", "")
                    and "未知原生方法" in logs.get("unknown_err", "")
                    and not (ddir / "store.json").exists()
                    and not (ddir / "files" / "a" / "b.txt").exists()
                    and not (ddir / "notifications.log").exists()
                )
                diff = {k: (logs.get(k), v) for k, v in PROBE_EXPECT_LIMITED.items() if logs.get(k) != v}
                report(f"limited/{tag}", good,
                       f"err={res.get('err')!r} errs={res.get('errs')!r} diff={diff} "
                       f"trav={logs.get('trav_err')!r} store={logs.get('store_set')!r}")
            except Exception as e:
                stop_proc(p)
                report(f"limited/{tag}", False, repr(e))

        # ---------- 5. 无壳降级（web build 产物在普通静态服务器打开） ----------
        from http.server import ThreadingHTTPServer, SimpleHTTPRequestHandler
        from functools import partial
        import threading

        class QuietHandler(SimpleHTTPRequestHandler):
            def log_message(self, *args):
                pass

        for tag, comp in (("hi", hi), ("hic", hic)):
            out = work / f"web_{tag}"
            rb = run([comp, "web", "build", probe_src, "-o", out], env)
            if rb.returncode != 0:
                report(f"noshell/{tag}", False, f"build rc={rb.returncode}: {rb.stderr[-200:]!r}")
                continue
            srv = ThreadingHTTPServer(("127.0.0.1", 0), partial(QuietHandler, directory=str(out)))
            th = threading.Thread(target=srv.serve_forever, daemon=True)
            th.start()
            try:
                url = f"http://127.0.0.1:{srv.server_address[1]}/index.html"
                res = with_browser(url, lambda pg, be: {"err": be, "log": pg.evaluate("window.__log")})
                logs = parse_log(res.get("log"))
                good = (
                    res.get("err") is None
                    and res.get("errs") == []
                    and logs.get("has_shell") == "0"
                    and logs.get("platform") == "web"
                    and logs.get("shell") == "none"
                    and logs.get("store_set") == "0"
                    and logs.get("file_write") == "0"
                    and logs.get("notify") == "0"
                    and logs.get("ready") == "1"
                    and "没有 APP 壳" in logs.get("trav_err", "")
                )
                report(f"noshell/{tag}", good,
                       f"err={res.get('err')!r} errs={res.get('errs')!r} logs={logs!r}")
            except Exception as e:
                report(f"noshell/{tag}", False, repr(e))
            finally:
                srv.shutdown()
                srv.server_close()

        # ---------- 6. examples/app_notes.hi 端到端（双端） ----------
        notes_res = {}
        for tag, comp in (("hi", hi), ("hic", hic)):
            out = work / f"notes_{tag}"
            rb = run([comp, "app", "build", notes_src, "-o", out,
                      "--name", "Hi Notes", "--version", "1.2.3"], env)
            if rb.returncode != 0:
                report(f"notes/{tag}", False, f"build rc={rb.returncode}: {rb.stderr[-200:]!r}")
                continue
            ok_art, msg_art = check_app_artifacts(out, expect_html=notes_html, expect_manifest={
                "id": "app_notes", "name": "Hi Notes", "version": "1.2.3",
            })
            if not ok_art:
                report(f"notes/{tag}", False, msg_art)
                continue
            ddir = work / f"notes_data_{tag}"
            p = None
            try:
                p, url = start_shell(out, ddir)

                def fn(pg, boot_err):
                    r = {"err": boot_err}
                    pg.fill("#note", "hello app 壳")
                    pg.click("#b-save")
                    pg.wait_for_timeout(120)
                    r["save_status"] = pg.inner_text("#status")
                    r["stored_len"] = pg.inner_text("#stored-len")
                    r["info"] = pg.inner_text("#info")
                    r["meta"] = pg.inner_text("#meta")
                    pg.click("#b-export")
                    pg.wait_for_timeout(120)
                    r["export_status"] = pg.inner_text("#status")
                    pg.fill("#note", "changed")
                    pg.click("#b-load")
                    pg.wait_for_timeout(120)
                    r["load_status"] = pg.inner_text("#status")
                    r["load_value"] = pg.input_value("#note")
                    pg.click("#b-copy")
                    pg.wait_for_timeout(120)
                    r["copy_status"] = pg.inner_text("#status")
                    pg.click("#b-notify")
                    pg.wait_for_timeout(120)
                    r["notify_status"] = pg.inner_text("#status")
                    pg.reload()
                    pg.wait_for_function("window.__ready || window.__err", timeout=15000)
                    pg.wait_for_timeout(120)
                    r["reload_value"] = pg.input_value("#note")
                    r["reload_len"] = pg.inner_text("#stored-len")
                    pg.click("#b-clear")
                    pg.wait_for_timeout(120)
                    r["clear_status"] = pg.inner_text("#status")
                    r["clear_value"] = pg.input_value("#note")
                    return r
                res = with_browser(url, fn)
                stop_proc(p)
                store_after = json.loads((ddir / "store.json").read_text(encoding="utf-8"))
                fpath = ddir / "files" / "notes" / "note.txt"
                clip = (ddir / "clipboard.txt").read_text(encoding="utf-8")
                notif = (ddir / "notifications.log").read_text(encoding="utf-8")
                good = (
                    res.get("err") is None
                    and res.get("errs") == []
                    and res["save_status"] == "已保存到 store（13 字符）"
                    and res["stored_len"] == "13"
                    and "name=Hi Notes" in res["info"] and "id=app_notes" in res["info"]
                    and "version=1.2.3" in res["info"] and "platform=desktop" in res["info"]
                    and "shell=node-http" in res["meta"] and "platform=desktop" in res["meta"]
                    and res["export_status"] == "已导出 notes/note.txt（存在=1）"
                    and res["load_status"] == "已从 notes/note.txt 读取 13 字符"
                    and res["load_value"] == "hello app 壳"
                    and res["copy_status"] == "剪贴板=hello app 壳"
                    and res["notify_status"] == "已发送通知"
                    and res["reload_value"] == "hello app 壳"
                    and res["reload_len"] == "13"
                    and res["clear_status"] == "已清空 store 与输入框"
                    and res["clear_value"] == ""
                    and "note" not in store_after
                    and fpath.read_text(encoding="utf-8") == "hello app 壳"
                    and clip == "hello app 壳"
                    and "Hi Notes" in notif and "笔记已保存" in notif
                )
                report(f"notes/{tag}", good, repr(res))
                notes_res[tag] = {k: v for k, v in res.items() if k != "errs"}
            except Exception as e:
                stop_proc(p)
                report(f"notes/{tag}", False, repr(e))

        if len(notes_res) == 2:
            report("notes/hi-hic-identical", notes_res["hi"] == notes_res["hic"],
                   f"hi={notes_res['hi']!r} hic={notes_res['hic']!r}")

        # ---------- 7. 壳重启后持久化（同一 data-dir） ----------
        ddir = work / "notes_data_hi"
        p = None
        try:
            def save_fn(pg, be):
                pg.fill("#note", "持久内容")
                pg.click("#b-save")
                pg.wait_for_timeout(180)
                return {"err": be, "status": pg.inner_text("#status")}

            def read_fn(pg, be):
                return {"err": be, "value": pg.input_value("#note"),
                        "len": pg.inner_text("#stored-len")}

            p, url = start_shell(work / "notes_hi", ddir)
            res1 = with_browser(url, save_fn)
            stop_proc(p)
            p = None
            p, url = start_shell(work / "notes_hi", ddir)
            res2 = with_browser(url, read_fn)
            stop_proc(p)
            p = None
            good = (
                res1.get("err") is None and res2.get("err") is None
                and res1.get("status") == "已保存到 store（12 字符）"
                and res2.get("value") == "持久内容" and res2.get("len") == "12"
            )
            report("shell/restart-persist", good, f"res1={res1!r} res2={res2!r}")
        except Exception as e:
            stop_proc(p)
            report("shell/restart-persist", False, repr(e))

        # ---------- 8. 命令行 app run（hi 传源文件 / hic 传已构建目录） ----------
        def app_run_case(cmd, expect_name):
            p = None
            try:
                p = subprocess.Popen([str(c) for c in cmd], cwd=str(ROOT), env=env,
                                     stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                     text=True, bufsize=1, start_new_session=True)
                url = None
                deadline = time.time() + 60
                lines = []
                while time.time() < deadline:
                    line = p.stdout.readline()
                    if not line:
                        break
                    lines.append(line.rstrip())
                    if line.startswith("HI_APP_URL="):
                        url = line.strip().split("=", 1)[1]
                        break
                if not url:
                    return False, "未拿到 HI_APP_URL: " + " | ".join(lines[-5:])
                with urllib.request.urlopen(url, timeout=10) as r:
                    html = r.read().decode("utf-8", "replace")
                shim = urllib.request.urlopen(url + "__hi_shell__.js", timeout=10).read().decode("utf-8")
                req = urllib.request.Request(
                    url + "__hi_native__/call",
                    data=json.dumps({"name": "app.info", "arg": ""}).encode("utf-8"),
                    headers={"Content-Type": "application/json"}, method="POST")
                with urllib.request.urlopen(req, timeout=10) as r:
                    body = json.loads(r.read().decode("utf-8"))
                good = (
                    "/__hi_shell__.js" in html and "__HI_APP__" in shim
                    and body.get("ok") is True and ("name=" + expect_name) in body.get("value", "")
                )
                return good, f"body={body!r}"
            except Exception as e:
                return False, repr(e)
            finally:
                if p:
                    try:
                        os.killpg(os.getpgid(p.pid), 15)
                    except Exception:
                        stop_proc(p)
                    try:
                        p.wait(timeout=5)
                    except Exception:
                        try:
                            os.killpg(os.getpgid(p.pid), 9)
                        except Exception:
                            pass

        good, msg = app_run_case(
            [hi, "app", "run", notes_src, "--no-open", "--data-dir", work / "run_data_hi"],
            "app_notes")
        report("app-run/hi-source", good, msg)
        good, msg = app_run_case(
            [hic, "app", "run", work / "notes_hic", "--no-open", "--data-dir", work / "run_data_hic"],
            "Hi Notes")
        report("app-run/hic-dir", good, msg)

    finally:
        shutil.rmtree(work, ignore_errors=True)

    print(f"[APP] {ok}/{total} 通过" + (f"，失败: {', '.join(bad)}" if bad else ""))
    return 0 if not bad else 1


if __name__ == "__main__":
    sys.exit(main())
