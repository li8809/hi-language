#!/usr/bin/env sh
# 把仓库 bin/ 下的编译器复制成 Tauri 要求的 sidecar 命名（<name>-<target-triple>）。
# 用法：在 adapters/tauri/ 下执行  sh prepare_bins.sh
set -eu

HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
DEST="$HERE/src-tauri/binaries"

TRIPLE=$(rustc -vV | sed -n 's/^host: //p')
if [ -z "$TRIPLE" ]; then
  echo "未找到 rustc，无法确定 target triple" >&2
  exit 1
fi

mkdir -p "$DEST"
EXE=""
case "$TRIPLE" in *windows*) EXE=".exe" ;; esac

cp "$ROOT/bin/hi_v0.1.6" "$DEST/hi-$TRIPLE$EXE"
cp "$ROOT/bin/hic_v0.1.18_body" "$DEST/hic-$TRIPLE$EXE"

echo "target triple: $TRIPLE"
ls -l "$DEST"
echo
echo "注意：hic 的 name 映射到 hic_v0.1.18_body（原生本体）。Python 启动器 hic_v0.1.18"
echo "依赖目标机有 python3，不适合进桌面包；桌面宿主默认只用 hi。"
