#!/usr/bin/env python3
"""把 runtime/hi_rt.c 编译、清理为 stdlib/native_rt.ll。

清理规则（避免与主模块拼接时冲突）：
  1. 去掉 source_filename / target 行与所有 metadata（!...），
     目标模块自己带 triple/datalayout，不重复声明。
  2. attributes 组编号整体 +1000（主模块也从 #0 开始编号，会撞）。
  3. declare 行抽到单独文件 native_rt.decls：拼接时由两端编译器按
     「主模块里是否已经声明过该符号」决定是否补上
     （LLVM 对同一符号重复 declare 会报 invalid redefinition）。
  4. define 行保持原样（external linkage，符号名 hi_dict_*/hi_sbuf_*）。

用法：python3 runtime/gen_rt.py   （在项目根运行）
依赖：clang（LLVM 18）
"""
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "runtime" / "hi_rt.c"
OUT = ROOT / "stdlib" / "native_rt.ll"
DECLS = ROOT / "stdlib" / "native_rt.decls"
SHIFT = 1000


def main() -> int:
    raw = subprocess.run(
        [
            "clang", "-O2", "-S", "-emit-llvm",
            "-fno-stack-protector", "-fno-asynchronous-unwind-tables", "-g0",
            str(SRC), "-o", "-",
        ],
        check=True, capture_output=True, text=True,
    ).stdout

    lines = []
    decls = []
    for ln in raw.splitlines():
        s = ln.strip()
        if s.startswith("source_filename") or s.startswith("target ") or s.startswith(";"):
            continue
        if s.startswith("!"):
            continue
        # 行内 metadata 引用（-g0 下通常没有，保守处理）
        if re.search(r",\s*![A-Za-z]", ln):
            ln = re.sub(r",\s*![A-Za-z][^,)]*", "", ln)
        # attributes 组编号平移
        ln = re.sub(r"#(\d+)", lambda m: "#" + str(int(m.group(1)) + SHIFT), ln)
        if s.startswith("declare "):
            if ln not in decls:
                decls.append(ln)
        else:
            lines.append(ln)

    body = "\n".join(lines).strip() + "\n"
    OUT.write_text(body, encoding="utf-8")
    DECLS.write_text("\n".join(decls) + "\n", encoding="utf-8")
    print(f"wrote {OUT} ({len(body)} bytes, {len(lines)} lines)")
    print(f"wrote {DECLS} ({len(decls)} decls)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
