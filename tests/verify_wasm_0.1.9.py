#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""0.2 第六步 #13 / 0.1.9：WASM 目标 + hi/hic web build 双端验证。

覆盖：
  1. 双端 native 运行基线（hi 与 hic 输出逐字一致）
  2. `hi web build` / `hic web build` 产物齐全：app.wasm / hi_runtime.js / run.js / index.html
  3. wasm 魔数、Node 直接运行 run.js 输出与 native 逐字一致
  4. 多种语言特性在 wasm32 上的行为：算术/递归、float/bool、字符串、列表、
     闭包、Result、dict/strbuf
  5. `hi web run` / `hic web run` 端到端输出一致
  6. 不支持的特性（net_listen）给出明确的中文错误提示
  7. 产物体积预算（纯计算示例 wasm < 200 KB）

用法: python3 tests/verify_wasm_0.1.9.py [--hi bin/hi_v0.1.19] [--hic bin/hic_v0.1.19] [-v]
"""
import argparse
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

CASES = {}

CASES["w01_arith"] = """
def fib(n: int) -> int:
    if n < 2:
        return n
    return fib(n - 1) + fib(n - 2)

def main():
    print("fib:", fib(15))
    print("float:", 3.5, 1.0 / 3.0, 2.25 * 2.0)
    print("bool:", true, false, 3 < 5)
    print("mix:", 6 * 7, 17 / 5, 17 % 5, -3 + 10)
"""

CASES["w02_strings"] = """
def main():
    s = "hello world"
    t = s + "!"
    print(t, len(t))
    print("abc" < "abd", "abc" == "abc")
    print("n=" + i2s(12345))
    out = ""
    i = 1
    while i <= 5:
        out = out + i2s(i * i) + ","
        i = i + 1
    print(out)
"""

CASES["w03_arrays"] = """
def main():
    xs = [3, 1, 4, 1, 5, 9, 2, 6]
    m = 0
    total = 0
    for x in xs:
        if x > m:
            m = x
        total = total + x
    print("max:", m, "sum:", total)
    ys = [0, 0, 0, 0]
    i = 0
    while i < 4:
        ys[i] = i * i
        i = i + 1
    print(ys[0], ys[1], ys[2], ys[3])
"""

CASES["w04_closure"] = """
def apply(f: fn(int) -> int, x: int) -> int:
    return f(x)

def main():
    k = 10
    f = fn(x: int) -> int: x + k
    print(apply(f, 5))
    g = fn(x: int) -> int: x * 2
    print(apply(g, 21))
"""

CASES["w05_result"] = """
def div(a: int, b: int) -> Result<int, str>:
    if b == 0:
        return err("divide by zero")
    return ok(a / b)

def compute(a: int, b: int) -> Result<int, str>:
    q: int = div(a, b)?
    return ok(q + 1)

def main():
    r = div(10, 2)
    print(is_ok(r), unwrap_int(r))
    print(is_err(div(1, 0)), unwrap_err_str(div(1, 0)))
    print(unwrap_int(compute(20, 4)))
    print(unwrap_err_str(compute(20, 0)))
"""

CASES["w06_dict_strbuf"] = """
def main():
    d: dict = dict_new(8)
    d = dict_put(d, "a", "1")
    d = dict_put(d, "b", "2")
    d = dict_put(d, "a", "3")
    print(dict_get(d, "a"), dict_get(d, "b"), dict_get(d, "zz"), dict_len(d), dict_has(d, "b"))
    d = dict_del(d, "b")
    print(dict_len(d), dict_has(d, "b"))
    dict_free(d)
    sb = strbuf_new(4)
    sb = strbuf_append(sb, "hello")
    sb = strbuf_append(sb, "-")
    sb = strbuf_append(sb, "wasm")
    print(strbuf_len(sb), strbuf_str(sb))
    strbuf_free(sb)
"""

UNSUPPORTED = """
def main():
    fd = net_listen(19999)
    print(fd)
"""


def run(cmd, env, cwd=None, timeout=180):
    return subprocess.run([str(c) for c in cmd], cwd=str(cwd) if cwd else None, env=env,
                          capture_output=True, text=True, timeout=timeout)


def check_artifacts(d: Path):
    names = ["app.wasm", "hi_runtime.js", "run.js", "index.html"]
    missing = [n for n in names if not (d / n).is_file()]
    if missing:
        return False, f"缺少产物: {missing}"
    if (d / "app.wasm").read_bytes()[:4] != b"\x00asm":
        return False, "app.wasm 魔数不是 \\0asm"
    rt = (d / "hi_runtime.js").read_text(encoding="utf-8")
    if "hi_wasm_write" not in rt or "hi_main" not in rt:
        return False, "hi_runtime.js 内容不完整"
    html = (d / "index.html").read_text(encoding="utf-8")
    if "HiWeb.run" not in html or "app.wasm" not in html:
        return False, "index.html 未引用 HiWeb.run/app.wasm"
    return True, ""


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--hi", default=str(ROOT / "bin" / ("hi_v0.1.19" + (".exe" if sys.platform == "win32" else ""))))
    ap.add_argument("--hic", default=str(ROOT / "bin" / ("hic_v0.1.19" + (".exe" if sys.platform == "win32" else ""))))
    ap.add_argument("-v", "--verbose", action="store_true")
    a = ap.parse_args()

    hi, hic = Path(a.hi).resolve(), Path(a.hic).resolve()
    for p in (hi, hic):
        if not p.exists():
            print(f"[错误] 编译器不存在: {p}")
            return 2
    node = os.environ.get("NODE") or shutil.which("node")
    if not node:
        print("[错误] 未找到 node（WASM 运行验证需要 Node.js）")
        return 2

    env = dict(os.environ, HI_STDLIB=str(ROOT / "stdlib"))
    total = 0
    ok = 0
    bad = []

    with tempfile.TemporaryDirectory(prefix="hiwasm_") as td:
        work = Path(td)
        for name, code in CASES.items():
            src = work / f"{name}.hi"
            src.write_text(code, encoding="utf-8")
            # 1) native 基线（双端逐字一致）
            rn_hi = run([hi, "run", src], env)
            rn_hic = run([hic, "run", src], env)
            base_ok = (rn_hi.returncode == 0 and rn_hic.returncode == 0
                       and rn_hi.stdout == rn_hic.stdout and rn_hi.stdout != "")
            # 2) hi / hic web build + node 运行
            for tag, comp in (("hi", hi), ("hic", hic)):
                total += 1
                outdir = work / f"{name}_{tag}_dist"
                rb = run([comp, "web", "build", src, "-o", outdir], env)
                detail = ""
                passed = False
                if rb.returncode != 0:
                    detail = f"build rc={rb.returncode} err={rb.stderr[-300:]!r}"
                else:
                    art_ok, art_msg = check_artifacts(outdir)
                    if not art_ok:
                        detail = art_msg
                    else:
                        rr = run([node, "run.js"], env, cwd=outdir)
                        if rr.returncode != 0:
                            detail = f"node rc={rr.returncode} err={rr.stderr[-300:]!r}"
                        elif not base_ok:
                            detail = f"native 基线不一致 hi={rn_hi.stdout[:120]!r} hic={rn_hic.stdout[:120]!r}"
                        elif rr.stdout != rn_hi.stdout:
                            detail = f"wasm 输出不一致 wasm={rr.stdout[:120]!r} native={rn_hi.stdout[:120]!r}"
                        else:
                            passed = True
                if passed:
                    ok += 1
                    if a.verbose:
                        print(f"  [OK] {name} ({tag})  {len(rn_hi.stdout.splitlines())} 行 wasm={(outdir / 'app.wasm').stat().st_size} B")
                else:
                    bad.append(f"{name}/{tag}")
                    print(f"  [FAIL] {name} ({tag}): {detail}")

            # 3) 体积预算与胶水一致性（每个用例的 hi 产物）
            hi_out = work / f"{name}_hi_dist"
            hic_out = work / f"{name}_hic_dist"
            total += 1
            if hi_out.is_dir() and hic_out.is_dir():
                same_js = all((hi_out / f).read_text(encoding="utf-8")
                              == (hic_out / f).read_text(encoding="utf-8")
                              for f in ("hi_runtime.js", "run.js", "index.html"))
                size = (hi_out / "app.wasm").stat().st_size
                if same_js and size < 200 * 1024:
                    ok += 1
                    if a.verbose:
                        print(f"  [OK] {name} 产物一致性/体积 ({size} B)")
                else:
                    bad.append(f"{name}/artifacts")
                    print(f"  [FAIL] {name} artifacts: same_js={same_js} size={size}")
            else:
                bad.append(f"{name}/artifacts")
                print(f"  [FAIL] {name} artifacts: 缺少构建目录")

        # 4) web run 端到端（hi / hic）
        src = work / "w01_arith.hi"
        rn = run([hi, "run", src], env)
        for tag, comp in (("hi", hi), ("hic", hic)):
            total += 1
            rr = run([comp, "web", "run", src], env)
            if rr.returncode == 0 and rr.stdout == rn.stdout:
                ok += 1
                if a.verbose:
                    print(f"  [OK] web run ({tag})")
            else:
                bad.append(f"web_run/{tag}")
                print(f"  [FAIL] web run ({tag}) rc={rr.returncode} out={rr.stdout[:120]!r} err={rr.stderr[-200:]!r}")

        # 5) 不支持特性错误提示（hi / hic）
        us = work / "unsupported.hi"
        us.write_text(UNSUPPORTED, encoding="utf-8")
        for tag, comp in (("hi", hi), ("hic", hic)):
            total += 1
            rr = run([comp, "web", "run", us], env)
            combined = (rr.stdout or "") + (rr.stderr or "")
            if rr.returncode != 0 and "不支持" in combined:
                ok += 1
                if a.verbose:
                    print(f"  [OK] 不支持特性提示 ({tag})")
            else:
                bad.append(f"unsupported/{tag}")
                print(f"  [FAIL] 不支持特性提示 ({tag}) rc={rr.returncode} out={combined[:200]!r}")

    print(f"[WASM] {ok}/{total} 双端通过")
    if bad:
        print("  失败项:", ", ".join(bad))
    return 0 if not bad else 1


if __name__ == "__main__":
    sys.exit(main())
