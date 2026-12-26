# `bin/` 目录说明（0.1.18 当前包）

> 说明：公开源码仓库不收录下表中的大二进制（全部由 `bin/` 下的构建命令或官方完整发布包提供）；本文件作为产物清单、md5 指纹与重建命令保留。

本目录**只包含当前 0.1.18 版本产物**：Linux x86-64 ELF（无后缀）+ Windows x64 PE64（`.exe`）+ 三个 C 兼容层/垫片源文件。
已剔除所有过期编译器、旧版 IDE/编辑器与历史 `.exe`（不再随附 `hi_v0.1.12~0.1.17`、`histudio_v0.1.2~0.1.5`、`hiide_v1.2~1.4.1`、`hip_v1.x~2.1` 或 0.1.15 旧 Windows `.exe`）。

## Linux x86-64 ELF（无后缀，当前 0.1.18）

| 文件 | 大小 | md5 | 说明 |
|---|---:|---|---|
| `hi_v0.1.18` | 110,013,424 B | `3db657c46dfef5759caa4ff7840ccd91` | 生产编译器 **0.1.18**（Rust + LLVM 18，纯静态链接 LLVM，无 `libLLVM.so` 依赖）；`./hi_v0.1.18 --version` → `hi 0.1.18` |
| `hic_v0.1.18` | 630,376 B | `a240f5f3386ca02b531c68beb85ffaeb` | 自举编译器 **0.1.18** Rust 启动器（优先加载同目录 `hic_v0.1.18_body`）；需与 `hic_v0.1.18_body` 同目录使用 |
| `hic_v0.1.18_body` | 1,046,792 B | `2a86049ccde265cbe6864c116174eecd` | 自举编译器 **0.1.18** 本体（Hi 编写，`hi_v0.1.18` 编译）；含 range 1~3 参、二维列表、块作用域 E15 等全部修复 |
| `histudio_v0.1.6` | 20,428,504 B | `62885e5cecd53e46cacbaf25e8f2ba16` | HiStudio 桌面 IDE **0.1.6**（Rust / egui，Linux ELF）；默认优先探测同目录 `hi_v0.1.18` / `hic_v0.1.18` |
| `hiide_v1.5.0_hi` | 85,096 B | `989c293abb6f5f966c57463906316819` | HiIDE 终端 IDE **1.5.0**（`hi_v0.1.18` 编译）；撤销栈 / 整词重命名 / 格式化；优先探测 `hi_v0.1.18` |
| `hiide_v1.5.0_hic` | 77,224 B | `7d73da36a2551ba20689ee03b3620983` | HiIDE 终端 IDE **1.5.0**（`hic_v0.1.18` 编译）；与 `hiide_v1.5.0_hi` 会话输出逐字一致 |
| `hip_v2.2.0_hi` | 106,576 B | `63a37b8d335370b07ca3171584cb7696` | hip 包管理器 **2.2.0**（`hi_v0.1.18` 编译）；依赖递归安装、`hip.lock`、`--frozen`、`pin` 等 |
| `hip_v2.2.0_hic` | 106,944 B | `fa7a05947a147239243a88aea56cea36` | hip 包管理器 **2.2.0**（`hic_v0.1.18` 编译）；与 `hip_v2.2.0_hi` 行为一致 |

## Windows x64 PE64（`.exe`，2026-12-25 在 Windows 11 x64 重建）

| 文件 | 大小 | md5 | 说明 |
|---|---:|---|---|
| `hi_v0.1.18.exe` | 83,547,136 B | `caad0a2edf24f7900d077e54f97f85ec` | 生产编译器 **0.1.18**（PE64，MSVC ABI）；`--version` → `hi 0.1.18` |
| `hic_v0.1.18.exe` | 530,944 B | `dea834db1964213f56b2d6ed9eb931d6` | 自举编译器启动器 **0.1.18**（PE64）；`--version` → `hic 0.1.18 (Hi-written LLVM backend)` |
| `hic_v0.1.18_body.exe` | 1,442,304 B | `5981687e540043989809c587ea1380ed` | 自举编译器本体 **0.1.18**（PE64，由 `hi_v0.1.18.exe` 自举构建） |
| `histudio_v0.1.6.exe` | 5,247,488 B | `0d30f375ed8deb88f2bdf7e4efa209fc` | HiStudio 桌面 IDE **0.1.6**（Rust/egui 原生 Windows 构建） |
| `hiide_v1.5.0_hi.exe` | 268,288 B | `94b0cdada6c602c10f88a87fb95340b4` | HiIDE 终端 IDE **1.5.0**（`hi_v0.1.18.exe` 编译；Windows `paths` 优先探测 `.exe`） |
| `hiide_v1.5.0_hic.exe` | 253,440 B | `5e8c8534de66f981d9360f319fe6ccee` | HiIDE 终端 IDE **1.5.0**（`hic_v0.1.18.exe` 编译）；双端会话逐字一致 |
| `hip_v2.2.0_hi.exe` | 288,256 B | `5646ce3243f22f6e820b9c2b15b57c9e` | hip 包管理器 **2.2.0**（`hi_v0.1.18.exe` 编译）；`--version` → `hip 2.2.0 (Hi 0.1.18 · 本地包管理 + 依赖锁 + 打包)` |
| `hip_v2.2.0_hic.exe` | 279,040 B | `54d606dd370af4c68ac972efc9faaac0` | hip 包管理器 **2.2.0**（`hic_v0.1.18.exe` 编译） |

## Windows 运行时源文件（双平台共用）

| 文件 | 大小 | md5 | 说明 |
|---|---:|---|---|
| `hi_shim.c` | 37,861 B | `5552e935b289bd04cd5a3bfc3007ced7` | 跨平台垫片源码（exec / dir / fs 等）；hic 本体直接链接 IR 时使用 |
| `win32_compat.c` | 15,797 B | `2d698260c0238c363e398e44936ab18c` | Windows MSVC 兼容层源码（pthread / socket 等）；Windows 构建时随编译器自动附带 |
| `win32_curl.c` | 8,330 B | `fad691467e5b7c2b2dad204c9366717f` | Windows WinHTTP curl 兼容实现源码；Windows 构建时自动附带 |

## 重建当前产物

- **0.1.18 编译器三件套**（Linux）：

  ```bash
  cd compiler/hi-rust && LLVM_SYS_180_PREFIX=/usr/lib/llvm-18 cargo build --release -j 2 && cd ../..
  cp compiler/hi-rust/target/release/hi bin/hi_v0.1.18
  cd compiler/hic-launcher && cargo build --release && cd ../..
  cp compiler/hic-launcher/target/release/hic bin/hic_v0.1.18
  HI_STDLIB=$PWD/stdlib bin/hi_v0.1.18 build compiler/hic/hic_llvm_v1.9.30_修复版.hi -o bin/hic_v0.1.18_body
  ```

- **HiIDE / hip 双端重建**（仓库根目录）：

  ```bash
  export HI_STDLIB=$PWD/stdlib
  bin/hi_v0.1.18  build tools/hiide/src/hiide_v1.5.0.hi -o bin/hiide_v1.5.0_hi
  bin/hic_v0.1.18 build tools/hiide/src/hiide_v1.5.0.hi -o bin/hiide_v1.5.0_hic
  bin/hi_v0.1.18  build tools/hip/hip_v2.2.0.hi -o bin/hip_v2.2.0_hi
  bin/hic_v0.1.18 build tools/hip/hip_v2.2.0.hi -o bin/hip_v2.2.0_hic
  ```

- **HiStudio 桌面 IDE 重建**：`cd ide/histudio-rs && cargo build --release && cp target/release/histudio ../../bin/histudio_v0.1.6`

- **Windows MSVC `.exe`**：本包已附带 2026-12-25 在 Windows 11 x64 重建的全部 0.1.18 `.exe`（上表）；如需复现，按根目录
  [`Windows适配说明.md`](../Windows适配说明.md) §1 命令即可**从零**重建 `hi_v0.1.18.exe`、`hic_v0.1.18.exe`、`hic_v0.1.18_body.exe`
  与当前 `hip` / HiIDE 1.5.0 / HiStudio 0.1.6 的 `.exe`（不依赖任何旧版 `.exe`）。
