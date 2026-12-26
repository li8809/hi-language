#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""0.2 #9 闭包 / 一等函数 / 间接调用 双端验证。

覆盖：
  1. 函数值赋值与调用、命名函数传参（thunk）
  2. lambda 单行 / 缩进块、工厂函数返回闭包
  3. 捕获快照（按值捕获，外层后续修改不影响闭包）
  4. float / bool / str 类型经统一 ABI 打包/解包
  5. struct 字段持有函数值、嵌套 lambda、闭包返回闭包
  6. 单行/块体 void lambda、while 循环中的闭包调用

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

CASES["c01_fn_values"] = """
def add(a: int, b: int) -> int:
    return a + b

def apply(g: fn(int, int) -> int) -> int:
    return g(10, 20)

def main():
    f: fn(int, int) -> int = add
    print(f(2, 3))
    print(apply(add))
    print(apply(f))
"""

CASES["c02_lambda_factory"] = """
def make_adder(n: int) -> fn(int) -> int:
    return fn(x: int) -> int: x + n

def apply(g: fn(int) -> int, x: int) -> int:
    return g(x)

def main():
    add5 = make_adder(5)
    print(add5(10))
    print(apply(add5, 7))
    dbl = fn(x: int) -> int:
        y = x * 2
        return y
    print(dbl(21))
    inc: fn(int) -> int = fn(x: int) -> int: x + 1
    print(apply(inc, 41))
"""

CASES["c03_capture_snapshot"] = """
def pick(flag: bool) -> fn(int) -> int:
    if flag:
        return fn(x: int) -> int: x + 100
    return fn(x: int) -> int: x - 100

def main():
    f: fn(int) -> int = pick(true)
    g: fn(int) -> int = pick(false)
    print(f(7), g(7))
    base = 10
    acc = fn(d: int) -> int: base + d
    base = 1000
    print(acc(5))
    tag = "v="
    sf: fn(int) -> str = fn(x: int) -> str: concat(tag, i2s(x + 5))
    print(sf(100))
"""

CASES["c04_types_abi"] = """
def half(x: float) -> float:
    return x / 2.0

def flagv(b: bool) -> bool:
    return not b

def greeting(s: str) -> str:
    return concat("hi ", s)

def main():
    h: fn(float) -> float = half
    print(h(9))
    ff: fn(float) -> float = fn(x: float) -> float: x * 1.5
    v: float = 4.0
    print(ff(v))
    bf: fn(bool) -> bool = flagv
    print(bf(false))
    print(bf(true))
    gf: fn(str) -> str = greeting
    print(gf("bob"))
    sh = fn(x: int) -> void: print("show", x)
    sh(9)
"""

CASES["c05_struct_nested"] = """
def inc(x: int) -> int:
    return x + 1

struct Box:
    fnv: fn(int) -> int

def call2(f: fn(int, int) -> int) -> int:
    return f(3, 4)

def compose(f: fn(int) -> int, g: fn(int) -> int) -> fn(int) -> int:
    return fn(x: int) -> int: f(g(x))

def main():
    b = Box(inc)
    bf = b.fnv
    print(bf(10))
    k = 3
    m = fn(a: int) -> int: a + k
    print(call2(fn(x: int, y: int) -> int: x * y + 1))
    h = compose(inc, m)
    print(h(10))
    mk = fn(a: int) -> fn(int) -> int: fn(x: int) -> int: a + x
    add7 = mk(7)
    print(add7(10))
    print(add7(add7(1)))
"""

CASES["c06_loops_cond"] = """
def main():
    k = fn() -> int:
        s = 0
        i = 0
        while i < 5:
            s += i
            i += 1
        return s
    print(k())
    cond = fn(x: int) -> bool: x > 0
    n = 3
    if cond(n):
        print("pos")
    while cond(n):
        n = n - 1
    print(n)
    p = fn(b: bool) -> bool: not b
    print(p(true))
    print(p(false))
"""


def run(compiler, src, env, work):
    r = subprocess.run([str(compiler), "run", str(src)], cwd=str(work), env=env,
                       capture_output=True, text=True, timeout=120)
    return r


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

    env = dict(os.environ, HI_STDLIB=str(ROOT / "stdlib"))
    ok = 0
    bad = []
    with tempfile.TemporaryDirectory(prefix="hiclosure_") as td:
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

    print(f"[闭包] {ok}/{len(CASES)} 双端逐字一致")
    if bad:
        print("  差异:", ", ".join(bad))
    return 0 if not bad else 1


if __name__ == "__main__":
    sys.exit(main())
