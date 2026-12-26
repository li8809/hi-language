"""第二档（中等）Python 参考实现。"""


def dist2(x: int, y: int) -> int:
    return x * x + y * y


def factorial(n: int) -> int:
    r = 1
    for i in range(2, n + 1):
        r *= i
    return r


def gcd(a: int, b: int) -> int:
    while b != 0:
        a, b = b, a % b
    return a


def lcm(a: int, b: int) -> int:
    return a // gcd(a, b) * b


def clamp(x: int, lo: int, hi: int) -> int:
    return lo if x < lo else (hi if x > hi else x)


def popcount(n: int) -> int:
    return bin(n).count("1")


def reverse8(n: int) -> int:
    return int(f"{n & 0xFF:08b}"[::-1], 2)


def main():
    print("dist2 =", dist2(3, 4))
    xs = [9, 3, 7, 1, 5]
    xs.sort()
    for x in xs:
        print(x)
    print("gcd =", gcd(12, 18))
    print("lcm =", lcm(12, 18))
    print("pow =", 2 ** 10)
    print("factorial =", factorial(6))
    print("clamp =", clamp(42, 0, 10))
    print("popcount =", popcount(255))
    print("is_power2 =", (256 > 0) and (256 & 255) == 0)
    print("reverse8 =", reverse8(1))
    print("hex =", hex(255))
    print("bin =", bin(5))
    print("bool_str_len =", len("true"))


if __name__ == "__main__":
    main()
