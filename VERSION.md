## 一、当前版本（0.1.19）

> 0.1.19（2026-12-26）：**用户实测 15 项缺陷全部修复**（编译器/核心/标准库 8 项 + hip 7 项），通过 25 组全量回归与 15/15 专项回归。
> Linux 预编译产物已升级为 `bin/hi_v0.1.19`、`bin/hic_v0.1.19`、`bin/hic_v0.1.19_body`，
> `hip` 升至 **2.4.1**（新增 `hip install <URL>`、连字符包名、可执行位保留、锁文件清理、entry 可选、版本串同步；
> 并接入官网类 PyPI 软件包仓库 `https://hi.hitools.org/api/packages`，支持按包名/版本约束联网下载、SHA-256 校验、依赖自动联网拉取；
> 2.4.0 新增源码链接安装与后台包数据管理、公众申请、管理员审核；2.4.1 按站点真实两种包形态精确分流：
> `site-code`（站点有源码，直接取站内 zip / 单 `.hi` / `siteFiles` 清单）与 `source-link`（站点仅有记录，按外部 `source` 链接取完整代码））。
> **Windows PE64 产物仍为 0.1.18**：本构建环境无 MSVC / Windows SDK，`.exe` 保留 `bin/*_v0.1.18.exe` 命名未冒充 0.1.19；
> 在 Windows 11 x64 按 `Windows适配说明.md` §1 可用 0.1.19 源码重建全部 `.exe`。
> 本体源码 `compiler/hic/hic_llvm_v1.9.30_修复版.hi` 21,527 行 / 1,041,247 B，md5 `27487bff56b8c6fc2d6c0b6ab9b5645a`；
> 自举固定点 A→B→C→D 实测 **B == C == D**，IR md5 `b75c65612b27770d8838f5890c4c21f5`（6,260,738 B）。

> 0.1.18（2026-12-25）：完成 0.1.17 交接清单全部收尾 —— `range` 1/2/3 参双端一致、`hic` 二维嵌套列表（`[[T]]`）收敛、
> 块级词法作用域 E15 双端对齐、结构体列表字段借用实参深拷贝快照（K10 fixed）、字符串字面量绑定可写副本、常量下标越界双端编译期拒绝；
> 并修复 `hic` 后端 `continue`/`break` 误选已闭合内层循环的潜伏 bug 与 `STRV`/`IRL` 固定容量自举瓶颈。
> 同步更新 Linux 预编译产物 `bin/hi_v0.1.18`、`bin/hic_v0.1.18`、`bin/hic_v0.1.18_body`（纯静态 LLVM，无 `libLLVM.so` 依赖）与全部测试默认路径；
> 本体源码 21,345 行 / 316 `def`，1,033,287 B，md5 `945a0c4d2b7917bfe778578a0be1b1f6`；自举固定点 IR md5 `37d51f91db677b905029b24b63cc5ff8`（6,214,812 B）。
> 2026-12-25 已在 Windows 11 x64（Rust 1.100 + LLVM 18.1.8 + MSVC 14.44 / SDK 10.0.26100）用同一份 0.1.18 源码重建全部 Windows PE64 产物：
> `bin/hi_v0.1.18.exe`、`bin/hic_v0.1.18.exe`、`bin/hic_v0.1.18_body.exe`、`bin/hip_v2.2.0_hi.exe` / `bin/hip_v2.2.0_hic.exe`、
> `bin/hiide_v1.5.0_hi.exe` / `bin/hiide_v1.5.0_hic.exe`、`bin/histudio_v0.1.6.exe`，并实测 21/21 回归全部通过（详见 `Windows适配说明.md` §2）。

| 组件 | 版本 | 规则 | 版本声明位置 |
|---|---|---|---|
| 生产编译器 `hi`（Rust + LLVM 18） | **0.1.19** | 与 hic 恒相同 | `compiler/hi-rust/Cargo.toml`、`src/main.rs` 的 `VERSION` |
| 自举编译器 `hic`（Hi 本体） | **0.1.19** | 与 hi 恒相同 | `compiler/hic-launcher/Cargo.toml`、`src/main.rs` 的 `VERSION`、`bin/hic_v0.1.19_body` |
| 字节码链（hvm / hic bytecode） | **0.1.19** | 与编译器相同 | 无独立声明，随编译器；0.1.18 实测 A==B md5 `75c23f0a735a4edc79290a40f48fa175` |
| Hi 语言 | **0.1.19** | 与编译器相同 | 本表（语言规格以此为准） |
| 标准库 `stdlib` | **0.1.19** | 随语言联动 | 57 模块（纯 Hi 自包含，无增减） |
| 桌面 IDE `HiStudio`（histudio-rs） | **0.1.6** | 独立编号 | 未改源码，不联动 |
| 终端 IDE `HiIDE`（`tools/hiide/src/hiide_v1.5.0.hi`） | **1.5.0** | 独立编号 | 未改源码，不联动 |
| 文档站 `web/` | **1.3.10** | 独立编号 | 官网域名 **hi.hitools.org**（`web/src/sitegen.hi`），文档与 IDE 内容同步 0.1.19 / HiStudio 0.1.6 / HiIDE 1.5.0，VPS 与 Vercel 共用同一份 `web/`；1.3.4 新增软件包索引、公开 Bug 反馈与后台 Bug 汇总；1.3.5 新增页面统一改用 Lumina UI SDK v0.7.1 官方组件，页脚文案改为「联系与授权：hi@hitools.org」；1.3.6 移除类比措辞并修复标准库页锚点遮挡；1.3.7 同步 0.1.19 / hip 2.2.1 与 15 项 Bug 已修复状态；1.3.8 同步 hip 2.3.0 联网安装命令与仓库说明；1.3.9 新增源码链接字段、公开申请与管理员审核、后台包数据管理并切换默认域名为 hi.hitools.org；1.3.10 明确站点两类包形态（站点有源码 `site-code` / 站点仅有记录 `source-link`），补齐 `siteFiles` 与两类中英文表单、标签和指南 |
| `hip` 包管理器（`tools/hip/hip_v2.4.1.hi`） | **2.4.1** | 独立编号 | 0.1.19 修复 7 项缺陷；2.3.0 新增对接官网 `/api/packages` 的联网安装与依赖联网解析；2.4.0 新增源码链接安装与 hi.hitools.org 默认域名；2.4.1 按 `installMode` 分流站点有源码（`url`/`siteFiles`）与站点仅有记录（外部 `source`） |

**核心约束**（保持不变）：`hi` 与 `hic` 版本号恒相同；编译器版本 = 字节码链版本 = Hi 语言版本 = 标准库版本；独立工具各自编号；版本只用 `主.次.修订`。

### 0.1.19 修复明细（15 项用户实测缺陷）

| 编号 | 组件 | 修复内容 |
|---|---|---|
| bug-001 | hic | `tc_check_unsupported_syntax` 的 str 变量名表按 `def` 边界重置，消除多 `use` 模块跨作用域 E9 误报 |
| bug-002 | hic | 新增 `tc_check_print_args`，直接 `print` 列表/数组按 [TYPECK][E4] 报错，与 hi 一致，不再静默打印 `1` |
| bug-003 | hi | `resultpass` 按所在函数 `Result<T, E>` 声明类型选择 `ok/err` 包装器，杜绝多 Result 函数推断串味 |
| bug-004 | hic | `not <call>` 改用完整边界扫描 `lg_scan_right` 取操作数，修复带参函数调用恒真 |
| bug-005 | runtime | `hi` / `hic` 的 `argv(i)` 均返回 `strdup` 独立副本，不再共享 C argv 缓冲区 |
| bug-006 | stdlib | `json_array_len` / `json_array_get` 按 JSON 顶层元素边界扫描，支持对象数组与混合数组 |
| bug-007 | hic | 函数/参数表扩容至 32768/524288，`Lm` 补发按实际最大 IL 扫描，消除大程序 `%LmNNN` 未定义 |
| bug-008 | hi / hic | `match` 副作用 scrutinee 先求值一次到临时变量，纯标识符保持内联以免 str move |
| bug-009 | hip | 新增 `hip install <URL>`（http/https zip 经 `net_download` 下载后安装） |
| bug-010 | hip | 包名/版本分界从右向左找「-数字」并读取清单 `entry`，支持连字符包名 |
| bug-011 | runtime | `hi_shim_copy_file` 保留源文件权限位，`hip install` 保留可执行位 |
| bug-012 | runtime | `hi_shim_zip_dir` 将相对 zip 路径转绝对路径，修复 `hip new` + `hip pack` 产物丢失 |
| bug-013 | hip | `hip remove` 同步清理 `hip.lock`，`hip verify` 不再误报 MISSING |
| bug-014 | hip | `hip check` 的 `entry` 改为可选（默认 `<name>.hi`），入口文件缺失仅警告 |
| bug-015 | hip | 版本横幅与本文件及双编译器版本一致（0.1.19 时为 `hip 2.2.1 (Hi 0.1.19 ...)`，当前 2.4.1 为 `hip 2.4.1 (Hi 0.1.19 ...)`） |

### 0.1.18 修复与新增明细

1. **`range` 1~3 参双端一致**：`hic` `typecheck` 参数个数 E6 放宽为 1~3（0/4 参双端编译期拒绝），`expand_rangefor` 重写支持 `range(stop)` / `range(start, stop)` / `range(start, stop, step)`（含正负步长与空区间）；`hi` 此前已支持。
2. **`hic` 二维嵌套列表 `[[T]]` 收敛**：重写 `expand_nested_arrays`（修正 `-> [[` 注解扫描偏移 `db1 + 5`），内层行表达式统一经 `__na_row` 物化；新增 `__na_len` 处理 `len(a[i])`，支持行取值、`len(a[i])`、二维元素读写与函数返回 `[[int]]` 等原 9 例差分场景。
3. **块级作用域与未定义变量 E15**：`hic` `typecheck` 新增 `tc_check_block_scope`（基于原始 `tc_scope_src` 快照做缩进块栈与符号链检查，支持 `def`/`async def`、跳过数字字面量避免 hex 误报），越界使用或未定义标识符报 `[TYPECK][E15]`，与 `hi` 编译失败对齐；同时修复 `break`/`continue` 目标搜索未过滤 `WON==1` 且含 `WB` 边界导致的死循环/错跳。
4. **结构体与字符串语义**：`hic` 结构体列表字段接借用实参时包 `clone(...)` 做深拷贝快照（K10 由 open 转为 fixed）；`hi` `Stmt::Let` 字符串字面量绑定改用 `dup_cstr` 可写堆缓冲（修复 `byte_put` 段错误）；`hic` 新增 `expand_str_lit_assign` 将字符串字面量绑定改写为 `concat(s, "")` 可写副本。
5. **常量下标越界与容量扩容**：`hi` `typeck` 记录常量数组长度并拒绝常量越界下标（与 `hic` E13 对齐）；`hic` 词法字符串常量表 `STRV` 4096→65536、IR 行缓冲 `IRL` 200000→500000，消除自编译越界。
6. **版本、产物与测试**：`hi`/`hic`/语言/标准库/字节码链统一 0.1.17 → **0.1.18**；`bin/` 新增纯静态 `hi_v0.1.18` 与 `hic_v0.1.18`/`hic_v0.1.18_body`，保留 0.1.17 及更早历史二进制；`run_all.py` 扩为 **21 组**（新增第 21 组 `Regress018` = `tests/verify_regress_0.1.18.py`，原 `tests/remaining_diff_0.1.17/` 15 例全部收敛 15/15）。
7. **Windows 0.1.18 PE64 补建（2026-12-25）**：在 Windows 11 x64 用同上源码从零构建 8 个 Windows 产物（大小/md5 见 `Windows适配说明.md` §2），`hip` 版本横幅同步为 `hip 2.2.0 (Hi 0.1.18 · 本地包管理 + 依赖锁 + 打包)`；补齐 `tests/stdlib/verify_cgo_py_diff.py`、`tests/stdlib/verify_stdlib_0.1.17.py`、`tests/remaining_diff_0.1.17/run_check.py`、`compiler/bytecode-chain/verify_bootstrap.py`、`tools/hidiag/hidiag.py` 的 Windows 扩展名/路径自适应；Electron 宿主契约 8/8、`run_all.py` **21/21**、字节码链 A==B 复验通过。

## 历史版本（0.1.17）

> 0.1.17（2026-12-24）：补齐双端词法/复合赋值/数值提升/数组初始化/结构体语义缺陷，新增 6 个纯 Hi 标准库模块（51 → 57），
> 修复 `hic` 自举链并维持 A→B→C→D 固定点。同步更新 Linux 预编译产物 `bin/hi_v0.1.17`、`bin/hic_v0.1.17`、
> `bin/hic_v0.1.17_body` 与全部测试默认路径；本体源码 20,246 行 / 297 `def`，984,443 B，md5 `aa3a1e832f0f7b29820e3b6cbbba2eaf`；自举固定点 IR md5 `aecb85ac77402ae2df315602e53f2628`（5,868,451 B）。Windows 预编译 `.exe` 仍为 0.1.15（同源码树可在 Windows 重建）。

| 组件 | 版本 | 规则 | 版本声明位置 |
|---|---|---|---|
| 生产编译器 `hi`（Rust + LLVM 18） | **0.1.17** | 与 hic 恒相同 | `compiler/hi-rust/Cargo.toml`、`src/main.rs` 的 `VERSION` |
| 自举编译器 `hic`（Hi 本体） | **0.1.17** | 与 hi 恒相同 | `compiler/hic-launcher/Cargo.toml`、`src/main.rs` 的 `VERSION`、`bin/hic_v0.1.17_body` |
| 字节码链（hvm / hic bytecode） | **0.1.17** | 与编译器相同 | 无独立声明，随编译器；0.1.17 实测 A==B md5 `75c23f0a735a4edc79290a40f48fa175` |
| Hi 语言 | **0.1.17** | 与编译器相同 | 本表（语言规格以此为准） |
| 标准库 `stdlib` | **0.1.17** | 随语言联动 | 57 模块（新增 `base32`/`fnmatch`/`fractions`/`calendar`/`difflib`/`primes`，纯 Hi 自包含） |
| 桌面 IDE `HiStudio`（histudio-rs） | **0.1.6** | 独立编号 | 未改源码，不联动 |
| 终端 IDE `HiIDE`（`tools/hiide/src/hiide_v1.5.0.hi`） | **1.5.0** | 独立编号 | 未改源码，不联动 |
| 文档站 `web/` | **1.3.1** | 独立编号 | 未改源码，不联动 |
| `hip` 包管理器（`tools/hip/hip_v2.3.0.hi`） | **2.3.0** | 独立编号 | 0.1.19 修复 7 项缺陷；2.3.0 新增对接官网 `/api/packages` 的联网安装与依赖联网解析，23 组回归 |

**核心约束**（保持不变）：`hi` 与 `hic` 版本号恒相同；编译器版本 = 字节码链版本 = Hi 语言版本 = 标准库版本；独立工具各自编号；版本只用 `主.次.修订`。

### 0.1.17 修复与新增明细

1. **词法与字面量双端对齐**：`0b/0B`、`0o/0O`、`0x/0X`、`_` 数字分隔、`e/E` 科学计数法、`.5` 前导小数点、单引号字符串（`hic` `normalize_tokens_fix` 归一化为双引号）。
2. **复合赋值与移位**：新增 `<<=` / `>>=` / `&=` / `|=` / `^=`；`hi` `AssignOp` 与 `typeck` 同步；`hic` `asg_op` 支持 `srem/shl/ashr/and/or/xor`；双端修复 `str += str`（`hi` 走 `concat_strings`，`hic` 走 `@hi_cat2`）；3 处 `lshr` 改 `ashr` 修复负数右移。
3. **消除静默错编译**：`hic` `tc_check_unsupported_syntax` 明确拒绝切片 `a[i:j]`、三元 `a if c else b`、字符串下标 `s[i]`，与 `hi` 编译失败对齐。
4. **数值与返回语义**：`hi` `Stmt::Let`/`Assign` 补齐 int→float 提升；`hic` `return` 在 float 函数返回 int 时补 `sitofp`；`expand_power` 修复 `lg_atom_left/right` 拆散 `2.0` 的问题并去掉 `i32(...)` 截断，双端 `**` 均返回 float。
5. **数组与打印**：`hi` `[str]` `list_new` 空串初始化、`range` 支持 1/2/3 参且负数不导致越界（`hic` 仍限 `range(n)` 单参，列为已知差异）、允许 `str` 与整数 0 做 NULL 指针比较；`hic` 新增 `str_list_new_pass` + `list_new_str` + 全局辅助函数 `@hi_list_new_str`（避免在主发射流插基本块破坏自举）、`bool_arr_mark_pass` + `bval` 使 `[bool]` 打印 `True/False`、`@hi_streq` NULL 安全比较。
6. **结构体与循环**：`hic` `sx_sub_fields` 修复下划线字段前缀误命中（`a` 与 `a_b` 共存）；`sx_is_call_stmt` 修复返回 struct 函数体副作用重复执行（K11）；函数尾循环补发 `LeN:` 修复末尾 `while`/`range`/`for` 少执行一次。
8. **差分探针收敛**：双端边界差分 `probe2` 91 例不一致 9 → 7、`probe3` 53 例不一致 12 → 8（本轮修复 K11 副作用重复、下划线字段、`ptr_eq_zero` 共 6 例）。剩余 15 例集中于 `hic` 二维嵌套数组（9 例）、`hi` 块级作用域比 `hic` 严格（3 例）、`hi` 字符串字面量不可写导致 `byte_put` 段错误（1 例）、`list_new_str` 行初始化（1 例）与负下标编译期/运行期检查形态差异（1 例）。另注：`range` 多参数（2/3 参）仅 `hi` 支持，`hic` 仍报 E6 限单参。15 个剩余用例与一键脚本已归档至 `tests/remaining_diff_0.1.17/`。
7. **标准库 51 → 57 模块**：新增 `base32` / `fnmatch` / `fractions` / `calendar` / `difflib` / `primes`，全部纯 Hi 自包含、双端逐字一致并与 Python 标准库差分一致；新增测试组 `tests/stdlib/verify_stdlib_0.1.17.py`（`run_all.py` 第 20 组）。

## 历史版本（0.1.16）

> 0.1.16（2026-12-23）：修复双端实测遗留的三类缺陷 —— `match` 分支误命中/语法错误、`hic` 闭包 `fn (`（括号前带空格）作函数参数报 E10、`hi` 打印非标量（如 `[str]` 列表）把句柄当 `%s` 解引用输出乱码字节；新增布尔字面量大小写别名 `True`/`False`。同步更新 Linux 预编译产物 `bin/hi_v0.1.16`、`bin/hic_v0.1.16`、`bin/hic_v0.1.16_body` 与测试默认路径。Windows 预编译 `.exe` 仍为 0.1.15（本次修改在同一源码树，Windows 可直接用同源码重建 0.1.16）。

| 组件 | 版本 | 规则 | 版本声明位置 |
|---|---|---|---|
| 生产编译器 `hi`（Rust + LLVM 18） | **0.1.16** | 与 hic 恒相同 | `compiler/hi-rust/Cargo.toml`、`src/main.rs` 的 `VERSION` |
| 自举编译器 `hic`（Hi 本体） | **0.1.16** | 与 hi 恒相同 | `compiler/hic-launcher/Cargo.toml`、`src/main.rs` 的 `VERSION`、`bin/hic_v0.1.16_body` |
| 字节码链（hvm / hic bytecode） | **0.1.16** | 与编译器相同 | 无独立声明，随编译器 |
| Hi 语言 | **0.1.16** | 与编译器相同 | 本表（语言规格以此为准） |
| 标准库 `stdlib` | **0.1.16** | 随语言联动 | 51 模块（新增 `url`/`ini`/`deque`/`bisect`/`text`/`hmac`，纯 Hi 自包含） |
| 桌面 IDE `HiStudio`（histudio-rs） | **0.1.6** | 独立编号 | `ide/histudio-rs/Cargo.toml`、`src/main.rs`、`bin/histudio_v0.1.6`（0.1.16 工具链原生构建） |
| 终端 IDE `HiIDE`（`tools/hiide/src/hiide_v1.5.0.hi`） | **1.5.0** | 独立编号 | 源文件内版本字符串与 `bin/hiide_v1.5.0_hi/hic` |
| 文档站 `web/` | **1.3.0** | 独立编号 | `web/package.json`、`web/src/sitegen.hi`（私有 Blob 适配、删除同步 Blob、API 资源管理工具包、自适应机器人拦截、Admin UI 重构） |
| `hip` 包管理器（`tools/hip/hip_v2.2.0.hi`） | **2.2.0** | 独立编号 | 文件名即版本 |

**核心约束**

1. `hi` 与 `hic` 版本号**恒相同**，任一升级必须同步改二者与本文档。
2. 编译器版本号 = 字节码链版本号 = Hi 语言版本号 = 标准库版本号，四者联动。
3. 独立工具（IDE、文档站、hip）各自编号，不随编译器联动。
4. 版本命名只用 `主.次.修订`（如 `0.1.16`），**不使用 `r1`/`r2` 之类的迭代后缀**；一次发布一个修订号。

### 0.1.16 工具链增补（2026-12-24）

- **标准库 45 → 51 模块**：对照 C（`bsearch`）、Go（`net/url`、`crypto/hmac`）与 Python（`urllib.parse`、`configparser`、`collections.deque`、`bisect`、`textwrap`、`hmac`）标准库缺口新增 `url`（14 函数）、`ini`（10）、`deque`（14）、`bisect`（5）、`text`（5）、`hmac`（2），全部纯 Hi 自包含；170 项断言与 Python 官方标准库差分一致，`hi`/`hic` 输出逐字节一致（`run_all.py` 第 19 组 `stdlib-cgo-py`）。
- **HiIDE 1.5.0**：新增 `undo`（50 步环形撤销栈）、`rename`（跳过注释/字符串的整词重命名）、`fmt`（Tab 与行尾空白格式化），`append` 保留缩进，关键字与补全对齐 0.1.16；双端会话逐字节一致。
- **HiStudio 0.1.6**：新增格式化代码（`Ctrl+Shift+F` / 编辑菜单）、关键字高亮对齐、优先探测 0.1.16 编译器；Linux 原生重编译完成，`cargo test --release` 8/8 通过。

### 0.1.16 现状

| 项 | 值 |
|---|---|
| 生产编译器 | Linux：`bin/hi_v0.1.16`（Rust，LLVM 18，Linux x86-64 ELF，104,765,488 B，md5 `faf154dd2817d711d366f8cd45c32609`，`hi --version` → `hi 0.1.16`） |
| 自举编译器 | Linux：`bin/hic_v0.1.16`（启动器，630,296 B，md5 `1c080c9aab98f4987f92f6282815e096`）+ `bin/hic_v0.1.16_body`（Hi 本体，C 代自举产物，965,320 B，md5 `c23f11127aa51c8f5d416a0c7c6c0dc2`） |
| Windows 预编译 | `bin/hi_v0.1.15.exe`、`bin/hic_v0.1.15.exe`、`bin/hic_v0.1.15_body.exe` 仍为 0.1.15（本次在 Linux 环境构建，未交叉生成 MSVC `.exe`；0.1.16 本体源码不含平台特定代码，可在 Windows 按 `bin/README.md` 一键重建） |
| 本体规模 | `compiler/hic/hic_llvm_v1.9.30_修复版.hi`，19,532 行，**286 个顶层 `def`**，954,423 B，md5 `de9a88e071e46bec327b0f72ea4f33b3` |
| 自举固定点 | A→B→C→D，实测 **A == B == C == D**（四代 IR 逐字节相同），IR md5 `3140d35a4ffc198c7f8188ee84e015c6`（5,669,595 B，`build/bootstrap_v0.1.16/B.ll`） |
| 历史 Linux 二进制保留 | `bin/` 同时保留 `hi_v0.1.15` / `hic_v0.1.15` / `hic_v0.1.15_body`（及更早 0.1.12–0.1.14）供回退对照 |

### 0.1.16 修复明细

1. **`match` 降级重写（`hi` `compiler/hi-rust/src/matchpass.rs` 与 `hic` `expand_match` 同语义重写）**
   - 根因：旧实现硬编码 `case` 缩进为 `match + 4`（2 空格缩进直接 `ncase=0` 静默空或生成 `pass`）；case 体重缩进切片下标错误导致嵌套 `if/else`/`for` 语句块逃逸或 `INDENT` 语法错误；不递归处理内层 `match`（残留源码行被顺序执行导致多分支同时输出）；空分支与无通配时填入 `pass`（Hi 无 `pass` 关键字，报 `未定义的变量或函数 'pass'`）；多模式 `case 1, 2:` 不支持。
   - 修复：自适应取块内 case 头最小缩进；case 体求最小公共缩进剥除、保留内部相对缩进并递归调用 `expand_match`；无通配或空分支输出无副作用赋值 `__hi_match_noop = 0`；支持顶层逗号多模式（正确忽略字符串 `"a,b"` 与括号 `Point(1, 2)` 内逗号），条件展开为 `(<expr>) == (<p1>) or (<expr>) == (<p2>)`。
   - 所有权处理：不生成 `__tmp = expr` 承接变量（避免 `str` scrutinee 触发所有权 move），改为内联括号比较，因此 `match` 之后原字符串变量仍可正常使用。**注意**：含副作用的 scrutinee 表达式（如 `match f():`）会按条件内联多次求值，建议先赋值给变量再 `match`。
2. **布尔字面量别名 `True` / `False`**
   - 根因：语言原生仅小写 `true`/`false`；用户写 `case True:` 或 `print(True)` 时，`hi` 报未定义变量，`hic` 把未知标识符静默当 `0` 编译（`false` 为 0 导致恒走 `case True` 第一分支）。
   - 修复：`hi` 词法 `token.rs` 增加 `"true" | "True"` / `"false" | "False"` 映射；`hic` 本体新增词法级预处理 `normalize_tokens_fix` 把标识符 `True`/`False` 归一为 `true`/`false`。
3. **`hic` 闭包 `fn (` 作函数参数报 E10**
   - 根因：`hc_run` 闭包源码展开按硬编码 `"fn("` 前缀匹配，`fn (`（`fn` 与 `(` 间有空格/制表符）的闭包或类型标注漏展开，残留 `fn` 进入 `typecheck` 触发 `[TYPECK][E10]`。
   - 修复：`normalize_tokens_fix` 扫描源码时跳过 `#` 行注释与 `'...'`/`"..."` 字符串字面量（处理 `\` 转义），仅在代码 token 流中把 `fn` + 空白 + `(` 归一为 `fn(`；在 `main()` `strip_crlf` 后及 `use` 展开循环后各执行一次（幂等）。
4. **`hi` 打印乱码（UTF-8 非法字节）**
   - 根因：`typeck` 对 `print`/`println` 不限制参数类型，而 `codegen` 的 `print_value` 对未知类型兜底 `_ => "%s"`，导致 `print(xs)`（`xs` 为 `[str]`/`[int]` 列表句柄或结构体）把整数句柄当 C 字符串指针解引用，输出裸内存字节（表现为中文乱码）。
   - 修复：`typeck/mod.rs` 限制 `print`/`println` 参数类型仅为 `int/float/bool/str`，其他类型报明确类型错误（提示逐元素打印或先转字符串）；`codegen/mod.rs` `print_value` 去掉 `_ => "%s"` 兜底改为显式 codegen 错误。
   - 说明：标准库 `str_sub` / `str_reverse` 等字符串接口按**字节**处理中文（非字符边界会切出残缺 UTF-8），这是 `string.hi` 文档化的字节语义，本次保持不变；需要按 Unicode 码点处理中文请使用 `utf8` 模块。
5. **测试与回归**
   - 新增 `tests/verify_regress_0.1.16.py`（12/12），并加入 `run_all.py` 第 18 组 `regress016`。
   - `run_all.py` **全量 19/19 组全部通过**（2026-12-24 含新增 `stdlib-cgo-py` 组实测）（含示例 34/34、标准库 46/46、差分 20/20、hip 34 场景、自举 B==C==D、已知缺陷 10/10、原生类型 5/5、闭包 6/6、Result 7/7、Spawn 8/8、HTTP 40/40、WASM 22/22、Web 15/15、App 16/16、Cross、Regress 0.1.14 13/13、新增 Regress016 12/12、IDE；Cross 组 `--version` 硬编码断言已由 0.1.15 更新为 0.1.16）。
   - `hi-rust` 测试：`cargo test` 全部通过（lib 57/57、integration 38/38）；其中原 `test_concurrency_reject_ownership_arg` 为 0.1.15 遗留的过时断言（断言 `spawn` 传列表应被拒绝，与 0.2 #11 已支持 `spawn` 传对象矛盾），已修正为正向用例 `test_concurrency_spawn_list_arg`。
   - 网站 `src/sitegen.hi` 用 0.1.16 的 `hi` 与 `hic` 双端重新生成，输出逐字节一致。

---

## 附：0.1.15 历史变更摘要

### 0.1.15 变更摘要

- **版本升级**：0.1.12 → **0.1.15**（compiler2.0），`hi` / `hic` / 字节码链 / 语言 / 标准库同步；
  二进制 `bin/hi_v0.1.15`、`bin/hic_v0.1.15`（`hic_v0.1.15` 保留历史资产名，字节相同）；
  `bin/hic_v0.1.15_body` 更新为含 K12–K17 的 C 代自举产物，固定点重新计算。
- **标准库扩充（40 → 45 模块）**：
  - 新增 `set.hi`（字符串集合：交/并/差/子集/相等）、`heap.hi`（二叉最小堆 + 堆排序）、
    `date.hi`（闰年/月天数/有效日期/日期天数换算/星期/ISO/日期时间/加减天）、
    `log.hi`（分级日志 + `log_kv`）、`args.hi`（flag/opt/opt_int/位置参数/usage）；
  - 扩充 `string.hi`（`str_join`/`str_insert`/`str_strip_prefix`/`str_strip_suffix`/`str_trim_char`/
    `str_is_*`/`str_title`/`str_truncate`/`str_center`/`str_levenshtein` 等）、
    `math.hi`（`pi`/`euler`/`fsin`/`fcos`/`ftan`/`flog`/`flog2`/`fexp`/`ffloor`/`fceil`/`fround`/`fpowf`/`fmod`/`fsign`/
    `comb`/`perm`/`digit_count`/`reverse_int`/`is_square`/`is_coprime`）、`list.hi`、`stats.hi`、`csv.hi`、`json.hi`
    （`json_get_float`/`json_type_of`/`json_valid`/`json_pretty`、`json_unescape` Unicode 与代理对）；
  - 修复：`str_repeat` 负数、`lcm(0,0)` 除零、`csv_field` 引号字段/负下标、`io.file_exists`
    （改为 shell `test -e`，修复 Rust `hi` 缺失文件 SIGSEGV 与 `hic` 恒 true）。
- **hip 2.2.0**（`tools/hip/hip_v2.2.0.hi`，纯 Hi，双端逐字一致）：
  - `install <dir|zip> [--frozen] [--path <dir>]`：递归安装 `[dependencies]`（`--path`/ `HIP_PATH` 找源码，
    先依赖后本体，深度上限 16）；成功后写当前目录 `hip.lock`（`name version sha256`，按名排序）；
    `--frozen` 按锁校验版本与内容哈希且不写锁；
  - `pack <dir> [-o out.zip]`：打包 zip（顶层 `<name>-<version>/`）并打印 sha256；
    `verify`：按 `hip.lock` 校验已安装包内容哈希（`OK`/`MISMATCH`/`MISSING`，失败退出码 1）；
  - `versions` / `pin` / `active` / `outdated` / `list --all`：多版本并存，`pins.txt` 指定激活版本，
    `paths` 按激活版本输出；`info` 增加 `active`/`hash`/依赖列表；
  - 新增 `bin/hip_v2.2.0_hi`、`bin/hip_v2.2.0_hic`；文档 `docs/技术文档/hip包管理指南.md` 更新为 2.2.0。
- **IDE 完善**：
  - `HiStudio 0.1.4`：`SymbolKind::Field`、`scan_source` 解析 `struct` 字段、
    `variable_type`/`complete_member` 与 `变量.`/`类型名.` 成员补全；默认编译器指向 0.1.15；
    单元测试 6 项通过（新增 `struct_fields_and_member_complete`）；产物 `bin/histudio_v0.1.4`。
  - `HiIDE 1.4.0`：新增 `stat` / `find` / `grep` / `symbols` / `replace` / `del` / `insert` 命令；
    产物 `bin/hiide_v1.4.0_hi` / `bin/hiide_v1.4.0_hic`。
- **编译器修复**：
  - `hic` 本体 K12（函数返回 `[str]` 数组）、K13（一元正负号与二元组合）、
    K14（数组变量重赋值后的 `len`）、K15（`while` 条件 `and`/`or` 短路展开，含越界保护；`sc_count_kw`
    取最终条件变量支持 3+ 操作数；`expand_shortcircuit` 前移到 `expand_arrays` 之前让条件内数组读取每次重算；
    循环体缩进改线性缓冲避免 O(n²) 自举内存爆炸）、K17（`clone([T])` 逐槽深拷贝，
    数组表查找改 `ar_lookup`）；
  - Rust `hi`：`main() -> int` 返回值截断为进程退出码；新增 `exit(code)` 内建
    （codegen / typeck / borrowck / resultpass）。
- **测试与文档**：新增 `tests/verify_hip_v2.2.0.py`、`tests/verify_regress_0.1.14.py`（13/13，含 0.1.15 结构体列表 / 枚举 `match` / 尾随逗号 / 嵌套列表 / 十六进制 / `hic run` cwd 用例）、
  `tests/verify_ide_0.1.14.py`（HiIDE 1.4.1 双端 + HiStudio 0.1.5）；`tests/verify_stdlib_dual_v0.1.8.py` 扩至 46 用例；
  `run_all.py` 扩为 **17 组**；`docs/技术文档/hip包管理指南.md`、`docs/技术文档/IDE能力说明.md` 等同步更新。
- **配套工程**：`HiStudio` 0.1.5（默认编译器 0.1.15）、`HiIDE` 1.4.1（随包探测 0.1.15）、字节码链 0.1.15 复验 A == B（md5 `75c23f0a735a4edc79290a40f48fa175`），详见「0.1.15 Linux 重建修订」。
- **验证**：全量 17 组通过；自举 B==C==D（0.1.15 固定点 IR md5 `3131176368d2ad4159cf1bbf4c2d6c3e`，5,625,291 B，Linux x64 实测；Windows 由同一份 0.1.15 源码重建 PE64 产物，`bin/hi_v0.1.15.exe` / `bin/hic_v0.1.15.exe` / `bin/hic_v0.1.15_body.exe` 等已随包提供）；
  Windows 适配说明见根目录 `Windows适配说明.md`。

### 0.1.12 变更摘要（上一版本）

- **版本升级**：0.1.11 → **0.1.12**（compiler1.11），`hi` / `hic` / 字节码链 / 语言 / 标准库同步；
  二进制 `bin/hi_v0.1.12`、`bin/hic_v0.1.12`（`hic_v0.1.15` 保留历史资产名，字节相同）；`hic` 本体未改，固定点沿用 0.1.10。
- **原生交叉编译（0.2 第九步 #16）**：
  - 双端 `build` 新增 `--target <triple>`（或 `HI_TARGET`）、`--sysroot <dir>`、`--emit-obj`；
    `hi` 驱动改为 `Target::initialize_all`，按三元组建 TargetMachine 并设置模块 triple/data layout，
    交叉目标使用通用 CPU/特性；宿主目标行为不变。
  - 支持 Android（`aarch64-linux-android` / `armv7a-linux-androideabi` / `x86_64-linux-android` 等）与
    iOS（`arm64-apple-ios` / 模拟器）；`--emit-obj` 产出 ELF / Mach-O 目标文件（实测对象头架构正确）。
  - NDK sysroot 自动探测（`ANDROID_NDK_HOME`/`ANDROID_NDK_ROOT`/`ANDROID_HOME/ndk/<ver>`/`HI_NDK_SYSROOT`），
    clang `-target` 自动补 `HI_ANDROID_API`（缺省 24）；Android 链接 `--sysroot` + `-fuse-ld=lld -lm`，
    iOS `-isysroot` + `-lm -pthread`；无 SDK 返回明确中文提示并建议 `--emit-obj`。
- **移动端 APP 宿主工程**：
  - 新增 `runtime/mobile/gen.rs`（双端共用）与 `runtime/mobile/` 模板；`app build --target android|ios`
    在 Web 应用包基础上追加 `android/` Gradle 工程（Java WebView + `@JavascriptInterface` 原生桥）与
    `ios/` Xcode 工程（Swift WKWebView + `WKURLSchemeHandler` + prompt 同步桥 + Info.plist）。
  - 新增 `runtime/mobile/hi_app_bridge.js`：把 Android `hiNative.call` 与 iOS `prompt("__HI_NATIVE__"+JSON)`
    适配为同一 `window.__HI_APP__` 接口；构建时自动注入 `index.html`；原生方法与权限同桌面壳。
  - 默认 `--target web` 行为不变；非法 target、`web build --target` 报错。
- **测试与文档**：新增 `tests/verify_cross_0.1.12.py`（25/25）与 `tests/fixtures/cross_hello.hi`；
  `run_all.py` 新增「Cross」组（**15 组**）；新增 `docs/技术文档/交叉编译与移动端打包.md`。
- **验证**：全量 15 组通过；自举 B==C==D（IR md5 `362152064b285733ad0404f900b4ed70`，本体未改）。

### 0.1.11 变更摘要（历史）

- **版本升级**：0.1.10 → **0.1.11**（compiler1.10），`hi` / `hic` / 字节码链 / 语言 / 标准库同步；
  二进制 `bin/hi_v0.1.12`、`bin/hic_v0.1.12`（`hic_v0.1.15` 保留历史资产名，字节相同）；`hic` 本体未改，固定点沿用 0.1.10。
- **APP 壳与原生桥（0.2 第八步 #15）**：
  - 新增 `stdlib/app.hi`（第 40 个标准库模块）：`app_call / app_last_error / app_ok / app_has_shell`、
    `app_platform / app_shell / app_info / app_has_permission`、`app_store_*`、`app_clipboard_*`、
    `app_file_read/write/exists/list/remove`、`app_notify / app_log`。
  - 新增 `runtime/app/hi_app_shell.js`（Node 零依赖桌面参考壳）：本地 HTTP 服务 + 注入
    `window.__HI_APP__` 同步 shim + `POST /__hi_native__/call`；原生能力 store / clipboard /
    fs（`files/` 沙箱，拒绝绝对路径与 `..`）/ notify；按 manifest `permissions` 逐项鉴权；
    数据目录 `~/.hi-app-data/<id>/`；可选 `chromium --app=<url>` 开窗。
  - `runtime/web/hi_runtime.js` 新增 `hi_web_has_shell / hi_web_native_call / hi_web_native_error` 导入。
  - 双端新子命令 `app build`（产出 manifest.json + Web 产物；`--name/--version/--id/--permissions`）
    与 `app run`（传源文件或已构建目录，内嵌壳脚本启动 node 壳；`--no-open/--port/--data-dir`）。
- **测试与示例**：新增 `examples/app_notes.hi` + `examples/app_notes.html`（便签应用）、
  `tests/fixtures/app_probe.hi` + `app_probe.html`、`tests/verify_app_0.1.11.py`（16/16：双端构建 /
  原生调用全量 / 落盘 / 权限最小化 / 无壳降级 / notes 端到端 / 壳重启持久化 / `app run`）；
  `tests/verify_examples.py` 跳过 `use "app"` 示例（原生仍 34/34）；`run_all.py` 新增「App」组（**14 组**）。
- **验证**：示例 34/34、标准库 34/34、差分 20/20、hip 21/21、闭包 6/6、Result 7/7、
  Spawn对象 8/8、HTTP 40/40、WASM 22/22、Web 15/15、App 16/16、缺陷追踪 10/10、原生类型 5/5、
  自举 B==C==D（IR md5 `362152064b285733ad0404f900b4ed70`）。

### 0.1.10 现状（历史）

| 项 | 值 |
|---|---|
| 生产编译器 | `bin/hi_v0.1.10`（Rust，LLVM 18） |
| 自举编译器 | `bin/hic_v0.1.15`（启动器）+ `bin/hic_v0.1.15_body`（Hi 本体，C 代产物）；别名 `bin/hic_v0.1.10` |
| 本体规模 | `compiler/hic/hic_llvm_v1.9.30_修复版.hi`，17,155 行，**246 个 `def`** |
| 自举固定点 | A→B→C→D，**B == C == D**，IR md5 `362152064b285733ad0404f900b4ed70` |
| 标准库 | **39 模块**（新增 `dom` / `ui`），`hi` / `hic` 双端逐字一致 |
| 示例回归 | **34/34** 原生示例与 Rust `hi` 输出逐字一致（另有 1 个 Web 示例 `examples/web_todo.hi`，由 Web 组验证） |
| 原生类型 | dict / strbuf 内建（0.2 第一步），专项 5/5 |
| 闭包 / 一等函数 | `fn(T...) -> R` 函数值、lambda、间接调用（0.2 第二步 #9），专项 6/6 |
| Result / `?` | `Result<T, E>`、`ok/err`、`?` 传播与 `unwrap_*`（0.2 第三步 #10），专项 7/7 |
| spawn 传对象 | `str` / `[T]` / `struct` 按值拷贝跨线程（0.2 第四步 #11），专项 8/8 |
| HTTP 服务栈 | HTTP/1.1 解析 / 路由 / 中间件 / 响应 / 线程池 / 优雅退出（0.2 第五步 #12），专项 40/40 |
| WASM 目标 | `hi web build/run` 与 `hic web build/run`：wasm32-unknown-unknown + PAL + JS 胶水（0.2 第六步 #13），专项 22/22 |
| Web 绑定与组件 | `use "dom"` / `use "ui"`：DOM/事件/存储/fetch/JS 互操作/信号组件/hash 路由/模板（0.2 第七步 #14），专项 15/15 |
| 缺陷追踪 | 10/10（K1–K9 fixed 护栏，K10 语义差异） |
| 已知差异 | **差分 20/20 全部一致**；运行时语义（数组传参、返回值、未定义函数）两端相同 |

### 0.1.10 变更摘要（历史）

- **版本升级**：0.1.9 → **0.1.10**（compiler1.9），`hi` / `hic` / 字节码链 / 语言 / 标准库同步；
  二进制 `bin/hi_v0.1.10`、`bin/hic_v0.1.10`（`hic_v0.1.15` 保留历史资产名，字节相同）。
- **Web 绑定层（0.2 第七步 #14）**：
  - 新增 `stdlib/dom.hi`：元素句柄 + DOM 查询/创建/文本/HTML/属性/表单值/复选框/样式/classList/
    节点操作/事件（`dom_on`、`dom_on_delegate`、`dom_on_click`）/localStorage/sessionStorage/
    fetch 回调/JS 互操作（`dom_js_call` 等）/定时器/hash 路由。
  - 新增 `stdlib/ui.hi`：信号 `ui_signal/ui_get/ui_set/ui_watch`、组件 `ui_mount/ui_refresh/ui_unmount`
    （渲染期自动依赖收集，信号变化后微任务重渲染）、事件委托 `ui_on`、路由与模板工具
    `ui_esc/ui_attr/ui_h/ui_hc/ui_text`。
  - 重写 `runtime/web/hi_runtime.js`（约 650 行）：元素表与句柄、`hi_web_*` 绑定、闭包 dispatch、
    响应表、信号与组件调度、路由/定时器、WASM 导入白名单。
  - 新增 `runtime/web_bridge.c`：`hi_web_alloc/free`、`hi_web_dispatch_i64/str`；用编译期宏
    `HI_COMPILER_HIC` 区分 `hi`（闭包结构体指针直接调用）与 `hic`（`__hi_call1` 弱符号分派）。
  - `web build` 双端链接时自动附加 bridge、导出 `hi_web_*` 与源码全部顶层 `def`；
    同目录存在同名 `.html` 时复制为 `index.html`。
- **`hic` 本体 5 处修复**（`compiler/hic/hic_llvm_v1.9.30_修复版.hi`）：
  1. `expand_nested_calls` 跳过 `extern` / `use` 声明行；
  2. typecheck 收集变量名对 `x: T = ...` 取冒号前标识符；
  3. 多参调用实参在形参为 `ptr` 时补 `inttoptr`；
  4. 函数结束补发块合并标签前若当前块无 terminator 先补 `br`（RETFIX2）；
  5. 局部变量/形参优先于同名顶层函数（SHADOWFIX）。
- **测试与示例**：新增 `tests/verify_web_0.1.10.py`（15/15，Node 导出函数 + Playwright/Chromium
  真实页面双端验证 + Todo 端到端）、`examples/web_todo.hi` + `examples/web_todo.html`；
  `tests/verify_examples.py` 跳过依赖 wasm 的 Web 示例（原生 34/34）；`run_all.py` 新增「Web」组（**13 组**）。
- **验证**：示例 34/34、标准库 34/34、差分 20/20、hip 21/21、闭包 6/6、Result 7/7、
  Spawn对象 8/8、HTTP 40/40、WASM 22/22、Web 15/15、缺陷追踪 10/10、原生类型 5/5、
  自举 B==C==D（IR md5 `362152064b285733ad0404f900b4ed70`）。

### 0.1.9 变更摘要（上一版本）

- **版本升级**：0.1.8 → **0.1.9**（compiler1.8），`hi` / `hic` / 字节码链 / 语言 / 标准库同步；
  二进制 `bin/hi_v0.1.9`、`bin/hic_v0.1.9`（`hic_v0.1.15` 保留历史资产名，字节相同）。
- **WASM 目标 + Web 构建（0.2 第六步 #13）**：
  - `hi web build <file.hi> [-o dir]` 与 `hic web build` 把同一份目标无关 IR 经
    `clang --target=wasm32-unknown-unknown` 链接 `runtime/wasm_pal.c`，产出
    `app.wasm` / `hi_runtime.js` / `run.js` / `index.html`；`web run` 用 Node 直接执行。
  - PAL（`runtime/wasm_pal.c`）：i64 签名的 malloc/free/calloc/realloc（32 MB arena）、
    printf/sprintf/snprintf/putchar/puts、strlen/strcmp/strstr/memcpy/memset/strtoll、
    基础数学、exit/abort；输出经导入 `env.hi_wasm_write(ptr,len)` 交给 JS。
  - JS 胶水：`WebAssembly.compile` + import 白名单检查，不支持的文件/网络/线程等给出中文提示。
  - `hic` 本体零改动（仍只发射目标无关 IR），`web` 子命令由 Rust 启动器实现。
- **顺带修复**：
  - `runtime/hi_rt.c` 的 dict 墓碑哨兵由 `(void*)-1` 改为 `(void*)1`，修复 wasm32
    指针零扩展导致 `ptrtoint` 比较失效、`hi_dict_free` 误 `free(0xFFFFFFFF)` 的越界；
  - wasm 链接启用 `-mbulk-memory`，让 `llvm.memcpy` 降级为 `memory.copy`，避免与 Hi IR
    直接调用 `memcpy(ptr,ptr,i64)` 的签名冲突。
- **测试与示例**：新增 `tests/verify_wasm_0.1.9.py`（22/22：6 组功能用例 × 双端 + 产物/体积 + web run + 不支持提示）、
  `examples/wasm_demo.hi`；`run_all.py` 新增「WASM」组（**12 组**）。
- **验证**：示例 34/34、标准库 34/34、差分 20/20、hip 21/21、闭包 6/6、Result 7/7、
  Spawn对象 8/8、HTTP 40/40、WASM 22/22、缺陷追踪 10/10、原生类型 5/5、
  自举 B==C==D（IR md5 `321356abd7fa789d4fa43f757ca6cb9b`）。

### 0.1.8 变更摘要

- **传参语义改为借用（核心）**：Rust `hi` 不再因传参消耗数组/列表实参，`f(xs)` 之后 `len(xs)` 仍为原值。
  形参 `owned=false`，函数退出不释放；`return 形参` 由调用点过继所有权（steals 分析，含别名链传递）；
  `y = 形参` 生成借用别名槽。差分用例 `c14_stats` 修复，**20/20 全部一致**。
- **临时实参回收**：`f(list_new(3))` 这类非变量实参由调用点在返回后回收，避免编译大程序时内存按函数数累积。
- **借用检查放宽**：列表/数组/struct 不再参与移动检查，只剩 `str` 的移动提示；用户函数实参一律按借用处理。
- **所有权收尾（v1.4）**：`hi` 的 move 分析改为分支敏感（K5）；`free_str` 只释放可静态证明为堆的
  字符串（K4）；struct 构造对借用实参做深拷贝（K9）。会崩溃的缺陷清零。
- **原生容器（v1.5）**：`dict` / `strbuf` 下沉为内建类型与内置函数，运行时为手写 IR
  `stdlib/native_rt.ll`（两端共用），按需注入（未用则 IR 不变）。10 万键 put+has ~43/51 ms。
- **闭包与一等函数（0.2 第二步 #9）**：函数类型 `fn(T1, T2) -> R` 可用于变量/形参/返回/struct 字段；
  命名函数自动转值，lambda 支持单行表达式体与缩进块体，捕获为按值快照（标量/句柄）；
  间接调用统一走 `i64(ptr env, i64...)` ABI（float 用 `fbits/fval`、str/bool 打包）。
  两端一致；`hi` 走 parser/typeck/codegen，`hic` 走源码级降级 pass（隐藏 `__hi_lam_N` + `__hi_call0..8` 派发表）。
- **Result / `?`（0.2 第三步 #10）**：`Result<T, E>` 类型位置降级为句柄 `int`；`ok/err` 按实参推断类型；
  行尾 `?` 降级为「临时变量 + 失败即返回 + `unwrap_*`」；运行时 `hi_res_*` 共用。
  同时修复 `hi` steals 按形参下标过继、`hic` 行表容量 16384→32768。
- **spawn 传对象（0.2 第四步 #11）**：`spawn` 参数支持 `str` / `[T]` / `struct` 按值拷贝跨线程，
  返回支持标量 / `void` / `str`（聚合返回第一版不支持，前端报错）；`hi` 与 `hic` 双端同构
  （`hic` 新增 E12），并修复 `hic` 的 `async def` 函数识别与列表形参索引降级。
- **HTTP 服务栈（0.2 第五步 #12）**：新增纯 Hi 标准库 `stdlib/http.hi`（协议解析 / 路由 / 中间件链 /
  响应与流式 chunked / 线程池 + 超时踢出 / 优雅退出）；编译器新增内置 `sig_stop_install`（原子槽 1023），
  `net_listen` 加 `SO_REUSEADDR`/backlog 128/失败返回 -1，`net_recv` 负数收敛为 0；
  `hi` 子模块也执行原生运行时注入，`hic` 闭包展开移到 `use` 展开之后并修复 E4 误判。
- **验证**：示例 33/33、标准库 34/34、差分 **20/20**、hip 21/21、闭包专项 6/6、Result 专项 7/7、
  Spawn对象专项 8/8、HTTP 专项 40/40、自举 B==C==D（IR md5 `321356abd7fa789d4fa43f757ca6cb9b`）、
  缺陷追踪 10/10、原生类型 5/5。
- **版本升级**：0.1.7 → **0.1.8**，`hi` / `hic` / 字节码链 / 语言 / 标准库同步。

---

## 二、版本历史

| 版本 | 日期 | 主题 |
|---|---|---|
| **0.1.14** | 2026-12-19 | 标准库扩到 45 模块（set/heap/date/log/args + 6 模块扩充）、hip 2.2.0（依赖锁/打包校验/版本管理）、HiStudio 0.1.4 成员补全、HiIDE 1.4.0、hic K12–K17 与 Rust hi `exit`/main 返回码修复（compiler2.0） |
| **0.1.12** | 2026-12-17 | 交叉编译（Android NDK / iOS）：双端 `build --target/--emit-obj/sysroot` + `app build --target android/ios` 宿主工程（compiler1.11，本体未改） |
| **0.1.11** | 2026-12-17 | APP 壳（WebView）+ 原生桥：`stdlib/app.hi`、`runtime/app/hi_app_shell.js`、`hi/hic app build/run`、manifest 权限（compiler1.10，本体未改） |
| **0.1.10** | 2026-12-17 | Web 绑定层 `dom` + 响应式组件框架 `ui` + JS 互操作双向 / 模板 / hash 路由；hic 本体 5 处修复（compiler1.9） |
| **0.1.9** | 2026-12-16 | WASM 目标 + `hi/hic web build/run`（wasm32 PAL + JS 胶水）；dict 墓碑哨兵兼容 32 位指针（compiler1.8） |
| **0.1.8** | 2026-12-14 | 传参改为借用（数组传参不再消耗实参）、steals 过继、临时实参回收，hi/hic 差分 20/20 全一致 |
| 0.1.8-r9 | 2026-12-16 | 0.2 第五步（#12）：HTTP 服务栈 + 路由/中间件/线程池/优雅退出（compiler1.7，不升版本号，随 0.1.8 修订交付） |
| 0.1.8-r8 | 2026-12-14 | 0.2 第四步（#11）：spawn 跨线程传对象（compiler1.6，不升版本号，随 0.1.8 修订交付） |
| 0.1.8-r7 | 2026-12-14 | 0.2 第三步（#10）：Result<T, E> / `?` 错误传播（compiler1.5，不升版本号，随 0.1.8 修订交付） |
| 0.1.8-r6 | 2026-12-14 | 0.2 第二步（#9）：闭包 / 一等函数 / 间接调用（compiler1.4，不升版本号，随 0.1.8 修订交付） |
| 0.1.8-r5 | 2026-12-14 | 0.2 第一步：原生 dict / strbuf 内建运行时（不升版本号，随 0.1.8 修订交付） |
| **0.1.7** | 2026-12-14 | json 序列化与嵌套路径、canvas 点阵文字与 alpha 混合、hic 未定义函数编译期报错（E10）及 4 处 codegen 缺陷修复 |
| **0.1.6** | 2026-12-14 | 标准库扩到 32 模块（新增 color/canvas/svg）、hip 2.0、启动器 Rust 化、`for` 内联数组/数组字面量实参/`list_new` 长度与健壮性修复 |
| 0.1.5 | 2026-12-12 | `[float]` 数组、短路求值、越界守卫、自举内存 7.1 GB → 525 MB、Windows 数据正确性 |
| 0.1.4 | 2026-12-11 | 比较/`and` 复合结果存变量发射为 0 的修复（P1） |
| 0.1.3 | 2026-12-11 | 泛型变量实参推断、`regex`/`clock` 模块 |
| 0.1.2 | 2026-12-10 | bool 实参、函数返回数组后下标两个 P0 修复 |
| 0.1.1 | 2026-12-10 | `semver` 所有权缺陷、泛型推断（阶段 3） |
| 0.1.0 | 2026-12-09 | 统一版本体系起点（编译、字节码链、语言三者合一） |

> 0.1.0 之前使用过 v1.9.x / v2.x / v4.x / v5.x / v6.x / v7.x 等并行里程碑编号，已废止，仅作历史追溯，不再出现在任何现行声明中。逐版本明细见 [`CHANGELOG.md`](CHANGELOG.md)。

---

## 三、验证

```bash
# 双编译器版本恒相同
./bin/hi_v0.1.18 --version         # hi 0.1.18（Windows：bin\hi_v0.1.18.exe --version）
./bin/hic_v0.1.18 --version        # hic 0.1.18 (Hi-written LLVM backend)

# 独立组件
grep '^version' ide/histudio-rs/Cargo.toml   # 0.1.6
grep -o '1\.5\.0' tools/hiide/src/hiide_v1.5.0.hi | head -1  # 1.5.0（HiIDE 源码内版本）
```

> `bin/` 当前在用 0.1.18 产物：Linux 无后缀文件 `hi_v0.1.18`（110,013,424 B）、`hic_v0.1.18`（630,376 B）、
> `hic_v0.1.18_body`（1,046,792 B）、`hip_v2.2.0_hi/hic`、`hiide_v1.5.0_hi/hic`、`histudio_v0.1.6`；
> Windows `.exe` 为同版本 0.1.18 PE64：`hi_v0.1.18.exe`（83,547,136 B）、`hic_v0.1.18.exe`（530,944 B）、
> `hic_v0.1.18_body.exe`（1,442,304 B）、`hip_v2.2.0_hi.exe`（288,256 B）/ `hip_v2.2.0_hic.exe`（279,040 B）、
> `hiide_v1.5.0_hi.exe`（268,288 B）/ `hiide_v1.5.0_hic.exe`（253,440 B）、`histudio_v0.1.6.exe`（5,247,488 B），
> 均在 Windows 11 x64 实测可运行；完整 md5 与重建步骤见 [`Windows适配说明.md`](Windows适配说明.md)；
> 旧版本产物（0.1.15 / 0.1.14 / 0.1.12 等）仅作对照保留；`hic_v7.2` 是历史资产名（仅作旧脚本兼容候选）。
