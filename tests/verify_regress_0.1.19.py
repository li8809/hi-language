#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""0.1.19 / hip 2.4.1 专项回归：用户实测 15 项缺陷（bug-001 ~ bug-015）。

用法：python3 tests/verify_regress_0.1.19.py
"""
import http.server
import json
import os
import shutil
import socketserver
import stat
import subprocess
import sys
import tempfile
import threading
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BIN = ROOT / "bin"
EXT = ".exe" if sys.platform == "win32" else ""
HI = str(BIN / ("hi_v0.1.19" + EXT))
HIC = str(BIN / ("hic_v0.1.19" + EXT))
HIP_HI = str(BIN / ("hip_v2.4.1_hi" + EXT))
HIP_HIC = str(BIN / ("hip_v2.4.1_hic" + EXT))
ENV = dict(os.environ, HI_STDLIB=str(ROOT / "stdlib"))

passed = []
failed = []


def run(cmd, **kw):
    return subprocess.run(cmd, capture_output=True, text=True, env=ENV, **kw)


def check(name, cond, detail=""):
    if cond:
        passed.append(name)
        print(f"  [OK] {name} {detail}")
    else:
        failed.append(name)
        print(f"  [FAIL] {name} {detail}")


def dual_output(src, args=()):
    with tempfile.TemporaryDirectory() as td:
        f = Path(td) / "t.hi"
        f.write_text(src, encoding="utf-8")
        res = []
        for cc in (HI, HIC):
            out = Path(td) / ("a_" + Path(cc).name)
            b = run([cc, "build", str(f), "-o", str(out)])
            if b.returncode != 0 or not out.exists():
                res.append((b.returncode, b.stdout + b.stderr))
                continue
            r = run([str(out), *args])
            res.append((r.returncode, r.stdout + r.stderr))
        return res


def main():
    print("== 0.1.19 / hip 2.2.1 15 项缺陷专项回归 ==")

    # bug-001: hic 同时 use ≥4 个标准库模块（str 名与列表下标名跨模块冲突）
    b1 = dual_output("""use "json"
use "difflib"
use "string"
use "list"
def main():
    xs = [7, 8]
    print(xs[1])
""")
    check("bug-001 hic 多模块 E9 误报", b1 == [(0, "8\n"), (0, "8\n")], str(b1))

    # bug-002: hic print [int] 静默输出 1 -> 应与 hi 一致报错
    with tempfile.TemporaryDirectory() as td:
        f = Path(td) / "t.hi"
        f.write_text("def main():\n    xs = [10, 20, 30]\n    print(xs)\n", encoding="utf-8")
        rh = run([HI, "run", str(f)])
        rc = run([HIC, "run", str(f)])
        check("bug-002 hic print 列表静默错值",
              rh.returncode != 0 and rc.returncode != 0 and "print 不支持" in (rc.stdout + rc.stderr),
              f"hi={rh.returncode} hic={rc.returncode} hic_out={rc.stdout.strip()!r}")

    # bug-003: hi 多个 Result<str,str> 函数推断串味
    r3 = dual_output("""use "string"
def a() -> Result<str, str>:
    return err("A")
def b() -> Result<str, str>:
    x = a()?
    return err(concat("B:", x))
def main():
    r = b()
    print(is_err(r))
""")
    check("bug-003 hi 多 Result<str,str> 推断串味", r3 == [(0, "True\n"), (0, "True\n")], str(r3))

    # bug-004: hic not <call with args> 恒真
    r4 = dual_output("""def eq1(s: str) -> bool:
    return s == "yes"
def main():
    if not eq1("no"):
        print("A")
    if not eq1("yes"):
        print("B")
""")
    check("bug-004 hic not 带参调用恒真", r4 == [(0, "A\n"), (0, "A\n")], str(r4))

    # bug-005: argv() 连续取值互相覆盖
    r5 = dual_output("""def main():
    a = argv(1)
    b = argv(2)
    c = argv(3)
    print(concat(a, concat("/", concat(b, concat("/", c)))))
    print(a)
    print(b)
    print(c)
""", ("alpha", "beta", "gamma"))
    expect = (0, "alpha/beta/gamma\nalpha\nbeta\ngamma\n")
    check("bug-005 argv 共享缓冲区覆盖", r5 == [expect, expect], str(r5))

    # bug-006: json_array_len / json_array_get 对象数组
    r6 = dual_output("""use "json"
def main():
    s = "{\\"items\\": [{\\"a\\":1},{\\"a\\":2},{\\"a\\":3}]}"
    print(json_array_len(s, "items"))
    print(json_array_get(s, "items", 0))
    print(json_array_get(s, "items", 2))
    s2 = "{\\"tags\\": [\\"x\\",\\"y\\"]}"
    print(json_array_len(s2, "tags"))
    print(json_array_get(s2, "tags", 1))
""")
    e6 = (0, '3\n{"a":1}\n{"a":3}\n2\ny\n')
    check("bug-006 json 对象数组", r6 == [e6, e6], str(r6))

    # bug-007: hic 较大程序 LLVM IR 未定义 %LmNNN
    lines = ['use "string"', 'use "json"', 'use "list"', 'use "sort"', 'use "io"', 'use "time"']
    for k in range(560):
        lines += [f"def bigfn{k}(x: int) -> int:", "    if x > 0:", f"        return x + {k}", "    return 0"]
    lines += ["def main():", "    print(bigfn559(1))"]
    r7 = dual_output("\n".join(lines) + "\n")
    check("bug-007 hic 大程序 %LmNNN 未定义", r7 == [(0, "560\n"), (0, "560\n")], str(r7)[:200])

    # bug-008: match scrutinee 副作用重复求值
    r8 = dual_output("""def next_val() -> int:
    print("eval")
    return 7
def main():
    match next_val():
        case 1:
            print("one")
        case 2:
            print("two")
        case 7:
            print("seven")
        case _:
            print("other")
    match next_val():
        case 7:
            print("hit")
        case _:
            print("miss")
""")
    e8 = (0, "eval\nseven\neval\nhit\n")
    check("bug-008 match 副作用重复求值", r8 == [e8, e8], str(r8))

    # hip 专项（使用 hi 编译的 hip，双端二进制行为一致）
    with tempfile.TemporaryDirectory() as td:
        home = Path(td) / "hiphome"
        work = Path(td) / "work"
        work.mkdir()
        hipenv = dict(ENV, HIP_HOME=str(home))

        def hip(*args, cwd=work):
            return subprocess.run([HIP_HI, *args], capture_output=True, text=True, env=hipenv, cwd=cwd)

        # bug-015: hip --version 与实际工具链一致
        v = hip("--version")
        hv = run([HI, "--version"]).stdout.strip()
        cv = run([HIC, "--version"]).stdout.strip()
        check("bug-015 hip --version 一致性",
              "2.4.1" in v.stdout and "0.1.19" in v.stdout and
              "0.1.19" in hv and "0.1.19" in cv,
              f"hip={v.stdout.strip()} hi={hv} hic={cv}")

        # bug-012: hip new + pack 相对路径 zip
        p = hip("new", "demo")
        zp = hip("pack", "demo")
        zipf = work / "demo-0.1.0.zip"
        check("bug-012 hip new+pack 相对路径", p.returncode == 0 and zipf.exists() and zipf.stat().st_size > 0,
              f"zip={zipf.exists()} size={zipf.stat().st_size if zipf.exists() else 0}")

        # bug-009: hip install <URL>
        srvdir = Path(td) / "srv"
        srvdir.mkdir()
        shutil.copy(zipf, srvdir / "demo.zip")
        handler = lambda *a, **kw: http.server.SimpleHTTPRequestHandler(*a, directory=str(srvdir), **kw)
        httpd = socketserver.TCPServer(("127.0.0.1", 0), handler)
        port = httpd.server_address[1]
        th = threading.Thread(target=httpd.serve_forever, daemon=True)
        th.start()
        try:
            ins = hip("install", f"http://127.0.0.1:{port}/demo.zip")
            check("bug-009 hip install URL",
                  ins.returncode == 0 and (home / "packages" / "demo-0.1.0" / "hip.toml").exists(),
                  (ins.stdout + ins.stderr).strip()[:160])
        finally:
            httpd.shutdown()
            httpd.server_close()

        # bug-010: 含连字符包名
        hp = work / "grade-cli-1.0.0"
        hp.mkdir()
        (hp / "hip.toml").write_text('[package]\nname = "grade-cli"\nversion = "1.0.0"\nentry = "main.hi"\n', encoding="utf-8")
        (hp / "main.hi").write_text('def main():\n    print("grade")\n', encoding="utf-8")
        hi_pkg = hip("install", str(hp))
        info = hip("info", "grade-cli")
        check("bug-010 连字符包名解析",
              hi_pkg.returncode == 0 and "1.0.0" in info.stdout and "entry" not in info.stdout.split("entry 缺失"),
              (info.stdout + info.stderr).strip()[:160])

        # bug-011: 可执行位保留
        ex = work / "exec-pkg-2.0.0"
        ex.mkdir()
        (ex / "hip.toml").write_text('[package]\nname = "exec-pkg"\nversion = "2.0.0"\nentry = "run.sh"\n', encoding="utf-8")
        sh = ex / "run.sh"
        sh.write_text("#!/bin/sh\necho ok\n", encoding="utf-8")
        os.chmod(sh, 0o755)
        ie = hip("install", str(ex))
        dst = home / "packages" / "exec-pkg-2.0.0" / "run.sh"
        check("bug-011 hip install 保留可执行位",
              ie.returncode == 0 and dst.exists() and bool(dst.stat().st_mode & stat.S_IXUSR),
              f"mode={oct(dst.stat().st_mode & 0o777) if dst.exists() else 'missing'}")

        # bug-013: 卸载后 hip.lock 不残留（verify 不误报 MISSING）
        rm = hip("remove", "demo")
        vf = hip("verify")
        check("bug-013 hip.lock 残留误报 MISSING",
              rm.returncode == 0 and vf.returncode == 0 and "MISSING" not in vf.stdout,
              (vf.stdout + vf.stderr).strip()[:160])

        # bug-014: hip check 不强制 entry 字段与入口文件存在
        ck = work / "noentry"
        ck.mkdir()
        (ck / "hip.toml").write_text('[package]\nname = "noentry"\nversion = "1.0.0"\n', encoding="utf-8")
        c = hip("check", str(ck / "hip.toml"))
        check("bug-014 hip check entry 可选", c.returncode == 0, (c.stdout + c.stderr).strip()[:160])

    print(f"\n结果: {len(passed)}/15 通过")
    if failed:
        print("失败:", ", ".join(failed))
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
