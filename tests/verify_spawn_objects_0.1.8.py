#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""0.2 #11 spawn 传对象（str / [T] / struct 按值深拷贝跨线程）双端验证。

覆盖：
  1. str 参数：worker 读取字符串并返回拼接结果
  2. str 副本隔离：spawn 后调用方 free_str 原始串，worker 仍能读到副本
  3. [int] 参数：worker 汇总；worker 改写自己的副本不影响调用方列表
  4. [str] 参数：逐元素读取并拼出新字符串返回
  5. struct 参数（标量字段）：worker 改写副本字段不影响调用方
  6. 嵌套 struct（str + [str] 字段）：字段值跨线程正确
  7. async def + void 返回：线程内执行打印，join 后主线程继续
  8. 多线程并发：4 个线程各自持不同 str/列表副本，结果互不干扰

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

CASES["s01_str_arg"] = """
def greet(name: str) -> str:
    return concat("hi ", name)

def main():
    msg = "world"
    t = spawn greet(msg)
    print(join(t))
    t2 = spawn greet("hi-lang")
    print(join(t2))
    print(msg)
"""

CASES["s02_str_copy"] = """
def wrap(s: str) -> str:
    return concat("[", concat(s, "]"))

def main():
    s = concat("ab", "cd")
    t = spawn wrap(s)
    free_str(s)
    print(join(t))
"""

CASES["s03_list_int"] = """
def total(xs: [int]) -> int:
    s = 0
    i = 0
    while i < len(xs):
        s += xs[i]
        i += 1
    return s

def bump(xs: [int]) -> int:
    xs[0] = 99
    return len(xs)

def main():
    a = [1, 2, 3, 4]
    t1 = spawn total(a)
    print(join(t1))
    t2 = spawn bump(a)
    print(join(t2), a[0], len(a))
"""

CASES["s04_list_str"] = """
def join_all(names: [str]) -> str:
    out = ""
    i = 0
    while i < len(names):
        out = concat(out, names[i])
        out = concat(out, "|")
        i += 1
    return out

def count_chars(names: [str]) -> int:
    s = 0
    i = 0
    while i < len(names):
        s += len(names[i])
        i += 1
    return s

def main():
    names: [str] = ["ab", "cde", "f"]
    t1 = spawn join_all(names)
    print(join(t1))
    t2 = spawn count_chars(names)
    print(join(t2), len(names))
"""

CASES["s05_struct_scalar"] = """
struct Point:
    x: int
    y: int

def dist_manh(p: Point) -> int:
    p.x = 100
    return p.x + p.y

def main():
    p = Point(3, 4)
    t = spawn dist_manh(p)
    print(join(t), p.x, p.y)
"""

CASES["s06_struct_nested"] = """
struct Item:
    name: str
    qty: int

struct Order:
    id: int
    item: Item
    tags: [str]

def order_score(o: Order) -> int:
    s = o.id + o.item.qty + o.item.qty
    i = 0
    while i < len(o.tags):
        s += len(o.tags[i])
        i += 1
    return s

def main():
    tags: [str] = ["red", "blue"]
    o = Order(11, Item("pen", 3), tags)
    t = spawn order_score(o)
    print(join(t), o.id, o.item.name, o.item.qty, len(o.tags))
"""

CASES["s07_async_void"] = """
async def report(tag: str, nums: [int]) -> int:
    s = 0
    i = 0
    while i < len(nums):
        s += nums[i]
        i += 1
    return s + len(tag)

def announce(msg: str):
    print("async:", msg)

def main():
    t = spawn report("sum", [10, 20, 30])
    print(join(t))
    t2 = spawn announce("done")
    join(t2)
    print("after")
"""

CASES["s08_multi_threads"] = """
def tag_len(tag: str) -> int:
    return len(tag)

def list_head(xs: [int]) -> int:
    return xs[0] * 10 + xs[1]

def main():
    t1 = spawn tag_len("abc")
    t2 = spawn tag_len("hello!")
    t3 = spawn list_head([7, 8])
    t4 = spawn list_head([1, 2])
    a = join(t1)
    b = join(t2)
    c = join(t3)
    d = join(t4)
    print(a + b)
    print(c + d)
"""


def run(compiler, src, env, work):
    return subprocess.run([str(compiler), "run", str(src)], cwd=str(work), env=env,
                          capture_output=True, text=True, timeout=120)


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
    with tempfile.TemporaryDirectory(prefix="hispawn_") as td:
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

    print(f"[Spawn对象] {ok}/{len(CASES)} 双端逐字一致")
    if bad:
        print("  差异:", ", ".join(bad))
    return 0 if not bad else 1


if __name__ == "__main__":
    sys.exit(main())
