#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""hidiag —— 把 Hi 编译器的文本诊断转成结构化 JSON。

为什么需要它：
  0.1.8 的编译器只输出一行行中文文本，且中止于第一个错误：
      [类型错误] 第6行第12列: 参数类型不匹配：期望 int，实际 str
  机器（尤其是代码生成模型）无法稳定解析这种格式，也就无法自动修复。
  本工具把输出归一化成 {code, severity, file, line, col, message, hint}，
  并附带可机械执行的修复建议。

用法：
  python3 tools/hidiag/hidiag.py check  path/to/a.hi            # 文本模式（易懂）
  python3 tools/hidiag/hidiag.py check  path/to/a.hi --json     # JSON（给程序吃）
  python3 tools/hidiag/hidiag.py build  path/to/a.hi --json
  python3 tools/hidiag/hidiag.py run    path/to/a.hi --json
  python3 tools/hidiag/hidiag.py check  a.hi --compiler hic     # 指定自举编译器

退出码：0 = 编译/检查通过；1 = 有诊断；2 = 工具自身出错。
"""
import json
import os
import re
import subprocess
import sys

TOOL_VERSION = "1.0"
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

# 编译器定位：优先包内固定版本，其次 PATH
_EXE = ".exe" if os.name == "nt" else ""
COMPILERS = {
    "hi": ["bin/hi_v0.1.18" + _EXE, "bin/hi" + _EXE, "hi"],
    "hic": ["bin/hic_v0.1.18" + _EXE, "bin/hic" + _EXE, "hic"],
}

# [类型错误] 第6行第12列: 参数类型不匹配：期望 int，实际 str
RE_POS = re.compile(r"^\[(?P<kind>[^\]]+)\]\s*第(?P<line>\d+)行第(?P<col>\d+)列:\s*(?P<msg>.+)$")
# [TYPECK][E9] 不支持 elif，请改写为嵌套 if/else
RE_CODE = re.compile(r"^\[(?P<kind>[A-Z]+)\]\[(?P<code>E\d+)\]\s*(?P<msg>.+)$")
# /tmp/xxx/out.ll:140:13: error: invalid redefinition of function 'strlen'
RE_LLVM = re.compile(r"^(?P<file>[^:\s]+\.(?:ll|c|o)):(?P<line>\d+):(?P<col>\d+):\s*(?P<sev>error|warning|note):\s*(?P<msg>.+)$")
RE_OK = re.compile(r"^\[hi\]\s*检查通过")
RE_SUM = re.compile(r"^\[TYPECK\]\s*编译中止")
RE_HIC_STATUS = re.compile(r"^\[hic\]\s*(检查通过|检查未通过)")

# 中文诊断类别 → 稳定错误码
KIND_CODES = {
    "语法错误": "E_SYNTAX",
    "类型错误": "E_TYPE",
    "所有权错误": "E_OWNERSHIP",
    "IO错误": "E_IO",
    "代码生成错误": "E_CODEGEN",
    "链接错误": "E_LINK",
}

# 可机械执行的修复建议：模型会照抄提示，所以写得越具体越好
HINTS = [
    ("参数类型不匹配", "实参类型与形参不符：改用 i2s/s2i 转换，或确认是否该用 str 而非 int"),
    ("返回类型不匹配", "返回类型与签名不符：检查 return 的值类型，或修改 def 的 -> 标注"),
    ("无法推断变量", "补类型标注，如 xs: [int] = list_new(8)"),
    ("未定义的变量或函数", "检查拼写；跨文件符号需要 use \"模块名\"；标准库函数要确认模块已 use"),
    ("使用了已移动的值", "该值已被 move：①把这次使用放到最后 ②用 clone() 显式复制 ③仅读取改用 len()/print()"),
    ("列表下标越界", "下标超出 len() 范围；循环上界用 len(xs) 而不是常量"),
    ("不支持 elif", "把 elif 改为嵌套 if/else，或把条件反转后提前 return"),
    ("substring not found", "检查字符串操作的边界"),
    ("invalid redefinition", "extern 符号与编译器内部声明冲突：换一个 C 包装函数名，不要直接 extern 该符号"),
    ("Call parameter type does not match", "extern 形参宽度与 C 原型不符：Hi 的 int 是 i64，C 的 int 是 i32，优先改用 ptr/size_t 签名"),
]


def find_compiler(name):
    for rel in COMPILERS.get(name, []):
        p = os.path.join(ROOT, rel)
        if os.path.isfile(p) and os.access(p, os.X_OK):
            return p
    raise SystemExit(f"找不到编译器 {name}（尝试过 {COMPILERS.get(name)}）")


def hint_for(msg):
    for key, hint in HINTS:
        if key in msg:
            return hint
    return ""


def locate_code_line(path, keyword):
    """hic 的部分诊断不带行号（如 E9），用关键字在源码里反查，给模型一个可定位的行。"""
    try:
        with open(path, "r", encoding="utf-8", errors="replace") as f:
            for idx, ln in enumerate(f, 1):
                if ln.lstrip().startswith(keyword):
                    return idx
    except OSError:
        pass
    return 0


def parse_output(text, target_file):
    diags = []
    passed = False
    summary = ""
    for raw in text.splitlines():
        line = raw.strip()
        if not line:
            continue
        if RE_OK.match(line):
            passed = True
            continue
        if RE_SUM.match(line) or RE_HIC_STATUS.match(line):
            summary = (summary + " | " + line) if summary else line
            continue

        m = RE_POS.match(line)
        if m:
            kind = m.group("kind")
            msg = m.group("msg")
            diags.append({
                "severity": "error",
                "code": KIND_CODES.get(kind, "E_" + kind.upper()),
                "compiler_kind": kind,
                "file": target_file,
                "line": int(m.group("line")),
                "col": int(m.group("col")),
                "message": msg,
                "hint": hint_for(msg),
                "raw": raw,
            })
            continue

        m = RE_CODE.match(line)
        if m:
            msg = m.group("msg")
            line_no = 0
            if "elif" in msg:
                line_no = locate_code_line(target_file, "elif")
            diags.append({
                "severity": "error",
                "code": m.group("code"),
                "compiler_kind": m.group("kind"),
                "file": target_file,
                "line": line_no,
                "col": 0,
                "message": msg,
                "hint": hint_for(msg),
                "raw": raw,
            })
            continue

        m = RE_LLVM.match(line)
        if m:
            msg = m.group("msg")
            diags.append({
                "severity": "error" if m.group("sev") == "error" else "warning",
                "code": "E_BACKEND",
                "compiler_kind": "后端(" + m.group("sev") + ")",
                "file": m.group("file"),
                "line": int(m.group("line")),
                "col": int(m.group("col")),
                "message": msg,
                "hint": hint_for(msg),
                "raw": raw,
            })
            continue

        # 未识别的行：保留为 note，避免丢信息
        if line.startswith("[") or "error" in line.lower():
            diags.append({
                "severity": "note",
                "code": "E_UNPARSED",
                "compiler_kind": "",
                "file": target_file,
                "line": 0,
                "col": 0,
                "message": line,
                "hint": "",
                "raw": raw,
            })
    return passed, summary, diags


def run(cmd, compiler, args, as_json):
    exe = find_compiler(compiler)
    if not os.path.isfile(args[0]):
        raise SystemExit(f"文件不存在: {args[0]}")
    env = dict(os.environ)
    if compiler == "hi":
        env["HI_STDLIB"] = env.get("HI_STDLIB", os.path.join(ROOT, "stdlib"))
    r = subprocess.run([exe] + cmd + args, cwd=os.getcwd(), env=env,
                       capture_output=True, text=True, encoding="utf-8", errors="replace")
    raw = (r.stdout or "") + (("" if not r.stderr else "\n" + r.stderr))
    passed, summary, diags = parse_output(raw, os.path.abspath(args[0]))

    try:
        ver = subprocess.run([exe, "--version"], capture_output=True, text=True,
                             encoding="utf-8", errors="replace").stdout.strip()
    except Exception:
        ver = ""

    report = {
        "ok": r.returncode == 0,
        "tool": "hidiag",
        "tool_version": TOOL_VERSION,
        "compiler": compiler,
        "compiler_version": ver,
        "command": cmd[0],
        "file": os.path.abspath(args[0]),
        "exit_code": r.returncode,
        "checked_pass": passed,
        "diagnostics": diags,
        "error_count": sum(1 for d in diags if d["severity"] == "error"),
        "warning_count": sum(1 for d in diags if d["severity"] == "warning"),
        "summary": summary,
        "raw": raw.strip(),
    }

    if as_json:
        print(json.dumps(report, ensure_ascii=False, indent=2))
    else:
        head = "通过" if report["ok"] else "失败"
        print(f"[hidiag] {head} · {compiler} {ver} · {report['file']}")
        if not diags:
            print("  无诊断信息")
        for d in diags:
            loc = f"{d['line']}:{d['col']}" if d["line"] else "-"
            print(f"  [{d['code']}] {loc} {d['message']}")
            if d["hint"]:
                print(f"      ↳ 修复建议：{d['hint']}")
        if summary:
            print(f"  {summary}")
    return 0 if report["ok"] else 1


def main():
    argv = sys.argv[1:]
    if not argv or argv[0] in ("-h", "--help"):
        print(__doc__)
        return 2
    cmd = argv.pop(0)
    if cmd not in ("check", "build", "run", "ir"):
        print(f"未知子命令: {cmd}（可用 check/build/run/ir）")
        return 2
    as_json = "--json" in argv
    argv = [a for a in argv if a != "--json"]
    compiler = "hi"
    if "--compiler" in argv:
        i = argv.index("--compiler")
        compiler = argv[i + 1]
        del argv[i:i + 2]
    if not argv:
        print("缺少源文件参数")
        return 2
    return run([cmd], compiler, argv, as_json)


if __name__ == "__main__":
    sys.exit(main())
