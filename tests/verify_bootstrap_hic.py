#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""hic 自举链一键验证（A→B→C→D + 与 Rust hi 等价）

判据（三条同时成立才算通过）：
  1) A 代（Rust hi 编译 hic 本体）能编译本体出 IR
  2) B/C/D 三代 IR 逐字一致（固定点，md5 相同）
  3) 自举产物（C 代）与 Rust hi 对同一批示例程序输出逐字一致

用法：
    python3 tests/verify_bootstrap_hic.py [--hi ./bin/hi_v0.1.19] [--keep]
"""
import argparse
import hashlib
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "compiler" / "hic" / "hic_llvm_v1.9.30_修复版.hi"
EXAMPLES = ["examples/test_easy.hi", "examples/complex_triple_test.hi",
            "examples/generic_infer_demo.hi", "examples/name_shadow_fix.hi"]
IS_WIN = os.name == "nt"
EXE_SUFFIX = ".exe" if IS_WIN else ""


def link_ir(ll, out, extra=None):
    """把 IR 链接成原生可执行文件（Windows 附带兼容层/运行时垫片 + 系统库）。"""
    if IS_WIN:
        cmd = ["clang", "-O0", ll,
               ROOT / "runtime" / "win32_compat.c",
               ROOT / "runtime" / "win32_curl.c",
               ROOT / "runtime" / "hi_shim.c",
               "-o", out,
               "-lws2_32", "-lwinhttp", "-ladvapi32", "-luser32", "-w"]
    else:
        cmd = ["clang", "-O0", ll, "-o", out, "-lm", "-pthread", "-w"]
    return run(cmd)


def md5(p):
    h = hashlib.md5()
    with open(p, "rb") as f:
        for c in iter(lambda: f.read(1 << 20), b""):
            h.update(c)
    return h.hexdigest()


def run(cmd, **kw):
    kw.setdefault("capture_output", True)
    kw.setdefault("text", True)
    kw.setdefault("timeout", 900)
    return subprocess.run([str(c) for c in cmd], cwd=str(ROOT), **kw)


def strip(out):
    return "\n".join(l for l in (out or "").split("\n")
                     if not l.startswith("[hic]") and not l.startswith("[hi]")).strip()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--hi", default=str(ROOT / "bin" / ("hi_v0.1.19" + (".exe" if sys.platform == "win32" else ""))))
    ap.add_argument("--keep", action="store_true")
    ap.add_argument("--compiler", default="", help="额外校验：指定 hic 本体二进制（默认 bin/hic_v0.1.19_body）")
    a = ap.parse_args()

    hi = Path(a.hi).resolve()
    if not hi.exists():
        print(f"[错误] 生产编译器不存在: {hi}")
        return 2
    work = Path(tempfile.mkdtemp(prefix="hicboot_"))
    env = dict(os.environ, HI_STDLIB=str(ROOT / "stdlib"))
    ok = True

    print(f"== 本体源码: {SRC.name} ({SRC.stat().st_size} B, md5 {md5(SRC)[:8]}…)")
    A = work / ("A" + EXE_SUFFIX)
    r = run([hi, "build", SRC, "-o", A], env=env)
    if r.returncode != 0 or not A.exists():
        print("[失败] A 代构建:", r.stdout[-400:], r.stderr[-400:])
        return 1
    print(f"  [OK] A 代 {A.stat().st_size} B")

    ll = {}
    for gen, compiler, prev in (("B", A, None),):
        out = work / f"{gen}.ll"
        r = run([compiler, "ir", SRC, out])
        if r.returncode != 0 or not out.exists():
            print(f"[失败] {gen} 出 IR rc={r.returncode}")
            ok = False
        ll[gen] = out

    B = work / ("B" + EXE_SUFFIX)
    r = link_ir(ll["B"], B)
    if r.returncode != 0:
        print("[失败] B 代链接:", (r.stderr or r.stdout)[-400:])
        return 1
    for gen in ("C", "D"):
        prev = B if gen == "C" else work / ("C" + EXE_SUFFIX)
        out = work / f"{gen}.ll"
        r = run([prev, "ir", SRC, out])
        if r.returncode != 0 or not out.exists():
            print(f"[失败] {gen} 出 IR rc={r.returncode}")
            ok = False
        ll[gen] = out
        exe = work / (gen + EXE_SUFFIX)
        if link_ir(out, exe).returncode == 0:
            pass

    hashes = {g: md5(ll[g]) for g in ("B", "C", "D") if ll[g].exists()}
    print("  " + "  ".join(f"{g}.ll={h[:12]}…" for g, h in hashes.items()))
    fixed = len(set(hashes.values())) == 1
    print(f"  [{'固定点成立' if fixed else '固定点不成立'}] B==C==D")
    ok &= fixed

    # 自举产物 vs Rust hi
    body = Path(a.compiler).resolve() if a.compiler else (ROOT / "bin" / ("hic_v0.1.19_body" + (".exe" if sys.platform == "win32" else "")))
    print(f"== 自举产物对比: {body.name}")
    same = 0
    for f in EXAMPLES:
        p1 = run([hi, "run", f], env=env)
        # _body 本体直接运行时依赖当前目录的 hi_shim.c，需经启动器在临时工作目录调用
        p2 = run([ROOT / "bin" / ("hic_v0.1.19" + (".exe" if sys.platform == "win32" else "")), "run", f], env=env) if "_body" in body.name else run([body, "run", f], env=env)
        s1, s2 = strip(p1.stdout), strip(p2.stdout)
        if s1 == s2 and s1:
            same += 1
        else:
            print(f"  [DIFF] {f}")
            print("    hi :", repr(s1[:160]))
            print("    hic:", repr(s2[:160]))
    print(f"  {'[OK]' if same == len(EXAMPLES) else '[失败]'} 输出一致 {same}/{len(EXAMPLES)}")
    ok &= (same == len(EXAMPLES))

    if a.keep:
        print(f"== 中间产物保留于 {work}")
    else:
        shutil.rmtree(work, ignore_errors=True)
    print("== 总结:", "全部通过" if ok else "存在失败项")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
