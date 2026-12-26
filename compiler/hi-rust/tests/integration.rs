//! 端到端集成测试：编译 examples 下的 .hi 程序，运行并校验输出。

use hi::driver::{build, compile_to_ir};
use std::process::Command;

fn compile_and_run(src: &str, name: &str) -> String {
    let out = format!("/tmp/hi_test_{}_{}", name, std::process::id());
    let src_path = format!("/tmp/hi_test_{}_{}.hi", name, std::process::id());
    std::fs::write(&src_path, src).unwrap();
    build(src, &out).unwrap_or_else(|e| panic!("编译失败 [{}]: {}", name, e));
    let result = Command::new(&out).output().expect("运行失败");
    let stdout = String::from_utf8_lossy(&result.stdout).to_string();
    let _ = std::fs::remove_file(&out);
    let _ = std::fs::remove_file(&src_path);
    stdout
}

#[test]
fn test_hello() {
    let out = compile_and_run("def main():\n    print(\"Hello, Hi!\")\n", "hello");
    assert_eq!(out.trim(), "Hello, Hi!");
}

#[test]
fn test_fib() {
    let out = compile_and_run(
        "def fib(n: int) -> int:\n    if n < 2:\n        return n\n    return fib(n - 1) + fib(n - 2)\n\ndef main():\n    print(fib(30))\n",
        "fib",
    );
    assert_eq!(out.trim(), "832040");
}

#[test]
fn test_arithmetic_and_types() {
    let out = compile_and_run(
        "def main():\n    x = 7\n    y = 3\n    print(x + y)\n    print(x - y)\n    print(x * y)\n    print(x / y)\n    print(x % y)\n",
        "arith",
    );
    let lines: Vec<&str> = out.trim().lines().collect();
    assert_eq!(lines, vec!["10", "4", "21", "2", "1"]);
}

#[test]
fn test_float() {
    let out = compile_and_run(
        "def main():\n    x: float = 3.5\n    y: float = 1.5\n    print(x + y)\n",
        "float",
    );
    assert_eq!(out.trim(), "5");
}

#[test]
fn test_struct() {
    let out = compile_and_run(
        "struct P:\n    x: int\n    y: int\n\ndef main():\n    p = P(3, 4)\n    print(p.x + p.y)\n",
        "struct",
    );
    assert_eq!(out.trim(), "7");
}

#[test]
fn test_array() {
    let out = compile_and_run(
        "def main():\n    a: [int; 3] = [10, 20, 30]\n    print(a[0])\n    a[1] = 99\n    print(a[1])\n",
        "array",
    );
    let lines: Vec<&str> = out.trim().lines().collect();
    assert_eq!(lines, vec!["10", "99"]);
}

#[test]
fn test_list_and_for() {
    let out = compile_and_run(
        "def main():\n    nums = [1, 2, 3, 4, 5]\n    total = 0\n    for n in nums:\n        total += n\n    print(total)\n    print(len(nums))\n",
        "list",
    );
    let lines: Vec<&str> = out.trim().lines().collect();
    assert_eq!(lines, vec!["15", "5"]);
}

#[test]
fn test_while() {
    let out = compile_and_run(
        "def main():\n    i = 5\n    while i > 0:\n        print(i)\n        i -= 1\n",
        "while",
    );
    let lines: Vec<&str> = out.trim().lines().collect();
    assert_eq!(lines, vec!["5", "4", "3", "2", "1"]);
}

#[test]
fn test_comparison_and_logic() {
    let out = compile_and_run(
        "def main():\n    print(3 < 5)\n    print(3 == 3)\n    print(true and false)\n    print(not false)\n",
        "logic",
    );
    let lines: Vec<&str> = out.trim().lines().collect();
    assert_eq!(lines, vec!["True", "True", "False", "True"]);
}

#[test]
fn test_ir_contains_expected() {
    let ir = compile_to_ir("def main():\n    print(\"hi\")\n", "m").unwrap();
    assert!(ir.contains("hi_main"));
    assert!(ir.contains("@main"));
}

#[test]
fn test_range() {
    let out = compile_and_run(
        "def main():\n    xs = range(4)\n    for x in xs:\n        print(x)\n",
        "range",
    );
    let lines: Vec<&str> = out.trim().lines().collect();
    assert_eq!(lines, vec!["0", "1", "2", "3"]);
}

#[test]
fn test_stdlib_math_and_list() {
    let out = compile_and_run(
        "use \"math\"\nuse \"list\"\n\ndef main():\n    print(abs(-7))\n    print(pow(2, 10))\n    print(factorial(5))\n    print(gcd(12, 18))\n    xs = [3, 1, 4, 1, 5]\n    print(sum(clone(xs)))\n    print(max_list(clone(xs)))\n    print(contains(clone(xs), 4))\n",
        "stdlib",
    );
    let lines: Vec<&str> = out.trim().lines().collect();
    assert_eq!(lines, vec!["7", "1024", "120", "6", "14", "5", "True"]);
}

#[test]
fn test_bootstrap_text_primitives() {
    // 文本处理原语：byte / concat / read_file / char / free_str
    let out = compile_and_run(
        "def main():\n    s = \"ABC\"\n    print(byte(s, 0))\n    print(byte(s, 2))\n    t = concat(\"foo\", \"bar\")\n    print(t)\n    print(len(t))\n    c = char(65)\n    print(c)\n    print(len(c))\n    free_str(t)\n    free_str(c)\n",
        "textprim",
    );
    let lines: Vec<&str> = out.trim().lines().collect();
    assert_eq!(lines, vec!["65", "67", "foobar", "6", "A", "1"]);
}

#[test]
fn test_bootstrap_lexer_runs() {
    // 用 Hi 写的词法器能编译并运行，产出统计（证明具备自举前端的文本处理能力）
    let out = compile_and_run(
        "def is_alpha(c: int) -> bool:\n    if c >= 97:\n        if c <= 122:\n            return true\n    return false\n\ndef main():\n    src = read_file(\"examples/hello.hi\")\n    n = len(src)\n    i = 0\n    count = 0\n    while i < n:\n        c = byte(src, i)\n        if is_alpha(c):\n            count += 1\n        i += 1\n    print(count)\n    free_str(src)\n",
        "blexer",
    );
    // hello.hi 中 ASCII 字母数量 > 0 即证明扫描有效
    let n: i64 = out.trim().parse().unwrap_or(0);
    assert!(n > 0, "词法扫描应统计到字母，实际 {}", n);
}

#[test]
fn test_move_error_rejected() {
    let result = compile_to_ir("def main():\n    s = \"x\"\n    t = s\n    print(s)\n", "m");
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("已移动"));
}

#[test]
fn test_bitwise_ops() {
    let out = compile_and_run(
        "def main():\n    print(6 & 3)\n    print(6 | 3)\n    print(6 ^ 3)\n    print(1 << 4)\n    print(256 >> 3)\n    print(~0)\n",
        "bitwise",
    );
    assert_eq!(out.trim().lines().collect::<Vec<_>>(), vec!["2", "7", "5", "16", "32", "-1"]);
}

#[test]
fn test_reassignment() {
    // 同作用域重复 name=expr 应视为重新赋值（Python 语义）
    let out = compile_and_run(
        "def main():\n    x = 1\n    x = 2\n    x = 3\n    print(x)\n",
        "reassign",
    );
    assert_eq!(out.trim(), "3");
}

#[test]
fn test_list_new() {
    let out = compile_and_run(
        "struct T:\n    v: int\ndef main():\n    xs: [int] = list_new(3)\n    xs[0] = 10\n    xs[2] = 30\n    print(xs[0] + xs[2])\n    ts: [T] = list_new(2)\n    ts[1] = T(7)\n    print(ts[1].v)\n",
        "listnew",
    );
    assert_eq!(out.trim().lines().collect::<Vec<_>>(), vec!["40", "7"]);
}

#[test]
fn test_stdlib_math_enhanced() {
    let out = compile_and_run(
        "use \"math\"\ndef main():\n    print(sum_to(10))\n    print(lcm(4, 6))\n    print(is_even(7))\n    print(factorial(5))\n    print(fabs(-3.5))\n    print(fpow(2.0, 10))\n    print(fclamp(5.0, 0.0, 3.0))\n",
        "mathenh",
    );
    assert_eq!(out.trim().lines().collect::<Vec<_>>(),
        vec!["55", "12", "False", "120", "3.5", "1024", "3"]);
}

#[test]
fn test_stdlib_string() {
    let out = compile_and_run(
        "use \"string\"\ndef main():\n    print(str_find(\"hello world\", \"world\"))\n    print(str_contains(\"abcdef\", \"cd\"))\n    print(str_starts_with(\"hello\", \"he\"))\n    print(str_ends_with(\"hello\", \"lo\"))\n    print(str_count_byte(\"banana\", 97))\n",
        "strlib",
    );
    assert_eq!(out.trim().lines().collect::<Vec<_>>(),
        vec!["6", "True", "True", "True", "3"]);
}

#[test]
fn test_stdlib_list_enhanced() {
    let out = compile_and_run(
        "use \"list\"\ndef main():\n    print(index_of([3, 1, 4], 4))\n    print(average([2, 4]))\n    r = reverse([1, 2, 3])\n    print(r[0])\n    print(r[2])\n    s = slice([1, 2, 3, 4], 1, 2)\n    print(s[0] + s[1])\n",
        "listenh",
    );
    assert_eq!(out.trim().lines().collect::<Vec<_>>(),
        vec!["2", "3", "3", "1", "5"]);
}

#[test]
fn test_stdlib_convert_io() {
    let out = compile_and_run(
        "use \"convert\"\nuse \"io\"\ndef main():\n    print(to_hex(255))\n    print(to_str(123))\n    print(s2i(\"678\"))\n    write_all(\"/tmp/hi_test_io_out.txt\", \"data\")\n    print(file_size(\"/tmp/hi_test_io_out.txt\"))\n",
        "convertio",
    );
    assert_eq!(out.trim().lines().collect::<Vec<_>>(),
        vec!["0xff", "123", "678", "4"]);
}

// ============ 并发（pthread 真线程）测试 ============

#[test]
fn test_concurrency_spawn_join() {
    let out = compile_and_run(
        "def square(x: int) -> int:\n    return x * x\ndef add(a: int, b: int) -> int:\n    return a + b\ndef main():\n    t1 = spawn square(7)\n    t2 = spawn square(9)\n    print(join(t1))\n    print(join(t2))\n    t3 = spawn add(20, 22)\n    print(join(t3))\n",
        "concur_spawn",
    );
    assert_eq!(out.trim().lines().collect::<Vec<_>>(), vec!["49", "81", "42"]);
}

#[test]
fn test_concurrency_scalar_types() {
    let out = compile_and_run(
        "def scale(x: float, k: float) -> float:\n    return x * k\ndef pick(ok: bool, a: int, b: int) -> int:\n    if ok:\n        return a\n    return b\ndef main():\n    hf = spawn scale(2.5, 4.0)\n    print(join(hf))\n    hb = spawn pick(true, 111, 222)\n    print(join(hb))\n",
        "concur_scalar",
    );
    assert_eq!(out.trim().lines().collect::<Vec<_>>(), vec!["10", "111"]);
}

#[test]
fn test_concurrency_parallel_results() {
    // 多任务并行，验证每个任务结果与串行一致（顺序无关）
    let out = compile_and_run(
        "def work(n: int) -> int:\n    return n * n + 1\ndef main():\n    h1 = spawn work(3)\n    h2 = spawn work(4)\n    h3 = spawn work(5)\n    r1 = join(h1)\n    r2 = join(h2)\n    r3 = join(h3)\n    print(r1 + r2 + r3)\n",
        "concur_parallel",
    );
    // 3^2+1=10, 4^2+1=17, 5^2+1=26 => 53
    assert_eq!(out.trim(), "53");
}

#[test]
fn test_concurrency_spawn_list_arg() {
    // 0.2 #11 起支持 spawn 传所有权对象（按值拷贝跨线程）；0.1.16 将原过时拒绝断言改为正向回归
    let src = "def f(x: [int]) -> int:\n    return len(x)\ndef main():\n    h = spawn f([1, 2, 3])\n    print(join(h))\n";
    let out = compile_and_run(src, "concur_spawn_list");
    assert_eq!(out.trim(), "3");
}

// ============ 原子计数 + 并行 for 测试 ============

#[test]
fn test_atomic_basic() {
    let out = compile_and_run(
        "def main():\n    h = atomic_new(0)\n    print(atomic_add(h, 5))\n    print(atomic_load(h))\n    atomic_store(h, 100)\n    print(atomic_load(h))\n",
        "atomic_basic",
    );
    assert_eq!(out.trim().lines().collect::<Vec<_>>(), vec!["5", "5", "100"]);
}

#[test]
fn test_atomic_concurrent_no_lost_update() {
    // 8 线程各加 1 万次，必须精确 80000（原子性，无丢失更新）
    let out = compile_and_run(
        "def worker(h: int, iters: int) -> int:\n    i = 0\n    while i < iters:\n        atomic_add(h, 1)\n        i += 1\n    return 0\ndef main():\n    h = atomic_new(0)\n    t1 = spawn worker(h, 10000)\n    t2 = spawn worker(h, 10000)\n    t3 = spawn worker(h, 10000)\n    t4 = spawn worker(h, 10000)\n    t5 = spawn worker(h, 10000)\n    t6 = spawn worker(h, 10000)\n    t7 = spawn worker(h, 10000)\n    t8 = spawn worker(h, 10000)\n    join(t1)\n    join(t2)\n    join(t3)\n    join(t4)\n    join(t5)\n    join(t6)\n    join(t7)\n    join(t8)\n    print(atomic_load(h))\n",
        "atomic_concurrent",
    );
    assert_eq!(out.trim(), "80000");
}

#[test]
fn test_parallel_for_atomic_sum() {
    // parallel for 捕获局部变量 h，8 分片并行累加 10 万次
    let out = compile_and_run(
        "def main():\n    h = atomic_new(0)\n    parallel for i in 100000:\n        atomic_add(h, 1)\n    print(atomic_load(h))\n",
        "pfor_atomic",
    );
    assert_eq!(out.trim(), "100000");
}

#[test]
fn test_parallel_for_result_equivalent() {
    // parallel for 各分片结果求和 == 串行求和
    let out = compile_and_run(
        "def main():\n    h = atomic_new(0)\n    parallel for i in 1000:\n        atomic_add(h, i)\n    print(atomic_load(h))\n",
        "pfor_sum",
    );
    // 0+1+...+999 = 499500
    assert_eq!(out.trim(), "499500");
}

// ============ 标准库扩展：stats / sort（v1.8）============

#[test]
fn test_stdlib_stats() {
    let out = compile_and_run(
        "use \"stats\"\n\ndef main():\n    xs = [5, 3, 8, 1]\n    print(stats_sum(clone(xs)))\n    print(stats_mean(clone(xs)))\n    print(stats_max(clone(xs)))\n    print(stats_min(clone(xs)))\n    print(stats_range(clone(xs)))\n    print(stats_count(clone(xs), 3))\n    print(stats_gcd_all([12, 18, 30]))\n",
        "stdlib_stats",
    );
    // [5,3,8,1]: sum=17 mean=4.25 max=8 min=1 range=7 count(3)=1 gcd(12,18,30)=6
    let lines: Vec<&str> = out.trim().lines().collect();
    assert_eq!(lines, vec!["17", "4.25", "8", "1", "7", "1", "6"]);
}

#[test]
fn test_stdlib_sort() {
    let out = compile_and_run(
        "use \"sort\"\n\ndef main():\n    xs = [5, 3, 8, 1, 3, 9]\n    asc = sort_asc(clone(xs))\n    print(asc[0], asc[1], asc[2], asc[3], asc[4], asc[5])\n    is_asc = sort_is_asc(clone(asc))\n    print(is_asc)\n    desc = sort_desc(clone(xs))\n    print(desc[0], desc[5])\n    r1 = sort_binary_search(clone(asc), 8)\n    r2 = sort_binary_search(asc, 7)\n    print(r1, r2)\n    n = sort_nth(clone(xs), 2)\n    print(n)\n",
        "stdlib_sort",
    );
    let lines: Vec<&str> = out.trim().lines().collect();
    assert_eq!(lines, vec![
        "1 3 3 5 8 9", "True", "9 1", "4 -1", "3",
    ]);
}

// ============ v1.8.1 回归：i64 大整数打印跨平台一致（Win64 LLP64 截断 bug）============

#[test]
fn test_i64_large_literal_print() {
    // Hi 的 int 是 i64；格式符必须是 %lld 而非 %ld（后者在 Windows LLP64 下 long=32bit 会截断）
    let out = compile_and_run(
        "def main():\n    print(5000000000)\n    print(3000000000)\n    print(2147483648)\n    print(499999500000)\n    print(10)\n",
        "i64_large_print",
    );
    let lines: Vec<&str> = out.trim().lines().collect();
    assert_eq!(lines, vec!["5000000000", "3000000000", "2147483648", "499999500000", "10"]);
}

#[test]
fn test_i64_large_arithmetic_print() {
    // 并发分治求和产生的 i64 大值（原 concurrent.hi 场景）
    let out = compile_and_run(
        "def range_sum(lo: int, hi: int) -> int:\n    s = 0\n    i = lo\n    while i < hi:\n        s = s + i\n        i += 1\n    return s\ndef main():\n    print(range_sum(0, 1000000))\n",
        "i64_large_arith",
    );
    assert_eq!(out.trim(), "499999500000");
}

#[test]
fn test_i2s_large_integer() {
    // i2s 内部 sprintf 也必须用 %lld
    let out = compile_and_run(
        "def main():\n    s = i2s(5000000000)\n    print(s)\n    free_str(s)\n",
        "i2s_large",
    );
    assert_eq!(out.trim(), "5000000000");
}

// ============ v1.9.0 新增：数学内置 / argv / 扩展标准库 ============

#[test]
fn test_math_builtins() {
    let out = compile_and_run(
        "def main():\n    print(sqrt(f64(16)))\n    print(floor(2.9))\n    print(ceil(2.1))\n    print(round(2.5))\n    print(absf(-3.5))\n    print(powf(2.0, 10.0))\n    print(sin(0.0))\n    print(cos(0.0))\n",
        "math_builtins",
    );
    assert_eq!(out.trim().lines().collect::<Vec<_>>(), vec!["4", "2", "3", "3", "3.5", "1024", "0", "1"]);
}

#[test]
fn test_stdlib_v19_extensions() {
    let out = compile_and_run(
        "use \"math\"\nuse \"stats\"\nuse \"sort\"\nuse \"string\"\nuse \"convert\"\n\ndef main():\n    print(isqrt(17))\n    print(hypot(3.0, 4.0))\n    print(stats_stddev([1, 2, 3, 4]))\n    print(stats_median([3, 1, 2]))\n    q = sort_heap([5, 3, 8, 1, 3, 9])\n    print(q[0], q[1], q[2], q[3], q[4], q[5])\n    s = str_trim(\"  hi  \")\n    print(s)\n    free_str(s)\n    r = str_reverse(\"abcde\")\n    print(r)\n    free_str(r)\n    b = to_bin(13)\n    print(b)\n    free_str(b)\n    o = to_oct(8)\n    print(o)\n    free_str(o)\n",
        "stdlib_v19",
    );
    assert_eq!(out.trim().lines().collect::<Vec<_>>(), vec![
        "4", "5", "1.11803", "2", "1 3 3 5 8 9", "hi", "edcba", "0b1101", "0o10",
    ]);
}

#[test]
// v1.9.8 回归：list/array 元素复合赋值 st[i] += / -= / *= / /= / %= 曾退化为 st[i] = rhs。
fn test_list_element_compound_assign() {
    let out = compile_and_run(
        "def main():\n    st = [10, 20, 30, 40, 42]\n    st[0] += 5\n    st[1] -= 3\n    st[2] *= 2\n    st[3] /= 4\n    st[4] %= 5\n    print(st[0], st[1], st[2], st[3], st[4])\n    a: [int; 3] = [1, 2, 3]\n    a[1] += 10\n    print(a[1])\n",
        "list_elem_compound",
    );
    assert_eq!(out.trim().lines().collect::<Vec<_>>(), vec!["15 17 60 10 2", "12"]);
}
