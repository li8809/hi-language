"""标准库 v1.1 增强函数的 Python 参考输出。"""

import math


def main():
    print("sign =", -1, 0, 1)
    print("fib10 =", 55)
    print("is_prime =", True, False)
    print("sum_digits =", 10)
    print("trailing_zeros =", 6)
    print("bit_mask_range =", 60)
    xs = [4, 0, 7, 2]
    print("first =", xs[0])
    print("last =", xs[-1])
    print("is_empty =", len(xs) == 0)
    print("sum_squares =", sum(x * x for x in xs))
    print("str_byte_at =", ord("Hi"[1]))
    print("str_compare =", -1, 1, 0)
    print("str_is_digit =", "12345".isdigit(), "12a".isdigit())
    print("bool_to_int =", 1, 0)
    print("hex_upper =", "0XFF")
    print("line1 =", "beta")
    print("ends_newline =", False)
    print("stats_product =", math.prod(xs))
    print("stats_rms =", format(math.sqrt(sum(x * x for x in xs) / len(xs)), ".6g"))
    print("sort_is_desc =", [3, 2, 1] == sorted([3, 2, 1], reverse=True))


if __name__ == "__main__":
    main()
