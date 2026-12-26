#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
verify_bootstrap.py —— 自举固定点一键验证（跨平台，纯 Python 无依赖）

验证内容：
  1) Stage-0 生产编译器（Rust/LLVM）把 hic.hi（修复版）与 hvm_v1.0.0.hi 编译为原生程序
  2) A 级：hic 编译 hic.hi 自身 -> 字节码 A
  3) B 级：hvm 执行 A，再编译 hic.hi 自身 -> 字节码 B
  4) A == B（md5 一致）且退出码 0  =>  自举固定点成立
  5) 三缺陷对照：修复版(42/hi/42) vs 原始版(40/0/0)

注意：hic / hvm 源码内硬编码 /tmp 路径（Windows CRT 将其映射为 C:\\tmp），
本脚本负责在对应平台准备该目录。

用法：
    python3 compiler/bytecode-chain/verify_bootstrap.py [--hi <生产编译器>] [--out <输出目录>]
"""
import argparse
import hashlib
import os
import platform
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent

def _find_root(start: Path) -> Path:
    """向上查找交付根（兼容现行 bin/ 布局与旧版 03-Rust编译器 / hi_release 布局）。"""
    p = start
    for _ in range(8):
        if not p.exists():
            break
        # 现行布局：仓库根含 bin/ 与 stdlib/
        if (p / "bin").is_dir() and (p / "stdlib").is_dir():
            return p
        if (p / "03-Rust编译器" / "hi_release").exists():
            return p
        if (p / "hi_release").exists():
            return p.parent
        for child in p.iterdir():
            if child.is_dir() and child.name.startswith("Rust编译器") and (child / "hi_release").exists():
                return p
        if p.parent == p:
            break
        p = p.parent
    return start

def _find_default_hi(root: Path) -> Path:
    """按现行优先顺序定位生产编译器 hi。"""
    cands = []
    bindir = root / "bin"
    if bindir.is_dir():
        for v in ("hi_v0.1.18", "hi_v0.1.14", "hi_v0.1.12"):
            c = bindir / (v + EXE)
            if c.exists():
                cands.append(c)
        cands.extend(sorted(bindir.glob("hi_v*" + EXE), reverse=True))
    cands.extend([
        root / "compiler" / "hi-rust" / "target" / "release" / ("hi" + EXE),
        root / "hi_release" / "target" / "release" / ("hi" + EXE),
        root / "03-Rust编译器" / "hi_release" / "target" / "release" / ("hi" + EXE),
    ])
    for c in cands:
        if c.is_file():
            return c
    return cands[0] if cands else root / "bin" / ("hi_v0.1.18" + EXE)

EXE = ".exe" if platform.system() == "Windows" else ""
ROOT = _find_root(HERE)
BS = HERE if (HERE / "hic.hi").exists() else (ROOT / "compiler" / "bytecode-chain")
DEFAULT_HI = _find_default_hi(ROOT)


def log(msg):
    print(msg, flush=True)


def run(cmd, **kw):
    kw.setdefault("stdout", subprocess.PIPE)
    kw.setdefault("stderr", subprocess.STDOUT)
    kw.setdefault("text", True)
    kw.setdefault("errors", "replace")
    kw.setdefault("timeout", 300)
    return subprocess.run([str(c) for c in cmd], **kw)


def tmp_root():
    """hic/hvm 硬编码 /tmp；Windows 返回 C:\\tmp 并确保存在。"""
    if platform.system() == "Windows":
        d = Path("C:/tmp")
    else:
        d = Path("/tmp")
    d.mkdir(parents=True, exist_ok=True)
    return d


def md5(path: Path) -> str:
    h = hashlib.md5()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def main():
    ap = argparse.ArgumentParser(description="Hi 自举固定点一键验证")
    ap.add_argument("--hi", default=str(DEFAULT_HI))
    ap.add_argument("--out", default=str(HERE / "bootstrap_verify_out"))
    args = ap.parse_args()

    hi = Path(args.hi).resolve()
    out = Path(args.out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    t = tmp_root()
    src_hic = BS / "hic.hi"           # 当前修复版（历史快照 hic_fixed_v1.0.2.hi 之上继续演进）
    src_orig = BS / "hic_v1.0.0.hi"   # 原始版（== hic_orig_v1.0.1.hi）
    src_hvm = BS / "hvm_v1.0.0.hi"

    if not hi.exists():
        log(f"[错误] 生产编译器不存在: {hi}（可用 --hi 指定 bin/hi_v0.1.18）")
        return 2
    for f in (src_hic, src_orig, src_hvm):
        if not f.exists():
            log(f"[错误] 自举资产缺失: {f}")
            return 2

    log("=== Stage-0：编译 hic / hvm 为原生程序 ===")
    native = {}
    for key, src in (("hic", src_hic), ("hic_orig", src_orig), ("hvm", src_hvm)):
        dst = out / (key + EXE)
        r = run([hi, "build", src, "-o", dst])
        if r.returncode != 0 or not dst.exists():
            log(f"[失败] 编译 {src.name}: {r.stdout[-500:]}")
            return 1
        if not EXE:
            os.chmod(dst, 0o755)
        native[key] = dst
        log(f"  [OK] {dst.name}")

    inp = t / "hi_hic_input.hi"
    hib = t / "hi_bootstrap_prog.hib"

    # ---- 固定点 A/B ----
    log("=== A 级：hic 编译 hic.hi 自身 ===")
    shutil.copyfile(src_hic, inp)
    hib.unlink(missing_ok=True)
    r = run([native["hic"]], cwd=out)
    if r.returncode != 0 or not hib.exists():
        log(f"[失败] A 级编译: {r.stdout[-500:]}")
        return 1
    a = out / "A.hib"
    shutil.copyfile(hib, a)
    log(f"  [OK] {a.stat().st_size} bytes / {len(a.read_text(encoding='utf-8', errors='replace').splitlines())} 行")

    log("=== B 级：hvm 执行 A 再编译 hic.hi ===")
    shutil.copyfile(src_hic, inp)
    shutil.copyfile(a, hib)
    r = run([native["hvm"]], cwd=out)
    if r.returncode != 0:
        log(f"[失败] B 级 hvm 退出 {r.returncode}: {r.stdout[-500:]}")
        return 1
    b = out / "B.hib"
    shutil.copyfile(hib, b)

    ma, mb = md5(a), md5(b)
    log(f"  A md5 = {ma}")
    log(f"  B md5 = {mb}")
    fixed = (ma == mb)
    log(f"  [{'固定点成立' if fixed else '固定点不成立'}] A == B: {fixed}")

    # ---- 三缺陷对照 ----
    log("=== 三缺陷对照（修复版 vs 原始版）===")
    cases = [
        ("带参返回值 add(20,22)",
         "def add(a: int, b: int) -> int:\n    return a + b\ndef main():\n    r = add(20, 22)\n    print(r)",
         "42", "40"),
        ("字符串句柄 s=hi",
         "def main():\n    s = \"hi\"\n    print(s)",
         "hi", "0"),
        ("print 内函数调用",
         "def f() -> int:\n    return 42\ndef main():\n    print(f())",
         "42", "0"),
    ]
    all_ok = fixed
    for name, src, exp_fixed, exp_orig in cases:
        inp.write_text(src, encoding="utf-8")
        got = {}
        for key in ("hic", "hic_orig"):
            hib.unlink(missing_ok=True)
            run([native[key]], cwd=out)
            rr = run([native["hvm"]], cwd=out)
            got[key] = " ".join(rr.stdout.split())
        ok = (got["hic"] == exp_fixed and got["hic_orig"] == exp_orig)
        all_ok &= ok
        log(f"  [{'PASS' if ok else 'FAIL'}] {name}: 修复版=[{got['hic']}] 原始版=[{got['hic_orig']}]")

    log("")
    log(f"=== 总结: {'全部通过' if all_ok else '存在失败项'} ===")
    return 0 if all_ok else 1


if __name__ == "__main__":
    sys.exit(main())
