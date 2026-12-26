#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""stdlib 双编译器有效性验证（v0.1.1，模块随版本增长）。

对每个模块调用代表性函数，用 hi(0.1.5) 与 hic(0.1.5) 分别编译运行，比对输出逐字一致。
0.1.5 新增 floatlist 用例（[float] 容器聚合），矩阵由 20 增至 21。
测试写法遵循 Hi 简化所有权：str 多次使用用 clone()；列表/含转义引号的 str 先存变量再传参，
避免触发"字面量直接作实参"的已知边界（见 历史限制项复核_0.1.0.md）。

用法: python3 tests/verify_stdlib_dual_v0.1.1.py
"""
import os, subprocess, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
HI = os.path.join(ROOT, "bin/" + "hi_v0.1.19" + (".exe" if sys.platform == "win32" else ""))
HIC = os.path.join(ROOT, "bin/" + "hic_v0.1.19" + (".exe" if sys.platform == "win32" else ""))
TMP = "/tmp/hi_stdlib_dual"
os.makedirs(TMP, exist_ok=True)

# (模块, 用例, Hi 源码)
CASES = [
 ("math", "整数与浮点", '''use "math"
def main():
    print(abs(-7))
    print(max(3, 9))
    print(pow(2, 10))
    print(factorial(5))
    print(gcd(12, 18))
    print(fib(10))
    print(is_prime(17))
    print(isqrt(81))
    print(fabs(-2.5))
    print(fsqrt(16.0))
'''),
 ("string", "字符串", '''use "string"
def main():
    a = "abcdef"
    print(str_upper("abc"))
    print(str_lower("ABC"))
    print(str_find(a, "cd"))
    print(str_contains(a, "cd"))
    print(str_starts_with(a, "ab"))
    print(str_ends_with(a, "ef"))
    print(str_sub(a, 1, 3))
    print(str_repeat("ab", 3))
    print(str_split_nth("a,b,c", 44, 1))
'''),
 ("convert", "类型转换", '''use "convert"
def main():
    print(to_str(123))
    print(to_int("456"))
    print(bool_str(true))
    print(bool_str(false))
'''),
 ("bits", "位运算", '''use "bits"
def main():
    print(bit_test(5, 2))
    print(bit_set(1, 2))
    print(popcount(7))
    print(is_power_of_two(16))
    print(rotl8(1, 3))
    print(trailing_zeros(8))
'''),
 ("path", "路径", '''use "path"
def main():
    p = "/a/b/c.txt"
    print(path_dirname(p))
    print(path_basename(p))
    print(path_ext(p))
    print(path_stem(p))
    print(path_join("/a/b", "c.hi"))
    print(path_is_abs("/a/b"))
'''),
 ("list", "标量返回(clone传参)", '''use "list"
def main():
    xs = [3, 1, 4, 1, 5]
    print(sum(clone(xs)))
    print(max_list(clone(xs)))
    print(min_list(clone(xs)))
    print(contains(clone(xs), 4))
    print(count(clone(xs), 1))
    print(index_of(clone(xs), 5))
    print(product(clone(xs)))
'''),
 ("stats", "统计", '''use "stats"
def main():
    xs = [1, 2, 3, 4]
    print(stats_sum(clone(xs)))
    print(stats_max(clone(xs)))
    print(stats_min(clone(xs)))
    print(stats_range(clone(xs)))
    print(stats_mean(clone(xs)))
'''),
 ("sort", "标量返回", '''use "sort"
def main():
    xs = [1, 3, 5, 7, 9]
    print(sort_binary_search(clone(xs), 7))
    print(sort_is_asc(clone(xs)))
    print(sort_nth(clone(xs), 2))
'''),
 ("json", "JSON 解析/序列化", '''use "json"
def main():
    s = "{\\"name\\": \\"demo\\", \\"n\\": 42, \\"ok\\": true, \\"tags\\": [\\"a\\",\\"b\\"]}"
    print(json_get_str(clone(s), "name"))
    print(json_get_int(clone(s), "n"))
    print(json_get_bool(clone(s), "ok"))
    print(json_count(clone(s)))
    print(json_array_len(clone(s), "tags"))
    print(json_quote("a\\"b"))
    print(json_num(42))
    print(json_true_false(true))
    print(json_object(["k", json_quote("v"), "n", "7"]))
    print(json_array(["1", json_quote("x")]))
    deep = "{\\"u\\": {\\"tags\\": [10, 20, 30]}}"
    print(json_path(clone(deep), "u.tags[1]"))
    print(json_path_str(clone(deep), "u.tags[0]"))
'''),
 ("semver", "版本比较/求解", '''use "semver"
def main():
    print(ver_cmp("1.2.0", "1.3.0"))
    print(ver_cmp("2.0.0", "1.9.9"))
    print(ver_satisfies("1.9.0", "^1.0.0"))
    print(ver_satisfies("2.0.0", "~1.0.0"))
    vlist = "1.0.0\\n1.5.0\\n2.0.0\\n1.9.0"
    print(ver_select(vlist, "^1.0.0"))
'''),
 ("hash", "哈希", '''use "hash"
def main():
    print(fnv1a32("hello"))
    print(djb2("hello"))
    print(checksum8("hello"))
    print(crc32("123456789"))
    print(crc32_hex("123456789"))
'''),
 ("csv", "CSV", '''use "csv"
def main():
    print(csv_fields("a,b,c"))
    print(csv_field("a,b,c", 1))
    q = "\\"a,b\\",c"
    print(csv_has_quotes(q))
'''),
 ("uuid", "UUID", '''use "uuid"
def main():
    print(uuid_from_seed(42))
'''),
 ("regex", "正则(回溯引擎)", '''use "regex"
def main():
    print(regex_match("a.c", "abc"))
    print(regex_match("a.c", "ac"))
    print(regex_match("ab*c", "abbbc"))
    print(regex_match("ab+c", "ac"))
    print(regex_match("ab?c", "ac"))
    print(regex_match("[a-z]+", "hello"))
    print(regex_match("[^0-9]+", "abc"))
    print(regex_match("\\\\d+", "12345"))
    print(regex_search("bc", "abcde"))
'''),
 ("time", "时间换算", '''use "time"
def main():
    print(time_hour(3661))
    print(time_minute(3661))
    print(time_hms(3661))
    print(time_is_leap(2024))
    print(time_days_in_month(2024, 2))
'''),
 ("random", "伪随机", '''use "random"
def main():
    print(rng_next(1))
    print(rng_below(1, 100))
    print(lcg_next(1))
    print(rng_float(1))
'''),
 ("map", "映射容器", '''use "map"
def main():
    m = map_new()
    m = map_put(clone(m), "a", "1")
    m = map_put(clone(m), "b", "2")
    print(map_get(clone(m), "a"))
    print(map_len(clone(m)))
    print(map_has(clone(m), "b"))
'''),
 ("io", "文件读写", '''use "io"
def main():
    p = "/tmp/hi_stdlib_io.txt"
    print(write_all(p, "hello"))
    print(read_all(p))
    print(file_size(p))
    print(file_exists(p))
'''),
 ("env", "环境变量", '''use "env"
def main():
    print(env_or("__HI_UNSET_X__", "dflt"))
    print(env_has("__HI_UNSET_X__"))
'''),
 ("dir", "目录", '''use "dir"
def main():
    print(dir_make("/tmp/hi_stdlib_dir"))
    print(dir_count("/tmp/hi_stdlib_dir"))
'''),
 ("string2", "查找替换填充(0.1.6)", '''use "string"
def main():
    s = "a-b-c-d"
    print(str_index_of(clone(s), "-", 1))
    print(str_last_index_of(clone(s), "-"))
    print(str_count_substr(clone(s), "-"))
    print(str_replace(clone(s), "-", "+"))
    print(str_replace_first(clone(s), "-", "="))
    print(str_trim_left("  hi  "))
    print(str_trim_right("  hi  "))
    print(str_pad_left("42", 5, 48))
    print(str_pad_right("42", 5, 46))
    print(str_split_count(clone(s), 45))
    print(str_hex_encode("Az"))
    print(str_hex_decode("417a"))
'''),
 ("base64", "Base64(0.1.6)", '''use "base64"
def main():
    print(base64_encode(""))
    print(base64_encode("f"))
    print(base64_encode("fo"))
    print(base64_encode("foo"))
    print(base64_encode("Hello, Hi!"))
    print(base64_decode("Zm9vYmFy"))
'''),
 ("sha256", "SHA-256(0.1.6)", '''use "sha256"
def main():
    print(sha256_hex(""))
    print(sha256_hex("abc"))
    print(sha256_hex("hello"))
    print(sha256_hex_upper("abc"))
'''),
 ("utf8", "UTF-8(0.1.6)", '''use "utf8"
def main():
    print(utf8_len("你好hi"))
    print(utf8_at("你好hi", 0))
    print(utf8_at("你好hi", 2))
    print(utf8_byte_len(20320))
    print(utf8_valid("你好"))
    print(utf8_prefix("你好hi", 2))
    e = utf8_encode(20320)
    print(utf8_decode_at(clone(e), 0))
'''),
 ("format", "格式化(0.1.6)", '''use "format"
def main():
    print(fmt_thousands(1234567))
    print(fmt_thousands(-9876543))
    print(fmt_zeropad(42, 6))
    print(fmt_percent(1, 8))
    print(fmt_bytes(512))
    print(fmt_bytes(1536))
    print(fmt_bytes(3145728))
    print(fmt_spacepad(7, 4))
'''),
 ("toml", "TOML 读取(0.1.6)", '''use "toml"
def main():
    t = "[package]\\nname = \\"demo\\"  # c\\nversion = \\"0.2.1\\"\\n\\n[dependencies]\\na = \\"1.0\\"\\nb = \\"2.0\\""
    print(toml_get_text(clone(t), "package", "name"))
    print(toml_get_text(clone(t), "package", "version"))
    print(toml_get_text(clone(t), "dependencies", "b"))
    print(len(toml_keys_text(clone(t), "dependencies")))
'''),
 ("color", "颜色(0.1.6)", '''use "color"
def main():
    c = rgb(11, 107, 203)
    print(rgb_hex(c))
    print(rgb_hex_upper(c))
    print(hex_rgb("#abc"))
    print(hex_rgb("zzz"))
    print(color_r(c), color_g(c), color_b(c))
    print(color_gray(c))
    print(rgb_hex(color_invert(c)))
    print(rgb_hex(color_lighten(c, 30)))
    print(rgb_hex(color_darken(c, 40)))
    print(rgb_hex(color_blend(rgb(0,0,0), rgb(255,255,255), 50)))
    print(rgb_hex(hsv_rgb(210, 95, 80)))
    print(color_hue(c), color_sat(c), color_val(c))
    print(color_distance(rgb(0,0,0), rgb(255,255,255)))
    print(color_css(c))
    pal = rainbow_list(4)
    print(rgb_hex(pal[0]))
    print(rgb_hex(pal[3]))
'''),
 ("canvas", "软件画布(0.1.7)", '''use "canvas"
use "color"
use "io"
def main():
    cv = canvas_new(64, 48)
    print(cv[0], cv[1])
    cv = canvas_fill(cv, rgb(255, 255, 255))
    cv = canvas_rect(cv, 4, 4, 20, 12, rgb(11, 107, 203))
    cv = canvas_frame(cv, 4, 4, 20, 12, rgb(0, 0, 0))
    cv = canvas_circle(cv, 44, 24, 10, rgb(242, 36, 36))
    cv = canvas_ring(cv, 44, 24, 15, rgb(30, 160, 60))
    cv = canvas_line(cv, 0, 47, 63, 30, rgb(120, 120, 120))
    cv = canvas_hline(cv, 0, 0, 64, rgb(200, 200, 200))
    cv = canvas_vline(cv, 63, 0, 48, rgb(200, 200, 200))
    print(cv[2 + 6 * 64 + 6] == rgb(11, 107, 203))
    print(cv[2 + 0 * 64 + 30] == rgb(200, 200, 200))
    print(cv[2 + 30 * 64 + 63] == rgb(200, 200, 200))
    grid = [0, 10, 8, 1, 0, 20, 8, 1]
    cv = canvas_rects(cv, grid, rgb(180, 180, 180))
    pts = [1, 1, 2, 2]
    cv = canvas_dots(cv, pts, rgb(9, 9, 9))
    boxes = [30, 30, 6, 6, 40, 30, 6, 6]
    cols = [rgb(10, 20, 30), rgb(40, 50, 60)]
    cv = canvas_rects_c(cv, boxes, cols)
    print(cv[2 + 32 * 64 + 32] == rgb(10, 20, 30))
    print(cv[2 + 32 * 64 + 42] == rgb(40, 50, 60))
    cv = canvas_to_ppm(cv, "/tmp/cv_dual.ppm")
    print(file_size("/tmp/cv_dual.ppm") > 0)
    cv = canvas_to_html(cv, "/tmp/cv_dual.html", "t")
    print(file_size("/tmp/cv_dual.html") > 0)
    cv = canvas_text(cv, 2, 2, "HI 9", rgb(0, 0, 0), 1)
    print(canvas_text_width("HI 9", 1))
    print(canvas_text_height(1))
    cv = canvas_blend(cv, 1, 1, rgb(255, 0, 0), 128)
    cv = canvas_rect_blend(cv, 0, 40, 64, 8, rgb(0, 0, 255), 100)
    print(cv[2 + 41 * 64 + 3])
    print(file_size("/tmp/cv_dual.ppm") > 0)
'''),
 ("svg", "SVG(0.1.6)", '''use "svg"
def main():
    body = svg_rect(10, 10, 40, 20, "#0b6bcb")
    body = concat(body, svg_circle(80, 20, 12, "#f22424"))
    body = concat(body, svg_line(0, 40, 120, 40, "#888888", 1))
    body = concat(body, svg_text(4, 36, 10, "a<b&c", "#333333"))
    body = concat(body, svg_polygon("4,44 20,44 12,58", "#0b6bcb"))
    doc = svg_doc(120, 60, body)
    print(len(doc))
    print(len(svg_escape("a<b&c>")))
    bars = svg_bars([3, 6, 2], 60, 40, "#0b6bcb", 2)
    print(len(svg_doc(60, 40, bars)))
'''),
 ("floatlist", "float 容器(0.1.5)", '''use "floatlist"
def main():
    xs = [1.5, 2.5, 3.5]
    print(xs[0])
    print(xs[2])
    print(flt_sum(clone(xs)))
    print(flt_mean(clone(xs)))
    print(flt_max(clone(xs)))
    print(flt_min(clone(xs)))
    ys = [2.0, 2.0, 2.0]
    print(flt_dot(clone(xs), ys))
    print(flt_sum_squares(clone(xs)))
'''),
 ("buf", "预分配构建器", '''use "buf"
def main():
    b = buf_new(32)
    b = buf_append(b, "Hello")
    b = buf_append_byte(b, 44)
    b = buf_append(b, "Hi")
    b = buf_append_int(b, 2026)
    print(buf_len(b), buf_room(b))
    s = buf_str(b)
    print(s)
    free_str(s)
    print(buf_ok(b), buf_cap(b))
    small = buf_new(2)
    small = buf_append(small, "abcd")
    print(buf_len(small), buf_fits(small, 4))
    big = buf_grow(small, 16)
    big = buf_append(big, "abcd")
    t = buf_str(big)
    print(t)
    free_str(t)
'''),
 ("dict", "哈希字典", '''use "dict"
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
'''),
 ("secure", "系统熵源令牌", '''use "secure"
def main():
    print(secure_ok())
    a = secure_hex(8)
    print(len(a))
    print(secure_eq(a, a))
    t = secure_token(20)
    print(len(t))
    g = secure_grouped(3, 4)
    print(len(g))
    print(secure_below(1))
    free_str(a)
    free_str(t)
    free_str(g)
'''),
 ("errors", "错误码约定", '''use "errors"
def main():
    print(err_ok(), err_not_found(), err_internal())
    print(err_is_ok(0), err_is_fail(404), err_retryable(429))
    print(err_is_client(404), err_is_server(500))
    print(err_from_rc(0), err_from_rc(9))
    print(err_from_lookup(-1), err_from_lookup(3))
    print(err_reason(404))
    print(err_reason_zh(500))
    m = err_message_of(400)
    print(len(m))
    free_str(m)
'''),
 ("string3", "v0.1.13 拼接/裁剪/判定", '''use "string"
def main():
    xs: [str] = ["a", "bb", "ccc"]
    j = str_join(xs, 45)
    print(j)
    free_str(j)
    print(str_insert("ac", 1, "b"))
    print(str_strip_prefix("foobar", "foo"), str_strip_suffix("foobar", "bar"))
    print(str_trim_char("__x__", 95))
    print(str_is_alpha("abc"), str_is_alnum("a1"), str_is_space("  "), str_is_upper("AB"), str_is_lower("ab"))
    print(str_title("hello world"))
    print(str_truncate("abcdefgh", 6, "..."))
    print(str_center("hi", 6, 46))
    print(str_levenshtein("kitten", "sitting"))
    print(len(str_repeat("ab", -3)), len(str_repeat("ab", 0)))
'''),
 ("math2", "v0.1.13 超越函数/组合", '''use "math"
def main():
    print(lcm(0, 0), lcm(4, 6), lcm(0, 5))
    print(fsin(0.0), fcos(0.0), fexp(0.0), flog(1.0), flog2(8.0))
    print(ffloor(2.7), fceil(2.1), fround(2.5))
    print(fpowf(2.0, 10.0), fmod(7.5, 2.0), fsign(-3.0))
    print(comb(10, 3), perm(5, 2), digit_count(12345), reverse_int(12300))
    print(is_square(144), is_square(145), is_coprime(9, 28))
'''),
 ("list2", "v0.1.13 插入/去重/轮转", '''use "list"
def main():
    xs = [3, 1, 4, 1, 5]
    ys = insert_at(clone(xs), 2, 9)
    print(len(ys), ys[2], ys[5])
    zs = remove_at(clone(xs), 1)
    print(len(zs), zs[0], zs[3])
    r = rotate_left(clone(xs), 2)
    print(r[0], r[4])
    w = zip_add(clone(xs), [10, 20, 30, 40, 50])
    print(w[0], w[4])
    u = unique(clone(xs))
    print(len(u), u[0], u[1], u[2], u[3])
    print(min_index(clone(xs)), max_index(clone(xs)))
    print(len(take(clone(xs), 2)), drop(clone(xs), 2)[0])
'''),
 ("stats2", "v0.1.13 分位/相关", '''use "stats"
def main():
    xs = [1, 2, 3, 4, 100]
    print(stats_percentile(clone(xs), 0), stats_percentile(clone(xs), 50), stats_percentile(clone(xs), 100))
    print(stats_percentile(clone(xs), 25))
    print(stats_mode([1, 2, 2, 3]))
    print(stats_covariance(clone(xs), [2, 3, 5, 7, 11]))
    print(stats_correlation(clone(xs), [2, 3, 5, 7, 11]))
'''),
 ("csv2", "v0.1.13 引号字段/写出", r"""
use "csv"
def main():
    line = "a,\"b,c\",\"he said \"\"hi\"\"\",d"
    print(csv_fields(line))
    print(csv_field(line, 0), csv_field(line, 1), csv_field(line, 2), csv_field(line, 3))
    print(csv_field(line, 4), csv_field(line, -1))
    xs = csv_parse(clone(line))
    print(len(xs), xs[1], xs[2])
    e = csv_escape("a,\"b\"")
    print(e)
    row = csv_row(xs)
    print(row)
"""),
 ("json2", "v0.1.13 unicode/美化", r"""
use "json"
def main():
    print(json_unescape("\\u0041\\u4f60\\u597d"))
    s = "{\"name\": \"hi\", \"n\": 42, \"f\": 1.5e2, \"a\": [1,2]}"
    print(json_get(s, "name"), json_get_int(s, "n"), json_get_float(s, "f"))
    print(json_type_of(s, "name"), json_type_of(s, "a"), json_type_of(s, "zz"))
    print(json_valid(s), json_valid("{\"a\": [1,2}"))
    p = json_pretty(s, 2)
    print(p)
"""),
 ("set", "v0.1.13 哈希集合", '''use "set"
def main():
    a = set_new(8)
    a = set_add(a, "x")
    a = set_add(a, "y")
    a = set_add(a, "x")
    print(set_len(a), set_has(a, "x"), set_has(a, "z"))
    b = set_new(8)
    b = set_add(b, "y")
    b = set_add(b, "z")
    u = set_union(clone(a), clone(b))
    print(set_len(u), set_has(u, "x"), set_has(u, "z"))
    it = set_inter(clone(a), clone(b))
    print(set_len(it), set_has(it, "y"), set_has(it, "x"))
    df = set_diff(clone(a), clone(b))
    print(set_len(df), set_has(df, "x"), set_has(df, "y"))
    print(set_is_subset(clone(it), clone(a)), set_equal(clone(a), clone(b)))
    ks = set_keys(clone(a), 44)
    print(len(ks))
    free_str(ks)
    c = set_del(clone(a), "x")
    print(set_len(c), set_has(c, "x"))
'''),
 ("heap", "v0.1.13 二叉最小堆", '''use "heap"
def main():
    h: [int] = list_new(0)
    h = heap_push(h, 5)
    h = heap_push(h, 1)
    h = heap_push(h, 7)
    h = heap_push(h, 3)
    print(len(h), heap_peek(h))
    h = heap_pop(h)
    print(heap_peek(h), len(h))
    xs = [9, 4, 7, 1, 8, 2]
    hh = heap_from(clone(xs))
    print(heap_peek(hh), len(hh))
    s = heap_sort(clone(xs))
    print(s[0], s[1], s[2], s[3], s[4], s[5])
'''),
 ("date", "v0.1.13 日期换算", '''use "date"
def main():
    print(date_to_days(1970, 1, 1), date_to_days(2000, 1, 1), date_to_days(1969, 12, 31))
    print(date_year(0), date_month(0), date_day(0))
    z = date_to_days(2026, 12, 19)
    print(date_year(z), date_month(z), date_day(z), date_weekday(z))
    s = date_iso(z)
    print(s)
    t = date_datetime(1797648326)
    print(t)
    print(date_is_leap(2000), date_is_leap(1900), date_is_valid(2024, 2, 29))
    print(date_days_in_month(2024, 2), date_days_in_month(2026, 4))
    a = date_add_days_iso(z, 30)
    print(a)
'''),
 ("log", "v0.1.13 分级日志", '''use "log"
def main():
    lg = log_new(1)
    print(log_get_level(lg))
    log_debug(lg, "hidden")
    log_info(lg, "hello")
    log_warn(lg, "careful")
    log_set_level(lg, 0)
    log_debug(lg, "visible")
    print(log_level_from_str("ERROR"), log_level_name(2))
    log_init(lg, "error")
    log_warn(lg, "skip")
    log_error(lg, "only")
'''),
 ("args", "v0.1.13 命令行解析", '''use "args"
def main():
    print(args_count())
    print(args_flag("verbose"), args_flag("quiet"))
    print(args_opt("port", "8080"), args_opt_int("retries", 3))
    print(args_pos_count())
'''),
 ("io2", "v0.1.13 io 存在性修复", '''use "io"
def main():
    print(file_exists("stdlib/io.hi"), file_exists("__missing_file_013__.hi"))
    print(file_size("stdlib/io.hi") > 0)
'''),
]

# 依赖外部环境的模块：cli 依赖 argv，net 依赖网络。单独标注。
SKIP_NOTE = "cli(依赖命令行参数)、net(依赖网络/本地服务) 由 tests/verify_net_v1.4.py 与独立脚本覆盖"


def run(exe, path, is_hi):
    env = dict(os.environ)
    if is_hi:
        env["HI_STDLIB"] = "stdlib"
    try:
        cmd = [exe, "run", path]
        r = subprocess.run(cmd, cwd=ROOT, env=env, capture_output=True, text=True,
                           encoding="utf-8", errors="replace", timeout=90)
        err = ("\n[stderr]" + r.stderr.strip()) if r.stderr.strip() else ""
        return (r.returncode, (r.stdout.strip() + err))
    except subprocess.TimeoutExpired:
        return (-99, "TIMEOUT")


def main():
    ok = 0
    rows = []
    for i, (mod, name, src) in enumerate(CASES):
        p = os.path.join(TMP, f"t{i:02d}.hi")
        with open(p, "w", encoding="utf-8") as f:
            f.write(src)
        hc, ho = run(HI, p, True)
        cc, co = run(HIC, p, False)
        good = (hc == 0 and cc == 0 and ho == co)
        ok += 1 if good else 0
        rows.append((mod, name, good, ho, co, hc, cc))

    print("=" * 92)
    print(f"{'模块':<9}{'用例':<20}{'结果':<7} 双端输出(逐字比对)")
    print("=" * 92)
    for mod, name, good, ho, co, hc, cc in rows:
        print(f"{mod:<9}{name:<20}{'OK' if good else 'FAIL':<7} {ho.replace(chr(10),' | ')}")
        if not good:
            print(f"{'':<9}{'':<20}{'':<7} [hi rc={hc}] / [hic rc={cc}] hic-> {co.replace(chr(10),' | ')}")
    print("=" * 92)
    print(f"逐模块有效性: {ok}/{len(CASES)} 通过（双端逐字一致且退出码 0）")
    print(f"未纳入自动矩阵: {SKIP_NOTE}")
    return 0 if ok == len(CASES) else 1


if __name__ == "__main__":
    sys.exit(main())
