#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""一键三端比对：Python 参考 / hi(Rust) / hic，对同一复杂程序的输出逐字一致。

用法: python3 tests/verify_triple_complex.py
依赖: bin/hi_v0.1.19、bin/hic_v0.1.19、examples/complex_triple_test.{hi,py}
"""
import os
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
HI = os.path.join(ROOT, "bin/" + "hi_v0.1.19" + (".exe" if sys.platform == "win32" else ""))
HIC = os.path.join(ROOT, "bin/" + "hic_v0.1.19" + (".exe" if sys.platform == "win32" else ""))
SRC = os.path.join(ROOT, "examples/complex_triple_test.hi")
PY = os.path.join(ROOT, "examples/complex_triple_test.py")
STDLIB = os.path.join(ROOT, "stdlib")


def run(cmd, env=None):
    e = dict(os.environ)
    if env:
        e.update(env)
    r = subprocess.run(cmd, cwd=ROOT, env=e, capture_output=True, text=True,
                       encoding="utf-8", errors="replace", timeout=180)
    return r.returncode, r.stdout.strip(), r.stderr.strip()


def main():
    results = {}
    # 1) Python 参考实现
    rc, out, err = run([sys.executable, PY])
    results["python"] = (rc, out)
    print(f"[python] rc={rc} lines={len(out.splitlines())}")
    if err:
        print("  stderr:", err[:200])

    # 2) hi (Rust 生产编译器)
    rc, out, err = run([HI, "run", SRC], {"HI_STDLIB": STDLIB})
    results["hi"] = (rc, out)
    print(f"[hi     ] rc={rc} lines={len(out.splitlines())}")
    if err:
        print("  stderr:", err[:200])

    # 3) hic (Hi 本体自举编译器)
    rc, out, err = run([HIC, "run", SRC])
    results["hic"] = (rc, out)
    print(f"[hic    ] rc={rc} lines={len(out.splitlines())}")
    if err:
        print("  stderr:", err[:200])

    print("=" * 60)
    ok = True
    base = results["python"][1]
    for name in ("hi", "hic"):
        rc, out = results[name]
        same = (rc == 0 and out == base)
        print(f"{name:8} vs python: {'逐字一致 OK' if same else '不一致 FAIL'}")
        ok = ok and same
        if not same:
            import difflib
            for line in difflib.unified_diff(base.splitlines(), out.splitlines(),
                                             fromfile="python", tofile=name, lineterm=""):
                print("   ", line)
    print("=" * 60)
    print("三端逐字一致" if ok else "三端存在差异")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
