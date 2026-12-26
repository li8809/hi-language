# stdlib v1.2 path/json 扩展测试的 Python 参考实现
import json as _json
import posixpath

p = "/a/b/report.tar.gz"
print("dir =", posixpath.dirname(p))
print("base =", posixpath.basename(p))
print("ext =", posixpath.splitext(p)[1])
print("stem =", posixpath.splitext(posixpath.basename(p))[0])

print("join =", posixpath.join("/a/b", "c.hi"))
print("abs1 =", posixpath.isabs("/a/b"))
print("abs2 =", posixpath.isabs("a/b"))

cfg = _json.loads('{"name": "hip", "version": "1.2.0", "n": 42}')
print("name =", cfg["name"])
print("ver =", cfg["version"])
print("num =", cfg["n"])
print("has name =", "name" in cfg)
print("has miss =", "missing" in cfg)
print("count =", len(cfg))
