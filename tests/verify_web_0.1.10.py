#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""0.2 第七步 #14 / 0.1.10：Web 绑定层 + 前端组件框架验证。

覆盖（双端 hi / hic）：
  1. `web build` 产物四件套、自定义同名 .html 模板复制、wasm 魔数与体积预算
  2. Node 环境调用导出 Hi 函数（i64 返回值 / str 参数与返回值，经 allocString/readString）
  3. 无头 Chromium（Playwright）加载真实页面：DOM 查询/文本/HTML/属性/表单/
     样式/classList/节点操作、事件监听、事件委托、信号与组件重渲染、信号订阅、
     localStorage/sessionStorage、fetch、JS 互操作、模板工具、hash 路由、定时器
  4. 浏览器内调用导出 Hi 函数
  5. examples/web_todo.hi 端到端 Todo 应用（增删切换、路由过滤、localStorage 持久化）
  6. hi 与 hic 产物行为逐项一致

用法: python3 tests/verify_web_0.1.10.py [--hi bin/hi_v0.1.18] [--hic bin/hic_v0.1.18] [-v]
"""
import argparse
import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FIXTURES = ROOT / "tests" / "fixtures"

PURE_SRC = """def add(a: int, b: int) -> int:
    return a + b

def tag(s: str) -> str:
    return "[" + s + "]"

def main():
    print("pure-ok")
"""

EXPECTED_LOG = [
    "text=txt-&lt;&amp;&gt;",
    "attr=v",
    "attr0=",
    "has1=1",
    "toggle=0:0",
    "cls=",
    "style=rgb(1, 2, 3)",
    "count=2",
    "nth=B",
    "byid=txt-&lt;&amp;&gt;",
    "body=1",
    "value=v1",
    "checked=1",
    'listhtml=<u></u><b class="z">1</b><i></i>',
    "parent_ok=1",
    'removed=<b class="z">1</b><i></i>',
    "cleared=",
    "watch=w1",
    "local=lv",
    "session=sv",
    "local0=",
    "js=fn:abc",
    "jseval=3",
    "js0=z0",
    "esc=&lt;a &amp; &#39;c&#39;&gt;",
    'h=<div class="k">x</div>',
    'hc=<span class="cls">txt</span>',
    "htext=<p>a&lt;b</p>",
    "route0=/",
    "fetch=200:data-ok",
    "timer=ok",
    "route=/demo",
]


def run(cmd, env, cwd=None, timeout=180):
    return subprocess.run([str(c) for c in cmd], cwd=str(cwd) if cwd else None, env=env,
                          capture_output=True, text=True, timeout=timeout)


def free_port():
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    p = s.getsockname()[1]
    s.close()
    return p


def check_artifacts(d: Path, expect_html=None):
    names = ["app.wasm", "hi_runtime.js", "run.js", "index.html"]
    missing = [n for n in names if not (d / n).is_file()]
    if missing:
        return False, f"缺少产物: {missing}"
    if (d / "app.wasm").read_bytes()[:4] != b"\x00asm":
        return False, "app.wasm 魔数不是 \\0asm"
    rt = (d / "hi_runtime.js").read_text(encoding="utf-8")
    for sym in ("hi_wasm_write", "hi_web_query", "hi_web_signal_new", "hi_web_dispatch_i64"):
        if sym not in rt:
            return False, f"hi_runtime.js 缺少 {sym}"
    html = (d / "index.html").read_text(encoding="utf-8")
    if "HiWeb.run" not in html or "app.wasm" not in html:
        return False, "index.html 未引用 HiWeb.run/app.wasm"
    if expect_html is not None and html != expect_html:
        return False, "index.html 未使用自定义同名 .html 模板"
    return True, ""


def node_exports(dist: Path, env, node):
    script = r"""
const fs = require("fs");
const HiWeb = require(process.cwd() + "/hi_runtime.js");
let out = "";
HiWeb.run(new Uint8Array(fs.readFileSync("app.wasm")), {
  onWrite: function (s) { out += s; }
}).then(function (r) {
  const a = r.exports.add(2n, 3n);
  const t = r.readString(r.exports.tag(r.allocString("q")));
  console.log(JSON.stringify({ add: String(a), tag: t, out: out.trim() }));
}).catch(function (e) {
  console.error(String(e && e.stack || e));
  process.exit(1);
});
"""
    rr = run([node, "-e", script], env, cwd=dist, timeout=60)
    if rr.returncode != 0:
        return None, f"node rc={rr.returncode} err={rr.stderr[-300:]!r}"
    try:
        data = json.loads(rr.stdout.strip().splitlines()[-1])
    except Exception as e:
        return None, f"node 输出无法解析: {rr.stdout[-300:]!r} ({e})"
    return data, ""


def with_server(dist: Path, fn):
    port = free_port()
    srv = subprocess.Popen([sys.executable, "-m", "http.server", str(port), "--directory", str(dist)],
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        time.sleep(0.5)
        return fn(port)
    finally:
        srv.terminate()
        try:
            srv.wait(timeout=5)
        except Exception:
            srv.kill()


def app_browser_result(dist: Path, verbose=False):
    from playwright.sync_api import sync_playwright

    def run_page(port):
        with sync_playwright() as p:
            b = p.chromium.launch()
            pg = b.new_page()
            errs = []
            pg.on("pageerror", lambda e: errs.append(str(e)))
            pg.goto(f"http://127.0.0.1:{port}/index.html")
            pg.wait_for_function("window.__ready === true || !!window.__err", timeout=15000)
            boot_err = pg.evaluate("window.__err")
            if boot_err:
                b.close()
                raise RuntimeError("启动失败: " + str(boot_err))
            pg.click("#btn")
            pg.wait_for_timeout(100)
            host = pg.text_content("#host")
            pg.click("#host2 button.del")
            pg.wait_for_timeout(100)
            pg.click("#host2 button.del")
            pg.wait_for_timeout(200)
            host2 = pg.text_content("#host2 .cnt")
            pg.evaluate("location.hash = '#/demo'")
            pg.wait_for_function(
                "window.__log.indexOf('timer=ok') >= 0 && "
                "window.__log.indexOf('fetch=200:data-ok') >= 0 && "
                "window.__log.indexOf('route=/demo') >= 0",
                timeout=10000)
            log = pg.evaluate("window.__log")
            exp = pg.evaluate(
                """() => {
                  const r = window.__r;
                  if (!r) return null;
                  return {
                    add_type: typeof r.exports.add,
                    add: String(r.exports.add(2n, 3n)),
                    tag: r.readString(r.exports.tag(r.allocString("q")))
                  };
                }"""
            )
            b.close()
            return {"errs": errs, "host": host, "host2": host2, "log": log, "exp": exp}

    return with_server(dist, run_page)


def todo_browser_result(dist: Path):
    from playwright.sync_api import sync_playwright

    def run_page(port):
        with sync_playwright() as p:
            b = p.chromium.launch()
            pg = b.new_page()
            errs = []
            pg.on("pageerror", lambda e: errs.append(str(e)))
            pg.goto(f"http://127.0.0.1:{port}/index.html")
            pg.wait_for_function("window.__ready || !!window.__err", timeout=15000)
            boot_err = pg.evaluate("window.__err")
            if boot_err:
                b.close()
                raise RuntimeError("启动失败: " + str(boot_err))

            pg.fill("#new", "写文档")
            pg.click("#add")
            pg.wait_for_timeout(120)
            pg.fill("#new", "写测试")
            pg.click("#add")
            pg.wait_for_timeout(120)
            items1 = pg.eval_on_selector_all("#app li .txt", "els => els.map(e => e.textContent)")
            sum1 = pg.text_content("#app .summary")
            pg.click("#app li:nth-child(1) button.toggle")
            pg.wait_for_timeout(120)
            done1 = pg.eval_on_selector_all("#app li", "els => els.map(e => e.className)")
            pg.click("#app a[href='#/active']")
            pg.wait_for_timeout(200)
            act = pg.eval_on_selector_all("#app li .txt", "els => els.map(e => e.textContent)")
            pg.click("#app a[href='#/done']")
            pg.wait_for_timeout(200)
            don = pg.eval_on_selector_all("#app li .txt", "els => els.map(e => e.textContent)")
            pg.reload()
            pg.wait_for_function("window.__ready || !!window.__err", timeout=15000)
            pg.wait_for_timeout(150)
            after = pg.eval_on_selector_all("#app li .txt", "els => els.map(e => e.textContent)")
            pg.click("#app a[href='#/all']")
            pg.wait_for_timeout(200)
            pg.click("#app li:nth-child(1) button.del")
            pg.wait_for_timeout(200)
            left = pg.eval_on_selector_all("#app li .txt", "els => els.map(e => e.textContent)")
            b.close()
            return {"errs": errs, "items1": items1, "sum1": sum1, "done1": done1,
                    "act": act, "don": don, "after": after, "left": left}

    return with_server(dist, run_page)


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
        print("[错误] 未找到 node（Web 运行验证需要 Node.js）")
        return 2
    try:
        import playwright  # noqa: F401
    except Exception:
        print("[错误] 未安装 playwright（浏览器验证需要 python3 -m pip install playwright 及 Chromium）")
        return 2

    env = dict(os.environ, HI_STDLIB=str(ROOT / "stdlib"))
    total = 0
    ok = 0
    bad = []

    def report(label, passed, detail="", extra=""):
        nonlocal total, ok
        total += 1
        if passed:
            ok += 1
            if a.verbose:
                print(f"  [OK] {label}{(' ' + extra) if extra else ''}")
        else:
            bad.append(label)
            print(f"  [FAIL] {label}: {detail}")

    with tempfile.TemporaryDirectory(prefix="hiweb_") as td:
        work = Path(td)

        # ---------- 1/2. 纯计算 + 导出函数（Node） ----------
        pure_src = work / "pure.hi"
        pure_src.write_text(PURE_SRC, encoding="utf-8")
        pure_dist = {}
        for tag, comp in (("hi", hi), ("hic", hic)):
            out = work / f"pure_{tag}"
            rb = run([comp, "web", "build", pure_src, "-o", out], env)
            if rb.returncode != 0:
                report(f"pure/{tag}/build", False, f"rc={rb.returncode} err={rb.stderr[-300:]!r}")
                continue
            art_ok, art_msg = check_artifacts(out)
            report(f"pure/{tag}/artifacts", art_ok, art_msg)
            data, msg = node_exports(out, env, node)
            good = data is not None and data.get("add") == "5" and data.get("tag") == "[q]" and data.get("out") == "pure-ok"
            report(f"pure/{tag}/node-exports", good, msg or f"got={data!r}")
            pure_dist[tag] = data
        if len(pure_dist) == 2:
            report("pure/hi-hic-identical", pure_dist["hi"] == pure_dist["hic"],
                   f"hi={pure_dist['hi']!r} hic={pure_dist['hic']!r}")

        # ---------- 3/4/5. 综合 DOM/事件/信号/存储/fetch/路由/JS 互操作（Chromium） ----------
        fixture_html = (FIXTURES / "web_app.html").read_text(encoding="utf-8")
        app_res = {}
        for tag, comp in (("hi", hi), ("hic", hic)):
            out = work / f"app_{tag}"
            rb = run([comp, "web", "build", FIXTURES / "web_app.hi", "-o", out], env)
            if rb.returncode != 0:
                report(f"app/{tag}/build", False, f"rc={rb.returncode} err={rb.stderr[-300:]!r}")
                continue
            art_ok, art_msg = check_artifacts(out, expect_html=fixture_html)
            report(f"app/{tag}/artifacts", art_ok, art_msg)
            (out / "data.txt").write_text("data-ok", encoding="utf-8")
            try:
                res = app_browser_result(out)
            except Exception as e:
                report(f"app/{tag}/browser", False, repr(e))
                continue
            good = (
                res["errs"] == []
                and res["host"] == "clicks=1"
                and res["host2"] == "2"
                # timer 与 fetch 的完成先后是异步竞态（Windows 上 timer 常先到），按集合比较
                and sorted(res["log"]) == sorted(EXPECTED_LOG)
                and res["exp"] == {"add_type": "function", "add": "5", "tag": "[q]"}
                and (out / "app.wasm").stat().st_size < 200 * 1024
            )
            detail = ""
            if not good:
                detail = (f"errs={res['errs']!r} host={res['host']!r} host2={res['host2']!r} "
                          f"exp={res['exp']!r} log_diff={[x for x in EXPECTED_LOG if x not in res['log']]} "
                          f"extra={[x for x in res['log'] if x not in EXPECTED_LOG]} size={(out / 'app.wasm').stat().st_size}")
            report(f"app/{tag}/browser", good, detail,
                   extra=f"wasm={(out / 'app.wasm').stat().st_size} B")
            app_res[tag] = dict(res, log=sorted(res["log"]))
        if len(app_res) == 2:
            report("app/hi-hic-identical", app_res["hi"] == app_res["hic"],
                   f"hi={app_res['hi']!r} hic={app_res['hic']!r}")

        # ---------- 6. 示例 Todo 应用端到端 ----------
        todo_src = ROOT / "examples" / "web_todo.hi"
        todo_html = (ROOT / "examples" / "web_todo.html").read_text(encoding="utf-8")
        todo_res = {}
        for tag, comp in (("hi", hi), ("hic", hic)):
            out = work / f"todo_{tag}"
            rb = run([comp, "web", "build", todo_src, "-o", out], env)
            if rb.returncode != 0:
                report(f"todo/{tag}/build", False, f"rc={rb.returncode} err={rb.stderr[-300:]!r}")
                continue
            art_ok, art_msg = check_artifacts(out, expect_html=todo_html)
            report(f"todo/{tag}/artifacts", art_ok, art_msg)
            try:
                res = todo_browser_result(out)
            except Exception as e:
                report(f"todo/{tag}/browser", False, repr(e))
                continue
            good = (
                res["errs"] == []
                and res["items1"] == ["写文档", "写测试"]
                and res["sum1"] == "剩余 2 项 / 共 2 项（当前视图：all）"
                and res["done1"] == ["item done", "item"]
                and res["act"] == ["写测试"]
                and res["don"] == ["写文档"]
                and res["after"] == ["写文档"]
                and res["left"] == ["写测试"]
                and (out / "app.wasm").stat().st_size < 200 * 1024
            )
            report(f"todo/{tag}/browser", good, "" if good else repr(res),
                   extra=f"wasm={(out / 'app.wasm').stat().st_size} B")
            todo_res[tag] = res
        if len(todo_res) == 2:
            report("todo/hi-hic-identical", todo_res["hi"] == todo_res["hic"],
                   f"hi={todo_res['hi']!r} hic={todo_res['hic']!r}")

    print(f"[Web] {ok}/{total} 通过" + (f"，失败: {', '.join(bad)}" if bad else ""))
    return 0 if not bad else 1


if __name__ == "__main__":
    sys.exit(main())
