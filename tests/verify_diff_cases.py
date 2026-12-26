#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""差分用例：20 个手写小程序，逐字比对 Rust hi 与自举 hic 的输出。

覆盖算术/浮点/位运算、字符串、列表、嵌套循环、struct、enum/match、泛型、
短路求值、标准库新增模块（base64/sha256/utf8/format/toml）、递归、闭包式回调等。

0.1.8 起无已知差异：Rust hi 的数组传参改为借用语义（形参 owned=false、
返回形参深拷贝），c14_stats 的输出与 hic 一致，白名单已清空。

用法：
    python3 tests/verify_diff_cases.py [--hi ...] [--hic ...] [-v]
"""
import argparse
import os
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

CASES = {}

CASES["c01_arith"] = """
def main():
    a = 17
    b = 5
    print(a + b, a - b, a * b, a / b, a % b)
    print(a >> 1, a << 2, a & 3, a | 8, a ^ 15, ~a)
"""

CASES["c02_float"] = """
def main():
    x = 1.5
    y = 2.25
    print(x + y)
    print(x * y)
    print(y / x)
    print(x < y)
"""

CASES["c03_string"] = """
use "string"

def main():
    s = "hello world"
    print(len(s))
    print(str_index_of(s, "o", 0))
    print(str_last_index_of(s, "o"))
    print(str_count_substr(s, "l"))
    print(str_trim("  pad  "))
    print(str_pad_left("7", 3, 48))
"""

CASES["c04_replace"] = """
use "string"

def main():
    s = "a-b-c"
    print(str_replace(s, "-", "+"))
    print(str_replace_first(s, "-", "+"))
    print(str_hex_encode("Hi"))
    print(str_hex_decode("4869"))
"""

CASES["c05_list"] = """
def main():
    xs = [3, 1, 4, 1, 5]
    print(len(xs))
    print(xs[0], xs[4])
    xs[1] = 9
    print(xs[1])
    total = 0
    for v in xs:
        total += v
    print(total)
"""

CASES["c06_nested_loop"] = """
def main():
    i = 0
    while i < 3:
        j = 0
        while j < 3:
            if j == 1:
                j += 1
                continue
            print(i * 10 + j)
            j += 1
        i += 1
"""

CASES["c07_struct"] = """
struct Point:
    x: int
    y: int

def main():
    p = Point(3, 4)
    print(p.x, p.y)
    print(p.x * p.x + p.y * p.y)
"""

CASES["c08_enum_match"] = """
enum Kind:
    A
    B
    C

def name_of(k: int) -> int:
    match k:
        case 0:
            return 100
        case 1:
            return 200
        case _:
            return 999

def main():
    print(Kind.A, Kind.B, Kind.C)
    print(name_of(Kind.A))
    print(name_of(Kind.B))
    print(name_of(7))
"""

CASES["c09_generic"] = """
def id<T>(x: T) -> T:
    return x

def first<T, U>(a: T, b: U) -> T:
    return a

def main():
    print(id(7))
    print(id("s"))
    print(id(1.25))
    print(first(5, "x"))
"""

CASES["c10_shortcircuit"] = """
def main():
    x = 0
    print(x != 0 and 100 / x > 1)
    y = 5
    print(y != 0 and 100 / y > 1)
    print(x == 0 or 100 / x > 1)
"""

CASES["c11_base64"] = """
use "base64"

def main():
    e = base64_encode("Hello, Hi!")
    print(e)
    print(base64_encoded_len(10))
    print(base64_decode(e))
"""

CASES["c12_sha256"] = """
use "sha256"

def main():
    print(sha256_hex("abc"))
    print(sha256_hex(""))
"""

CASES["c13_utf8"] = """
use "utf8"

def main():
    s = "中a"
    print(utf8_len(s))
    print(utf8_valid(s))
    print(utf8_byte_len(20013))
    print(utf8_byte_len(97))
    print(utf8_at(s, 0))
"""

CASES["c14_stats"] = """
use "stats"

def sum_all(xs: [int]) -> int:
    t = 0
    for v in xs:
        t += v
    return t

def main():
    xs = [2, 4, 6, 8]
    print(sum_all(xs))
    print(len(xs))
"""

CASES["c15_format"] = """
use "format"

def main():
    print(fmt_thousands(1234567))
    print(fmt_zeropad(42, 5))
    print(fmt_percent(1, 3))
    print(fmt_bytes(1536))
    print(fmt_bool(true))
    print(fmt_bool(false))
"""

CASES["c16_toml"] = """
use "toml"

def main():
    t = "[package]\\nname = \\"hi\\"\\nversion = \\"0.1.6\\"\\n"
    print(toml_get_text(t, "package", "name"))
    print(toml_get_text(t, "package", "version"))
    print(toml_keys_text(t, "package"))
"""

CASES["c17_sort"] = """
use "sort"

def main():
    xs = [5, 2, 9, 1, 7]
    ys = sort_asc(clone(xs))
    for v in ys:
        print(v)
    print(sort_nth(xs, 2))
"""

CASES["c18_recursion"] = """
def fib(n: int) -> int:
    if n < 2:
        return n
    return fib(n - 1) + fib(n - 2)

def main():
    i = 0
    while i < 12:
        print(i, fib(i))
        i += 1
"""

CASES["c19_rec_arr"] = """
def make(n: int) -> [int]:
    xs: [int] = list_new(n)
    i = 0
    while i < n:
        xs[i] = i * i
        i += 1
    return xs

def take(n: int) -> [int]:
    return make(n)

def main():
    a = take(4)
    print(a[0], a[1], a[2], a[3])
    b = make(3)
    print(len(b))
"""

CASES["c20_json"] = """
use "json"

def main():
    s = "{\\"a\\": 12, \\"ok\\": true, \\"name\\": \\"hi\\"}"
    print(json_get_int(s, "a"))
    print(json_get_bool(s, "ok"))
    print(json_get_str(s, "name"))
"""

KNOWN_DIFF = set()  # 0.1.8：c14_stats 已修复，无已知差异


def run(compiler, src, env, cwd):
    return subprocess.run([str(compiler), "run", str(src)], cwd=str(cwd), env=env,
                          capture_output=True, text=True, timeout=300)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--hi", default=str(ROOT / "bin" / ("hi_v0.1.18" + (".exe" if sys.platform == "win32" else ""))))
    ap.add_argument("--hic", default=str(ROOT / "bin" / ("hic_v0.1.18" + (".exe" if sys.platform == "win32" else ""))))
    ap.add_argument("-v", "--verbose", action="store_true")
    ap.add_argument("--strict", action="store_true", help="已知差异也算失败")
    a = ap.parse_args()

    hi, hic = Path(a.hi).resolve(), Path(a.hic).resolve()
    env = dict(os.environ, HI_STDLIB=str(ROOT / "stdlib"))
    work = Path(tempfile.mkdtemp(prefix="hidiff_"))

    same = 0
    unexpected = []
    for name in sorted(CASES):
        src = work / f"{name}.hi"
        src.write_text(CASES[name].lstrip("\n"), encoding="utf-8")
        r1 = run(hi, src, env, ROOT)
        r2 = run(hic, src, env, ROOT)
        ok = (r1.returncode == r2.returncode == 0 and r1.stdout == r2.stdout)
        if ok:
            same += 1
            if a.verbose:
                print(f"  [OK] {name}")
        else:
            tag = "已知差异" if name in KNOWN_DIFF else "意外差异"
            print(f"  [{tag}] {name}")
            print(f"    hi  rc={r1.returncode} out={r1.stdout[:160]!r} err={r1.stderr.strip()[:160]!r}")
            print(f"    hic rc={r2.returncode} out={r2.stdout[:160]!r} err={r2.stderr.strip()[:160]!r}")
            if name not in KNOWN_DIFF:
                unexpected.append(name)

    print(f"[差分] {same}/{len(CASES)} 逐字一致（已知差异 {len(KNOWN_DIFF)} 例）")
    if unexpected:
        print("  意外差异:", ", ".join(unexpected))
    if a.strict:
        return 0 if same == len(CASES) else 1
    return 0 if not unexpected else 1


if __name__ == "__main__":
    sys.exit(main())
