#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""0.1.18 回归：15 个原剩余差分收敛 + range 1~3 参数 + 后端 continue 标签修复护栏。

覆盖：
  1. tests/remaining_diff_0.1.17/ 原 15 个双端差分用例（9 项二维嵌套数组、3 项块级作用域、
     K10 结构体列表字段快照、直接构造实参未声明、闭包字符串字面量可写、负下标/常量越界编译期拒绝）。
  2. range 多参数边界（1/2/3 参、正/负步长、空区间、嵌套循环与 continue）与双端 arity 拒绝。
  3. hic 后端 break/continue 目标选择修复护栏（内层 while 闭合后紧跟外层 continue，原会跳回内层 Lc 死循环）。
  4. 字面量数组合法常量下标不误报越界。

用法：python3 tests/verify_regress_0.1.18.py [--hi ...] [--hic ...]
"""
import argparse
import os
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REMAIN_DIR = ROOT / "tests" / "remaining_diff_0.1.17"

RANGE_EDGE = '''def main():
    a = 0
    for x in range(5):
        a = a * 10 + x
    print(a)
    for x in range(2, 9):
        print(x)
    for x in range(2, 9, 3):
        print(x)
    for x in range(10, 1, -2):
        print(x)
    for x in range(5, 2):
        print(999)
    for x in range(2, 5, -1):
        print(998)
    for x in range(-5, -1):
        print(x)
    for x in range(0, -10, -3):
        print(x)
    t = 0
    for i in range(1, 5):
        if i == 2:
            continue
        for j in range(i, i + 3):
            t += i * 10 + j
    print(t)
'''

CONT_AFTER_INNER_WHILE = '''def main():
    i = 0
    out = 0
    while i < 8:
        i += 1
        if i == 3:
            k = 0
            while k < 2:
                k += 1
            continue
        if i == 6:
            continue
        out += i
    print(out)
'''

CONST_INDEX_OK = '''def main():
    a: [int] = [10, 20, 30]
    print(a[0], a[1], a[2])
    s: [str] = ["x", "y"]
    print(s[0], s[1])
'''

RANGE_EDGE_OUT = (
    "1234\n2\n3\n4\n5\n6\n7\n8\n2\n5\n8\n10\n8\n6\n4\n2\n"
    "-5\n-4\n-3\n-2\n0\n-3\n-6\n-9\n273\n"
)
CONT_OUT = "27\n"
CONST_INDEX_OUT = "10 20 30\nx y\n"


def build_run(exe, src: Path, out: str, env):
    r = subprocess.run([str(exe), "build", str(src), "-o", out],
                       capture_output=True, text=True, timeout=120, env=env)
    if r.returncode != 0:
        txt = ((r.stderr or "") + "\n" + (r.stdout or "")).strip()
        first = txt.splitlines()[0] if txt else ""
        return ("compile", r.returncode, "", first)
    rr = subprocess.run([out], capture_output=True, text=True, timeout=15)
    return ("run", rr.returncode, rr.stdout, "")


def stage_same(hi, hic):
    if hi == hic:
        return True
    return hi[0] == "compile" and hic[0] == "compile"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--hi", default=str(ROOT / "bin" / ("hi_v0.1.19" + (".exe" if os.name == "nt" else ""))))
    ap.add_argument("--hic", default=str(ROOT / "bin" / ("hic_v0.1.19" + (".exe" if os.name == "nt" else ""))))
    a = ap.parse_args()
    hi, hic = a.hi, a.hic
    env = dict(os.environ, HI_STDLIB=str(ROOT / "stdlib"))

    results = []
    # 1. 原 15 个剩余差分用例
    for case_dir in sorted(p for p in REMAIN_DIR.iterdir() if p.is_dir() and (p / "main.hi").exists()):
        with tempfile.TemporaryDirectory(prefix="reg018_") as td:
            h1 = build_run(hi, case_dir / "main.hi", str(Path(td) / "b1"), env)
            h2 = build_run(hic, case_dir / "main.hi", str(Path(td) / "b2"), env)
        results.append((f"diff15/{case_dir.name}", stage_same(h1, h2), h1, h2))

    # 2. 精确输出用例
    for name, src, expected in (
        ("range/multi_edge", RANGE_EDGE, RANGE_EDGE_OUT),
        ("loop/cont_after_inner_while", CONT_AFTER_INNER_WHILE, CONT_OUT),
        ("arr/const_index_ok", CONST_INDEX_OK, CONST_INDEX_OUT),
    ):
        with tempfile.TemporaryDirectory(prefix="reg018_") as td:
            sp = Path(td) / "main.hi"
            sp.write_text(src, encoding="utf-8")
            h1 = build_run(hi, sp, str(Path(td) / "b1"), env)
            h2 = build_run(hic, sp, str(Path(td) / "b2"), env)
        ok = h1[0] == "run" and h2[0] == "run" and h1[2] == expected and h2[2] == expected
        results.append((name, ok, h1, h2))

    # 3. range arity 0 / 4 双端编译期拒绝
    for name, call in (("range/arity0_reject", "range()"), ("range/arity4_reject", "range(1, 5, 1, 2)")):
        with tempfile.TemporaryDirectory(prefix="reg018_") as td:
            sp = Path(td) / "main.hi"
            sp.write_text(f"def main():\n    for x in {call}:\n        print(x)\n", encoding="utf-8")
            h1 = build_run(hi, sp, str(Path(td) / "b1"), env)
            h2 = build_run(hic, sp, str(Path(td) / "b2"), env)
        ok = h1[0] == "compile" and h2[0] == "compile"
        results.append((name, ok, h1, h2))

    passed = 0
    for name, ok, h1, h2 in results:
        print(f"[{'OK' if ok else 'FAIL'}] {name}")
        if not ok:
            print("   hi :", h1)
            print("   hic:", h2)
        else:
            passed += 1
    print(f"== 0.1.18 回归: {passed}/{len(results)} 通过 ==")
    return 0 if passed == len(results) else 1


if __name__ == "__main__":
    raise SystemExit(main())
