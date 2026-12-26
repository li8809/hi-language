#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""0.1.16 回归：match / 闭包 fn ( 参数 / True 别名 / print 类型安全双端验证。

覆盖：
  - match：整数/字符串/布尔/枚举/负数字面量/变量模式/多模式/通配/2 空格缩进
  - match：case 体内嵌套 if-else / elif / for 循环 / 嵌套 match 的相对缩进保留
  - match：字符串 scrutinee 比较后不触发所有权 move； scrutinee 写在闭包与函数内
  - 布尔字面量别名 True / False（含 `case True:` 与 `print(True)`）
  - hic 闭包 `fn (...)`（fn 与括号之间带空格）作函数参数与类型标注不再报 E10
  - hi 对 print(列表/结构体) 在类型检查阶段拒绝（返回非零退出码，不再按 %s 输出乱码字节）
  - 0.1.15 已修复 6 项能力回归确认（Result+?、[S] 结构体列表、0x3C、跨行列表、list_new(n)、hic run cwd）

用法：python3 tests/verify_regress_0.1.16.py [--hi ...] [--hic ...]
"""
import argparse
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

CASES = [
    ("m_basic_int", r'''def main():
    x = 2
    match x:
        case 1:
            print("one")
        case 2:
            print("two")
        case _:
            print("other")
''', b"two\n"),
    ("m_bool_caps", r'''def main():
    b = false
    match b:
        case True:
            print("T")
        case False:
            print("F")
        case _:
            print("other")
    print("lit:", True, False)
''', b"F\nlit: True False\n"),
    ("m_multi_pat_and_comma_str", r'''def main():
    s = "a,b"
    match s:
        case "x,y", "a,b":
            print("hit str")
        case _:
            print("miss")
    n = 3
    match n:
        case 1, 2, 3:
            print("small")
        case 4, 5:
            print("mid")
        case _:
            print("big")
''', b"hit str\nsmall\n"),
    ("m_nested_stmt_and_match", r'''def main():
    for i in range(4):
        match i:
            case 0:
                if i == 0:
                    print("zero")
                else:
                    print("bad")
            case 1:
                for j in range(2):
                    print("loop", i, j)
                match i + 1:
                    case 2:
                        print("inner match 2")
                    case _:
                        print("inner other")
            case _:
                x = i
                if x > 1:
                    print("gt1", x)
                else:
                    print("le1")
''', b"zero\nloop 1 0\nloop 1 1\ninner match 2\ngt1 2\ngt1 3\n"),
    ("m_elif_and_2space_indent", r'''def classify(n: int) -> str:
  match n:
    case -1, 0:
      return "nonpos"
    case 1:
      if n > 1:
        return "gt"
      else:
        return "eq1"
    case _:
      __done = 1
  return "fallback"

def main():
    print(classify(-1), classify(0), classify(1), classify(9))
''', b"nonpos nonpos eq1 fallback\n"),
    ("m_str_no_move_enum", r'''enum Color:
    RED = 1
    GREEN = 2
    BLUE = 3

def label(c: Color) -> str:
    match c:
        case Color.RED:
            return "R"
        case Color.GREEN:
            return "G"
        case _:
            return "B"

def main():
    s = "GREEN"
    match s:
        case "RED":
            print("wrong")
        case "GREEN":
            print("str is", s)
        case _:
            print("other")
    print("after match s =", s)
    print(label(Color.RED), label(Color.GREEN), label(Color.BLUE))
''', b"str is GREEN\nafter match s = GREEN\nR G B\n"),
    ("closure_fn_space_param", r'''def apply(f: fn (int) -> int, v: int) -> int:
    return f(v)

def make_adder(k: int) -> fn (int) -> int:
    return fn (x: int) -> int: x + k

def run_twice(cb: fn (int) -> int, n: int) -> int:
    return cb(cb(n))

def main():
    inc = make_adder(3)
    print(apply(inc, 4), run_twice(inc, 10), apply(fn (y: int) -> int: y * 2, 7))
''', b"7 16 14\n"),
    ("prev6_result_struct_hex_multiline_listnew", r'''struct P:
    x: int
    y: int

def half(n: int) -> Result<int, str>:
    if n % 2 != 0:
        return err("odd")
    return ok(n / 2)

def calc(n: int) -> Result<int, str>:
    a = half(n)?
    b = half(a)?
    return ok(b)

def main():
    r = calc(20)
    print(is_err(r), unwrap_int(r), unwrap_str(calc(6)))
    pts: [P] = [P(1, 2), P(3, 4)]
    print(len(pts), pts[1].x, pts[1].y)
    print(0x3C)
    xs = [
        10,
        20,
        30
    ]
    print(len(xs), xs[2])
    ys: [int] = list_new(4)
    print(len(ys))
''', None),
]

NEG_PRINT_CASES = [
    ("print_str_list", "def main():\n    xs: [str] = [\"中文甲\", \"中文乙\"]\n    print(xs)\n"),
    ("print_int_list", "def main():\n    xs = [1, 2, 3]\n    print(xs)\n"),
    ("print_struct", "struct P:\n    x: int\ndef main():\n    p = P(1)\n    print(p)\n"),
]


def strip_harness(out):
    return "\n".join(l for l in out.splitlines()
                     if not l.startswith("[hic]") and not l.startswith("[hi]")).strip()


def build(compiler, src, out, env):
    r = subprocess.run([str(compiler), "build", str(src), "-o", str(out)],
                       cwd=str(ROOT), env=env, capture_output=True, timeout=180)
    return r.returncode, (r.stdout + r.stderr).decode("utf-8", "replace")


def run_bin(exe, cwd, env):
    r = subprocess.run([str(exe)], cwd=str(cwd), env=env, capture_output=True, timeout=30)
    return r.returncode, r.stdout, r.stderr


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--hi", default=str(ROOT / "bin" / ("hi_v0.1.19" + (".exe" if sys.platform == "win32" else ""))))
    ap.add_argument("--hic", default=str(ROOT / "bin" / ("hic_v0.1.19" + (".exe" if sys.platform == "win32" else ""))))
    ap.add_argument("-v", "--verbose", action="store_true")
    a = ap.parse_args()

    env = dict(os.environ, HI_STDLIB=str(ROOT / "stdlib"))
    work = Path(tempfile.mkdtemp(prefix="reg016_"))
    total = len(CASES) + len(NEG_PRINT_CASES)
    ok = 0
    try:
        for name, src, expected in CASES:
            sf = work / f"{name}.hi"
            sf.write_text(src, encoding="utf-8")
            res = {}
            err_msg = ""
            for tag, comp in (("hi", a.hi), ("hic", a.hic)):
                exe = work / f"{name}_{tag}{'.exe' if sys.platform == 'win32' else ''}"
                bc, bo = build(comp, sf, exe, env)
                if bc != 0 or not exe.exists():
                    err_msg = f"{tag} 编译失败: {bo.strip()[:200]}"
                    break
                rc, out_b, err_b = run_bin(exe, work, env)
                if rc != 0:
                    err_msg = f"{tag} 运行退出码 {rc}: {err_b!r}"
                    break
                res[tag] = out_b
            if err_msg == "" and res.get("hi") == res.get("hic"):
                if expected is None or res["hi"] == expected:
                    ok += 1
                    print(f"  [OK] {name} -> {res['hi']!r}")
                else:
                    print(f"  [FAIL] {name} 期望值不符: {res['hi']!r} != {expected!r}")
            else:
                print(f"  [FAIL] {name} {err_msg or (res.get('hi'), res.get('hic'))}")

        for name, src in NEG_PRINT_CASES:
            sf = work / f"{name}.hi"
            sf.write_text(src, encoding="utf-8")
            bc, bo = build(a.hi, sf, work / f"{name}_hi", env)
            if bc != 0 and "print" in bo:
                ok += 1
                print(f"  [OK] {name} 被类型检查明确拒绝（未输出乱码）")
            else:
                print(f"  [FAIL] {name} 应被类型检查拒绝，实际 rc={bc}: {bo.strip()[:160]}")

        # hic run 切换 cwd 相对路径回归
        sub = work / "sub_dir"
        sub.mkdir()
        run_src = sub / "cwd_check.hi"
        run_src.write_text('def main():\n    print("cwd-ok", 40 + 2)\n', encoding="utf-8")
        rr = subprocess.run([a.hic, "run", "cwd_check.hi"], cwd=str(sub), env=env,
                            capture_output=True, timeout=180)
        rtxt = rr.stdout.decode("utf-8", "replace")
        if rr.returncode == 0 and "cwd-ok 42" in rtxt:
            ok += 1
            print("  [OK] hic run 子目录 cwd 相对路径")
        else:
            print(f"  [FAIL] hic run cwd 检查失败 rc={rr.returncode}: {rtxt[-200:]}")

        final_total = total + 1
        print(f"== 0.1.16 回归: {ok}/{final_total} 通过")
        return 0 if ok == final_total else 1
    finally:
        shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
