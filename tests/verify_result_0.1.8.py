#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""0.2 #10 Result<T, E> / ? 错误传播 双端验证。

覆盖：
  1. int 载荷：ok/err、is_ok/is_err、unwrap_int/unwrap_err_str、? 赋值传播
  2. str 载荷 + int 错误：? 传播链与失败短路
  3. float / bool 载荷：unwrap_float（fbits/fval 位模式）/ unwrap_bool
  4. `?` 语句形式与条件分支返回
  5. 构造器类型推断：ok/err 的 int/float/str/bool 形态
  6. 多层错误传播与错误值保留
  7. free_result 句柄释放

判据：hi 与 hic 输出逐字一致且退出码 0。
"""
import argparse
import os
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

CASES = {}

CASES["r01_int_propagation"] = """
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
    r2 = div(10, 0)
    print(is_err(r2), unwrap_err_str(r2))
    print(unwrap_int(compute(20, 4)))
    print(unwrap_err_str(compute(20, 0)))
"""

CASES["r02_str_chain"] = """
def greet(name: str) -> Result<str, int>:
    if len(name) == 0:
        return err(400)
    return ok(concat("hi ", name))

def chain(name: str) -> Result<str, int>:
    g: str = greet(name)?
    return ok(concat(g, "!"))

def main():
    print(unwrap_str(chain("bob")))
    print(unwrap_err_int(chain("")))
    r = greet("ann")
    print(is_ok(r), unwrap_str(r))
"""

CASES["r03_float_bool"] = """
def half(x: int) -> Result<float, str>:
    if x < 0:
        return err("neg")
    return ok(x / 2.0)

def use_float(x: int) -> Result<float, str>:
    v: float = half(x)?
    return ok(v + 0.5)

def check(x: int) -> Result<bool, str>:
    if x == 0:
        return err("zero")
    return ok(true)

def use_bool(x: int) -> Result<int, str>:
    b: bool = check(x)?
    if b:
        return ok(1)
    return ok(0)

def main():
    r = half(9)
    print(is_ok(r), unwrap_float(r))
    e = half(-3)
    print(is_err(e), unwrap_err_str(e))
    print(unwrap_float(use_float(5)))
    print(unwrap_err_str(use_float(-1)))
    print(unwrap_int(use_bool(2)))
    print(unwrap_err_str(use_bool(0)))
"""

CASES["r04_statement_form"] = """
def is_even(x: int) -> Result<int, str>:
    if x % 2 == 0:
        return ok(x)
    return err(404)

def notify(x: int) -> Result<int, str>:
    is_even(x)?
    return ok(x * 10)

def main():
    print(unwrap_int(notify(4)))
    print(unwrap_err_int(notify(3)))
"""

CASES["r05_ctor_inference"] = """
def main():
    s = ok("payload")
    print(is_ok(s), unwrap_str(s))
    bb = ok(false)
    print(is_ok(bb), unwrap_bool(bb))
    ff = ok(1.25)
    print(unwrap_float(ff))
    ii = err(7)
    print(is_err(ii), unwrap_err_int(ii))
    ss = err("boom")
    print(is_err(ss), unwrap_err_str(ss))
"""

CASES["r06_deep_chain"] = """
def bottom(x: int) -> Result<int, str>:
    if x < 0:
        return err("negative")
    return ok(x + 1)

def mid(x: int) -> Result<int, str>:
    a: int = bottom(x)?
    return ok(a * 2)

def top(x: int) -> Result<int, str>:
    b: int = mid(x)?
    return ok(b + 3)

def main():
    print(unwrap_int(top(4)))
    print(unwrap_err_str(top(-1)))
    r = top(-9)
    print(is_ok(r), is_err(r), unwrap_err_str(r))
"""

CASES["r07_free_result"] = """
def make(n: int) -> Result<int, str>:
    if n == 0:
        return err("none")
    return ok(n * 3)

def main():
    r = make(7)
    print(unwrap_int(r))
    print(free_result(r))
    e = make(0)
    print(unwrap_err_str(e))
    print(free_result(e))
"""


def run(compiler, src, env, work):
    return subprocess.run([str(compiler), "run", str(src)], cwd=str(work), env=env,
                          capture_output=True, text=True, timeout=120)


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

    env = dict(os.environ, HI_STDLIB=str(ROOT / "stdlib"))
    ok = 0
    bad = []
    with tempfile.TemporaryDirectory(prefix="hiresult_") as td:
        work = Path(td)
        for name, code in CASES.items():
            src = work / f"{name}.hi"
            src.write_text(code, encoding="utf-8")
            r1 = run(hi, src, env, work)
            r2 = run(hic, src, env, work)
            same = (r1.returncode == r2.returncode == 0 and r1.stdout == r2.stdout)
            if same:
                ok += 1
                if a.verbose:
                    print(f"  [OK] {name}  ({len(r1.stdout.splitlines())} 行)")
            else:
                bad.append(name)
                print(f"  [DIFF] {name}")
                print(f"    hi  rc={r1.returncode} out={r1.stdout[:300]!r} err={r1.stderr[-300:]!r}")
                print(f"    hic rc={r2.returncode} out={r2.stdout[:300]!r} err={r2.stderr[-300:]!r}")

    print(f"[Result] {ok}/{len(CASES)} 双端逐字一致")
    if bad:
        print("  差异:", ", ".join(bad))
    return 0 if not bad else 1


if __name__ == "__main__":
    sys.exit(main())
