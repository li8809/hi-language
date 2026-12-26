# 用户文档

> 版本 **0.1.19**（2026-12-25）· 目标：读完 `Hi语言完整指南.md`，你就能独立用 Hi 写、编译、调试程序。

## 阅读顺序

| 顺序 | 文档 | 用途 |
|---|---|---|
| 1 | [`START_HERE.md`](START_HERE.md) | 仓库导航：目录结构、三步上手、按目标找文档 |
| 2 | [`Hi语言完整指南.md`](Hi语言完整指南.md) | 主文档：安装、语法、类型、所有权、内置与全部标准库函数、命令行、错误诊断、完整示例 |
| 3 | [`标准库函数清单.md`](标准库函数清单.md) | **57 模块**的完整函数签名 |
| 4 | [`../技术文档/架构与自举链.md`](../技术文档/架构与自举链.md) | 两个编译器、hi 流水线、A→B→C→D 固定点、字节码链 |
| 5 | [`../技术文档/所有权与内存模型.md`](../技术文档/所有权与内存模型.md) | move / 借用 / `clone()` / 释放时机，以及跨编译器差异 |
| 6 | [`../技术文档/hip包管理指南.md`](../技术文档/hip包管理指南.md) | 用 `hip` 新建、安装、解析依赖 |
| 7 | [`../技术文档/`](../技术文档/) 其他 | 语言规格、泛型与 trait、并发、网络、IDE |
| 8 | [`../../Windows适配说明.md`](../../Windows适配说明.md) | Windows 构建环境、产物清单、兼容层/垫片、修复要点与限制 |
| 9 | [`../../CHANGELOG.md`](../../CHANGELOG.md) | 逐版本变更 |

> 文档内路径均相对本仓库根。

## 最快上手（Windows，cmd 示例）

仓库已含 **0.1.18 Windows x64 预编译二进制**（PE64，`bin\*.exe`，与 Linux 无后缀 ELF 共存于 `bin/`，待 Windows 环境重建为 0.1.19），开箱即用；运行 `hi`/`hic build|run` 需 `PATH` 中有 `clang.exe`（见 `Windows适配说明.md` §1）：

```bat
set HI_STDLIB=%CD%\stdlib

:: 生产编译器 hi（Rust）
bin\hi_v0.1.18.exe run examples\test_easy.hi

:: 自举编译器 hic（启动器自动带 stdlib）
bin\hic_v0.1.18.exe build examples\test_easy.hi -o easy.exe && easy.exe

:: 编译为 WASM 并用 Node 运行（浏览器用 web build）
bin\hi_v0.1.18.exe web run examples\wasm_demo.hi

:: 构建响应式 Web 应用示例（0.1.10 新增；页面模板 web_todo.html）
bin\hi_v0.1.18.exe web build examples\web_todo.hi -o dist_todo

:: APP 包 + 原生桥示例（0.1.11 新增；桌面壳运行）
bin\hi_v0.1.18.exe app build examples\app_notes.hi -o dist_notes --name "Hi Notes"
bin\hi_v0.1.18.exe app run dist_notes --no-open

:: 交叉编译 / 移动端宿主工程（0.1.12 新增；--emit-obj 不需要 NDK / Xcode）
bin\hi_v0.1.19.exe build examples\test_easy.hi --target aarch64-linux-android --emit-obj -o easy_android.o
bin\hi_v0.1.18.exe app build examples\app_notes.hi --target android -o dist_notes_android

:: 一键全量回归（21 组，需 clang 在 PATH）
python run_all.py
```

> Linux 用法等价：去掉 `.exe`、加 `./` 前缀，用 `HI_STDLIB=stdlib ./bin/hi_v0.1.19 …`（`bin/` 无后缀含当前 0.1.19 Linux 预编译 ELF 与当前 IDE/工具，`.exe` 为同版本 0.1.19 Windows PE64，均已随包提供；不含历史旧二进制）。macOS 需从源码重建（`cd compiler/hi-rust && cargo build --release`，需 Rust + LLVM 18）；Linux 重建命令见 [`../../bin/README.md`](../../bin/README.md)，Windows 重建步骤见 [`Windows适配说明.md`](../../Windows适配说明.md) §1。

## 文档要点

- **语法**：Python 风格缩进、类型推断、`int`/`float`/`bool`/`str`/`[T]`/struct/`enum`、`match`、泛型。
- **内存**：简化单一所有权，`clone()` 逃逸，作用域自动释放；`len()`/`byte()`/`print()` 为借用。
- **标准库 57 模块**：`math / io / string / list / convert / sort / stats / bits / path / json / env / dir / net / http / dom / ui / app / map / semver / hash / cli / random / csv / uuid / time / regex / clock / floatlist / base64 / sha256 / utf8 / format / toml / color / canvas / svg / buf / dict / secure / errors / set / heap / date / log / args / url / ini / deque / bisect / text / hmac / base32 / fnmatch / fractions / calendar / difflib / primes`（单一权威副本 `stdlib/`）。
- **0.1.17/0.1.19 语法与语义增强**：支持 `0b`/`0o`/`0x` 与 `_` 数字分隔、科学计数法、`.5`、单引号字符串；新增 `<<=` `>>=` `&=` `|=` `^=` 与 `str += str`；负数右移改为算术右移（`ashr`）；`**` 双端返回 `float`；`int` 赋给 `float` 或 `float` 函数返回 `int` 自动转换；`[str]` 的 `list_new` 双端初始化为空串、`[bool]` 打印 `True`/`False`；切片、三元、字符串下标双端一致拒绝。0.1.19 起 `range` 1/2/3 参（含负步长）双端一致支持，二维嵌套列表 `[[T]]` 常用读写与块级词法作用域也实现双端对齐。
- **0.1.14 新增标准库（5 模块）**：`set`（字符串集合运算）、`heap`（二叉堆/堆排序）、`date`（儒略日与日期换算）、`log`（分级日志/键值日志）、`args`（命令行参数解析）；并扩充 `math`/`string`/`list`/`stats`/`json`/`csv`。
- **0.1.15 修复**：`hic` 结构体列表 `[S]` 一等化（函数返回/重赋值/嵌套结构体字段/bool 字段/遍历）、`hi` 枚举 `match` 分支类型误报、`hic` 调用/数组尾随逗号、`hic` 嵌套列表 `[[T]]`；并补齐 `0x` 十六进制字面量与跨行列表（`0b`/`0o` 与 `_` 分隔仅 Rust `hi` 支持）。
- **网站文件同步 API（站点 1.1.0）**：`GET/POST/DELETE /api/files` 使用 `ADMIN_TOKEN` 批量列出 MD5 并更新文档与站点文件（属官网 `web/` 子项目，当前干净包未附 `web/` 目录；语言文档以 `docs/` 目录为准）。
- **Web 绑定 / 组件（0.1.10）**：`use "dom"`（DOM/事件/存储/fetch/JS 互操作/hash 路由）+ `use "ui"`（信号/组件自动重渲染/事件委托/模板），详见 [`../技术文档/Web绑定与组件框架.md`](../技术文档/Web绑定与组件框架.md)。
- **APP 壳 / 原生桥（0.1.11）**：`use "app"`（store/clipboard/fs 沙箱/notify/应用信息）+ `hi/hic app build/run`（APP 包 manifest 权限 + Node WebView 壳），详见 [`../技术文档/APP壳与原生桥.md`](../技术文档/APP壳与原生桥.md)。
- **交叉编译与移动端（0.1.12）**：`hi/hic build --target <triple>`（Android NDK / iOS，`--sysroot/--emit-obj`）+ `app build --target android|ios` 生成 Gradle / Xcode 宿主工程，详见 [`../技术文档/交叉编译与移动端打包.md`](../技术文档/交叉编译与移动端打包.md)。
- **数组**：`list_new(n)` 分配 n+1 槽（第 0 槽存长度），`len()` 运行时读长度；`hic` 读写均带越界守卫。
- **多参数 print**：逗号分隔，参数间补空格，末参数换行；`true`/`false` 打印为 `True`/`False`。
- **编译选项**：`HI_OPT=none|less|default|aggressive`，`hi run` 默认 `none`；`HI_STDLIB` 可用 `:` 分隔多个目录。
- **网络**：`net_get`/`net_post`/`net_status`（Linux/macOS 链接 `-lcurl`，Windows 由 WinHTTP 兼容层实现，系统库自动附带）。
- **Windows 原生支持**：x64 MSVC ABI；兼容层提供 pthread / POSIX socket / `/tmp` 映射 / 宽字符路径（UTF-8 与 ANSI/GBK 双编码），跨平台垫片提供 env / dir / fs / exec / zip / sha256，标准库与工具不依赖 `sh`；随包附带 0.1.18 Windows PE64（`hi_v0.1.18.exe`、`hic_v0.1.18.exe`、`hic_v0.1.18_body.exe`、`hip_v2.2.0_hi/hic.exe`、`hiide_v1.5.0_hi/hic.exe`、`histudio_v0.1.6.exe`），也可按 `Windows适配说明.md` §1 从源码重建。
- **并发**：`spawn`/`join`、`atomic_*`、`parallel for`（pthread）。
- **工具链**：`hip` 2.4.1（纯 Hi；默认对接官网 `https://hi.hitools.org/api/packages`，按 `installMode` 区分「站点有源码」与「站点仅有记录、按外部源码链接取码」两类形态，支持依赖递归安装 + `hip.lock` + `--frozen` + `pack`/`verify` + `versions`/`pin`/`active`/`outdated`）、HiIDE 1.5.0（纯 Hi 终端 IDE，含撤销栈/整词重命名/格式化/`find`/`grep`/`symbols`，优先探测 0.1.19 编译器）、HiStudio 0.1.6（Rust GUI，成员补全与格式化，优先探测 0.1.19 编译器）。
- **一致性**：所有公开能力均经 `hi`/`hic` 逐字对照；自举固定点 B == C == D。

## 已知限制（务必先看）

| 限制 | 影响与应对 |
|---|---|
| 数组传参（0.1.8 已统一） | 两端都是借用，无需处理；要独立副本用 `clone(xs)` |
| Windows 平台 | 已原生适配：`/tmp` → `C:\tmp`（`HI_WIN_TMP` 可覆盖）；服务优雅退出用 `CTRL_BREAK_EVENT`/Ctrl+C；交叉编译完整链接需 NDK/Xcode（`--emit-obj` 不需要）；其他详见 [`Windows适配说明.md`](../../Windows适配说明.md) §5 |
| `hic` 未定义函数静默为 0 | 用 Rust `hi` 做一次编译检查即可暴露 |
| 嵌套 `use` 链不展开 | 在入口文件平铺所有 `use` |
