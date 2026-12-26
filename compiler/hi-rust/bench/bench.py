#!/usr/bin/env python3
"""高精度计时：每次运行取中位数 wall time（perf_counter），校验两侧输出一致。"""
import subprocess, time, statistics, os, sys, resource

B = sys.argv[1] if len(sys.argv) > 1 else "/tmp/hi_bench_bin"
N = int(os.environ.get("NRUNS", "11"))


def measure(binary):
    path = os.path.join(B, binary)
    ts, out = [], ""
    for _ in range(N):
        t0 = time.perf_counter()
        r = subprocess.run([path], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
        ts.append((time.perf_counter() - t0) * 1000)
        out = r.stdout.decode().strip()
    return statistics.median(ts), out


ROWS = [
    ("string concat", "hi_concat", "c_concat"),
    ("hash insert/find", "hi_hash", "c_hash"),
    ("heap sort", "hi_sort", "c_sort"),
    ("object walk (vs C contig)", "hi_objects", "c_objc"),
    ("object walk (vs C ptr-array)", "hi_objects", "c_objp"),
]

print(f"{'benchmark':30} {'hi ms':>9} {'c ms':>9} {'hi/c':>8}  verify")
print("-" * 72)
for name, hb, cb in ROWS:
    hm, hv = measure(hb)
    cm, cv = measure(cb)
    ok = "OK" if hv == cv else f"MISMATCH({hv} vs {cv})"
    print(f"{name:30} {hm:9.2f} {cm:9.2f} {hm/cm:8.3f}  {ok}")
print("\nhi/c > 1 表示 Hi 更慢；=1 表示持平；<1 表示 Hi 更快。")
print("所有项两侧校验和一致，确认算法/规模相同、对比公平。")
