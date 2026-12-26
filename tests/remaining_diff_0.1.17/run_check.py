#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""0.1.17 剩余 15 项双端差分复现与回归脚本。

用法：python3 tests/remaining_diff_0.1.17/run_check.py
全部 15 项两端编译/运行结果一致时退出码为 0。
"""
import subprocess, sys, tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
_EXE = ".exe" if sys.platform == "win32" else ""
HI = ROOT / "bin" / ("hi_v0.1.18" + _EXE)
HIC = ROOT / "bin" / ("hic_v0.1.18" + _EXE)
import os

def check_one(src: Path):
    with tempfile.TemporaryDirectory(prefix="rdiff_") as td:
        b1 = str(Path(td) / ("b_hi" + _EXE))
        b2 = str(Path(td) / ("b_hic" + _EXE))
        env = dict(os.environ, HI_STDLIB=str(ROOT / "stdlib"))
        def build_run(exe, out):
            r = subprocess.run([str(exe), "build", str(src), "-o", out], capture_output=True, text=True, timeout=60, env=env)
            if r.returncode != 0:
                return ("compile", r.returncode, "", (r.stderr or r.stdout).strip().splitlines()[0] if (r.stderr or r.stdout).strip() else "")
            rr = subprocess.run([out], capture_output=True, text=True, timeout=15)
            return ("run", rr.returncode, rr.stdout, "")
        return build_run(HI, b1), build_run(HIC, b2)

def main():
    cases = sorted(p for p in HERE.iterdir() if p.is_dir() and (p / "main.hi").exists())
    bad = 0
    for c in cases:
        hi, hic = check_one(c / "main.hi")
        same = hi == hic
        # 编译错误信息文本允许不同，只看两端是否都编译失败（阶段一致）
        stage_same = (hi[0] == hic[0] and (hi[0] == "compile" or hi == hic))
        ok = same or stage_same
        print(f"[{'OK' if ok else 'DIFF'}] {c.name}")
        if not ok:
            bad += 1
            print("  hi :", hi)
            print("  hic:", hic)
    print(f"== {len(cases) - bad}/{len(cases)} 一致 ==")
    return 1 if bad else 0

if __name__ == "__main__":
    sys.exit(main())
