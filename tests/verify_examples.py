#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""示例回归：examples/*.hi 用 Rust hi 与自举 hic 各跑一遍，stdout 逐字比对。

用法：
    python3 tests/verify_examples.py [--hi bin/hi_v0.1.19] [--hic bin/hic_v0.1.19] [-v]

退出码：0 全通过；1 有差异或失败。
"""
import argparse
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def run(compiler, src, env):
    return subprocess.run([str(compiler), "run", str(src)], cwd=str(ROOT), env=env,
                          capture_output=True, text=True, timeout=300)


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
    files = sorted((ROOT / "examples").glob("*.hi"))
    if not files:
        print("[错误] examples/ 下没有 .hi")
        return 2

    ok = 0
    bad = []
    skipped = []
    for f in files:
        src = f.read_text(encoding="utf-8", errors="replace")
        # Web / APP 示例依赖 wasm 目标的绑定层（use "dom" / "ui" / "app"），不能原生运行：
        # Web 示例归 Web 组（tests/verify_web_0.1.10.py）、APP 示例归 App 组（tests/verify_app_0.1.11.py）验证。
        if 'use "dom"' in src or 'use "ui"' in src or 'use "app"' in src:
            skipped.append(f.name)
            if a.verbose:
                print(f"  [跳过] {f.name}（Web/APP 示例，由对应专项组验证）")
            continue
        r1 = run(hi, f, env)
        r2 = run(hic, f, env)
        same = (r1.returncode == r2.returncode == 0 and r1.stdout == r2.stdout)
        if same:
            ok += 1
            if a.verbose:
                print(f"  [OK] {f.name}  ({len(r1.stdout.splitlines())} 行)")
        else:
            bad.append(f.name)
            print(f"  [DIFF] {f.name}")
            print(f"    hi  rc={r1.returncode} out={r1.stdout[:200]!r} err={r1.stderr[-200:]!r}")
            print(f"    hic rc={r2.returncode} out={r2.stdout[:200]!r} err={r2.stderr[-200:]!r}")

    tested = len(files) - len(skipped)
    extra = f"（跳过 {len(skipped)} 个 Web 示例：{', '.join(skipped)}）" if skipped else ""
    print(f"[示例] {ok}/{tested} 逐字一致{extra}")
    if bad:
        print("  差异:", ", ".join(bad))
    return 0 if not bad else 1


if __name__ == "__main__":
    sys.exit(main())
