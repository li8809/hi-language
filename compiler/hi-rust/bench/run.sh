#!/usr/bin/env bash
# 真实负载基准：Hi(native, LLVM Aggressive) vs C(-O3 -march=native)
# 高精度计时见 bench/bench.py。本脚本仅负责编译 + 调用。
set -euo pipefail
cd "$(dirname "$0")/.."
BINDIR=/tmp/hi_bench_bin
mkdir -p "$BINDIR"

echo "[1/2] 编译 C 版 (cc -O3 -march=native)..."
cc -O3 -march=native bench/concat.c         -o "$BINDIR/c_concat"
cc -O3 -march=native bench/hash.c           -o "$BINDIR/c_hash"
cc -O3 -march=native bench/sort.c           -o "$BINDIR/c_sort"
cc -O3 -march=native bench/objects_contig.c -o "$BINDIR/c_objc"
cc -O3 -march=native bench/objects_ptr.c    -o "$BINDIR/c_objp"

echo "[2/2] 编译 Hi 版 (LLVM OptimizationLevel::Aggressive)..."
for f in concat hash sort objects; do
  ./target/release/hi build "bench/$f.hi" -o "$BINDIR/hi_$f" >/dev/null 2>&1
done

python3 "$(dirname "$0")/bench.py" "$BINDIR"
