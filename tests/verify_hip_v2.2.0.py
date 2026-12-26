#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""hip 2.2.0 双端回归：依赖递归 / hip.lock / --frozen / pack / verify / 版本管理。

流程：
  - 用 hi 与 hic 分别编译 tools/hip/hip_v2.2.0.hi；
  - 两端各自在独立临时目录与 HIP_HOME 下执行同一组场景；
  - 输出做路径归一化（zip 含时间戳，sha256 行归一化为 <HASH>），逐字比对。

用法：
    python3 tests/verify_hip_v2.2.0.py [--hi ...] [--hic ...] [-v]
"""
import argparse
import difflib
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "tools" / "hip" / "hip_v2.2.0.hi"


def build(compiler, out, env):
    return subprocess.run([str(compiler), "build", str(SRC), "-o", str(out)],
                          cwd=str(ROOT), env=env, capture_output=True, text=True, timeout=300)


def make_src(base: Path):
    # liba 1.0.0
    a = base / "liba"
    a.mkdir(parents=True)
    (a / "hip.toml").write_text(
        '[package]\nname = "liba"\nversion = "1.0.0"\ndescription = "lib a"\n'
        'hi = ">=0.1.6"\nentry = "liba.hi"\n\n[dependencies]\n')
    (a / "liba.hi").write_text('def main():\n    print("liba 1.0.0")\n')
    # libb 1.1.0 依赖 liba
    b = base / "libb"
    b.mkdir(parents=True)
    (b / "hip.toml").write_text(
        '[package]\nname = "libb"\nversion = "1.1.0"\ndescription = "lib b"\n'
        'hi = ">=0.1.6"\nentry = "libb.hi"\n\n[dependencies]\nliba = ">=1.0.0"\n')
    (b / "libb.hi").write_text('def main():\n    print("libb 1.1.0")\n')
    # app 0.2.0 依赖 libb + liba
    c = base / "app"
    c.mkdir(parents=True)
    (c / "hip.toml").write_text(
        '[package]\nname = "app"\nversion = "0.2.0"\ndescription = "demo app"\n'
        'hi = ">=0.1.6"\nentry = "app.hi"\n\n[dependencies]\nlibb = ">=1.0.0"\nliba = ">=1.0.0"\n')
    (c / "app.hi").write_text('def main():\n    print("app 0.2.0")\n')


def run(binary, args, cwd, home, env):
    e = dict(env, HIP_HOME=str(home))
    e.pop("HIP_PATH", None)
    p = subprocess.run([str(binary)] + args, cwd=str(cwd), env=e,
                       capture_output=True, text=True, timeout=120)
    return p.returncode, p.stdout, p.stderr


def scenario(binary, env, work):
    base = work / "base"
    home = work / "home"
    src = work / "src"
    cwd = work / "cwd"
    src.mkdir(parents=True)
    cwd.mkdir(parents=True)
    make_src(src)
    out = []

    def rec(label, args, home_override=None, check=True):
        rc, o, e = run(binary, args, cwd, home_override or home, env)
        out.append(f"== {label} rc={rc}")
        out.append(o)
        if e:
            out.append("STDERR:" + e)
        if check and rc != 0:
            out.append(f"!! UNEXPECTED FAIL rc={rc}")

    rec("version", ["--version"])
    rec("help", ["help"])
    rec("new", ["new", "demo"])
    rec("check", ["check", "demo/hip.toml"])
    rec("install-recurse", ["install", str(src / "app"), "--path", str(src)])
    lock_txt = (cwd / "hip.lock").read_text() if (cwd / "hip.lock").is_file() else ""
    out.append("lock-names=" + ",".join(ln.split()[0] for ln in lock_txt.splitlines() if ln))
    rec("list", ["list"])
    rec("list-all", ["list", "--all"])
    rec("versions", ["versions", "liba"])
    rec("info", ["info", "libb"])
    rec("resolve", ["resolve", "libb", ">=1.0.0"])
    rec("paths", ["paths"])
    rec("outdated", ["outdated"])
    rec("verify", ["verify"])

    # 打包 libb 并安装 zip 到全新环境
    zpath = work / "libb-1.1.0.zip"
    rec("pack", ["pack", str(src / "libb"), "-o", str(zpath)])
    out.append(f"zip_exists={zpath.is_file()}")
    home_zip = work / "home_zip"
    rec("install-zip", ["install", str(zpath), "--path", str(src)], home_override=home_zip)
    rec("zip-list", ["list"], home_override=home_zip)

    # 篡改已安装内容 -> verify 必须失败
    inst = home / "packages" / "liba-1.0.0" / "liba.hi"
    inst.write_text(inst.read_text() + "# tamper\n")
    rec("verify-tampered", ["verify"], check=False)
    rec("verify-tampered-rc", ["verify"], check=False)

    # 8 冻结安装：与锁一致通过；内容变更必须失败
    home_frozen = work / "home_frozen"
    rec("frozen-pass", ["install", str(src / "app"), "--frozen", "--path", str(src)],
        home_override=home_frozen)
    bad = work / "bad_src"
    shutil.copytree(src, bad)
    with open(bad / "app" / "app.hi", "a") as f:
        f.write("# changed\n")
    rec("frozen-hash-fail", ["install", str(bad / "app"), "--frozen", "--path", str(bad)],
        home_override=work / "home_frozen_bad", check=False)

    # 第二版本 + pin / active / paths / outdated
    src2 = work / "src2"
    shutil.copytree(src, src2)
    mf2 = src2 / "liba" / "hip.toml"
    mf2.write_text(mf2.read_text().replace('version = "1.0.0"', 'version = "1.2.0"'))
    rec("install-second-ver", ["install", str(src2 / "liba"), "--path", str(src2)])
    rec("list-all2", ["list", "--all"])
    rec("pin", ["pin", "liba", "1.0.0"])
    rec("active", ["active", "liba"])
    rec("outdated2", ["outdated"])
    rec("paths-pinned", ["paths"])

    rec("remove-all", ["remove", "libb"])
    rec("list-after-remove", ["list"])
    rec("remove-ver", ["remove", "liba", "1.2.0"])
    rec("list-all3", ["list", "--all"])
    rec("search", ["search", "lib"])
    rec("config-set", ["config", "registry", "local"])
    rec("config-get", ["config", "registry"])
    rec("doctor", ["doctor"])

    txt = "\n".join(out)
    for p, tag in ((work, "<WORK>"), (ROOT, "<ROOT>"), (Path.home(), "<USERHOME>")):
        txt = txt.replace(str(p), tag)
    txt = re.sub(r"sha256 = [0-9a-f]{64}", "sha256 = <HASH>", txt)
    return txt


# 功能性断言（不只比双端一致，还要结果本身正确）
EXPECT = [
    ("递归安装顺序 & hip.lock", "lock-names=app,liba,libb"),
    ("verify 全部 OK", "OK 3 | 失败 0"),
    ("pack 产出 zip", "zip_exists=True"),
    ("zip 安装含依赖", "== zip-list rc=0\n  liba 1.0.0\n  libb 1.1.0"),
    ("篡改后 verify 失败", "== verify-tampered rc=1\nOK app 0.2.0\nMISMATCH liba 1.0.0"),
    ("frozen 校验通过", "frozen 校验通过: app 0.2.0"),
    ("frozen 检测内容哈希", "== frozen-hash-fail rc=1\n[hip] frozen: 内容哈希不一致: app"),
    ("pin 切激活版本", "== active rc=0\n1.0.0"),
    ("outdated 对比锁与激活", "liba lock= 1.2.0 active= 1.0.0"),
    ("paths 遵循 pin",
     "== paths-pinned rc=0\n<WORK>/home/packages/app-0.2.0:<WORK>/home/packages/liba-1.0.0:<WORK>/home/packages/libb-1.1.0"),
    ("remove 全版本",
     "== list-after-remove rc=0\n  app 0.2.0\n  liba 1.0.0\n  liba 1.2.0\n[hip] 共 3 个包目录"),
    ("remove 单版本",
     "== list-all3 rc=0\n  app 激活= 0.2.0 已装=[ 0.2.0 ]\n  liba 激活= 1.0.0 已装=[ 1.0.0 ]"),
    ("search 命中", "== search rc=0\n  liba-1.0.0 | liba | lib a"),
]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--hi", default=str(ROOT / "bin" / ("hi_v0.1.18" + (".exe" if sys.platform == "win32" else ""))))
    ap.add_argument("--hic", default=str(ROOT / "bin" / ("hic_v0.1.18" + (".exe" if sys.platform == "win32" else ""))))
    ap.add_argument("-v", "--verbose", action="store_true")
    a = ap.parse_args()

    env = dict(os.environ, HI_STDLIB=str(ROOT / "stdlib"))
    work = Path(tempfile.mkdtemp(prefix="hipv21_"))
    try:
        bins = {}
        for tag, compiler in (("hi", a.hi), ("hic", a.hic)):
            out = work / f"hip_{tag}"
            r = build(compiler, out, env)
            if r.returncode != 0 or not out.exists():
                print(f"[失败] {tag} 编译 hip_v2.2.0.hi: rc={r.returncode}")
                print("  ", (r.stdout or r.stderr)[-400:])
                return 1
            bins[tag] = out

        res = {}
        for tag in ("hi", "hic"):
            w = work / f"run_{tag}"
            w.mkdir(parents=True)
            res[tag] = scenario(bins[tag], env, w)

        if res["hi"] == res["hic"]:
            # Windows 路径分隔符为 '\'，断言模板统一用 '/' 表示目录层级
            norm = res["hi"].replace("\\", "/") if os.name == "nt" else res["hi"]
            missing = [name for name, pat in EXPECT if pat not in norm]
            if missing:
                print("[hip] hip 2.2.0 断言失败:", ", ".join(missing))
                if a.verbose:
                    print(res["hi"])
                return 1
            n = sum(1 for ln in res["hi"].splitlines() if ln.startswith("== "))
            print(f"[hip] hip 2.2.0 {n} 场景双端逐字一致；{len(EXPECT)} 项结果断言通过")
            if a.verbose:
                print(res["hi"])
            return 0
        print("[hip] hip 2.2.0 双端存在差异：")
        for line in difflib.unified_diff(res["hi"].splitlines(), res["hic"].splitlines(),
                                         "hi", "hic", lineterm=""):
            print(line)
        return 1
    finally:
        shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
