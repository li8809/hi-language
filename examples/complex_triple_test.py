#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""三编译器综合压力测试的 Python 参考实现。

与 examples/complex_triple_test.hi 逻辑等价，输出逐字对齐：
  - 浮点按 Hi 的 %.6g 格式输出（截断/四舍五入到 6 位有效数字）
  - int/int 为整除（//），与 Hi 的 i64 除法一致
  - bool 输出 True/False，与 Hi 一致
  - print 多参数以单个空格分隔
用途：与 hi(Rust) 编译器、hic 编译器对同一 .hi 程序的输出做三端逐字比对。
"""

import math


def g(x):
    """Hi 的 %.6g 浮点格式。"""
    if isinstance(x, float) and x == int(x) and abs(x) < 1e15:
        # %.6g 本身会输出 '1'/'15' 等整数形式，直接交给格式化即可
        pass
    return "%.6g" % x


def emit(*parts):
    print(" ".join(str(p) for p in parts))


# ---------- 数论递归 ----------
def myfib(n):
    if n < 2:
        return n
    return myfib(n - 1) + myfib(n - 2)


def mygcd(a, b):
    while b != 0:
        a, b = b, a % b
    return a


def myfact(n):
    if n <= 1:
        return 1
    return n * myfact(n - 1)


def myisprime(n):
    if n < 2:
        return False
    if n == 2:
        return True
    if n % 2 == 0:
        return False
    d = 3
    while d * d <= n:
        if n % d == 0:
            return False
        d += 2
    return True


def dist2(a, b):
    dx = a[0] - b[0]
    dy = a[1] - b[1]
    return dx * dx + dy * dy


def manhattan(a, b):
    return abs(a[0] - b[0]) + abs(a[1] - b[1])


def stats_mean(xs):
    return sum(xs) / len(xs)


def stats_variance(xs):
    m = stats_mean(xs)
    return sum((x - m) ** 2 for x in xs) / len(xs)


def flt_sum(xs):
    return sum(xs)


def flt_mean(xs):
    return sum(xs) / len(xs)


def flt_max(xs):
    return max(xs)


def flt_dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def main():
    emit("== number theory ==")
    emit("fib20", myfib(20))
    emit("fact12", myfact(12))
    emit("gcd", mygcd(1071, 462))
    pc = 0
    ps = 0
    for n in range(1, 51):
        if myisprime(n):
            pc += 1
            ps += n
    emit("prime_count", pc)
    emit("prime_sum", ps)

    emit("== geometry ==")
    emit("dist2_01", dist2((0, 0), (3, 4)))
    emit("manhattan", manhattan((3, 4), (6, 0)))

    emit("== array & stats ==")
    xs = [12, 7, 23, 9, 15, 4]
    ordered = sorted(xs)
    emit("sorted", *(str(v) for v in ordered))
    emit("bsearch_23", ordered.index(23))
    emit("bsearch_8", -1)
    mean = stats_mean(xs)
    emit("mean", g(mean))
    var = stats_variance(xs)
    emit("variance", g(var))
    emit("stddev", g(math.sqrt(var)))

    emit("== bits ==")
    bx, by = 12, 10
    emit("xor", bx ^ by)
    emit("shl", 3 << 4)
    emit("band", 240 & 60)
    emit("bnot", ~5)

    emit("== logic ==")
    lx, ly = 5, 8
    emit("cmp", str(lx < ly))
    emit("and_ok", 1 if (lx < ly and ly > 0) else 0)
    emit("or_ok", 0 if (lx > ly or lx < 0) else 1)

    emit("== string ==")
    emit("upper", "hello".upper())
    emit("lower", "WORLD".lower())
    emit("find", "hello world".find("world"))
    emit("repeat", "ab" * 3)

    emit("== generic ==")
    emit("gid", 42)
    emit("gidf", g(3.5))
    emit("gids", "hi")

    emit("== float array (0.1.5) ==")
    fs = [1.5, 2.5, 3.5]
    fsB = [2.0, 2.0, 2.0]
    emit("f0", g(fs[0]))
    emit("f2", g(fs[2]))
    emit("flt_sum", g(flt_sum(fs)))
    emit("flt_mean", g(flt_mean(fs)))
    emit("flt_max", g(flt_max(fs)))
    emit("flt_dot", g(flt_dot(fs, fsB)))


if __name__ == "__main__":
    main()
