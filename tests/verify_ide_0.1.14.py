#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""IDE 冒烟回归（0.1.16）：
  1. HiIDE 1.5.0（hi/hic 双端）脚本化终端会话输出逐字一致（编辑/撤销/整词重命名/格式化/查找/符号/补全）
  2. HiStudio 0.1.6 二进制存在且内嵌版本与格式化功能标识
"""
import argparse
import os
import subprocess
import sys
import tempfile
import shutil
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

SESSION = """new main.hi
line 0 0 def main():
line 1 4 x = 1
line 2 4 return x
rename x value
undo
undo
show
rename x total
fmt
show
stat
symbols
find total
complete un
complete fmt
quit
"""


def run_session(binary, cwd):
    env = dict(os.environ, HI_STDLIB=str(ROOT / "stdlib"))
    p = subprocess.run([str(binary)], cwd=str(cwd), env=env,
                       input=SESSION, capture_output=True, text=True, timeout=60)
    return p.returncode, p.stdout + p.stderr


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--hiide-hi", default=str(ROOT / "bin" / ("hiide_v1.5.0_hi" + (".exe" if sys.platform == "win32" else ""))))
    ap.add_argument("--hiide-hic", default=str(ROOT / "bin" / ("hiide_v1.5.0_hic" + (".exe" if sys.platform == "win32" else ""))))
    ap.add_argument("--histudio", default=str(ROOT / "bin" / ("histudio_v0.1.6" + (".exe" if sys.platform == "win32" else ""))))
    a = ap.parse_args()

    ok = True
    work = Path(tempfile.mkdtemp(prefix="ide014_"))
    try:
        outs = {}
        for tag, b in (("hi", a.hiide_hi), ("hic", a.hiide_hic)):
            d = work / tag
            d.mkdir()
            (d / "seed.hi").write_text("def seed():\n    return 42\n", encoding="utf-8")
            rc, out = run_session(b, d)
            outs[tag] = (rc, out.replace(str(d), "<CWD>"))
        has_new = all(k in outs["hi"][1] for k in ("整词重命名完成", "已撤销上一次修改", "格式化完成"))
        if outs["hi"] == outs["hic"] and outs["hi"][0] == 0 and has_new:
            print("  [OK] HiIDE 1.5.0 双端会话一致")
        else:
            print("  [FAIL] HiIDE 1.5.0 双端会话不一致")
            print("    hi :", outs["hi"][0], repr(outs["hi"][1][:500]))
            print("    hic:", outs["hic"][0], repr(outs["hic"][1][:500]))
            ok = False

        hp = Path(a.histudio)
        if hp.is_file():
            data = hp.read_bytes()
            has_ver = b"HiStudio 0.1.6" in data
            has_member = "格式化代码".encode("utf-8") in data
            if has_ver and has_member:
                print("  [OK] HiStudio 0.1.6 二进制含版本与成员补全标识")
            else:
                print(f"  [FAIL] HiStudio 标识缺失 (ver={has_ver}, member={has_member})")
                ok = False
        else:
            print("  [FAIL] 缺少二进制:", hp)
            ok = False
    finally:
        shutil.rmtree(work, ignore_errors=True)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
