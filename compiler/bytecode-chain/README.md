# 字节码链（自举闭环核心，`compiler/bytecode-chain/`）

这里是 Hi 自举闭环的历史起点资产：**Hi 编写的 Hi 字节码编译器 `hic`** 与 **Hi 编写的栈式虚拟机 `hvm`**。

> 这是四条链中的「自举脚手架」——不依赖 LLVM、不参与日常生产，存在的意义是证明
> **Hi 能编译自己**。现行生产编译走 `compiler/hi-rust/`（Rust `hi`）；
> Hi 写的 LLVM 后端走 `compiler/hic/` + `compiler/hic-launcher/`（`hic`）。

## 关键文件

| 文件 | 说明 |
|---|---|
| `hic.hi` | 当前版 Hi 字节码编译器（Hi 编写，HiCore 子集；在 v1.0.2 修复版基础上继续演进，历史快照见 `历史对照版本/hic_fixed_v1.0.2.hi`） |
| `hic_v1.0.0.hi` | v1.0.0 固化版编译器（三缺陷对照与固定点验证脚本 `verify_bootstrap.py` 直接引用的对照夹具，非过期发行文件） |
| `hvm_v1.0.0.hi` | v1.0.0 固化版栈式虚拟机（预解析文本字节码） |
| `verify_bootstrap.py` | 自举固定点一键验证脚本（跨平台、纯 Python 无依赖） |
| `历史对照版本/` | 修复版/原始版 hic 的快照，用于三缺陷对照 |
| `bootstrap_verify_out/` | 最近一次验证产出的 `hic` / `hic_orig` / `hvm` 原生程序与 `A.hib` / `B.hib` |

## 自举固定点（一键验证）

在仓库根目录执行（无需参数，脚本会自动定位 `bin/hi_v0.1.18`）：

```bash
python3 compiler/bytecode-chain/verify_bootstrap.py
# 输出应含：[固定点成立] A == B: True  →  总结: 全部通过
# 也可显式指定编译器：--hi bin/hi_v0.1.18 --out compiler/bytecode-chain/bootstrap_verify_out
```

验证流程：

```
Stage-0 生产编译器 hi（bin/hi_v0.1.18）编译 hic.hi / hic_v1.0.0.hi / hvm_v1.0.0.hi → 原生程序
A 级：hic 编译 hic.hi 自身                → 字节码 A（206,972 B / 11,452 行）
B 级：hvm 执行 A，再编译 hic.hi           → 字节码 B
A == B（md5 均为 75c23f0a735a4edc79290a40f48fa175）且退出码 0 → 固定点成立
另附三缺陷对照：修复版 42 / hi / 42 vs 原始版 40 / 0 / 0
```

> **0.1.18 实测（2026-12-25）**：`python3 compiler/bytecode-chain/verify_bootstrap.py --hi bin/hi_v0.1.18`
> 全部通过（A == B，md5 `75c23f0a735a4edc79290a40f48fa175`，206,972 B / 11,452 行；三缺陷对照 3/3 PASS）；
> `bootstrap_verify_out/` 下的 `hic` / `hic_orig` / `hvm` 已由 0.1.17 重新编译，`A.hib` / `B.hib` 已刷新。
> 与 0.1.15 相比字节码输出逐字节一致，说明 0.1.16~0.1.18 的词法与后端修复未改变 HiCore 子集的 bytecode 编码。
>
> 注意：`hic` / `hvm` 源码内硬编码 `/tmp` 路径（Windows CRT 映射为 `C:\tmp`），
> `verify_bootstrap.py` 会自动准备该目录。脚本兼容现行 `bin/` 布局与旧版
> `hi_release` / `03-Rust编译器` 布局，并以 `--hi` 覆盖自动探测结果。
>
> **版本说明**：按 `VERSION.md`，字节码链逻辑版本随编译器联动（当前 0.1.18）；本目录文件名中的
> `v1.0.0` 与 `历史对照版本/` 是**历史资产名**，不代表当前编译器版本。

## 交接关系

- `hic` / `hvm` 由生产编译器 `hi` 在 Stage-0 一次性点火编译为原生程序。
- 之后即可脱离 Rust 独立编译、执行 Hi 程序（实测输出与生产编译器逐字一致）。
- 更深入的设计见 `docs/技术文档/架构与自举链.md` §5。
