#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""已知缺陷追踪（0.1.8 → 0.1.8 修订）。

每个用例有两种期望：
  fixed  —— 两端都成功且输出逐字一致（缺陷已修，作为回归护栏）
  known  —— 仍以已知形态存在（断言具体表现，修好时本组会失败以提醒更新）

K1~K10 均已修好（K10 自 0.1.18 起 hic 结构体列表字段改为深拷贝快照，双端一致），全部作为 fixed 护栏。

用法: python3 tests/verify_known_issues_0.1.8.py
"""
import os
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
HI = os.path.join(ROOT, "bin/" + "hi_v0.1.19" + (".exe" if sys.platform == "win32" else ""))
HIC = os.path.join(ROOT, "bin/" + "hic_v0.1.19" + (".exe" if sys.platform == "win32" else ""))
TMP = "/tmp/hi_known_issues"
os.makedirs(TMP, exist_ok=True)


def run(exe, path, is_hi):
    env = dict(os.environ)
    if is_hi:
        env["HI_STDLIB"] = "stdlib"
    try:
        r = subprocess.run([exe, "run", path], cwd=ROOT, env=env,
                           capture_output=True, text=True,
                           encoding="utf-8", errors="replace", timeout=60)
        return r.returncode, r.stdout.strip(), r.stderr.strip()
    except subprocess.TimeoutExpired:
        return -99, "", "TIMEOUT"


CASES = []


def case(tag, title, src, expect, check=None):
    CASES.append((tag, title, src, expect, check))


def clean(out):
    """去掉 hic 自己的状态行，只留程序输出。"""
    keep = []
    for line in (out or "").split("\n"):
        if line.startswith("[hic]") or line.startswith("[hi]"):
            continue
        keep.append(line)
    return "\n".join(keep).strip("\n")


def same_ok(hi, hic):
    return hi[0] == 0 and hic[0] == 0 and clean(hi[1]) == clean(hic[1]) and clean(hi[1]) != ""


# ---- 已修复：K1 / K2 / K6 -------------------------------------------------
case("K1", "struct 的 [str] 字段（已修复）", '''struct D:
    keys: [str]
    n: int

def mk(cap: int) -> D:
    ks: [str] = list_new(cap)
    return D(ks, 0)

def put(d: D, k: str) -> D:
    d.keys[0] = k
    d.n = d.n + 1
    return d

def main():
    d = mk(4)
    d = put(d, "alpha")
    print(d.n)
    print(d.keys[0])
    print(len(d.keys))
''', "fixed", same_ok)


case("K2", "struct 的 str 字段原地写（已修复）", '''struct A:
    total: int
    data: str

def mkstr() -> str:
    b = alloc_bytes(8)
    byte_put(b, 0, 97)
    byte_put(b, 1, 98)
    byte_put(b, 2, 99)
    byte_put(b, 3, 0)
    return b

def add(a: A, v: int) -> A:
    a.total = a.total + v
    return a

def touch(a: A, c: int) -> A:
    byte_put(a.data, 0, c)
    return a

def main():
    a = A(0, mkstr())
    print(a.data)
    a = add(a, 7)
    a = add(a, 5)
    print(a.total)
    a = touch(a, 88)
    print(a.data)
    print(a.total)
''', "fixed", same_ok)


case("K6", "elif（已实现，两端一致）", '''def grade(n: int) -> str:
    if n >= 90:
        return "A"
    elif n >= 80:
        return "B"
    elif n >= 60:
        return "C"
    else:
        return "D"

def main():
    print(grade(95))
    print(grade(85))
    print(grade(70))
    print(grade(10))
''', "fixed", same_ok)


# ---- 已修复：K7 / K8 -----------------------------------------------------
case("K7", "struct 字段嵌套 struct（已修复）", '''struct Leaf:
    a: int
    s: str

struct Mid:
    leaf: Leaf
    m: int

struct Top:
    mid: Mid
    t: int

def build(s: str, n: int) -> Top:
    return Top(Mid(Leaf(n, s), n * 2), n * 3)

def pick(t: Top) -> str:
    return t.mid.leaf.s

def bump(t: Top) -> Top:
    u = t
    u.t = t.t + 1
    return u

def main():
    t = build("h", 5)
    print(t.mid.leaf.a)
    print(t.mid.leaf.s)
    print(t.mid.m)
    print(t.t)
    print(pick(t))
    u = bump(t)
    print(u.t)
    print(t.t)
    print(u.mid.leaf.s)
''', "fixed", same_ok)


case("K8", "struct 变量整体复制（已修复）", '''struct P:
    x: int
    y: int
    s: str

def clone_p(p: P) -> P:
    q = p
    q.x = p.x + 1
    return q

def main():
    p = P(1, 2, "aa")
    q = p
    print(q.x)
    print(q.y)
    print(q.s)
    q.x = 7
    print(p.x)
    print(q.x)
    r = clone_p(p)
    print(r.x)
    print(r.y)
    print(r.s)
''', "fixed", same_ok)


# ---- 已修复：K3 / K4 / K5 / K9 / K10 --------------------------------
case("K3", "extern 支持带位宽的 C 整数（ABI 包装，已修复）", '''extern "open"      c_open(path: ptr, flags: i32, mode: u32) -> i32
extern "close"     c_close(fd: i32) -> i32
extern "abs"       c_abs(x: i32) -> i32
extern "inet_addr" c_inet_addr(s: str) -> u32
extern "strlen"    c_strlen(s: str) -> size_t

def main():
    fd = c_open("/dev/null", 0, 0)
    print(fd > 0)
    print(c_close(fd))
    # 有符号扩展：abs(-5)=5；若误用 zext 会得到 4294967291
    print(c_abs(-5))
    # 无符号扩展：255.255.255.255 = 4294967295；若误用 sext 会得到 -1
    print(c_inet_addr("255.255.255.255"))
    # size_t 在 LP64 下与 int 同宽，只是标注、不生成包装
    print(c_strlen("hello"))
''', "fixed", same_ok)


case("K4", "clone 集合元素后 free 不再重复释放（已修复）", '''def main():
    xs: [str] = list_new(2)
    xs[0] = "abc"
    t = clone(xs[0])
    print(t)
    free_str(t)
    print(xs[0])
    print(len(xs))
''', "fixed", same_ok)


case("K5", "分支内 return 形参不再误报已移动（已修复）", '''def f(b: str, flag: bool) -> str:
    if flag == true:
        return b
    byte_put(b, 0, 66)
    return b

def main():
    s = alloc_bytes(4)
    byte_put(s, 0, 65)
    byte_put(s, 1, 0)
    print(f(s, false))
''', "fixed", same_ok)


case("K9", "[str] 形参装进 struct 返回不再双重释放（已修复）", '''struct D:
    ks: [str]
    n: int

def mk(xs: [str], m: int) -> D:
    return D(xs, m)

def main():
    xs: [str] = ["a", "b"]
    d = mk(xs, 1)
    print(len(d.ks))
    print(d.ks[0])
    print(xs[0])
''', "fixed", same_ok)


case("K10", "struct 字段接借用实参：双端深拷贝快照（0.1.18 修复）", '''struct D:
    ks: [str]
    n: int

def mk(xs: [str], m: int) -> D:
    return D(xs, m)

def main():
    xs: [str] = ["a", "b"]
    d = mk(xs, 1)
    print(d.ks[0])
    xs[0] = "z"
    print(d.ks[0])
    print(len(d.ks))
''', "fixed", same_ok)


def main():
    rows = []
    ok = 0
    for tag, title, src, expect, check in CASES:
        p = os.path.join(TMP, tag + ".hi")
        with open(p, "w", encoding="utf-8") as f:
            f.write(src)
        hi = run(HI, p, True)
        hic = run(HIC, p, False)
        try:
            passed = bool(check(hi, hic))
        except Exception:
            passed = False
        ok += 1 if passed else 0
        rows.append((tag, title, expect, passed, hi, hic))

    print("=" * 100)
    print(f"{'编号':<5}{'用例':<40}{'期望':<8}{'状态':<8}当前表现")
    print("=" * 100)
    for tag, title, expect, passed, hi, hic in rows:
        state = "通过" if passed else "失败"
        note = f"hi rc={hi[0]} out={clean(hi[1])[:24]!r} | hic rc={hic[0]} out={clean(hic[1])[:24]!r}"
        print(f"{tag:<5}{title:<40}{expect:<8}{state:<8}{note}")
        if not passed:
            print(f"{'':<5}{'':<40}{'':<8}{'':<8}详情 hi stderr={hi[2][:110]!r} / hic stderr={hic[2][:110]!r}")
    print("=" * 100)
    print(f"已知缺陷追踪: {ok}/{len(CASES)} 与预期一致")
    print("说明：fixed 用例是回归护栏——某天两端又出现差异，这一组会立刻失败。")
    return 0 if ok == len(CASES) else 1


if __name__ == "__main__":
    sys.exit(main())
