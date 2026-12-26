"""第一档（简单）Python 参考实现：作为 Hi 两个编译器的输出标准。"""


def fib(n: int) -> int:
    if n < 2:
        return n
    return fib(n - 1) + fib(n - 2)


def gcd(a: int, b: int) -> int:
    while b != 0:
        a, b = b, a % b
    return a


def is_even(n: int) -> bool:
    return n % 2 == 0


def main():
    total = sum(range(1, 101))
    print("sum_1_100 =", total)
    print("fib10 =", fib(10))
    print("gcd48_18 =", gcd(48, 18))
    print("is_even(7) =", is_even(7))
    s = "Hi" + "Language"
    print("len_str =", len(s))
    print("str =", s)
    t = str(255)
    print("i2s =", t)
    print("byte0_minus_48 =", ord(t[0]) - 48)


if __name__ == "__main__":
    main()
