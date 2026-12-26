#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""0.1.13 回归：编译器/标准库修复项双端逐字一致。

覆盖：
  - K12 hic 返回 [str] 数组
  - K13 hic 一元负号/正号与二元表达式组合
  - K14 hic 数组变量被返回数组函数重新赋值后的 len()
  - K15 hic while 条件短路求值（含越界保护、or）
  - K17 hic clone(list) 深拷贝
  - Rust hi main 返回值作为退出码 / exit() 内建
  - stdlib: str_repeat 负数、lcm(0,0)、file_exists 缺失文件、csv 引号字段、json unicode 转义

用法：python3 tests/verify_regress_0.1.14.py [--hi ...] [--hic ...]
"""
import argparse
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

CASES = [
    ("k12_strarr", r'''def mk() -> [str]:
    a: [str] = list_new(2)
    a[0] = "hi"
    a[1] = "yo"
    return a

def main():
    b = mk()
    print(b[0], b[1], len(b))
'''),
    ("k13_unary", r'''def main():
    a = 5
    b = 2
    print(2 * -3, -a + 1, -(-4), 2 * -3 + -4 * -2, - a * b)
'''),
    ("k14_listlen", r'''def grow(a: [int], v: int) -> [int]:
    n = len(a)
    b: [int] = list_new(n + 1)
    i = 0
    while i < n:
        b[i] = a[i]
        i += 1
    b[n] = v
    return b

def main():
    xs: [int] = list_new(0)
    xs = grow(xs, 5)
    xs = grow(xs, 6)
    print(len(xs), xs[0], xs[1])
'''),
    ("k15_while_short", r'''def main():
    a = [3, 4, 5]
    i = 0
    s = 0
    while i < len(a) and a[i] < 5:
        s += a[i]
        i += 1
    print("sum", s, "i", i)
    j = 10
    while j > 3 or j < 0:
        j -= 3
    print("j", j)
    k = 0
    t = 0
    while k < 4 and a[k] != 4:
        m = 0
        while m < 2 and m <= k:
            t += 1
            m += 1
        k += 1
    print("t", t, "k", k)
'''),
    ("k15_while_three", r'''def main():
    a = [1, 2, 3, 4, 5]
    i = 0
    s = 0
    while i < len(a) and i < 4 and a[i] < 10:
        s += a[i]
        i += 1
    print("three", s, i)
    k = 0
    t = 0
    while k < len(a) and k < 3 and a[k] > 0:
        if k < 2 or k > 10:
            t += 1
        k += 1
    print("multi", t, k)
'''),
    ("k17_clone", r'''def main():
    xs = [1, 2, 3]
    ys = clone(xs)
    ys[0] = 9
    print(xs[0], ys[0], len(xs), len(ys))
    zs: [int] = list_new(3)
    zs[0] = 4
    zs[1] = 5
    zs[2] = 6
    ws = clone(zs)
    ws[2] = 7
    zs[1] = 8
    print(zs[0], zs[1], zs[2], ws[0], ws[1], ws[2])
'''),
    ("hex_literal", r'''def main():
    print(0x3C, 0 + 0x10, 0xFF + 0x1, 0X3c)
'''),
    ("multiline_list", r'''def main():
    xs = [
        1,
        2,
        3
    ]
    ys = [4,
          5, 6,]
    print(len(xs), xs[0], xs[2], len(ys), ys[1], ys[2])
'''),
    ("struct_list", r'''struct P:
    x: int
    y: int

def mk(a: int, b: int) -> P:
    return P(a, b)

def main():
    ps = [P(1, 2), P(3, 4)]
    print(len(ps), ps[0].x, ps[0].y, ps[1].x, ps[1].y)
    ps[0].x = 9
    print(ps[0].x, ps[0].y)
    qs: [P] = list_new(2)
    qs[0] = P(5, 6)
    qs[1] = mk(7, 8)
    print(len(qs), qs[0].x, qs[1].y)
    s = 0
    for p in ps:
        s = s + p.x + p.y
        print(p.x, p.y)
    print(s)
'''),
    ("stdlib_fixes", r'''use "string"
use "math"
use "io"
use "csv"
use "json"

def main():
    print(len(str_repeat("ab", -3)), len(str_repeat("ab", 3)))
    print(lcm(0, 0), lcm(4, 6))
    print(file_exists("stdlib/io.hi"), file_exists("__no_such_file_0.1.13__.hi"))
    print(csv_field("a,\"b,c\",d", 1))
    print(csv_field("a,b", -1))
    print(json_unescape("\\u4f60\\u597d"))
'''),
]

EXIT_CASES = [
    ("exit_return", r'''def main() -> int:
    print("ret3")
    return 3
'''),
    ("exit_builtin", r'''def main() -> int:
    print("exit7")
    exit(7)
    return 0
'''),
]


def strip_harness(out):
    return "\n".join(l for l in out.splitlines()
                     if not l.startswith("[hic]") and not l.startswith("[hi]")).strip()


def build(compiler, src, out, env):
    r = subprocess.run([str(compiler), "build", str(src), "-o", str(out)],
                       cwd=str(ROOT), env=env, capture_output=True, text=True, timeout=180)
    return r.returncode, r.stdout + r.stderr


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--hi", default=str(ROOT / "bin" / ("hi_v0.1.18" + (".exe" if sys.platform == "win32" else ""))))
    ap.add_argument("--hic", default=str(ROOT / "bin" / ("hic_v0.1.18" + (".exe" if sys.platform == "win32" else ""))))
    ap.add_argument("-v", "--verbose", action="store_true")
    a = ap.parse_args()

    env = dict(os.environ, HI_STDLIB=str(ROOT / "stdlib"))
    work = Path(tempfile.mkdtemp(prefix="reg013_"))
    ok = 0
    total = len(CASES) + len(EXIT_CASES)
    try:
        for name, src in CASES + EXIT_CASES:
            sf = work / f"{name}.hi"
            sf.write_text(src, encoding="utf-8")
            outs = {}
            for tag, comp in (("hi", a.hi), ("hic", a.hic)):
                exe = work / f"{name}_{tag}"
                bc, bo = build(comp, sf, exe, env)
                if bc != 0 or not exe.exists():
                    outs[tag] = (bc, "BUILD_FAIL:" + strip_harness(bo)[-200:])
                    continue
                r = subprocess.run([str(exe)], cwd=str(ROOT), capture_output=True,
                                   text=True, timeout=30)
                outs[tag] = (r.returncode, strip_harness(r.stdout + r.stderr))
            # 判定：双端逐字一致；且非 exit 用例退出码为 0，exit 用例退出码为预期值
            if outs["hi"] == outs["hic"]:
                if name in ("exit_return",):
                    good = outs["hi"][0] == 3
                elif name in ("exit_builtin",):
                    good = outs["hi"][0] == 7
                else:
                    good = outs["hi"][0] == 0
            else:
                good = False
            if good:
                ok += 1
            print(f"  [{'OK' if good else 'FAIL'}] {name}")
            if a.verbose or not good:
                print(f"      hi  rc={outs['hi'][0]} out={outs['hi'][1]!r}")
                print(f"      hic rc={outs['hic'][0]} out={outs['hic'][1]!r}")
        # 额外检查：hic run 不能切换工作目录（相对路径读写需与调用处一致）
        cwd_ok = True
        (work / "marker.txt").write_text("hi\n", encoding="utf-8")
        cwd_src = work / "cwd_check.hi"
        cwd_src.write_text('use "io"\ndef main():\n    print(file_exists("marker.txt"))\n', encoding="utf-8")
        try:
            r = subprocess.run([str(a.hic), "run", str(cwd_src)], cwd=str(work), env=env,
                               capture_output=True, text=True, timeout=60)
            cwd_ok = (r.returncode == 0 and r.stdout.strip().splitlines()[-1:] == ["True"])
        except Exception:
            cwd_ok = False
        print(f"  [{'OK' if cwd_ok else 'FAIL'}] hic_run_cwd")
        if not cwd_ok:
            print(f"      out={r.stdout!r} rc={r.returncode}")
        total += 1
        if cwd_ok:
            ok += 1
        print(f"[regress] {ok}/{total} 通过")
        return 0 if ok == total else 1
    finally:
        shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
