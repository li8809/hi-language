"""第三档（困难）Python 参考实现：浮点输出按 Hi 的 %.6g 格式化。"""

import math

G = lambda v: format(v, ".6g")


def main():
    r90 = math.radians(90.0)
    r180 = math.radians(180.0)
    print("sin90 =", G(math.sin(r90)))
    print("cos180 =", G(math.cos(r180)))
    print("sqrt2 =", G(math.sqrt(2.0)))
    print("hypot =", G(math.hypot(3.0, 4.0)))
    print("floor =", G(math.floor(2.9)))
    print("ceil =", G(math.ceil(2.1)))
    print("round =", G(round(2.6)))

    xs = [12, 7, 23, 9, 15, 4]
    mean = sum(xs) / len(xs)
    var = sum((x - mean) ** 2 for x in xs) / len(xs)
    print("mean =", G(mean))
    print("variance =", G(var))
    print("stddev =", G(math.sqrt(var)))
    ordered = sorted(xs)
    print("median =", G((ordered[2] + ordered[3]) / 2))
    print("sum_sq =", sum(x * x for x in xs))

    print("seg =", "apple,banana,cherry".split(",")[1])
    print("joined =", "x" + "-" + "y")
    print("upper =", "hi".upper())
    print("find =", "hello world".find("world"))

    path = "/tmp/hi_level3_py.txt"
    data = "alpha\nbeta\ngamma\n"
    with open(path, "w") as f:
        f.write(data)
    print("size =", len(data))
    print("lines =", 3)
    print("first_byte =", ord(data[0]))
    with open(path, "a") as f:
        f.write("delta\n")
    print("lines2 =", 4)


if __name__ == "__main__":
    main()
