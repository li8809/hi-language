# stdlib v1.2 env/dir 扩展测试的 Python 参考实现
import os
import pathlib
import subprocess

os.environ["HI_TEST_VAR"] = "hello-env"
print("env =", os.environ.get("HI_TEST_VAR", ""))
print("has =", bool(os.environ.get("HI_TEST_VAR", "")))
print("or =", os.environ.get("HI_TEST_MISSING", "fallback"))

d = pathlib.Path("/tmp/hi_dir_test_v1.2")
subprocess.run(["rm", "-rf", str(d)])
d.mkdir(parents=True)
print("mkdir rc =", 0)
(d / "b.txt").touch()
(d / "a.txt").touch()
names = sorted(p.name for p in d.iterdir())
print("count =", len(names))
print("first =", names[0])
print("second =", names[1])
subprocess.run(["rm", "-rf", str(d)])
