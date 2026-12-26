import os, subprocess, hashlib, hmac, urllib.parse, bisect, collections, textwrap, configparser

import pathlib
R = str(pathlib.Path(__file__).resolve().parents[2])
env = dict(os.environ, HI_STDLIB=R + "/stdlib")

hi = []
exp = []

def lit(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n") + '"'

def emit_s(tag, expr, expected_val):
    hi.append(f'    e = emit("{tag}", {expr})')
    exp.append((tag, str(expected_val)))

def emit_i(tag, expr, expected_val):
    hi.append(f'    iv = {expr}')
    hi.append(f'    es = i2s(iv)')
    hi.append(f'    e = emit("{tag}", es)')
    hi.append('    free_str(es)')
    exp.append((tag, str(expected_val)))

def emit_b(tag, expr, expected_val):
    hi.append(f'    bv = {expr}')
    hi.append(f'    bs = bool_str(bv)')
    hi.append(f'    e = emit("{tag}", bs)')
    hi.append('    free_str(bs)')
    hi.append('    free_str(bv)' if False else '')
    exp.append((tag, "true" if expected_val else "false"))

# ===== url =====
for s in ["hello world", "a+b=c&d=1", "中文/路径?x=1#锚点", "~unreserved-._OK", "100%", "a%20b+c"]:
    hi.append(f'    u1 = url_quote({lit(s)})\n    u2 = url_quote_plus({lit(s)})\n    e = emit("UQ", u1)\n    e = emit("UQP", u2)')
    exp.append(("UQ", urllib.parse.quote(s, safe="-_.~")))
    exp.append(("UQP", urllib.parse.quote_plus(s)))
for s in ["%E4%B8%AD%20a+b", "plain", "a%2Fb%3Fc%3Dd"]:
    emit_s("UUD", f"url_unquote({lit(s)})", urllib.parse.unquote(s))
    emit_s("UDP", f"url_unquote_plus({lit(s)})", urllib.parse.unquote_plus(s))

qs_cases = ["a=1&b=hello%20world&b=2&empty=&noval&ch=%E4%B8%AD+%E6%96%87", "?x=10&y=20", ""]
for qi, qs in enumerate(qs_cases):
    pairs = [p for p in qs.lstrip("?").split("&") if p]
    emit_i("QC", f"url_query_count({lit(qs)})", len(pairs))
    pmap = {}
    for p in pairs:
        kk, vv = p.split("=", 1) if "=" in p else (p, "")
        kk, vv = urllib.parse.unquote_plus(kk), urllib.parse.unquote_plus(vv)
        if kk not in pmap:
            pmap[kk] = vv
    for k in ["b", "x", "empty", "noval", "ch", "missing"]:
        emit_s("QG", f"url_query_get({lit(qs)}, {lit(k)})", pmap.get(k, ""))
    for i in range(4):
        kv = urllib.parse.unquote_plus(pairs[i].split("=", 1)[0]) if i < len(pairs) else ""
        emit_s("QK", f"url_query_key({lit(qs)}, {i})", kv)

for u in [
    "HTTPS://User:pw@Example.COM:8443/a/b%20c?x=1&y=2#frag",
    "https://example.com",
    "http://127.0.0.1:8080/health?ok=1",
    "https://[::1]:9443/v1?q=a",
    "ws://socket.local/chat",
]:
    us = urllib.parse.urlsplit(u)
    emit_s("SC", f"url_scheme({lit(u)})", us.scheme.lower())
    h = us.hostname or ""
    if ":" in h:
        h = "[" + h + "]"
    emit_s("HO", f"url_host({lit(u)})", h.lower())
    if us.port: pv = us.port
    elif (us.scheme or "").lower() in ("https", "wss"): pv = 443
    elif (us.scheme or "").lower() in ("http", "ws"): pv = 80
    else: pv = -1
    emit_i("PO", f"url_port({lit(u)})", pv)
    emit_s("PA", f"url_path({lit(u)})", us.path or "/")
    emit_s("QY", f"url_query({lit(u)})", us.query)
    emit_s("FR", f"url_fragment({lit(u)})", us.fragment)

emit_s("UB", 'url_build("https", "api.example.com", 8443, "/v1/pkgs", "name=hip")', "https://api.example.com:8443/v1/pkgs?name=hip")
emit_s("UB", 'url_build("http", "localhost", 0, "", "")', "http://localhost/")

# ===== ini =====
ini_text = """# top comment
app_name = "My App #1"
version = 1.2.0
debug = yes
count = -42
bad_int = 12x
empty_val =

[server]
host = 0.0.0.0
port = 8080 ; inline comment
tls = OFF
banner = 'keep # and ; inside'

[server]
extra = dup-section-line

[database]
host = "127.0.0.1"
password = s3cr3t
"""
hi.append(f'    INI_S = {lit(ini_text)}')
# 手工期望值（configparser strict=False 对同名节会合并；我们的语义与 ini_get 首值相同，除全局节名 ""）
ini_expect_get = [
    ("", "app_name", "My App #1"),
    ("", "version", "1.2.0"),
    ("", "empty_val", ""),
    ("server", "port", "8080"),
    ("server", "tls", "OFF"),
    ("server", "banner", "keep # and ; inside"),
    ("server", "extra", "dup-section-line"),
    ("database", "host", "127.0.0.1"),
    ("database", "password", "s3cr3t"),
    ("database", "missing", ""),
]
for sec, key, val in ini_expect_get:
    emit_s("IG", f'ini_get(INI_S, {lit(sec)}, {lit(key)})', val)
for sec, key, want in [("", "app_name", True), ("server", "port", True), ("server", "nope", False), ("", "missing", False)]:
    emit_b("IHK", f'ini_has_key(INI_S, {lit(sec)}, {lit(key)})', want)
for sec, want in [("server", True), ("database", True), ("missing", False), ("", True)]:
    emit_b("IHS", f'ini_has_section(INI_S, {lit(sec)})', want)
emit_i("IGI", 'ini_get_int(INI_S, "server", "port", -1)', 8080)
emit_i("IGI", 'ini_get_int(INI_S, "", "count", 0)', -42)
emit_i("IGI", 'ini_get_int(INI_S, "", "bad_int", 99)', 99)
emit_b("IGB", 'ini_get_bool(INI_S, "", "debug", false)', True)
emit_b("IGB", 'ini_get_bool(INI_S, "server", "tls", true)', False)
emit_i("ISC", 'ini_sections_count(INI_S)', 3)  # server, server, database 三个节头
emit_s("ISA", 'ini_section_at(INI_S, 0)', "server")
emit_s("ISA", 'ini_section_at(INI_S, 2)', "database")
emit_i("IKC", 'ini_keys_count(INI_S, "server")', 5)  # host, port, tls, banner, extra（两段同名节合并）
emit_s("IKA", 'ini_key_at(INI_S, "server", 4)', "extra")

# ini_to_json 与 Python json 语义对比（重复节合并、同节首值）
import json

pyj = {}
for sec, key, val in ini_expect_get:
    pyj.setdefault(sec, {})
for sec in list(pyj.keys()):
    pass
# 按 ini 语义构造期望 JSON 结构
parsed = {}
cur = ""
for line in ini_text.splitlines():
    t = line.strip()
    if not t or t.startswith("#") or t.startswith(";"):
        continue
    if t.startswith("[") and t.endswith("]"):
        cur = t[1:-1].strip()
        parsed.setdefault(cur, {})
    elif "=" in t:
        k, v = t.split("=", 1)
        k = k.strip()
        if k not in parsed.setdefault(cur, {}):
            v = v.strip()
            # 去行尾注释（简化测试内行为）
            if v and (v[0] in "\"'" and v[-1] == v[0]):
                v = v[1:-1]
            else:
                for sep in (" ;", " #"):
                    if sep in v:
                        v = v.split(sep, 1)[0].strip()
            parsed[cur][k] = v

# ===== bisect =====
xs = [1, 2, 2, 2, 5, 9, 10]
xs_s = ",".join(map(str, xs))
hi.append(f'    BXS: [int] = [{xs_s}]')
for x in [0, 1, 2, 3, 9, 10, 11]:
    emit_i("BL", f"bisect_left(BXS, {x})", bisect.bisect_left(xs, x))
    emit_i("BR", f"bisect_right(BXS, {x})", bisect.bisect_right(xs, x))
    emit_b("BC", f"bisect_contains(BXS, {x})", x in xs)

# ===== deque =====
hi.append("    dq = deque_new(4)")
emit_i("DQL", "deque_len(dq)", 0)
hi.append("    b1 = deque_push_back(dq, 10)\n    b2 = deque_push_back(dq, 20)\n    b3 = deque_push_front(dq, 5)\n    b4 = deque_push_back(dq, 30)\n    b5 = deque_push_back(dq, 40)")
emit_b("DQLEN", "deque_is_full(dq)", True)
emit_i("DQPEEK", "deque_peek_front(dq)", 5)
emit_i("DQPEEK", "deque_peek_back(dq)", 30)
# deque_from [1,2,3] 测 pop
hi.append("    dqa = deque_to_array(dq)")
for di in range(4):
    emit_i("DQA", f"dqa[{di}]", [5,10,20,30][di])
hi.append("    v1 = deque_pop_front(dq)\n    v2 = deque_pop_back(dq)\n    b6 = deque_push_front(dq, 7)")
emit_i("DQPOPF", "v1", 5)
emit_i("DQPOPB", "v2", 30)
emit_i("DQPEEK", "deque_peek_front(dq)", 7)
emit_i("DQPEEK", "deque_peek_back(dq)", 20)

# ===== text =====
tw_s = "The quick brown fox jumps over the lazy dog"
emit_s("TW", "text_wrap(" + lit(tw_s) + ', 12)', "\n".join(textwrap.wrap(tw_s, 12, break_long_words=True, break_on_hyphens=False)))
emit_s("TW", 'text_wrap("abcdefghijk lmn", 4)', "\n".join(textwrap.wrap("abcdefghijk lmn", 4, break_long_words=True, break_on_hyphens=False)))
ti_in = "one\n\n two\n   \nthree"
emit_s("TI", "text_indent(" + lit(ti_in) + ', ">> ")', textwrap.indent(ti_in, ">> "))
ded_src = "    line1\n      line2\n\n    line3\n"
emit_s("TD", 'text_dedent(' + lit(ded_src) + ')', textwrap.dedent(ded_src))
emit_s("TTL", "text_trim_lines(" + lit("  a  \n\n   \n b\tc \n  ") + ")", "a\nb\tc")

# ===== hmac =====
hmac_vecs = [
    ("key", "The quick brown fox jumps over the lazy dog"),
    ("", ""),
    ("", "abc"),
    ("secret-key-2026", "中文消息体 payload=123&x=hello"),
    ("a" * 64, "exact block key"),
    ("b" * 65, "key longer than 64 bytes"),
    ("c" * 200, "very long key triggers sha256 compression"),
]
for k, m in hmac_vecs:
    want = hmac.new(k.encode(), m.encode(), hashlib.sha256).hexdigest()
    emit_s("HM", f'hmac_sha256_hex({lit(k)}, {lit(m)})', want)
    emit_b("HV", f'hmac_sha256_verify({lit(k)}, {lit(m)}, "{want}")', True)
    bad = ("0" if want[0] != "0" else "1") + want[1:]
    emit_b("HV", f'hmac_sha256_verify({lit(k)}, {lit(m)}, "{bad}")', False)

hi.append('    ij = ini_to_json(INI_S)\n    print("IJ|" + ij)\n    free_str(ij)')
src = """# 标准库新增模块（url / ini / deque / bisect / text / hmac）双编译器一致性测试
# 期望输出同时与 Python 官方标准库差分比对（生成脚本校验）。
use "url"
use "ini"
use "deque"
use "bisect"
use "text"
use "hmac"
use "convert"

def emit(tag: str, val: str) -> int:
    line = concat(tag, "|")
    line2 = concat(line, val)
    print(line2)
    free_str(line)
    free_str(line2)
    return 0

def main():
""" + "\n".join([l for l in hi if l != ""]) + "\n"

test_path = R + "/tests/stdlib/stdlib_cgo_py_diff_test.hi"
open(test_path, "w", encoding="utf-8", newline="\n").write(src)

_EXE = ".exe" if os.name == "nt" else ""
outputs = {}
for name, binname in [("hi", "hi_v0.1.18" + _EXE), ("hic", "hic_v0.1.18" + _EXE)]:
    p = subprocess.run([R + "/bin/" + binname, "run", test_path], env=env, capture_output=True, text=True, timeout=120)
    if p.returncode != 0:
        print(f"[{name}] FAILED rc={p.returncode}\nSTDERR:\n{p.stderr}\nSTDOUT:\n{p.stdout[:2000]}")
        raise SystemExit(1)
    outputs[name] = p.stdout

if outputs["hi"] != outputs["hic"]:
    a, b = outputs["hi"].splitlines(), outputs["hic"].splitlines()
    for i in range(max(len(a), len(b))):
        la = a[i] if i < len(a) else "<EOF>"
        lb = b[i] if i < len(b) else "<EOF>"
        if la != lb:
            print(f"DIFF hi/hic line {i}: {la!r} != {lb!r}")
            break
    raise SystemExit("hi 与 hic 输出不一致")

all_txt = outputs["hi"]
ij_pos = all_txt.rindex("\nIJ|") + 1
ij_line = all_txt[ij_pos:].strip()
norm_txt = all_txt[:ij_pos]
got_lines = [norm_txt]
print(f"双端逐字节一致 OK；期望记录数 {len(exp)}")
want_txt = "\n".join(f"{t}|{v}" for t, v in exp) + "\n"
mism = 0
if norm_txt != want_txt:
    gl = norm_txt.split("\n")
    wl = want_txt.split("\n")
    for i in range(max(len(gl), len(wl))):
        a = gl[i] if i < len(gl) else "<EOF>"
        b = wl[i] if i < len(wl) else "<EOF>"
        if a != b:
            print(f"TEXT MISMATCH at line {i}: got {a!r} expected {b!r}")
            mism += 1
            if mism > 15:
                break
obj = json.loads(ij_line[3:])
assert obj == parsed, f"ini_to_json 不符:\ngot={obj}\nexp={parsed}"
print("ini_to_json JSON 结构与 Python 解析一致 OK")
assert mism == 0, f"{mism} mismatches"
print("ALL DIFF TESTS PASSED (hi == hic == Python stdlib reference)")
