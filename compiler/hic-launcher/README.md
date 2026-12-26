# hic-launcher —— `hic` 启动器的 Rust 实现（当前版本 0.1.18）

`bin/hic_v0.1.18`（以及 Windows 重建后的 `bin/hic_v0.1.18.exe`）的 Rust 源码。
自 0.1.6 起用 Rust 启动器替代早期 Python 启动器，**目标是消除运行时依赖**：产物是零第三方 crate 的单文件，目标机不需要 Python。

## 职责与模块

| 文件 | 职责 |
|---|---|
| `src/main.rs` | `VERSION = "0.1.18"`；CLI 解析（`build/run/ir/check/web/app` 与 `--target` 等）；`find_backend` 优先定位同目录 `hic_v0.1.18_body`（Windows 自动补 `.exe`，向下兼容回退）；准备临时工作目录并合并 `HI_STDLIB`；调用本体出 IR、调 `clang`/`link` 链接并执行；WASM `web build/run` 与 APP `app build/run` |
| `src/infer.rs` | 泛型实参推断（如 `id(5)` → 显式泛型实参改写） |
| `src/staticcheck.rs` | 调用后端前的源码静态检查（E10 未定义函数、E13 常量下标越界、E14 等）与闭包 C 垫片（`hi_clo_p2i`/`hi_clo_i2p`）生成；解析本体 `[TYPECK] 编译中止` 输出转换为非零退出码 |
| `src/irharden.rs` | 整数 `sdiv/srem` 除零检查 IR 加固与 helper 注入 |

> 注意：**E13 常量越界与闭包 C 垫片等逻辑在启动器中**，因此日常使用必须经 `bin/hic_v0.1.18` 启动器调用，不要脱离启动器直接跑 `_body`（测试脚本 `tests/verify_regress_0.1.18.py` 等均走启动器）。

## 构建与安装

```sh
cd compiler/hic-launcher
cargo build --release          # 产物：target/release/hic（零第三方 crate，可离线编译）
cp target/release/hic ../../bin/hic_v0.1.18
# Windows：copy target\release\hic.exe ..\..\bin\hic_v0.1.18.exe
```

配套的 `_body` 由当前本体源码用 `hi` 编译得到（与本启动器放在同一目录）：

```sh
HI_STDLIB=$PWD/stdlib bin/hi_v0.1.18 build compiler/hic/hic_llvm_v1.9.30_修复版.hi -o bin/hic_v0.1.18_body
```

## 测试

```sh
cargo test --release           # 18 个单元测试（0.1.18 实测 18/18 通过）
```

端到端回归（在仓库根目录执行，均走 `bin/hic_v0.1.18` 启动器）：

```sh
python3 run_all.py                        # 21 组全量回归（0.1.18 实测 21/21 通过）
python3 tests/verify_bootstrap_hic.py     # A→B→C→D 自举固定点 B == C == D
python3 tests/verify_regress_0.1.18.py    # 0.1.18 回归护栏 20/20
```

## 环境变量与注意事项

- `bin/hic_v0.1.18_body` 必须与启动器 `bin/hic_v0.1.18` 同目录（候选名见 `src/main.rs` `find_backend`）。
- `HI_STDLIB` 支持多目录（Linux/macOS `:`、Windows `;`），内容会合并复制到临时工作目录的 `stdlib/`。
- `HI_LINKER` / `CC` 覆盖链接器；`HI_NO_CURL=1` 去掉 `-lcurl`；`HI_LINK_FLAGS` 追加/覆盖链接参数。
