#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""0.2 原生 dict / strbuf 验证（任务 #8）。

三组：
  A 功能    dict 增删改查 / 自动扩容 / 墓碑回收 / 旧 API 兼容 / strbuf 可增长
  B 隔离    未用 dict/strbuf 的程序，IR 里不出现运行时定义（按需注入）
  C 基准    10 万键写入 + 10 万次查找：两端输出一致，打印耗时

用法: python3 tests/verify_native_types_0.1.8.py
"""
import os
import subprocess
import sys
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
HI = os.path.join(ROOT, "bin/" + "hi_v0.1.18" + (".exe" if sys.platform == "win32" else ""))
HIC = os.path.join(ROOT, "bin/" + "hic_v0.1.18" + (".exe" if sys.platform == "win32" else ""))
TMP = "/tmp/hi_native_types"
os.makedirs(TMP, exist_ok=True)


def run(exe, path, is_hi, timeout=120):
    env = dict(os.environ)
    if is_hi:
        env["HI_STDLIB"] = "stdlib"
    try:
        r = subprocess.run([exe, "run", path], cwd=ROOT, env=env,
                           capture_output=True, text=True,
                           encoding="utf-8", errors="replace", timeout=timeout)
        return r.returncode, r.stdout.strip(), r.stderr.strip()
    except subprocess.TimeoutExpired:
        return -99, "", "TIMEOUT"


def clean(out):
    keep = []
    for line in (out or "").split("\n"):
        if line.startswith("[hic]") or line.startswith("[hi]"):
            continue
        keep.append(line)
    return "\n".join(keep).strip("\n")


def same_ok(hi, hic):
    return hi[0] == 0 and hic[0] == 0 and clean(hi[1]) == clean(hic[1]) and clean(hi[1]) != ""


CASES = []


def case(tag, title, src, check=None):
    CASES.append((tag, title, src, check or same_ok))


# ---- A 组：功能 ------------------------------------------------------------
case("dict_core", "dict 增删改查 + 自动扩容 + 墓碑回收", '''def main():
    d: dict = dict_new(2)
    i = 0
    while i < 40:
        d = dict_put(d, concat("k", i2s(i)), concat("v", i2s(i)))
        i += 1
    print(dict_len(d), dict_cap(d) >= 64)
    print(dict_has(d, "k39"), dict_has(d, "k40"))
    print(dict_get(d, "k7"), dict_get_or(d, "zz", "def"))
    d = dict_put(d, "k7", "seven")
    print(dict_get(d, "k7"), dict_len(d))
    d = dict_del(d, "k7")
    print(dict_has(d, "k7"), dict_len(d))
    j = dict_to_json(d)
    print(j)
    free_str(j)
    ks = dict_keys_join(d, 44)
    print(len(ks))
    free_str(ks)
    i = 0
    while i < 40:
        d = dict_del(d, concat("k", i2s(i)))
        i += 1
    print(dict_len(d), dict_cap(d) >= 64)
    d = dict_put(d, "again", "1")
    print(dict_get(d, "again"), dict_len(d))
    dict_free(d)
''')

case("dict_legacy", "旧 API 兼容（use dict 的调用形态）", '''use "dict"
def main():
    d = dict_new(8)
    print(dict_cap(d), dict_used(d))
    d = dict_put(d, "a", "1")
    d = dict_put(d, "b", "2")
    d = dict_put(d, "a", "3")
    print(dict_used(d), dict_has(d, "b"), dict_has(d, "z"))
    v = dict_get(d, "a")
    print(v)
    free_str(v)
    ks = dict_keys_join(d, 44)
    print(ks)
    free_str(ks)
    j = dict_to_json(d)
    print(j)
    free_str(j)
    d = dict_del(d, "a")
    print(dict_has(d, "a"), dict_used(d))
    d = dict_put(d, "a", "9")
    w = dict_get(d, "a")
    print(w)
    free_str(w)
    print(dict_keys_concat(d))
    print(dict_full(d))
''')

case("strbuf_grow", "strbuf 可增长 + 单字节 + 整数 + 清空", '''def main():
    b: strbuf = strbuf_new(2)
    i = 0
    while i < 300:
        b = strbuf_append(b, "xy")
        i += 1
    b = strbuf_push(b, 90)
    b = strbuf_append_int(b, -12345)
    print(strbuf_len(b), strbuf_cap(b) >= 600)
    s = strbuf_str(b)
    print(byte(s, 0), byte(s, 599), byte(s, 600))
    t = alloc_bytes(8)
    k = 0
    while k < 7:
        byte_put(t, k, byte(s, strbuf_len(b) - 7 + k))
        k += 1
    byte_put(t, 7, 0)
    print(t)
    free_str(t)
    b = strbuf_clear(b)
    print(strbuf_len(b), len(strbuf_str(b)))
    strbuf_free(b)
''')

# ---- B 组：按需注入（IR 隔离）---------------------------------------------
NO_RT_SRC = '''def main():
    print(1 + 2)
'''

VARIANTS_SRC = '''def main():
    d: dict = dict_new(4)
    d = dict_put(d, "x", "1")
    b: strbuf = strbuf_new(4)
    b = strbuf_append(b, "z")
    print(dict_len(d), strbuf_len(b))
    dict_free(d)
    strbuf_free(b)
'''


def ir_text(exe, path, is_hi):
    env = dict(os.environ)
    if is_hi:
        env["HI_STDLIB"] = "stdlib"
    r = subprocess.run([exe, "ir", path], cwd=ROOT, env=env,
                       capture_output=True, text=True,
                       encoding="utf-8", errors="replace", timeout=120)
    return r.returncode, r.stdout


def check_isolation():
    p0 = os.path.join(TMP, "no_rt.hi")
    open(p0, "w", encoding="utf-8").write(NO_RT_SRC)
    ok = True
    for name, exe, is_hi in (("hi", HI, True), ("hic", HIC, False)):
        rc, ir = ir_text(exe, p0, is_hi)
        bad = ("@hi_dict_" in ir) or ("@hi_sbuf_" in ir)
        print(f"  [{name}] 未用 dict/strbuf 的 IR 含运行时: {bad} (rc={rc}, {len(ir)} B)")
        if rc != 0 or bad:
            ok = False
    p1 = os.path.join(TMP, "use_rt.hi")
    open(p1, "w", encoding="utf-8").write(VARIANTS_SRC)
    for name, exe, is_hi in (("hi", HI, True), ("hic", HIC, False)):
        rc, ir = ir_text(exe, p1, is_hi)
        has = ("@hi_dict_new" in ir) and ("@hi_sbuf_new" in ir)
        print(f"  [{name}] 用了 dict/strbuf 的 IR 含运行时定义: {has} (rc={rc}, {len(ir)} B)")
        if rc != 0 or not has:
            ok = False
    return ok


# ---- C 组：基准 ------------------------------------------------------------
BENCH_SRC = '''def main():
    d: dict = dict_new(8)
    i = 0
    while i < 100000:
        d = dict_put(d, concat("key", i2s(i)), "v")
        i += 1
    hit = 0
    i = 0
    while i < 100000:
        if dict_has(d, concat("key", i2s(i))) == true:
            hit += 1
        i += 1
    print(dict_len(d), hit)
    dict_free(d)
'''


def bench():
    p = os.path.join(TMP, "bench.hi")
    open(p, "w", encoding="utf-8").write(BENCH_SRC)
    res = {}
    for name, exe, is_hi in (("hi", HI, True), ("hic", HIC, False)):
        out_bin = os.path.join(TMP, f"bench_{name}")
        env = dict(os.environ)
        if is_hi:
            env["HI_STDLIB"] = "stdlib"
        b = subprocess.run([exe, "build", p, "-o", out_bin], cwd=ROOT, env=env,
                           capture_output=True, text=True, timeout=300)
        if b.returncode != 0:
            print(f"  [{name}] 构建失败: {b.stderr.strip()[:200]}")
            return False
        t0 = time.time()
        r = subprocess.run([out_bin], capture_output=True, text=True, timeout=120)
        dt = time.time() - t0
        res[name] = (r.returncode, r.stdout.strip(), dt)
        print(f"  [{name}] 10 万键 put + 10 万次 has = {dt*1000:.1f} ms  输出: {r.stdout.strip()}")
    ok = (res["hi"][0] == 0 and res["hic"][0] == 0
          and res["hi"][1] == res["hic"][1] == "100000 100000"
          and res["hi"][2] < 5.0 and res["hic"][2] < 5.0)
    return ok


def main():
    print("== 0.2 原生 dict / strbuf 验证（#8）")
    failed = 0
    print("\n-- A 组：功能（双端逐字一致）")
    for tag, title, src, check in CASES:
        p = os.path.join(TMP, f"{tag}.hi")
        open(p, "w", encoding="utf-8").write(src)
        hi = run(HI, p, True)
        hic = run(HIC, p, False)
        ok = check(hi, hic)
        if not ok:
            failed += 1
        print(f"  {tag:<14} {title:<34} {'OK' if ok else 'FAIL'}")
        if not ok or "-v" in sys.argv:
            print(f"    hi : rc={hi[0]} out={clean(hi[1])!r} err={hi[2][:160]!r}")
            print(f"    hic: rc={hic[0]} out={clean(hic[1])!r} err={hic[2][:160]!r}")
    print("\n-- B 组：按需注入（IR 隔离）")
    if not check_isolation():
        failed += 1
    print("\n-- C 组：10 万键基准")
    if not bench():
        failed += 1
    total = len(CASES) + 2
    passed = total - failed
    print(f"\n结果: {passed}/{total} 通过")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
