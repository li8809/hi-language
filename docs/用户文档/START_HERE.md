# Hi 语言 · 从这里开始

> 版本 **0.1.19**（2026-12-26）· **Linux x86-64 0.1.19 与 Windows x64 0.1.18 PE64 双平台预编译（Windows 待重建，含当前 IDE/hip/字节码链）** · 缩进语法 / 类型推断 / 简化所有权 / LLVM 原生码 / 完整自举（B == C == D）
> 双编译器（Rust `hi` + Hi 自写 `hic`）逐字一致 · **57 模块**标准库 · 纯 Hi 包管理器 `hip` 2.4.1（联网仓库 `https://hi.hitools.org/api/packages`）· Windows 原生兼容层

**0.1.19 重点更新**：用户实测 15 项缺陷全部修复（含 0.1.17 交接项收敛） —— `range` 1/2/3 参（含负步长）双端一致支持；二维嵌套列表 `[[T]]` 常用读写与 `len(a[i])` 双端对齐；块级词法作用域与未定义变量双端一致检查（E15）；结构体列表字段借用实参深拷贝快照（K10 修复，K1~K10 全部转为 fixed 护栏）；字符串字面量绑定可写副本与常量数组下标越界编译期检查。`run_all.py` 扩至 **25 组**。

> 0.1.17 要点：标准库 51 → **57 模块**（`base32`/`fnmatch`/`fractions`/`calendar`/`difflib`/`primes`）；词法 `0b/0o/0x`、`_` 分隔、`.5`、单引号字符串、复合位运算 `<<=` 等、`str += str`、`ashr`、`**` 返回 `float` 等双端对齐。

> 上版（0.1.16）要点：`match` 多分支/嵌套/多模式/缩进修复，闭包 `fn (` 带空格报 E10 修复，`True`/`False` 字面量兼容，`print` 不再把列表句柄当字符串打印。

这份文件是仓库导航。两分钟读完，你就知道项目是什么、目录怎么组织、该先看哪份文档。

---

## 一、Hi 是什么

Hi 是一门**静态编译**语言：`.hi` 源码经自研编译器直接生成原生可执行文件，无虚拟机、无解释开销。

```python
# hello.hi
def main():
    print("Hello, Hi!")
```

```bat
set HI_STDLIB=%CD%\stdlib
bin\hi_v0.1.18.exe run hello.hi      :: 生产编译器（Rust）
bin\hic_v0.1.18.exe run hello.hi        :: 自举编译器（Hi 写，启动器自动带 stdlib）
```

> 运行 `hi` / `hic build|run` 需要 `PATH` 中有 `clang.exe`（LLVM 18 包自带，Windows 下同时需要 MSVC 链接器 `link.exe` 与 Windows SDK；见 [`Windows适配说明.md`](../../Windows适配说明.md) §1）。

设计目标：**好写**（Python 缩进 + 类型推断）、**快**（LLVM 原生码）、**简化安全**（单一所有权 + 作用域自动释放）、**能自举**（Hi 写的编译器编译 Hi 自身，达成 IR 级固定点 **B == C == D**）。

---

## 二、目录结构

仓库开箱即用（当前 0.1.19 包）：`bin/` 含 **0.1.19 Linux x86-64 ELF**（无后缀：`hi_v0.1.19`、`hic_v0.1.19`、`hic_v0.1.19_body`、`hip_v2.4.1_hi/hic`、`hiide_v1.5.0_hi/hic`、`histudio_v0.1.6`）与 **0.1.18 Windows x64 PE64**（`.exe`：`hi_v0.1.18.exe`、`hic_v0.1.18.exe`、`hic_v0.1.18_body.exe`、`hip_v2.2.0_hi/hic.exe`、`hiide_v1.5.0_hi/hic.exe`、`histudio_v0.1.6.exe`，待 Windows 环境重建为 0.1.19），不含历史 `.exe`；macOS 可按 §三-2 从源码重建。

```
Hi-Language/
├── README.md                    # 总入口（能力矩阵、快速开始、验证结果）
├── VERSION.md                   # 版本号唯一权威来源
├── CHANGELOG.md                 # 逐版本变更
├── Windows适配说明.md           # Windows 构建环境、产物清单、兼容层/垫片与修复要点
├── run_all.py                   # 一键全量回归
│
├── compiler/
│   ├── hi-rust/                 # 生产编译器 hi（Rust + LLVM 18：loader/lexer/parser/typeck/borrowck/codegen）
│   ├── hic/                     # 自举编译器本体（Hi 源码，21,345 行 / 316 def）
│   └── bytecode-chain/          # 字节码链与自举验证（逻辑版本 0.1.19，A==B md5 `75c23f0a…`）
│
├── stdlib/                      # 标准库单一权威副本（57 模块，纯 Hi；含 set/heap/date/log/args、url/ini/deque 等 6 模块与 base32 等 6 模块）
├── runtime/                     # 运行时：hi_rt.c / wasm_pal.c / web（JS 胶水）/ app 桌面壳 / mobile 移动端宿主模板
│                                #        + Windows 兼容层 win32_compat.c · win32_curl.c · 跨平台垫片 hi_shim.c
├── tools/
│   ├── hip/                     # 包管理器 hip 2.4.1（纯 Hi）
│   ├── hiide/                   # 命令行 IDE（纯 Hi）
│   └── histudio/                # HiStudio FFI 示例（历史资产）
├── ide/histudio-rs/             # GUI IDE（Rust，HiStudio 0.1.6）
├── examples/                    # 36 个示例（含 web_todo.hi、app_notes.hi + 对应 .html）+ compiler示例/
├── tests/                       # 双端验证脚本与固件
├── docs/用户文档/               # 📖 你正在这里
├── docs/技术文档/               # 📚 架构、语言规格、自举链、hip、并发、网络
├── build/                       # 构建产物与自举链落盘
└── web/                         # Vercel 官网与文档站（Hi 编写的站点生成器 web/src/sitegen.hi）
```

---

## 三、三步上手

### 1. 直接跑（Windows，cmd 示例）

```bat
:: 生产编译器 hi（stdlib 由 HI_STDLIB 指定；在仓库根目录时也可省略）
set HI_STDLIB=%CD%\stdlib
bin\hi_v0.1.18.exe run examples\test_easy.hi

:: 自举编译器 hic（启动器自动携带 stdlib）
bin\hic_v0.1.18.exe build examples\test_easy.hi -o easy.exe
easy.exe
```

> Linux 把 `bin\hi_v0.1.18.exe`（随包 Windows 产物，重建后为 `hi_v0.1.19.exe`）换成 `./bin/hi_v0.1.19`、`set HI_STDLIB=%CD%\stdlib` 换成 `export HI_STDLIB=$PWD/stdlib` 即可（`bin/hi_v0.1.19`、`bin/hic_v0.1.19` 为随包提供的 0.1.19 Linux 预编译 ELF；Windows `.exe` 需按上文命令构建）；macOS 需从源码重建（见下）。

### 2. 从源码重建编译器（可选）

Windows（详见 [`Windows适配说明.md`](../../Windows适配说明.md) §1，命令均在工程根执行）：

```bat
set PATH=D:\llvm18\bin;%PATH%
set LLVM_SYS_180_PREFIX=D:\llvm18
set RUSTUP_HOME=D:\rust\rustup
set CARGO_HOME=D:\rust\cargo
set HI_STDLIB=%CD%\stdlib

cd compiler\hi-rust && cargo build --release && cd ..\..
copy /Y compiler\hi-rust\target\release\hi.exe bin\hi_v0.1.19.exe
copy /Y compiler\hi-rust\target\release\hi.exe bin\hi_v0.1.19

cd compiler\hic-launcher && cargo build --release && cd ..\..
copy /Y compiler\hic-launcher\target\release\hic.exe bin\hic_v0.1.19.exe
copy /Y compiler\hic-launcher\target\release\hic.exe bin\hic_v0.1.19
cd ..\..

:: hic 自举本体（Hi 编写，由 hi 构建）
bin\hi_v0.1.19.exe build compiler\hic\hic_llvm_v1.9.30_修复版.hi -o bin\hic_v0.1.19_body.exe
```

Linux/macOS：`sudo apt install llvm-18-dev libpolly-18-dev clang`，再 `cd compiler/hi-rust && cargo build --release`；`LLVM_SYS_180_PREFIX` 指向 LLVM 18 安装前缀（`llvm-config` 所在目录）。

### 3. 一键验证

```bat
python run_all.py        :: 25 组全量：示例 / 标准库双端 / 差分 / 自举 / hip 2.4.1 / 两类站点包形态 / 包申请审核 / Web / App / Cross / Regress019 …（需 clang 在 PATH）
```

### 4. 用 hip 从官网联网装包（0.1.19 / hip 2.4.1）

官网域名为 **hi.hitools.org**，默认仓库索引 `https://hi.hitools.org/api/packages`：

```bash
bin/hip_v2.4.1_hi install greet          # 按包名安装（自动校验 SHA-256 与依赖）
export HI_STDLIB="$(bin/hip_v2.4.1_hi paths):./stdlib"
bin/hi_v0.1.19 run app.hi
```

站点上包有两种形态，由索引 `installMode` 区分：
- **站点有源码**（`site-code`）：完整代码就在本站，hip 直接按站内 `url`（zip / tar.gz / 单 `.hi`）或 `siteFiles` 多文件清单取完整代码；
- **站点仅有记录**（`source-link`，代码不在本站）：hip 先从站点取得包数据，再按外部 `source` 源码链接（源码归档 / git 仓库 / 单 `.hi`）获取完整代码。

详见 [`../技术文档/hip包管理指南.md`](../技术文档/hip包管理指南.md) §3.1–3.3。

---

## 四、按目标找文档

| 我想… | 读哪份 |
|---|---|
| 从零学会写 Hi | [`Hi语言完整指南.md`](Hi语言完整指南.md) |
| 查标准库函数签名（57 模块） | [`标准库函数清单.md`](标准库函数清单.md) |
| 理解编译器架构与自举链 | [`../技术文档/架构与自举链.md`](../技术文档/架构与自举链.md) |
| 读语言规格（语法/类型/语义） | [`../技术文档/语言规格说明.md`](../技术文档/语言规格说明.md) |
| 搞清所有权与 clone | [`../技术文档/所有权与内存模型.md`](../技术文档/所有权与内存模型.md) |
| 用 hip 装包、发包 | [`../技术文档/hip包管理指南.md`](../技术文档/hip包管理指南.md) |
| 泛型与 trait | [`../技术文档/泛型与trait.md`](../技术文档/泛型与trait.md) |
| 写并发程序 | [`../技术文档/并发编程指南.md`](../技术文档/并发编程指南.md) |
| 用网络内置 | [`../技术文档/网络支持说明.md`](../技术文档/网络支持说明.md) |
| 用 HiStudio IDE | [`../技术文档/IDE能力说明.md`](../技术文档/IDE能力说明.md) |
| 写浏览器 Web 应用（0.1.10） | [`../技术文档/Web绑定与组件框架.md`](../技术文档/Web绑定与组件框架.md) |
| 打包 APP 并调用原生能力（0.1.11） | [`../技术文档/APP壳与原生桥.md`](../技术文档/APP壳与原生桥.md) |
| 交叉编译 Android/iOS 或生成移动端宿主工程（0.1.12） | [`../技术文档/交叉编译与移动端打包.md`](../技术文档/交叉编译与移动端打包.md) |
| 在 Windows 上构建、打包或排查兼容问题 | [`../../Windows适配说明.md`](../../Windows适配说明.md) |
| 版本号从哪来 | [`../../VERSION.md`](../../VERSION.md) |

---

## 五、特性速览

- 类型：`int` / `float` / `bool` / `str` / `[T]` / 数组 / struct / `enum`
- 语法：缩进块、`if`/`while`/`for ... in range()`/`for x in xs`、位运算、`match`、泛型 `def id<T>`
- 所有权：move 语义 + `clone()` 显式共享 + 作用域自动释放；`len()`/`byte()`/`print()` 为借用
- 模块：`use "name"`，标准库 **57 模块**纯 Hi 编写（含 Web/APP 专用 `dom`/`ui`/`app`）；`HI_STDLIB`（`:` 分隔）指定搜索路径
- 并发：`spawn`/`join`、`atomic_*`、`parallel for`（pthread 真线程）
- FFI：`extern` + `fn(...) -> ...` 回调，支持 str / void / bool / 多参数 / 结构体指针
- 网络：`net_get` / `net_post` / `net_status`（Linux/macOS 走 libcurl，**Windows 由 WinHTTP 兼容层实现**）
- Windows：原生 x64（MSVC ABI）编译与运行；兼容层提供 pthread / POSIX socket / `/tmp` 映射 / 宽字符路径，垫片提供 env / dir / fs / exec / zip / sha256 —— 标准库与工具不再依赖 `sh`
- Web / APP：`dom` / `ui`（浏览器绑定与组件）、`app`（原生桥）+ `hi/hic web build/run`、`app build/run`
- 移动端：`hi/hic build --target`（Android ELF / iOS Mach-O）、`app build --target android|ios` 生成 Gradle / Xcode 宿主工程
- 工具链：`hip` 2.4.1 包管理器（联网仓库 + 站点两类包形态 + 依赖锁）、HiIDE 1.5.0（优先探测 0.1.19 编译器）、HiStudio 0.1.6（优先探测 0.1.19 编译器）
- 0.1.15 修复：结构体列表 `[S]` 一等化（返回/重赋值/嵌套字段/bool 字段/遍历）、`hi` 枚举 `match` 类型误报、`hic` 尾随逗号、`[[T]]` 嵌套列表
- 字面量与排版：`0x/0X` 十六进制字面量、跨行列表/调用、尾随逗号（`0b`/`0o` 与 `_` 分隔仅 Rust `hi` 支持，`hic` 暂不支持）

---

## 六、已知限制

| 限制 | 说明 |
|---|---|
| 数组传参 | 0.1.8 起两端都是借用，`f(xs)` 之后 `xs` 仍可用（0.1.7 及以前 `hi` 会消耗） |
| Windows 平台 | 已原生适配（x64 MSVC ABI）。注意：`/tmp` 映射为 `C:\tmp`（`HI_WIN_TMP` 可覆盖）；服务优雅退出需 `CTRL_BREAK_EVENT` / Ctrl+C（`TerminateProcess` 不投递信号）；交叉编译完整链接需 NDK / Xcode SDK（`--emit-obj` 不需要）；默认 `argv` 为系统 ANSI 代码页，路径 API 同时兼容 GBK 与 UTF-8 |
| 未定义函数 | 自 0.1.7 起双端统一在编译期报错（`hic` 报 `[TYPECK][E10]`） |
| 嵌套 `use` 链 | 模块内再 `use` 另一模块不展开，需在入口文件里平铺 `use` |

---

**逻辑版本 0.1.19（2026-12-25）· hi == hic · 自举 B == C == D（固定点 IR md5 `37d51f91db677b905029b24b63cc5ff8`）**
