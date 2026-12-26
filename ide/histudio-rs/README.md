# HiStudio v0.1.6 —— Hi 语言 IDE（Rust 原生）

> 版本独立编号（见根目录 `VERSION.md`）。原 v5.0 为历史里程碑名，仅供追溯。

一个用 **Rust + egui** 编写的后代 IDE，VS Code 风格布局，白灰简洁主题，微软雅黑优先字体（跨平台自动降级）。
这是 v4.0「用 Hi 写 GUI IDE」之外的**生产级 IDE 路线**：编辑器/高亮/文件树用 Rust，编译器后端仍是 Hi 的 `hi`/`hic`。

## 功能

| 功能 | 说明 |
|---|---|
| 多标签编辑 | 同时打开多个 `.hi` 文件，标签显示 dirty 标记 `●` |
| 语法高亮 | 关键字/类型/字符串/注释/数字/函数名分色（白灰主题配色） |
| 项目文件树 | 「资源管理器」输入项目目录 → 打开 → 树形浏览，点 `.hi` 打开 |
| 另存为 | 侧栏「当前文件」输入路径 → 「另存此路径」（跨平台可靠，不依赖系统对话框） |
| F5 运行 | 调 `hi run` / `hic run`，输出显示底部「输出」面板 |
| F6 语法检查 | 调 `hi check` / `hic check`，结果显示底部「问题」面板 |
| 编译器切换 | 「编译器」菜单 radio 切换 hi(Rust) / hic(自举) |
| 命令行打开 | `histudio file1.hi file2.hi` —— 启动时打开文件并定位项目目录 |
| 自动补全 | Ctrl+Space 打开符号面板，按前缀补全函数/结构体/枚举/变量（本地 + `use` 模块符号） |
| 跳转定义 | 点击补全候选或 F12 跳到符号定义（切换标签页 + 滚到目标行） |
| 跨文件 use 跳转 | `use "math"` 等模块的函数/结构体纳入索引；F12 跳转会自动打开对应 `.hi` 文件（在打开目录或 stdlib/ 中查找） |
| 格式化 | Ctrl+Shift+F 或菜单「编辑 → 格式化代码」（Tab 转 4 空格、去行尾空白） |
| 快捷键 | Ctrl+S 保存、Ctrl+N 新建、Ctrl+Space 补全、Ctrl+Shift+F 格式化、F5 运行、F6 检查、F12 跳转定义 |

## 构建

```bash
# Linux / macOS
cd ide/histudio-rs
cargo build --release
./target/release/histudio [file.hi ...]

# Windows (MSVC)：在 VS Developer Prompt 中
cd ide\histudio-rs
cargo build --release
target\release\histudio.exe [file.hi ...]
```

依赖从 crates.io 拉取（egui/eframe/rfd）。首次构建较慢，后续增量很快。

## 编译器路径

IDE 自动在以下位置查找编译器（按顺序，Windows 自动追加 `.exe`）：
1. `hi_v0.1.18` / `hic_v0.1.18`：可执行文件同目录、`../bin`（如 `bin/histudio_v0.1.6` 直接命中同目录 0.1.18 编译器）、当前目录 `bin/`
2. 通用名 `hi` / `hic`：可执行文件同目录、`../bin`、当前目录 `bin/`
3. PATH 中的 `hi` / `hic`

也可在「编译器」菜单里手动填写编译器路径。标准库目录自动定位（用于跨文件 `use` 跳转）：优先可执行文件上级 `../stdlib`（对应 `bin/` 布局）、同目录 `stdlib`、项目根 `stdlib/` 与当前目录 `stdlib/`。
也可在「编译器」菜单里手动填写编译器绝对路径。

## 已知边界

- 补全/跳转为**文本级符号索引**（`src/symbols.rs`），已覆盖打开标签 + `use` 模块文件，但按模块名查文件、不做作用域/类型推断语义；完整 LSP 语义服务见 `docs/技术文档/IDE能力说明.md`。
- 断点调试未实现（需 DAP + lldb/gdb），架构方案见 `docs/技术文档/IDE能力说明.md`。
- `run` 模式编译器不转发命令行参数给被运行程序；需要传参请用 `build` 后手动运行可执行文件。
- 中文输入需要系统输入法；Linux 无中文字体时界面用默认无衬线字体（不影响功能）。
