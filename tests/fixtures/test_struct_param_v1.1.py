# v1.9.29 结构体参数回归测试的 Python 参考实现（结果比对标准）
class Point:
    def __init__(self, x, y):
        self.x = x
        self.y = y


def getx(p):
    return p.x


def add(a, b):
    return a.x + b.x + a.y + b.y


def mk(x, y):
    return Point(x, y)


def main():
    q1 = Point(3, 4)
    v = getx(q1)
    print("assign =", v)
    q2 = Point(3, 4)
    print("nested =", getx(q2))
    a1 = Point(3, 4)
    b1 = Point(5, 6)
    print("two params =", add(a1, b1))
    print("string safe =", "a,b(c)")
    s = mk(7, 8)
    print("struct ret =", s.x, s.y)
    q3 = Point(3, 4)
    print("mul =", getx(q3) * 2)


main()
