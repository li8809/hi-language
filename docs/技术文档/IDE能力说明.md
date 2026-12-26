# IDE 能力说明（HiStudio 0.1.6 / HiIDE 1.5.0）

> Hi 项目提供两个 IDE：
> - **HiStudio**：桌面 IDE（Rust / egui 原生，`ide/histudio-rs/`），Linux 二进制 `bin/histudio_v0.1.6`，Windows 二进制 `bin/histudio_v0.1.6.exe`（2026-12-25 随 0.1.19 一起重建，均已随包提供）。
> - **HiIDE**：纯 Hi 编写的终端 IDE（`tools/hiide/src/hiide_v1.5.0.hi`，逻辑版本 **1.5.0**），
>   二进制 `bin/hiide_v1.5.0_hi`（0.1.19 `hi` 编译）/ `bin/hiide_v1.5.0_hic`（0.1.19 `hic` 编译）；Windows 为 `bin/hiide_v1.5.0_hi.exe` / `bin/hiide_v1.5.0_hic.exe`（已随包提供；Windows 下 `paths` 按 `argv(0)` 后缀优先探测 `.exe` 编译器）。
> - **旧版清理**：过期 IDE 二进制与旧源码（`histudio_v0.1.2~0.1.5`、`hiide_v1.2/v1.3/v1.4.x`、`tools/histudio/histudio_v1.0.hi` 早期原型等）**不再随当前干净包分发**。
>
> IDE 与编译器各自独立编号，不随编译器版本（0.1.19）联动，见根目录 [`VERSION.md`](../../VERSION.md)。

## 一、HiStudio 0.1.6

### 已实现能力

| 能力 | 状态 | 说明 |
|---|---|---|
| 多标签编辑 | ✅ | 打开 / 新建 / 保存（Ctrl+S、Ctrl+N） |
| 语法高亮 | ✅ | 关键字 / 类型 / 字符串 / 注释 / 数字 / 函数名分色 |
| 项目文件树 | ✅ | 目录浏览、打开文件 |
| F5 运行 | ✅ | 调用当前后端（`hi` 或 `hic`）编译并运行 |
| F6 语法检查 | ✅ | 只做前端检查（`check`） |
| 输出 / 问题面板 | ✅ | 编译输出与错误行定位 |
| 自动补全 | ✅ | Ctrl+Space 打开符号面板，按前缀补全函数 / 结构体 / 枚举 / 变量 / 字段 |
| 跳转定义 | ✅ | 点击候选或 F12，跳到定义所在标签页与行号 |
| 跨文件 `use` 跳转 | ✅ 0.1.1 | `use "name"` 模块的符号纳入索引，F12 自动打开对应 `.hi` |
| 作用域感知补全 | ✅ 0.1.2 | 补全按当前函数过滤局部变量；候选显示类型标注与函数签名 |
| **结构体字段索引与成员补全** | ✅ 0.1.3 | `struct` 字段成为独立符号；`变量.` 或 `类型名.` 后按字段前缀补全 |

### 0.1.6 变更（本轮新增）

- **源码格式化**：新增「编辑 → 格式化代码」菜单项与 `Ctrl+Shift+F` 快捷键（调用纯函数 `format_code`：行首 Tab 转 4 空格、去行尾空白与 CR、非空文件末尾补换行），格式化后可使用 egui 内建 `Ctrl+Z` 撤销。
- **关键字高亮对齐 0.1.16**：新增 `match` / `case` / `enum` / `fn` / `elif` / `True` / `False` 等，移除语言不存在的 `let`；类型表补充 `i64`。
- **默认编译器（0.1.19 更新）**：候选优先 `hi_v0.1.19` / `hic_v0.1.19`（查找可执行文件同目录、上级 `../bin` 与当前目录 `bin/`，Windows 自动补 `.exe`），回退通用名 `hi` / `hic`（同目录、`../bin`、`bin/` 及 PATH），不再引用 `hic_v7.2` / `hi_v0.1.12` 等旧文件名；`stdlib` 自动查找新增可执行文件上级 `../stdlib`（使放在 `bin/` 的 `histudio_v0.1.6` 直接找到 `<root>/stdlib`）。Linux 已用 Rust release 实机重编 `bin/histudio_v0.1.6`。
- **测试**：`cargo test --release` 8/8 通过（6 项符号索引测试 + 2 项格式化单测）。

### 0.1.5 变更（历史）

- **默认编译器**：候选顺序更新为 `bin/hi_v0.1.15` / `bin/hic_v0.1.15`（保留 `0.1.14` / `0.1.12` 回退，再回退 `PATH` 里的 `hi` / `hic`）；标题栏与「关于」显示 `HiStudio 0.1.5`。
- **产物**：Linux `bin/histudio_v0.1.5`（Rust release）；Windows `.exe` 预编译为 `bin/histudio_v0.1.5.exe`（PE64，5,232,128 B，默认编译器候选按平台补 `.exe`）。

### 0.1.3 变更

- **字段索引与成员补全**：`SymbolKind::Field`、`scan_source()` 解析 `struct` 字段、`variable_type` / `complete_member`。
- **字段符号**：`SymbolKind` 新增 `Field`；`scan_source()` 在顶层 `struct Name:` 后解析缩进的
  `field: type` 行为字段符号（`scope = Some(struct_name)`、`type_hint = Some(type)`）。
- **成员补全 API**：
  - `SymbolIndex::variable_type(name, current_fn)`：取变量类型——优先当前函数的形参/局部，再全局；
  - `SymbolIndex::complete_member(type_name, prefix, limit)`：按 `scope == type_name` 且名字前缀匹配返回字段候选。
- **符号面板**：查询串含 `.` 时（如 `greet.` 或 `Greet.`），前半段为变量时查其声明类型、首字母大写时直接当类型名，
  调用 `complete_member` 给出字段列表，面板标题显示「成员补全 · 类型 X」。
- **测试**：`cargo test` 6 项通过（新增 `struct_fields_and_member_complete`）。

### 符号索引（轻量「语言服务」）

不依赖独立 LSP server，用本地索引实现补全与跳转，模块 `ide/histudio-rs/src/symbols.rs`：

| 方法 | 作用 |
|---|---|
| `scan_source()` | 扫描 `def` / `struct` / `enum` / `extern` / 形参 / 局部变量 / 结构体字段，记录名字、类型、行号、所属函数或结构体 |
| `scan_use_modules(src)` | 提取 `use "name"` 引用 |
| `SymbolIndex::rebuild_with(tabs, stdlib_dir)` | 跨标签页 + `use` 模块重建索引（在打开目录或 `stdlib/` 里找 `name.hi`） |
| `SymbolIndex::complete_in_scope(prefix, current_fn, limit)` | 前缀补全；`current_fn` 给定时只保留该函数的形参与局部变量 + 全局符号 |
| `SymbolIndex::variable_type(name, current_fn)` | 推断变量的声明类型（用于成员补全） |
| `SymbolIndex::complete_member(type_name, prefix, limit)` | 结构体成员补全（字段名 + 类型） |
| `SymbolIndex::find_definition(name)` | 跳转定义 |

`Symbol` 结构（0.1.2 起）：

| 字段 | 含义 |
|---|---|
| `name` / `kind` / `line` / `file` / `tab` | 基本定位信息；`kind` 含 `Function` / `Struct` / `Enum` / `Extern` / `Param` / `Local` / `Field` |
| `scope` | 所属函数（`None` 表示全局）；字段则为所属结构体名 |
| `type_hint` | 类型标注或返回类型 |
| `signature` | 函数签名文本，如 `(x: int) -> int` |

快捷键：Ctrl+Space 重建索引并打开符号面板；输入 `变量.` 或 `类型名.` 后触发成员补全；F12 按查询词跳转，符号来自 `use` 模块时自动打开对应 `.hi`。

**边界**：文本级索引，不做完整类型推断；变量类型仅取显式标注（`x: T`、形参、函数返回），
链式成员（`a.b.c`）与容器泛型参数（`[T]` 元素）不参与补全；真正的语义补全需要完整语言服务。

## 二、HiIDE 1.5.0（纯 Hi 终端 IDE）

`tools/hiide/src/hiide_v1.5.0.hi`（代码内版本与界面显示为 **1.5.0**；本干净包仅分发当前 1.5.0 源码，旧版 1.4.x/1.2 源码不随包分发），
交互式从 stdin 读命令（也可用临时命令文件驱动），双端编译产物行为逐字一致。

### 基础命令（v1.0–v1.2 已有）

| 命令 | 作用 |
|---|---|
| `help` | 帮助 |
| `new <file>` / `open <file>` / `list <dir>` / `paths` / `config` | 新建 / 打开 / 列目录 / 路径配置 |
| `show` / `line <n> <text>` / `append <text>` / `save` | 查看、改单行、追加、保存 |
| `hl` | 语法高亮预览 |
| `complete` | 补全候选 |
| `check <file>` / `errors` / `build <file> [hi\|hic]` / `run <file> [hi\|hic]` | 调用编译器检查/构建/运行并显示输出 |
| `ver` / `quit` | 版本 / 退出 |

### 1.5.0 新增能力（本轮新增）

| 命令 / 特性 | 说明 |
|---|---|
| `undo` | 撤销当前文件上一次编辑（`line`/`append`/`replace`/`del`/`insert`/`rename`/`fmt` 前自动压栈；50 槽环形快照存于系统临时目录，跨 `open` 切换仍可对各文件独立撤销） |
| `rename <old> <new>` | 整词重命名：两遍扫描精确计算输出长度，仅替换标识符 token（跳过 `#` 注释与 `"..."` 字符串字面量，不误伤 `x1` 之类子串），非法标识符拒绝执行 |
| `fmt` | 源码格式化：行首 Tab 展开为 4 空格、去除行尾空白，处理后可直接 `check` / `run` |
| `append <text>` 改进 | 保留命令词之后的前导空格缩进（`append     s = 0` 可直接写入 4 空格缩进，不必改用 `line`） |
| 高亮与补全更新 | 关键字表对齐 0.1.16（补 `match`/`case`/`enum`/`True`/`False`/`extern`/`spawn` 等，移除 `pass`/`import`）；补全词表加入 `undo`/`rename`/`fmt` 及常用标准库函数 |
| 编译器探测 | 自动优先 `hi_v0.1.19` / `hic_v0.1.19`（查找同目录、`bin/`、`../bin` 及 `.exe` 变体），回退通用 `hi`/`hic` 与 `PATH`，支持 `HI`/`HIC`/`HI_STDLIB` 环境变量与命令行参数覆盖 |

- 双端构建产物：`bin/hiide_v1.5.0_hi` / `bin/hiide_v1.5.0_hic`，脚本化会话（含连续撤销、整词重命名、格式化、编译运行）输出**逐字节一致**。

### 1.4.1 变更（历史）

- **随包编译器探测（0.1.19 更新）**：优先探测同目录、`bin/`、`../bin` 下的 `hi_v0.1.19` / `hic_v0.1.19`（Windows 为 `.exe`），其次回退通用名 `hi` / `hic` 与环境变量 `HI`/`HIC`；`paths` 命令可查看解析结果。
- **产物**：`bin/hiide_v1.5.0_hi` / `bin/hiide_v1.5.0_hic`（均由 0.1.19 工具链双端重编，会话输出逐字一致）；Windows 按构建命令生成 `bin\hiide_v1.5.0_hi.exe` / `bin\hiide_v1.5.0_hic.exe`。

### 1.4.0 新增命令

| 命令 | 作用 |
|---|---|
| `stat` | 当前文件统计：字节数、总行数、空行数、注释行数、函数（`def`）数 |
| `find <text>` | 在当前文件内查找，输出匹配行号与内容 |
| `grep <text>` | 在当前目录递归查找所有 `.hi` 文件（纯 Hi 递归遍历匹配，不依赖外部 `grep`） |
| `symbols` | 列出当前文件顶层符号（`def` / `async def` / `struct` / `enum` / `extern`）及行号 |
| `replace <n> <text>` | 替换当前文件第 n 行（1 起） |
| `del <n>` | 删除当前文件第 n 行 |
| `insert <n> <indent> <text>` | 在第 n 行前插入一行，缩进为 `<indent>` 个空格，`<text>` 为内容 |

### 0.1.14 相关修复

- 标准库 `io.file_exists` 由「直接 `read_file`」改为垫片 `hi_shim_path_exists`，
  修复当前文件不存在时 HiIDE 执行 `stat` / `find` / `symbols` 等命令触发崩溃（Rust `hi` 端 SIGSEGV、`hic` 端误报存在）的问题。
- **Windows x64 适配**：HiIDE 不再依赖 `printf` / `read` / `ls` / `grep` 与 `/tmp`——读命令改 `hi_shim_read_line`（EOF 视为 `quit`），
  `check` / `build` / `run` 经 `hi_shim_exec_out`（`2>&1`）把日志写到系统临时目录，`list` 用垫片 `dir_list`，`grep_workspace` 为纯 Hi 遍历，
  Windows 构建产物自动带 `.exe` 后缀；Windows 下 `paths` 优先 `.exe` 编译器，会话行为与 Linux 逐字一致（`tests/verify_ide_0.1.14.py` 双端通过）。
- **Windows 当前构建**：`ide/histudio-rs` 在 Windows 上 `cargo build --release` 构建并复制为 `bin\histudio_v0.1.6.exe`（默认编译器候选优先 `hi_v0.1.18.exe` / `hic_v0.1.18.exe`（Windows 重建后为 0.1.19））；
  `tests/verify_ide_0.1.14.py` 校验二进制含版本与格式化标识；Electron 宿主桥候选名为 `hi_v0.1.19` / `hi` 与 `hic_v0.1.19` / `hic`（自动按平台补 `.exe`）。

## 三、断点调试（未实现）

需要调试器协议与运行时配合。推荐路线：

1. **DAP（Debug Adapter Protocol）**：Hi 产物是带 DWARF 的原生 ELF，可被 gdb/lldb 调试。
   IDE 侧实现 DAP 客户端（断点、单步、变量、调用栈），adapter 侧把 DAP 请求转成 gdb/mi 或 lldb 命令。
2. **运行时插桩**：后端加 `--debug`，在函数入口与行号处发事件，IDE 经 stdin/stdout 通信。
   不需外部调试器，但要改 codegen，且会影响自举固定点复核成本。

推荐方案 1：不动编译器，不影响 B == C == D。

## 四、后续路线

- **HiStudio**：诊断波浪线（把 `hi check` 错误映射到行内）、成员补全支持链式与泛型元素、断点调试（DAP）。
- **HiIDE**：多文件缓冲区、跨文件项目级重命名（1.5.0 已完成单文件整词重命名与撤销栈）、结构化代码折叠。
