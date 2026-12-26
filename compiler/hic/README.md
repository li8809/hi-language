# Hi 语言自举编译器本体（`compiler/hic/`）

本目录只保留**当前版本**的 `hic` LLVM 后端本体源码：

| 文件 | 说明 |
|---|---|
| `hic_llvm_v1.9.30_修复版.hi` | 当前 `hic` 本体源码（逻辑版本 **0.1.18**，21,345 行 / 316 `def`，1,033,287 B，md5 `945a0c4d2b7917bfe778578a0be1b1f6`） |

> 旧版历史快照（`hic_llvm_v1.6/v1.7/v1.9.28` 等）、`.bak` 备份、`构建工具/` 下的 v1.9.28 旧启动器与旧二进制、
> 旧 `生成脚本/` 及本目录重复的旧 `stdlib/` 子集均已作为**过期文件**从干净交付包中移除。
> 标准库唯一权威副本在仓库根目录 [`stdlib/`](../../stdlib/)；当前 Rust 启动器源码在 `../hic-launcher/`。

## 构建当前 `hic`

仓库的 `hic` 由两部分组成（缺一不可，需放在同一目录）：

1. **启动器** `bin/hic_v0.1.18`：由 `compiler/hic-launcher/`（Rust）`cargo build --release` 构建，负责定位 `_body`、准备 `stdlib` 工作目录、E13/闭包静态检查、调 `clang` 链接。
2. **本体** `bin/hic_v0.1.18_body`：由本目录本体源码经 `hi` 编译生成（支持 CLI：`build` / `run` / `ir` / `check` / `--version`）。

Linux 构建命令（在仓库根目录执行）：

```bash
cd compiler/hic-launcher && cargo build --release && cd ../..
cp compiler/hic-launcher/target/release/hic bin/hic_v0.1.18

HI_STDLIB=$PWD/stdlib bin/hi_v0.1.18 build compiler/hic/hic_llvm_v1.9.30_修复版.hi -o bin/hic_v0.1.18_body
```

使用示例：

```bash
./bin/hic_v0.1.18 --version          # hic 0.1.18 (Hi-written LLVM backend)
./bin/hic_v0.1.18 build hello.hi -o hello
./bin/hic_v0.1.18 run examples/test_easy.hi
./bin/hic_v0.1.18 ir hello.hi        # 输出 LLVM IR 到 stdout
./bin/hic_v0.1.18 check hello.hi      # 只做类型检查
```

自举固定点与本体历史架构详见 [`docs/技术文档/架构与自举链.md`](../../docs/技术文档/架构与自举链.md)。
