# Hi 语言版本变更记录

> 当前版本 **0.1.19**（编译器 `hi` = 自举编译器 `hic` = 字节码链 = Hi 语言 = 标准库）。
> 版本规则见 [`VERSION.md`](VERSION.md)；本文件只记「改了什么」，不承担版本声明职责。

---

## hip 2.4.1 / 官网 1.3.10（2026-12-26）：明确站点两类包形态（站点有源码 / 站点仅有记录）

- **两类形态明确二分**：`/api/packages` 显式输出 `installMode`（`site-code` / `source-link`）、`hasCodeOnSite` 与 `siteFiles`；`repo` / `homepage` 仅作参考链接，不再参与模式判定。
  - **站点有源码**（`site-code`）：完整代码就在本站，hip 直接按 `url`（zip / tar.gz / 单 `.hi`）或 `siteFiles`（经 `/api/file?path=` 取回的站内多文件清单）获取完整代码，并校验 SHA-256、自动包装 `hip.toml`；
  - **站点仅有记录**（`source-link`）：本站只存元数据与外部 `source` 源码链接，hip 取索引数据后再按 `source`（源码归档 / git 仓库 / 单 `.hi`）去外部获取完整代码。
- **后台与申请表单同步**：管理后台「包数据管理」与 `packages.html`「申请添加软件包数据」均新增站点形态选择、`siteFiles` 字段与对应校验；审核通过后即时写入正式 catalog。
- **产物与回归**：`bin/hip_v2.4.1_hi`（159,224 B，md5 `9014e27f16bcbe584f3ecbf8af45fbd2`）、`bin/hip_v2.4.1_hic`（151,528 B，md5 `7544f5cd59140f69ac164a6cc9bddf2a`）；新增第 24 组 `tests/verify_hip_two_forms_2.4.1.py`（42/42，双端逐字一致、严格隔离站点服务与外部源码服务），全量回归 **25/25 通过**。

---

## hip 2.4.0 / 官网 1.3.9（2026-12-26）：源码链接安装、hi.hitools.org 默认域名与包数据审核

- **默认域名切换**：官网域名确定为 `hi.hitools.org`，hip 默认软件仓库索引改为 `https://hi.hitools.org/api/packages`；站点、前端文案、文档与交付说明同步。
- **源码链接安装**：网站收录标准库（`stdlib.html`）与部分第三方库记录；当第三方库仅在网站登记元数据、代码不在本站时，`/api/packages` 返回空 `url` 与 `source` 源码链接（`sourceType`/`installMode = source`），`hip install <包名>` 从索引取包数据后经源码归档（zip/tar.gz/codeload）、git 仓库（clone + checkout，GitHub 回退 codeload）或单文件 `.hi` 源码取得完整代码，并自动包装为 hip 包、递归安装依赖、写入 `hip.lock`。
- **后台包数据管理**：管理后台新增「包数据管理」面板，可直接新增、编辑、删除包记录（含 `source`/`url`/`sha256`）并热更新正式目录快照。
- **公众申请与管理员审核**：`packages.html` 新增「申请添加软件包数据」表单，提交至 `POST /api/package-requests` 进入待审核队列；管理员在后台「包申请审核」中通过或拒绝，通过后自动写入 `/api/packages` 与正式目录（乐观锁防覆盖），`hip install <包名>` 即时生效。
- **产物与回归**：`bin/hip_v2.4.0_hi`（155,000 B，md5 `63059e29f907f918d68faaca94ef4f24`）、`bin/hip_v2.4.0_hic`（147,304 B，md5 `202042358cbbcdcbee70db9df06a8d0e`）；`hi` / `hic` 仍为 0.1.19，自举固定点不变。

---

## hip 2.3.0 / 官网 1.3.8（2026-12-26）：hip 接入类 PyPI 联网软件仓库

- **按包名联网安装**：`hip install <name>`、`hip install <name>@<version|constraint>` 对接官网 `/api/packages`（类 PyPI 索引），从 `url` 下载 zip 并校验索引 `sha256`；支持 `ver_select` 的 semver 约束与精确版本兜底。
- **依赖自动联网解析**：`[dependencies]` 未安装包先查 `--path` / `HIP_PATH`，本机缺失时自动从仓库联网拉取并递归安装；`--frozen` 按 `hip.lock` 锁定版本校验。
- **仓库地址可配置**：`--index <url>` > `HIP_INDEX` > `hip config index <url>` > 默认 `https://hi-language.vercel.app/api/packages`；`--offline` 禁用联网；新增 `hip search --remote`、`hip doctor` 显示 `index`。
- **官网同步 1.3.8**：`packages.html` 与前端安装命令改为 `hip install <包名>`，中英文指南更新联网仓库与配置说明；`hi` / `hic` 仍为 0.1.19，自举固定点不变。
- **产物与回归**：`bin/hip_v2.3.0_hi`（146,408 B，md5 `9e2799df4667c6c688c2d3318abba473`）、`bin/hip_v2.3.0_hic`（138,712 B，md5 `af3b246010f9e1a9c13e0eacbfcab63d`）；新增第 23 组 `tests/verify_hip_remote_2.3.0.py`（31/31，双端一致），全量回归 **23/23 通过**。

---

## 0.1.19（2026-12-26）：15 项用户实测缺陷全修复 + hip 2.2.1

- 编译器/核心/标准库 8 项：hic 多模块 E9 误报、hic print 列表静默错值、hi 多 Result<str,str> 推断串味、hic `not <call>` 恒真、`argv()` 共享缓冲区、json 对象数组、hic 大程序 `%LmNNN` 未定义、match 副作用 scrutinee 重复求值。
- hip 7 项：`hip install <URL>`、连字符包名、可执行位保留、`hip new` + `pack` 相对路径产物、卸载同步清理 `hip.lock`、`hip check` entry 可选、版本串与工具链同步。
- 版本：`hi` / `hic` / 语言 / 标准库 / 字节码链 0.1.18 → **0.1.19**；`hip` 2.2.0 → **2.2.1**；官网 1.3.6 → **1.3.7**。
- 新增第 22 组回归 `tests/verify_regress_0.1.19.py`（15/15 专项），全量回归 **22/22 通过**；自举固定点 B==C==D，IR md5 `b75c65612b27770d8838f5890c4c21f5`（6,260,738 B）；Linux 双编译器与工具已重建，Windows PE64 保留 0.1.18 产物并注明需 Windows 环境重建。

---

## 0.1.18（2026-12-25）：0.1.17 交接项全收敛（range 多参 / 二维列表 / 块作用域 / K10）+ 自举后端修复

- **`range` 1~3 参双端一致**：`hic` `expand_rangefor` 支持 1/2/3 参及正负步长，E6 校验改为 1~3 个参数（0/4 参双端拒绝），消除 0.1.17 仅剩的多参范围差异。
- **`hic` 二维嵌套列表 `[[T]]`**：`expand_nested_arrays` 全量重写并修正返回注解偏移 `db1+5`，新增 `__na_len(xs, i)` 支持 `len(a[i])`，9 个二维列表差分用例双端一致。
- **块级词法作用域 E15 双端对齐**：`hic` 新增 `tc_check_block_scope` 及配套作用域链辅助函数，在 `typecheck` 入口对 `tc_strip_async` 之前的 `tc_scope_src` 快照执行，避免 `async def` 缩进误判与 `0x...` 数字字面量拆词误报。
- **K10 与字符串可写性**：`hic` 结构体构造/列表字段对借用列表实参深拷贝快照（K10 转为 fixed）；`hi` 字符串字面量绑定改用 `dup_cstr` 堆副本，`hic` 新增 `expand_str_lit_assign`（`concat(s, "")`），双端 `byte_put` 安全可写。
- **常量下标越界**：`hi` `typeck` 引入按作用域维护的 `const_arr_lens`，常量整数下标越界在编译期报错，与 `hic` E13 对齐。
- **后端自举关键修复**：修复 `hic` `break`/`continue` 目标选择未检查 `WON[wk] == 1` 且 `while_tok <= WB` 把已闭合内层循环选作目标的问题（原会导致自举 B 代在 `tc_check_block_scope` 内死循环）；`STRV` 扩容至 65536、`IRL` 扩容至 500000 以承载本体自编译规模。
- **版本与产物**：统一版本 0.1.17 → **0.1.18**；Linux `bin/hi_v0.1.18`（110,013,424 B，纯静态 LLVM，md5 `3db657c46dfef5759caa4ff7840ccd91`）、`bin/hic_v0.1.18`（630,376 B，md5 `a240f5f3386ca02b531c68beb85ffaeb`）、`bin/hic_v0.1.18_body`（1,046,792 B，md5 `2a86049ccde265cbe6864c116174eecd`）；本体源码 21,345 行 / 316 `def`（1,033,287 B，md5 `945a0c4d2b7917bfe778578a0be1b1f6`）。
- **Windows 0.1.18 PE64 产物（2026-12-25）**：在 Windows 11 x64（Rust 1.100 + LLVM 18.1.8 + MSVC 14.44 / SDK 10.0.26100）用同一份 0.1.18 源码从零重建并随包附带 `bin/hi_v0.1.18.exe`（83,547,136 B，md5 `caad0a2edf24f7900d077e54f97f85ec`）、`bin/hic_v0.1.18.exe`（530,944 B，md5 `dea834db1964213f56b2d6ed9eb931d6`）、`bin/hic_v0.1.18_body.exe`（1,442,304 B，md5 `5981687e540043989809c587ea1380ed`）、`bin/hip_v2.2.0_hi.exe` / `bin/hip_v2.2.0_hic.exe`（288,256 / 279,040 B）、`bin/hiide_v1.5.0_hi.exe` / `bin/hiide_v1.5.0_hic.exe`（268,288 / 253,440 B）、`bin/histudio_v0.1.6.exe`（5,247,488 B）；`hip` 版本横幅同步为 `hip 2.2.0 (Hi 0.1.18 · 本地包管理 + 依赖锁 + 打包)`；补测 `verify_cgo_py_diff.py`、`verify_stdlib_0.1.17.py`、`tests/remaining_diff_0.1.17/run_check.py`、`compiler/bytecode-chain/verify_bootstrap.py`、`tools/hidiag/hidiag.py` 的 Windows 扩展名/路径自适应；Windows 实测 `run_all.py` **21/21** 组通过，Electron 宿主契约 8/8。
- **自举与回归**：A→B→C→D 固定点 B==C==D 成立，IR md5 `37d51f91db677b905029b24b63cc5ff8`（6,214,812 B / 208,754 行）；字节码链 A==B md5 `75c23f0a735a4edc79290a40f48fa175` 不变；`tests/remaining_diff_0.1.17/` 15/15 一致，新增 `tests/verify_regress_0.1.18.py`（20/20）并纳入 `run_all.py` 第 **21** 组。

---

## 0.1.17（2026-12-24）：双端词法/复合赋值/数组与结构体语义修复 + 标准库 57 模块

- **词法双端对齐**：`0b/0o/0x` 与 `_` 分隔、`e/E` 科学计数法、`.5` 前导小数点、单引号字符串归一化（`hi` `lexer/mod.rs`、`hic` `normalize_tokens_fix` 与主词法）。
- **复合赋值与移位**：新增 `<<=` / `>>=` / `&=` / `|=` / `^=`，双端支持 `str += str`；`hic` 3 处 `lshr` → `ashr` 修复负数右移。
- **消除静默错编译**：`hic` `tc_check_unsupported_syntax` 拒绝切片、三元与字符串下标，与 `hi` 编译失败对齐。
- **数值与 `**`**：`hi` int→float 提升；`hic` `return` 补 `sitofp`，`expand_power` 修复小数点拆分与 `i32(...)` 截断，双端 `**` 返回 float。
- **数组与打印**：`hi` `[str]` `list_new` 空串初始化、`hi` `range` 1/2/3 参及负步长保护（`hic` 仍限单参 `range(n)`）、`str` 与 0 的 NULL 指针比较；`hic` `str_list_new_pass` + `@hi_list_new_str` 全局辅助函数、`bool_arr_mark_pass` + `bval`（`[bool]` 打印 `True/False`）、`@hi_streq` NULL 安全比较。
- **结构体与循环**：`hic` `sx_sub_fields` 修复下划线字段前缀误命中、`sx_is_call_stmt` 修复 K11 副作用重复、函数尾循环补发 `LeN:`。
- **标准库 51 → 57**：新增 `base32` / `fnmatch` / `fractions` / `calendar` / `difflib` / `primes`，双端逐字一致 + Python 标准库差分 6/6 PASS；新增 `tests/stdlib/verify_stdlib_0.1.17.py` 并纳入 `run_all.py` 第 20 组。
- **差分复现交接**：剩余 15 项未收敛双端差分归档至 `tests/remaining_diff_0.1.17/`（含 README 根因分类与 `run_check.py`）。
- **字节码链**：0.1.17 实测 A == B 固定点 md5 `75c23f0a735a4edc79290a40f48fa175`（206,972 B / 11,452 行），与 0.1.15 字节码逐字节一致；刷新 `bootstrap_verify_out/`。
- **版本与产物**：`hi` / `hic` / 语言 / 标准库 / 字节码链统一 0.1.16 → **0.1.17**；Linux 产物 `bin/hi_v0.1.17`、`bin/hic_v0.1.17`、`bin/hic_v0.1.17_body`，测试默认路径全量同步。

---

## 0.1.16（2026-12-23）：match 降级重写 + 闭包 `fn (` 归一化 + True/False 别名 + print 类型安全

- **`match` 双端重写**：`hi`（`matchpass.rs`）与 `hic`（`expand_match`）改为自适应 case 缩进、case 体按最小公共缩进剥除并保留嵌套 `if/else`/`for`/`elif` 相对缩进、递归展开嵌套 `match`、空分支输出 `__hi_match_noop = 0`（不再输出 Hi 中不存在的 `pass`）、支持多模式 `case p1, p2:`（不拆字符串与括号内逗号）；scrutinee 用 `(<expr>) == (<pat>)` 内联括号比较，避免 `str` 变量 move。修复 `match` 恒走第一分支 / `hi` 报语法或类型错误。
- **闭包 `fn (` 空格漏展开（E10）**：`hic` 本体新增词法级 `normalize_tokens_fix`（跳过注释与字符串字面量、处理转义），把 `fn (` → `fn(`，在 `strip_crlf` 后与 `use` 展开后执行；彻底解决 `fn (x: int) -> int` / `fn (int)` 作参数与类型标注时残留 `fn` 被 E10 误报的问题。
- **布尔别名 `True`/`False`**：`hi` 词法关键字映射与 `hic` `normalize_tokens_fix` 同步支持大写 `True`/`False`（原 `hic` 把 `True` 静默当 0 导致 `case True` 误命中，`hi` 报未定义变量）。
- **`hi` 打印乱码治理**：`print`/`println` 在 `typeck` 限制参数类型为 `int/float/bool/str`，其余类型给出明确类型错误；`codegen` `print_value` 移除 `_ => "%s"` 兜底，杜绝把列表句柄/结构体按 C 字符串解引用输出非法 UTF-8 裸字节。
- **版本与产物**：`hi` / `hic` / 语言 / 标准库 / 字节码链统一 0.1.15 → **0.1.16**（`Cargo.toml`、`src/main.rs` `VERSION`、启动器候选 `_body` 名与报错提示同步更新）。新增 Linux `bin/hi_v0.1.16`（104,765,488 B，md5 `faf154dd2817d711d366f8cd45c32609`）、`bin/hic_v0.1.16`（630,296 B，md5 `1c080c9aab98f4987f92f6282815e096`）、`bin/hic_v0.1.16_body`（C 代，965,320 B，md5 `c23f11127aa51c8f5d416a0c7c6c0dc2`）；本体源码 19,532 行 / 286 `def`（md5 `de9a88e071e46bec327b0f72ea4f33b3`）。Windows `.exe` 保留 0.1.15 预编译，同源码可在 Windows 重建。
- **自举与回归**：A→B→C→D 固定点实测 A == B == C == D，IR md5 `3140d35a4ffc198c7f8188ee84e015c6`（5,669,595 B，`build/bootstrap_v0.1.16/B.ll`）；新增 `tests/verify_regress_0.1.16.py`（12/12）并纳入 `run_all.py`（18 组）。`run_all.py` 扩为 **19 组**（新增 `stdlib-cgo-py`）并实测全量 **19/19 通过**（含 Cross 版本断言同步 0.1.16；示例 34/34、标准库 46/46、差分 20/20、hip 34 场景、HTTP 40/40、WASM 22/22、Web 15/15、App 16/16 等）；`hi-rust` `cargo test` 57+38 全过（原过时 `spawn` 拒绝列表断言已按 0.2 #11 更新为正向测试）。
- **已知边界说明**：`match` scrutinee 为带副作用表达式时因内联比较会重复求值（建议先赋给变量）；字符串 `str_sub` 等接口保持文档约定的字节语义（Unicode 码点操作请用 `utf8` 模块）；闭包工厂需显式标注返回类型 `-> fn(...) -> R`（`hic` 对省略返回类型的函数默认按 `void` 处理）。

### 0.1.16 工具链增补（2026-12-24）：标准库 51 模块、IDE 升级与网站 1.3.0

- **标准库 45 → 51 模块（编译器版本仍 0.1.16，不变）**：参考 C / Go / Python 标准库新增纯 Hi 自包含模块 `url`（14 函数）、`ini`（10）、`deque`（14）、`bisect`（5）、`text`（5）、`hmac`（2），共 50 个新公开函数；文档 `标准库函数清单.md` 与 `stdlib/README.md` 同步。新增 `tests/stdlib/stdlib_cgo_py_diff_test.hi` 与 `tests/stdlib/verify_cgo_py_diff.py`（170 项与 Python 官方 `urllib.parse`/`textwrap`/`hmac` 差分一致，`hi`/`hic` 输出逐字节一致），作为第 19 组 `stdlib-cgo-py` 纳入 `run_all.py`（全量 19/19 组通过）。
- **HiIDE 1.5.0**（`tools/hiide/src/hiide_v1.5.0.hi`，产物 `bin/hiide_v1.5.0_hi` / `hiide_v1.5.0_hic`）：新增 `undo`（50 槽快照环形撤销，按路径哈希隔离）、`rename`（两遍扫描精确分配、跳过注释与字符串的整词重命名）、`fmt`（Tab 转空格与行尾空白清理），`append` 保留缩进；关键字/补全与编译器探测对齐 0.1.16。`tests/verify_ide_0.1.14.py` 更新断言。
- **HiStudio 0.1.6**（`ide/histudio-rs/`、`bin/histudio_v0.1.6`）：`Ctrl+Shift+F` / 编辑菜单新增格式化代码，关键字高亮对齐 0.1.16，默认优先探测 0.1.16 编译器；Linux 原生重编译，`cargo test --release` 8/8 通过。Windows `.exe` 预编译仍为 1.4.1 / 0.1.5，Linux 环境未交叉生成 MSVC 二进制。
- **文档站 1.3.1**（`web/package.json`）：私有 Blob Store 自适应读写与删除同步清 Blob、独立 Admin 控制台 UI 与「API 与工具包」（专属工具包 ZIP 打包 + 三类资源管理器 + CLI 命令预览）、内置 `toolkit/` 零依赖 API CLI，以及 `middleware.js` + `lib/bot-guard.js` 防护：**默认进网页前先过门禁**（配置密钥用官方 Cloudflare Turnstile，未配置用内置无感 PoW，12 小时 Cookie），siteverify 更新为官方最新 `/turnstile/v0/siteverify`；静态资源/下载移出中间件 matcher、`/api/catalog` 与 `/api/file` 启用匿名 CDN 共享缓存以降低函数与 Blob 费用，hip 机器下载与元数据接口永不弹挑战。

## 0.1.15（2026-12-20；Windows PE64 产物补建 2026-12-22）：结构体列表一等化 + 枚举 match / 嵌套列表 / 尾随逗号修复

- `hic` 结构体列表改为运行时注册表（`__sl_*` 辅助函数 + `__sl_begin/put/field/get/set`）：`[S]` 成为一等句柄，支持函数返回/形参/整体赋值、`return [S(...)]`、嵌套结构体字段、bool 字段打印、无标注字面量推断。
- `hi` `expand_enum` 把枚举类型名改写为 `int`，修复 `match` 分支枚举常量比较的类型误报。
- `hic` 新增 `strip_trailing_commas`（调用/数组尾随逗号）与 `expand_nested_arrays`（`[[T]]` 二维列表字面量及读写）。
- 编译器版本 0.1.14 → **0.1.15**：`bin/hi_v0.1.15`、`bin/hic_v0.1.15`、`bin/hic_v0.1.15_body`；测试脚本默认路径同步；Regress 13/13（`tests/verify_regress_0.1.14.py`）、示例 34/34、闭包 6/6、Result 7/7、自举 B == C == D。
- **配套工程同步**：`HiStudio` 0.1.4 → **0.1.5**（默认编译器 0.1.15，`bin/histudio_v0.1.5`）；`HiIDE` 1.4.0 → **1.4.1**（新增随包 0.1.15/0.1.14 编译器探测，`bin/hiide_v1.4.1_hi/hic`）；字节码链 `compiler/bytecode-chain/verify_bootstrap.py` 默认定位 `bin/hi_v0.1.15`，复验 A == B（md5 `75c23f0a735a4edc79290a40f48fa175`），`bootstrap_verify_out/` 下 `hic`/`hvm` 由 0.1.15 重编；站点 1.1.0 新增 `/api/files` 与 `/api/file` 文件同步接口。
- **Windows 0.1.15 PE64 产物（2026-12-22 补建）**：在 Windows 11 x64（Rust + LLVM 18.1.8 + MSVC/SDK）用同一份 0.1.15 源码重建 `bin/hi_v0.1.15.exe`（83,519,488 B，md5 `3aac3d25294472c5dc420e8d1611bc99`）、`bin/hic_v0.1.15.exe`（530,432 B，md5 `c90ca160ae703fc6ec44ce3cbc4e872a`）、`bin/hic_v0.1.15_body.exe`（1,323,008 B，md5 `f01f1c611cbcd90c365f699bdd6fe423`）、`bin/hip_v2.2.0_hi.exe`（286,720 B）/ `bin/hip_v2.2.0_hic.exe`（277,504 B）、`bin/hiide_v1.4.1_hi.exe`（261,120 B）/ `bin/hiide_v1.4.1_hic.exe`（247,296 B）、`bin/histudio_v0.1.5.exe`（5,232,128 B）；`hip` 版本横幅改为 `Hi 0.1.15`，HiIDE 按 `argv(0)` 后缀在 Windows 优先探测 `.exe`，HiStudio 默认编译器候选按平台补 `.exe`，20 个 `tests/verify_*.py` 默认二进制路径改为平台自适应；五个 Windows 归档（`hi/hic/histudio/hiide/hip-*-windows-x86_64.tar.gz`）加入 `web/downloads/` 与 `web/content/catalog.json`（25 条），`sitegen.hi` 15 处 Windows 链接与文案改为 0.1.15，`hi`/`hic` 双端生成站点逐字一致；Windows 全量 `run_all.py` **17/17 通过**。

## 0.1.14（compiler2.0）：Windows x64 原生适配 + 全组件版本规范化（2026-12-19；Linux 重建修订 2026-12-20）

基于 0.1.13 交付内容完成 Windows x64（MSVC ABI）原生适配，并按 `VERSION.md` 的三段式规范为**所有本次更新的组件**升版：

| 组件 | 旧版本 | 新版本 | 版本声明 / 产物 |
| --- | --- | --- | --- |
| Hi 语言 / `hi` / `hic` / 字节码链 / 标准库 | 0.1.13 | **0.1.14** | `compiler/hi-rust/Cargo.toml`、`compiler/hic-launcher/Cargo.toml`、二者 `src/main.rs` 的 `VERSION`；`bin/hi_v0.1.14(.exe)`、`bin/hic_v0.1.14(.exe)`、`bin/hic_v0.1.14_body(.exe)` |
| `hip` 包管理器 | 2.1 | **2.2.0** | `tools/hip/hip_v2.2.0.hi`；`bin/hip_v2.2.0_hi(.exe)` / `bin/hip_v2.2.0_hic(.exe)` |
| `HiIDE` 终端 IDE | 1.3 | **1.4.0** | `tools/hiide/src/hiide_v1.4.0.hi`；`bin/hiide_v1.4.0_hi(.exe)` / `bin/hiide_v1.4.0_hic(.exe)` |
| `HiStudio` 桌面 IDE | 0.1.3 | **0.1.4** | `ide/histudio-rs/Cargo.toml`、`src/main.rs`；`bin/histudio_v0.1.4(.exe)` |
| 文档站 `web/` | 1.0.0 | **1.0.1** | `web/package.json`；首页 / 下载页 / 25 篇文档 / 发布目录同步 |
| hic 历史资产名 | `v7.2` | **0.1.14** | 新产物使用三段式 `hic_v0.1.14(_body)`；`hic_v7.2*` 仅作为旧脚本兼容候选保留 |

### 0.1.14 Linux 重建修订（2026-12-20）

- **Linux 0.1.14 产物**：在 Linux（Rust 1.99 + LLVM/clang 18）从 0.1.14 源码重建 `bin/hi_v0.1.15`、`bin/hic_v0.1.15`、
  `bin/hic_v0.1.15_body`、`bin/histudio_v0.1.4`、`bin/hip_v2.2.0_hi/hic`、`bin/hiide_v1.4.0_hi/hic`（ELF）；
  `run_all.py` **17/17** 在 Linux 原生重跑通过。
- **`hic` 本体修复**（`hic_llvm_v1.9.30_修复版.hi`，18,188 行 / 259 `def`，md5 `835d02011d3040b6286436196a58b0d9`）：
  - 词法器与 `str2int` 支持 `0x/0X`、`0b/0B`、`0o/0O` 字面量与 `_` 分隔；Rust `hi` 词法器对等支持；
  - `join_bracket_lines`：按 `[ ({` 括号深度合并跨行列表/调用字面量（跳过字符串与 `#` 注释）；数组字面量裁剪尾随逗号；
  - `expand_struct_lists` / `sl_*`：结构体列表（字面量、`list_new` + 构造器、整元素赋值、`ps[i].f`、`len(ps)`、`for p in ps`）按字段数组降级；
  - `@hi_atomics` 原子槽 64,000,000 → 128,000,000（修复大程序自举越界 SIGSEGV）；
  - `hic` 启动器 `run` 不再切换 cwd 到临时目录；
  - `match`、闭包 `fn(...)`、`Result` + `?`、`list_new` 长度在新构建上双端复验一致。
- **测试**：`tests/verify_regress_0.1.14.py` 新增 hex / 跨行列表 / 尾随逗号 / 结构体列表 / `hic run` cwd 用例（9/9）。
- **自举固定点**：B == C == D，IR md5 `e9765601e439d1274038a6311609f661`（5,317,300 B，`build/bootstrap_v0.1.14/B.ll`）。
- **站点**：`web/` 1.0.1 → **1.0.2**，下载目录新增 Linux 0.1.14 包（`hi-0.1.14-linux-x86_64.tar.xz` 19.2 MB 等），
  历史 `hi-0.1.13` Linux 包改为 `.tar.xz` 以适配 25 MB 单文件上限。

- Windows 原生适配内容（兼容层 / 垫片 / 路径编码 / 客户端与工具链 / 双端回归）沿用下方 0.1.13 小节的技术说明；正式发布版本号为 0.1.14。
- 自举固定点 B == C == D 不变：IR md5 `5fb67c722a1ebca2b0ce1bbac9e8836b`（5,134,214 B）。
- `run_all.py` 17 组回归在 0.1.14 命名产物上重跑，测试脚本中的默认编译器 / 工具路径同步更新。

## 0.1.13（compiler2.0，历史版本）：标准库扩充（45 模块）+ hip 2.1 + IDE 升级 + 编译器/标准库修复（2026-12-19）

版本号正常迭代：0.1.12 → **0.1.13**。本轮扩充标准库至 45 模块、hip 升级到 2.1（依赖锁/打包校验/版本管理）、
HiStudio 0.1.3 成员补全、HiIDE v1.3 编辑与检索命令，并修复 `hic` 本体 6 处缺陷（K12–K17）与 Rust `hi` 退出码/`exit` 内建。
**另完成 Windows x64 原生适配（MSVC ABI）**：两个编译器、全部工具与标准库在原生 Windows 上可构建、可运行并通过 17 组全量回归（见 `Windows适配说明.md`）。

### Windows x64 原生适配（技术说明；正式发布于 0.1.14）

- **新增运行时文件**：
  - `runtime/win32_compat.c`：pthread→`_beginthreadex`、`usleep`、`arc4random_buf`、`close`（closesocket→`_close`）、
    WSAStartup + 二进制标准流 + UTF-8 控制台构造函数、`/tmp` → `C:\tmp` 映射、`fopen/open/access` 宽字符包装
    （严格 UTF-8 失败回退 `CP_ACP`，同时支持源码 UTF-8 与命令行 ANSI/GBK 中文路径）、POSIX `open` 标志翻译、
    `setsockopt` 选项翻译、`accept` 超时（select+非阻塞轮询）、`signal`→`SetConsoleCtrlHandler` 桥接。
  - `runtime/win32_curl.c`：WinHTTP 实现 `curl_easy_*` 子集（`net_get/net_post`）。
  - `runtime/hi_shim.c`：跨平台垫片（env / temp / mkdir_p / remove_all / copy / dir_list / walk_files /
    exec_out / read_line / zip / unzip / sha256_file），全部宽字符化。
- **编译器**：`hi` 与 `hic` 启动器在 Windows 上把 IR 中 `@fopen/@open/@access/@setsockopt/@signal/@accept/@recv/@send`
  重写到兼容层包装；链接自动附带三份 C 源与 `-lws2_32 -lwinhttp -ladvapi32 -luser32`；`read_file`/`write_file`
  打开失败返回空串/0（修复 `0xC0000409`）；`build` 自动补 `.exe`。`hic` 本体新增
  `host_is_win` / `host_file_exists` / `host_exe_dir` / `strip_crlf` 及 Windows 链接/运行分支。
- **标准库与工具**：`env` / `dir` / `io` / `toml` / `net` 改走垫片，不再依赖 `sh`/`ls`/`grep`/`find`/`sha256sum`；
  修复 `toml._t_strip_comment` 截断位置未写 NUL 的缺陷；`hip` 2.1 全面去 shell（tar.exe 处理 zip、纯 Hi 遍历/哈希/排序）；
  `HiIDE` 去 shell（stdin 读行、`exec_out`、纯 Hi grep）；`HiStudio` 0.1.3 原生 cargo 构建。
- **验证**：`run_all.py` **17/17** 全部通过；自举固定点 B == C == D（新 IR md5 `5fb67c722a1ebca2b0ce1bbac9e8836b`，
  5,134,214 B）；`tests/verify_*` 中仅测试端做 Windows 适配（临时文件、信号、假链接器 `.cmd`、路径归一、日志乱序比较）。
- 详见根目录 `Windows适配说明.md`。

### 新增

- **标准库（40 → 45 模块，纯 Hi，双端逐字一致）**：
  - `stdlib/set.hi`：字符串集合 `set_new / set_add / set_has / set_del / set_len / set_clear / set_keys /
    set_union / set_inter / set_diff / set_is_subset / set_equal / set_show`。
  - `stdlib/heap.hi`：二叉最小堆 `heap_push / heap_peek / heap_pop / heap_from / heap_sort`。
  - `stdlib/date.hi`：`date_is_leap / date_days_in_month / date_is_valid / date_to_days / date_year /
    date_month / date_day / date_weekday / date_weekday_name / date_iso / date_datetime / date_add_days_iso`。
  - `stdlib/log.hi`：分级日志 `log_new / log_set_level / log_get_level / log_init / log_level_from_str /
    log_level_name / log_enabled / log_debug / log_info / log_warn / log_error / log_kv`。
  - `stdlib/args.hi`：命令行解析 `args_count / args_raw / args_all / args_flag / args_opt / args_opt_int /
    args_pos_count / args_pos / args_pos_all / args_usage`。
  - 扩充 `stdlib/string.hi`（`str_join / str_insert / str_strip_prefix / str_strip_suffix / str_trim_char /
    str_is_alpha / str_is_digit / str_is_alnum / str_is_space / str_is_upper / str_is_lower / str_title /
    str_truncate / str_center / str_levenshtein`）、`math.hi`（精确 `pi`/`euler`、`fsin/fcos/ftan/flog/flog2/
    fexp/ffloor/fceil/fround/fpowf/fmod/fsign`、`comb/perm/digit_count/reverse_int/is_square/is_coprime`）、
    `list.hi`、`stats.hi`、`csv.hi`、`json.hi`（`json_get_float / json_type_of / json_valid / json_pretty`）。
- **hip 2.1**（`tools/hip/hip_v2.1.hi`，1,226 行；`bin/hip_v2.1_hi` / `bin/hip_v2.1_hic`）：
  - `install <dir|zip> [--frozen] [--path <dir>]`：支持目录与 zip；读取 `[dependencies]` **递归安装**
    （在 `HIP_PATH` 或 `--path` 写入的 `$HIP_HOME/.last_path` 下找 `<name>/hip.toml`，先依赖后本体，
    深度上限 16，找不到源码报错中止）；成功后写当前目录 `hip.lock`（行格式 `name version sha256`，按名排序）；
    `--frozen` 不写锁，按锁校验版本与内容哈希一致才安装（不一致退出码 1）。
  - `pack <dir> [-o out.zip]`：临时目录 + `zip -qr` 产出顶层 `<name>-<version>/` 的 zip 并打印 sha256；
    `verify`：按 `hip.lock` 校验已装包目录内容哈希（`OK`/`MISMATCH`/`MISSING`，失败退出码 1）。
  - `versions <name>` / `pin <name> <version>` / `active <name>` / `outdated` / `list --all`：
    多版本并存，`$HIP_HOME/pins.txt` 指定激活版本，`paths` 与 `info.active` 按激活版本（pin 优先，否则最高）；
    `info` 增加 `active` / `hash` 与依赖列表。
  - 文档 `docs/技术文档/hip包管理指南.md` 重写为 2.1 版；新增 `tests/verify_hip_v2.1.py`（34 场景双端逐字一致 + 13 项结果断言）。
- **HiStudio 0.1.3**（`ide/histudio-rs/`，`bin/histudio_v0.1.3`）：
  - `symbols.rs`：`SymbolKind` 新增 `Field`；`scan_source` 解析顶层 `struct Name:` 下缩进字段
    （`scope = Some(struct_name)`，`type_hint = Some(type)`）；新增 `variable_type(name, current_fn)` 与
    `complete_member(type_name, prefix, limit)`；新增单元测试 `struct_fields_and_member_complete`。
  - `main.rs`：符号面板输入 `变量.` 或 `类型名.` 触发成员补全并显示「成员补全 · 类型 X」；
    默认编译器候选优先 `hi_v0.1.13` / `hic_v0.1.13`；版本标题/状态栏更新。
- **HiIDE v1.3**（`tools/hiide/src/hiide_v1.2.hi`，`bin/hiide_v1.3_hi` / `bin/hiide_v1.3_hic`）：
  - 新增命令 `stat`（字节/行/空行/注释/函数数）、`find <text>`、`grep <text>`（`grep -rn -f ... --include='*.hi'`）、
    `symbols`（顶层 def/struct/enum/extern 及行号）、`replace <n> <text>`、`del <n>`、
    `insert <n> <indent> <text>`；帮助/补全词表/版本显示更新为 v1.3。

### 修复

- **标准库**：
  - `io.file_exists`：改为 shell `test -e`，修复 Rust `hi` 对不存在文件 `read_file` 段错误、
    `hic` 恒返回 true 的问题（同时修复 HiIDE 在无当前文件时崩溃）。
  - `string.str_repeat` 负数次数不再死循环/异常；`math.lcm(0,0)` 不再除零；
  - `csv.csv_field` 正确处理带引号字段与负下标；`json.json_unescape` 支持 `\uXXXX` 与代理对。
- **`hic` 本体（`compiler/hic/hic_llvm_v1.9.30_修复版.hi`，17,420 行，247 def）**：
  - K12：函数返回 `[str]` 数组；K13：一元正负号与二元表达式组合；K14：数组变量被返回数组函数重赋值后的 `len()`；
  - K15：`while` 条件含 `and`/`or` 时改为短路展开循环（`__scwN_w` 标志 + 体末判定），修复条件越界求值；
    缩进改写为单次缓冲 + `substr_new` 线性构造，避免 3000+ 行循环体自举 OOM；
    K15b：退出判定变量按条件中顶层 and/or 个数取 `__scwN_c_<n-1>`（新增 `sc_count_kw`），
    修复 3 个及以上操作数的 while 条件（如自举主循环 `scan == 1 and tp < cnt and TK[tp] != 5`）检查错变量导致的死循环；
    `expand_shortcircuit` 提前到 `expand_arrays` 之前，使条件中的数组读取（`TK[tp]`）随迭代重新求值；
  - K17：`clone([T])` 两遍降级为逐槽复制循环（深拷贝），数组表查询改 `ar_lookup` 降低自举耗时。
- **Rust `hi`**：
  - `gen_main_wrapper` 将用户 `main() -> int` 返回值截断/扩展为 i32 作为进程退出码（此前恒返回 0）；
  - 新增 `exit(code)` 内建（codegen 调 `@exit`；typeck / borrowck / resultpass 登记）。

### 测试与版本

- 新增 `tests/verify_regress_0.1.13.py`（9/9：K12/K13/K14/K15（含 3 操作数）/K17 + stdlib 修复 + `main` 返回码/`exit`）；
  `tests/verify_hip_v2.1.py`（34 场景双端逐字一致 + 13 项结果断言）；`tests/verify_ide_0.1.13.py`（HiIDE v1.3 双端会话逐字一致 + HiStudio 0.1.3 校验）；
  `tests/verify_stdlib_dual_v0.1.8.py` 增 `string3/math2/list2/stats2/csv2/json2/set/heap/date/log/args/io2`，共 **46/46**；
  `tests/*.py` 默认二进制路径统一为 `bin/hi_v0.1.13` / `bin/hic_v0.1.13`。
- `run_all.py` 扩为 **17 组**（新增 Regress、IDE；hip 组改用 `verify_hip_v2.1.py`）。
- 版本迭代：`hi` / `hic` / 字节码链 / 语言 / 标准库 → **0.1.13**；`bin/hi_v0.1.13`、`bin/hic_v0.1.13`、`bin/hic_v7.2`；
  `bin/hic_v7.2_body` 更新为含 K12–K17 的自举产物；自举固定点 B==C==D（IR md5 `4cea26cecd85744ff4d253a218d7e4ac`）。

---

## 0.1.12（0.2 第九步 #16 / compiler1.11）：交叉编译（Android NDK / iOS）+ 移动端 APP 宿主工程（2026-12-17）

版本号正常迭代：0.1.11 → **0.1.12**。本轮补齐原生代码交叉编译与 Android/iOS 宿主工程生成；
`hic` 本体未改，自举固定点沿用 0.1.10。

### 新增

- **原生交叉编译（`hi build` / `hic build` 双端）**：
  - 新增 `--target <triple>`（或 `HI_TARGET`）、`--sysroot <dir>`、`--emit-obj`；`hi build` 支持灵活参数顺序；
  - `hi` 驱动 `Target::initialize_all`，按目标三元组创建 TargetMachine 并设置模块 triple / data layout，
    交叉目标使用空 CPU/特性（通用指令集），宿主目标保持原行为；
  - 支持 `aarch64-linux-android`、`armv7a-linux-androideabi`、`x86_64-linux-android`、`arm64-apple-ios`、
    `x86_64-apple-ios-simulator` 等三元组；`--emit-obj` 输出 ELF / Mach-O 目标文件；
  - NDK sysroot 自动探测（`--sysroot` → `HI_SYSROOT` → `HI_NDK_SYSROOT` → `ANDROID_NDK_HOME`/`ANDROID_NDK_ROOT`
    → `ANDROID_HOME`/`ANDROID_SDK_ROOT` 下 `ndk/<最高版本>`）；clang `-target` 自动补 `HI_ANDROID_API`（缺省 24）；
    Android 链接 `--sysroot -fuse-ld=lld -lm`，iOS 链接 `-isysroot -lm -pthread`；
  - 缺少 NDK / iOS SDK 时返回明确中文错误并提示 `--emit-obj`；`hic run` 拒绝交叉目标。
- **移动端 APP 宿主工程（`hi app build --target android|ios`，`hic` 同）**：
  - 新增 `runtime/mobile/gen.rs`（双端共用 `#[path]` 引入）与 `runtime/mobile/` 模板：
    `android/`（`settings.gradle`/`build.gradle`/`app/build.gradle`/`AndroidManifest.xml`/`strings.xml`、
    `MainActivity.java` 虚拟源 `appassets.androidplatform.net`、`NativeBridge.java` `@JavascriptInterface` 同步桥、
    `assets/www/` 应用包副本）与 `ios/`（`HiApp.xcodeproj/project.pbxproj`、`AppDelegate.swift`、
    `ViewController.swift`（`WKUIDelegate` 拦截 `prompt`）、`SchemeHandler.swift`（`hi-app://` 方案）、
    `NativeBridge.swift`、`Info.plist`、`HiApp/www/` 应用包副本）；
  - 新增 `runtime/mobile/hi_app_bridge.js`：Android 走 `hiNative.call`、iOS 走 `prompt("__HI_NATIVE__" + JSON)`，
    统一暴露 `window.__HI_APP__`（`platform=android/ios`、`shell=android-webview/ios-wkwebview`）；
    构建时写入应用包并在 `index.html` 首个 `<script>` 前注入引用；
  - 原生方法/权限/沙箱语义与桌面壳一致；默认 `--target web` 不变；非法目标与 `web build --target` 报错。

### 测试与版本

- 新增 `tests/verify_cross_0.1.12.py`（**25/25**）：双端版本、8 项双端 `--emit-obj` 对象架构（ELF64 AArch64 /
  ELF32 ARM / Mach-O arm64 / Mach-O x86_64）、假 NDK + 假链接器验证 `-target/--sysroot/-fuse-ld=lld`、
  `--sysroot` 显式 + `HI_ANDROID_API=29`、iOS 无 SDK 错误、假 SDK 的 `-isysroot` 链接参数、
  Android 宿主工程结构与 XML/占位符/桥注入/wasm 魔数、双端宿主源码一致、Java 源码经 Android API 桩 `javac` 编译、
  iOS 工程/plist（plistlib）/pbxproj/Swift 括号校验、双端 iOS 宿主一致、Node `vm` 验证桥脚本双分支、
  非法目标拒绝、默认 web 目标不变。
- `tests/verify_examples.py` 不变（原生 34/34）；`run_all.py` 新增「Cross」组（**15 组**）；
  `tests/*.py` 默认二进制路径更新为 `bin/hi_v0.1.12` / `bin/hic_v0.1.12`。
- 版本迭代：`hi` / `hic` / 字节码链 / 语言 / 标准库 → **0.1.12**；二进制
  `bin/hi_v0.1.12`、`bin/hic_v0.1.12`（`bin/hic_v7.2` 字节相同）；`bin/hic_v7.2_body` 不变。
- 自举：本体未改，固定点沿用 0.1.10（B==C==D，IR md5 `362152064b285733ad0404f900b4ed70`）。
- 全量验证：15 组通过（示例 34/34、标准库 34/34、差分 20/20、hip 21/21、闭包 6/6、Result 7/7、
  Spawn对象 8/8、HTTP 40/40、WASM 22/22、Web 15/15、App 16/16、Cross 25/25、缺陷 10/10、原生类型 5/5、自举）。

---

## 0.1.11（0.2 第八步 #15 / compiler1.10）：APP 壳（WebView）+ 原生桥（2026-12-17）

版本号正常迭代：0.1.10 → **0.1.11**。在 Web 绑定层之上补齐 APP 包格式、原生桥标准库与
可运行的桌面 WebView 参考壳；`hic` 本体未改，自举固定点沿用 0.1.10。

### 新增

- **`stdlib/app.hi`（第 40 个标准库模块，仅 wasm 目标）**：
  - 通用：`app_has_shell / app_call / app_last_error / app_ok`
  - 信息：`app_platform / app_shell / app_info / app_has_permission`
  - 存储：`app_store_get / app_store_set / app_store_remove / app_store_clear`
  - 剪贴板：`app_clipboard_get / app_clipboard_set`
  - 沙箱文件：`app_file_read / app_file_write / app_file_exists / app_file_list / app_file_remove`
  - 通知/日志：`app_notify / app_log`
- **`runtime/app/hi_app_shell.js`（桌面参考壳，Node 零依赖）**：
  本地 HTTP 服务（`HI_APP_URL=` 输出）、入口页注入 `/__hi_shell__.js` 的同步
  `window.__HI_APP__` shim、`POST /__hi_native__/call` 原生端点；能力 `app.info/platform/shell/
  permission/log`、`store.*`、`clipboard.*`、`fs.*`（`files/` 沙箱，拒绝绝对路径与 `..`）、
  `notify`；按 manifest `permissions` 逐项鉴权；数据目录 `~/.hi-app-data/<id>/`
  （`store.json` / `files/` / `clipboard.txt` / `notifications.log`）；`--port/--no-open/
  --data-dir`；有图形会话时用 `chromium --app=<url>` 开窗。
- **`runtime/web/hi_runtime.js`**：新增 `hi_web_has_shell`、`hi_web_native_call`、
  `hi_web_native_error` 三个 env 导入；支持 `options.native` 注入。
- **双端 `app` 子命令**（`hi` / `hic`）：
  - `app build <file.hi> [-o dir] [--name N] [--version V] [--id ID] [--permissions a,b]`
    → `manifest.json` + `app.wasm` + `hi_runtime.js` + `index.html`（默认输出 `dist_app`）
  - `app run <file.hi|app_dir> [--no-open] [--port N] [--data-dir D]`
    → 临时构建（或直接用已构建目录）并以 Node 壳运行；壳脚本内嵌在二进制里
- **示例**：`examples/app_notes.hi` + `examples/app_notes.html`（便签：store 保存 / 文件导出读取 /
  剪贴板 / 通知 / 清空 / 刷新与重启壳后持久化 / 无壳降级提示）。

### 测试与版本

- 新增 `tests/verify_app_0.1.11.py`（**16/16**）：双端 `app build` 产物与 manifest、`app.hi`
  全量原生调用探针（`tests/fixtures/app_probe.hi`）、壳侧真实落盘与路径穿越拒绝、
  `--permissions app` 最小权限、`web build` 无壳降级、`app_notes` 端到端（双端 + 一致）、
  壳重启持久化、`hi app run <源文件>` 与 `hic app run <已构建目录>`。
- `tests/verify_examples.py` 跳过 `use "app"` 的 APP 示例（原生 34/34）；
  `run_all.py` 新增「App」组（**14 组**）。
- 版本迭代：`hi` / `hic` / 字节码链 / 语言 / 标准库 → **0.1.11**；二进制
  `bin/hi_v0.1.12`、`bin/hic_v0.1.12`（`bin/hic_v7.2` 字节相同）；`bin/hic_v7.2_body` 不变。
- 自举：本体未改，固定点沿用 0.1.10（B==C==D，IR md5 `362152064b285733ad0404f900b4ed70`）。
- 全量验证：示例 34/34、标准库 34/34、差分 20/20、hip 21/21、闭包 6/6、Result 7/7、
  Spawn对象 8/8、HTTP 40/40、WASM 22/22、Web 15/15、App 16/16、缺陷追踪 10/10、
  原生类型 5/5、自举 B==C==D。

---

## 0.1.10（0.2 第七步 #14 / compiler1.9）：Web 绑定层 + 前端组件框架（2026-12-17）

版本号正常迭代：0.1.9 → **0.1.10**。在 WASM 目标之上补齐浏览器绑定层与响应式组件框架，
双端（`hi` / `hic`）同构，并在无头 Chromium 中完成真实页面验证。

### 新增

- **`stdlib/dom.hi`（Web 绑定层）**：元素句柄（int，0 不存在）与 DOM API ——
  `dom_query/count/nth/by_id/body/create`、`dom_text/set_text`、`dom_html/set_html`、
  `dom_attr/set_attr/remove_attr`、`dom_value/set_value`、`dom_checked/set_checked`、
  `dom_style/style_get`、`dom_add_class/remove_class/toggle_class/has_class/set_class`、
  `dom_append/prepend/remove/clear/parent/focus`；事件 `dom_on/dom_off/dom_on_delegate/dom_on_click`
  （闭包回调 `fn(int) -> void`，参数为命中元素句柄）；`dom_storage_*` / `dom_session_*`；
  fetch `dom_fetch/dom_fetch_get/post/status/text/error/header`；JS 互操作
  `dom_js_call/dom_js_call0/dom_js_eval/dom_log`；`dom_timeout/dom_clear_timeout`；
  hash 路由 `dom_route_get/navigate/on/off`。
- **`stdlib/ui.hi`（组件框架）**：信号 `ui_signal/ui_get/ui_set/ui_watch`；组件
  `ui_mount/ui_mount_el/ui_refresh/ui_unmount`（渲染期自动依赖收集，信号变化后微任务重渲染
  整块 `innerHTML`）；事件委托 `ui_on`；路由 `ui_route/ui_navigate/ui_on_route/ui_route_off`；
  模板 `ui_esc/ui_attr/ui_h/ui_hc/ui_text`。
- **`runtime/web/hi_runtime.js` 重写（约 650 行）**：元素表与 `WeakMap` 去重、`hi_web_*` 全部绑定、
  `hi_web_alloc/free`、`hi_web_dispatch_i64/str`、fetch 响应表、信号/组件调度、
  事件/路由/定时器登记、WASM 导入白名单（仅 `hi_wasm_write` 与 `hi_web_*`）。
- **`runtime/web_bridge.c`（新增）**：`hi_web_alloc/free` 与闭包 dispatch；用
  `HI_COMPILER_HIC` 区分 `hi`（闭包结构体 `{fnptr, env}` 直接调用）与
  `hic`（闭包句柄经弱符号 `__hi_call1` 分派，未定义时不引入额外导入）。
- **构建器**：`hi` / `hic` 的 `web build` 链接期自动附加 `web_bridge.c`，导出 `hi_web_alloc/free/
  dispatch_i64/dispatch_str` 与源码全部顶层 `def`（跳过 `main`、去重）；同目录同名 `.html`
  复制为 `index.html` 作为自定义页面模板。
- **标准库模块数**：37 → **39**（新增 `dom`、`ui`）。

### 修复（`hic` 本体 5 处）

- `expand_nested_calls` 跳过 `extern ` / `use ` 声明行（避免拍平 `fn(...)` 类型标注导致 E10）。
- typecheck 变量收集对 `x: T = ...` 取冒号前标识符（避免 lambda 带标注形参误报 E2）。
- 多参调用实参在形参为 `ptr` 而实参非 `ptr` 时补 `inttoptr i64 %v to ptr`（修复传闭包给 extern）。
- 函数结束补发块合并标签前，若当前块未以 terminator 结束先补 `br`（RETFIX2，修复 `expected instruction opcode`）。
- `hc_rw_expr` 局部变量/形参优先于同名顶层函数（SHADOWFIX，修复实参被替换为 `__hi_clo_new_fn_*`）。

### 版本与测试

- 版本迭代：`hi` / `hic` / 字节码链 / 语言 / 标准库 → **0.1.10**；二进制
  `bin/hi_v0.1.10`、`bin/hic_v0.1.10`（`bin/hic_v7.2` 历史资产名保留，字节相同）。
- 新增 `tests/verify_web_0.1.10.py`（**15/15**）：纯导出函数在 Node 经 `allocString/readString` 调用、
  无头 Chromium 覆盖综合绑定页（`tests/fixtures/web_app.hi` + `web_app.html`）与
  `examples/web_todo.hi` 端到端，要求双端行为逐项一致、wasm < 200 KB。
- 新增 `examples/web_todo.hi` / `examples/web_todo.html`；`tests/verify_examples.py` 自动跳过
  `use "dom"` / `use "ui"` 的 Web 示例（原生仍 34/34）；`run_all.py` 新增「Web」组（**13 组**）。
- 自举固定点重建：本体源码 17,155 行 / 246 def，B==C==D，IR md5
  `362152064b285733ad0404f900b4ed70`（4,892,362 B），`bin/hic_v7.2_body` md5 `0abd71a0235b6a172019ca7deadd8b77`。
- 全量验证：示例 34/34、标准库 34/34、差分 20/20、hip 21/21、HTTP 40/40、WASM 22/22、
  Web 15/15、闭包 6/6、Result 7/7、Spawn对象 8/8、原生类型 5/5、缺陷追踪 10/10、自举 B==C==D。

---

## 0.1.9（0.2 第六步 #13 / compiler1.8）：WASM 目标 + Web 构建（2026-12-16）

版本号正常迭代：0.1.8 → **0.1.9**。`hi` 与 `hic` 均支持把 Hi 源码编译为
`wasm32-unknown-unknown`，在 Node / 浏览器运行，输出与 native 逐字一致。

### 新增

- **`hi web build <file.hi> [-o dir]` / `hi web run <file.hi>`**，以及
  **`hic web build` / `hic web run`**：产物目录固定四件 —— `app.wasm`、`hi_runtime.js`
  （浏览器/Node 通用胶水）、`run.js`（Node 入口）、`index.html`（白/灰演示页）。
- **WASM PAL `runtime/wasm_pal.c`**：按 Hi IR 的 i64 长度签名提供
  `malloc`/`free`/`calloc`/`realloc`（32 MB 静态 arena + 块头）、
  `printf`/`sprintf`/`snprintf`/`putchar`/`puts`（自实现 `%s %c %d %u %x %X %p %f %g %e` 等）、
  `strlen`/`strcmp`/`strstr`/`memcpy`/`memset`/`memmove`/`strtoll`、
  `sqrt`/`sin`/`cos`/`tan`/`exp`/`log`/`log2`/`log10`/`pow` 等数学函数、`exit`/`abort`。
  唯一导入：`env.hi_wasm_write(ptr, len)`（输出字节流交给 JS）。
- **JS 胶水**：`WebAssembly.compile` 后按 `WebAssembly.Module.imports` 白名单检查；
  只允许 `hi_wasm_write`，遇到 `net_*` / 文件 / 线程等原生符号直接抛出明确中文错误。
  兼容 `hi`（入口 `hi_main`）与 `hic`（入口 `main`）。
- **`hic` 侧不修改本体**：`web` 子命令由 Rust 启动器实现（后端出 IR → `irharden` → `staticcheck` →
  clang wasm32 链接），双端共用同一份 PAL 与胶水文件。

### 修复

- `runtime/hi_rt.c`：dict 墓碑哨兵由 `(void *)(intptr_t)-1` 改为 `(void *)1`。
  wasm32 指针为 32 位，`ptrtoint ptr → i64` 零扩展后 `0xFFFFFFFF != -1`，导致
  `hi_dict_free` 把墓碑当有效键 `free()` 触发越界；改为 1（malloc 16 字节对齐，永不冲突），
  并重新生成 `stdlib/native_rt.ll`。
- wasm 链接启用 `-mbulk-memory`，使 `native_rt.ll` 的 `llvm.memcpy.p0.p0.i64` 降级为
  `memory.copy` 指令，避免与 Hi IR 直接调用 `memcpy(ptr, ptr, i64)` 的函数签名冲突。

### 版本与测试

- 版本迭代：`hi` / `hic` / 字节码链 / 语言 / 标准库 → **0.1.9**；二进制
  `bin/hi_v0.1.9`、`bin/hic_v0.1.9`（`bin/hic_v7.2` 历史资产名保留，字节相同）。
- 新增 `tests/verify_wasm_0.1.9.py`（**22/22**）：算术/字符串/列表/闭包/Result/dict+strbuf
  六组用例在 `hi` 与 `hic` 下分别 native 基线 + `web build` + `node run.js`，要求逐字一致；
  另查四件产物、wasm 魔数、双端胶水逐字相同、wasm < 200 KB、`web run`、不支持特性提示。
- 新增 `examples/wasm_demo.hi`；`run_all.py` 新增「WASM」组（**12 组**）。
- 全量验证：示例 34/34、标准库 34/34、差分 20/20、hip 21/21、HTTP 40/40、WASM 22/22、
  闭包 6/6、Result 7/7、Spawn对象 8/8、原生类型 5/5、缺陷追踪 10/10、
  自举 B==C==D（IR md5 `321356abd7fa789d4fa43f757ca6cb9b`）。

---

## 0.2 第五步（#12 / compiler1.7）：HTTP 服务栈 + 线程池（2026-12-16）

新增纯 Hi 标准库 `stdlib/http.hi`：HTTP/1.1 服务端协议栈、路由、中间件链、响应构造、
流式 chunked、固定 worker 线程池、连接超时/慢连接踢出与优雅退出；`hi` 与 `hic` 双端一致，
自举固定点重建。

### 新增

- **协议层**：`http_parse_header_block` / `http_parse_request` / `http_read_request`（socket 读取，
  支持 keep-alive、管线化 leftover、Content-Length 与 chunked）、`http_chunk_decode` 状态机
  （`ok`/`more`/`bad`）；URL 编解码（`http_url_encode` / `http_url_decode_q` / `http_url_decode_path`）、
  query/form/multipart 解析、响应构造（`http_resp_new` / `_status` / `_body` / `_ct` / `_header` /
  `_json` / `_html` / `_text` / `_file`）、完整发送与 chunked 流式（`http_stream_begin/write/end`）。
- **路由层**：`http_router_add`（不可变字符串表 `METHOD|pattern|id
`）、`http_path_match`
  （`:param` 与末尾 `*` 通配）、`http_route_match`（404 / 405 + `Allow` 聚合）、
  `http_dispatch(routes, handler, req)`。
- **中间件链**：类型 `fn(str) -> str` 闭包，按「包装 next」组合（`mw_auth(mw_log(base))`）；
  `struct HttpApp { mw }` / `http_app(mw)`；`http_mw_continue()` 表示继续。
- **并发层**：`http_server_config` / `http_server_run_at(port, workers, timeout_ms, max_body,
  max_header, app)` / `http_server_run`；`http_pool_spawn` 递归 `spawn` 固定 worker 共享 `accept`；
  `http_conn_loop` 每连接 keep-alive 循环；超限返回 431 / 413 / 400；慢连接由 socket 读写超时踢出；
  `http_server_stop` / `http_server_stopping` / `http_wait_stop` / `http_server_reset_stop`
  与 `sig_stop_install()`（`SIGTERM`/`SIGINT` 写原子槽 1023）实现优雅退出（等待在途请求）。
- **编译器内置（双端一致）**：
  - 新增 `sig_stop_install() -> int`：安装 `SIGTERM(15)`/`SIGINT(2)` 处理器，`@hi_atomics[1023] = 1`
    （`hi` typeck/codegen 新增；`hic` 新增 bif 37、`tc_bif_name`/`is_builtin`/`rp_builtin_ret`、
    IR 前导 `@hi_sig_stop_handler` 与 `@signal` 声明；启动器 `staticcheck.rs` 白名单放行）。
  - `net_listen`：加 `SO_REUSEADDR`、backlog 8→128、`bind`/`listen` 失败返回 `-1`（不再返回 fd）。
  - `net_recv`：`recv()` 返回 -1（含超时）收敛为 0，避免负长度写坏堆。
- **修复**：
  - `hi` 加载器：`use` 子模块也执行原生运行时（dict/strbuf）类型名重写与一次性 extern 声明注入
    （此前子模块 `dict` 类型未替换、`dict_*` 声明缺失）；
  - `hic`：闭包/函数类型展开 `hc_run` 移到 `use` 展开之后（此前 stdlib 模块内 `fn(...)` 形参/字段
    残留到 typecheck，被 E10 误报 `fn`/闭包变量未定义）；
  - `hic` E4：仅把以引号开头的表达式视为字符串字面量，修复 `return send_all(fd, "0\r\n\r\n")` 误报；
  - `http_resp_file` 通过 `access(path, R_OK)` 先判存在，缺失文件返回空正文而不崩溃；
  - `http_read_request` 在完整请求一次到达时也校验 `max_header`（此前只在不完整头时检查）。
- **测试与示例**：`tests/verify_http_0.1.8.py`（40/40：离线 6 组 + 实时 14 项×2，含真实 socket
  keep-alive/管线化/中间件 403/431/413/400/慢连接踢出/2 worker 并发/在途请求优雅退出/chunked 流式）、
  `examples/http_demo.hi`；`run_all.py` 新增「HTTP」组（**11 组**）。
- **文档**：新增 `docs/技术文档/HTTP服务栈.md`，同步 `README.md` / `VERSION.md` /
  `docs/用户文档/Hi语言完整指南.md` / `docs/用户文档/标准库函数清单.md` / `stdlib/README.md` 等。

### 验证（compiler1.7）

| 项 | 结果 |
|---|---|
| HTTP 专项 | **40/40** 通过（离线双端逐字一致 + 实时双端各自 socket 客户端验证） |
| 示例 / 标准库 | **33/33**（新增 `http_demo.hi`）、34/34 |
| 差分 / hip | 20/20、21/21 |
| 原生类型 / 闭包 / Result / Spawn对象 / 缺陷追踪 | 5/5、6/6、7/7、8/8、10/10 |
| 自举固定点 | **B == C == D**（IR md5 `321356abd7fa789d4fa43f757ca6cb9b`，4,874,137 B；本体 17,087 行 / 246 `def`，842,353 B，md5 `7120cb942d7cf2dfde871dd3a5a1c213`） |
| 部署本体 | C 代 836,808 B，md5 `94e356ddaacfa3ee2882b9f55ec51870`（A 代 828,384 B） |
| 一键回归 | **11/11**（新增「HTTP」组） |

详见 [`docs/技术文档/HTTP服务栈.md`](docs/技术文档/HTTP服务栈.md)。

---

## 0.2 第四步（#11 / compiler1.6）：spawn 跨线程传对象（2026-12-14）

`spawn` 跨线程参数从纯标量扩展到 `str` / `[T]` / `struct`（按值拷贝），返回值支持标量 / `void` / `str`；
`hi` 与 `hic` 双端一致，自举固定点重建。

### 新增

- **参数**：标量按位打包；`str` 在 `spawn` 处复制为新堆串；`[T]` 克隆元素缓冲；`struct` 按字段按值
  （含嵌套 struct / `str` / 列表字段）。调用方与 worker 互不影响。
- **返回**：标量 / `void` / `str`（`str` 回传时再复制一份）；聚合返回（`[T]` / `struct`）第一版不支持，
  编译期报错（`hi` typeck / `hic` E12）。
- **`hi` 端（Rust）**：typeck 放开 spawn 参数并收紧返回值；codegen 新增 `dup_cstr` / `box_value` /
  `unbox_value` / `is_agg_ty`，改造 `gen_spawn` / `get_or_build_thunk` / `gen_join`；thunk 退出释放
  聚合副本与装箱块（返回标量/void/str 时同时释放 `str` 参数副本）。
- **`hic` 端（Hi 本体）**：新增参数类别表 `FPK`（标量/float/str/列表）；spawn 打包按类别复制或克隆；
  新增手写 IR 助手 `@hi_list_dup`（`@hi_atomics` 槽段克隆）；thunk 支持 `void` 返回与 `str` 指针回写；
  join 对 `ptr` 任务 `inttoptr` 还原；typecheck 移除旧 E1、新增 E12。
- **修复**：`hic` 的 `async def` 函数识别（`tc_strip_async` 规范化、`expand_arrays` 作用域名与
  形参数组注册、启动器 `staticcheck.rs` 的 `match_def`/`is_decl_line` 兼容 `async` 前缀）。
- **测试与示例**：`tests/verify_spawn_objects_0.1.8.py`（8 组双端逐字一致）、`examples/spawn_objects_demo.hi`；
  `run_all.py` 新增「Spawn对象」组（**10 组**）。

### 验证（compiler1.6）

| 项 | 结果 |
|---|---|
| Spawn对象专项 | **8/8** 双端逐字一致 |
| 示例 / 标准库 | **32/32**（新增 `spawn_objects_demo.hi`）、34/34 |
| 差分 / hip | 20/20、21/21 |
| 原生类型 / 闭包 / Result / 缺陷追踪 | 5/5、6/6、7/7、10/10 |
| 自举固定点 | **B == C == D**（IR md5 `1baf420de2574088e01a5c83c5285f6c`，4,828,118 B；本体 16,985 行 / 246 `def`，836,305 B，md5 `bbe1ec29…`） |
| 一键回归 | **10/10**（新增「Spawn对象」组） |

详见 [`docs/技术文档/跨线程传对象.md`](docs/技术文档/跨线程传对象.md)。

---

## 0.2 第三步（#10 / compiler1.5）：Result<T, E> / ? 错误传播（2026-12-14）

Hi 新增内建结果类型 `Result<T, E>`：`ok(x)` / `err(x)` 构造、`?` 在行尾自动传播错误、
`is_ok/is_err` 查询与 `unwrap_*` 解包；`hi` 与 `hic` 双端一致，自举固定点重建。

### 新增

- **Result 类型**：`Result<T, E>` 可用于函数返回与变量标注；`T` 支持 `int`/`float`/`bool`/`str`，
  `E` 支持 `int`/`str`/`bool`；源码层整体降级为堆句柄 `int`（`HiResult`，按值可复制，不自动释放）。
- **构造与查询**：`ok(x)` / `err(x)` 按实参推断改写为 `__hi_rt_res_*`；
  `is_ok` / `is_err` / `unwrap_int` / `unwrap_float` / `unwrap_bool` / `unwrap_str` /
  `unwrap_err_int` / `unwrap_err_str` / `free_result` 由 prelude 自动注入。
- **`?` 传播**：`x = f(...)?`、`x: T = f(...)?` 与语句形式 `f(...)?` 降级为
  临时变量 + `if is_err(tmp): return tmp` + `unwrap_<T>(tmp)`（`?` 须在行尾）。
- **运行时**：`runtime/hi_rt.c` 新增 `HiResult` 与 16 个 `hi_res_*` 函数（字符串构造时复制，
  `free_result` 释放句柄与副本）→ 重新生成 `stdlib/native_rt.ll`；两端按需注入并剥离重复 `declare`。
- **`hi` 端（Rust）**：新增 `resultpass.rs`（类型重写、构造器/`?` 展开、prelude 注入）；
  typeck/codegen 新增 `fbits(float)->int` / `fval(int)->float` 位转换内置。
- **`hic` 端（Hi 本体）**：新增约 1,300 行 `rp_*` 源码级 pass（`rp_run` 位于 `use` 展开后、`rt_need_rt` 前）；
  行表容量 16384 → 32768 适配本体行数增长；typecheck E4 放行 `return __hi_rt_res_*("…")`。
- **修复**：`hi` codegen 的 steals 分析改为按形参下标（且仅需 drop 类型）记录，
  避免「被调函数返回标量形参」导致调用方列表实参槽被清零；`hic` `?` 展开改用 `is_err` 避开 `if not <call>` 缺陷。
- **启动器**：`staticcheck.rs` 放行 `ok/err/is_ok/is_err/unwrap_*/free_result` 与 `Result`。
- **测试与示例**：`tests/verify_result_0.1.8.py`（7 组双端逐字一致）、`examples/result_demo.hi`；
  `run_all.py` 新增「Result」组（**9 组**）。

### 验证（compiler1.5）

| 项 | 结果 |
|---|---|
| Result 专项 | **7/7** 双端逐字一致 |
| 示例 / 标准库 | **31/31**（新增 `result_demo.hi`）、34/34 |
| 差分 / hip | 20/20、21/21 |
| 原生类型 / 闭包 / 缺陷追踪 | 5/5、6/6、10/10 |
| 自举固定点 | **B == C == D**（IR md5 `0e5ca91dcf3a2cdc0caf0fa259803fd6`，4,723,993 B；本体 16,712 行 / 244 `def`，812,072 B，md5 `736a0f66…`） |
| 一键回归 | **9/9**（新增「Result」组） |

详见 [`docs/技术文档/Result与错误传播.md`](docs/技术文档/Result与错误传播.md)。

---

## 0.2 第二步（#9 / compiler1.4）：闭包 / 一等函数 / 间接调用（2026-12-14）

Hi 从「函数只能直接调用」升级为一等函数：函数值可赋值、可作实参/返回值/结构体字段、
可按实参个数经统一 ABI 间接调用；lambda 捕获标量与句柄的当值快照。

### 新增

- **函数类型**：`fn(T1, T2) -> R` 可用于变量、形参、返回类型、`struct` 字段；
  返回 `void` 写 `-> void`，实参/返回支持 `int` / `float` / `bool` / `str` / `ptr` / 嵌套函数类型。
- **命名函数转值**：`f: fn(int, int) -> int = add` 自动包 thunk；函数值可传给其他 Hi 函数。
- **lambda**：
  - 单行：`fn(x: int) -> int: x + 5`
  - 块体：`fn(x: int) -> int:` 换行缩进 + `return`
  - 支持 `void` lambda、嵌套 lambda、工厂返回闭包（`def make_adder(n) -> fn(int) -> int: return fn(x) -> ...`）
- **捕获**：按值快照捕获自由变量（`int` / `float` / `bool` / `str` / `ptr` / 函数值）；
  创建后再改外层变量不影响闭包。不支持捕获 `struct` / `[T]`、可变引用与递归闭包。
- **间接调用**：`f(a, b)` 按实参个数分派 `__hi_call0` … `__hi_call8`；函数值可存 struct 字段再取出调用。
- **统一 ABI**：闭包 = `{ id, env }` 句柄，所有 thunk 为 `i64(ptr env, i64...)`；
  float 用 `fbits`/`fval` 位转换、bool 用 `(x != 0)`、str 经 `__hi_pb`/`__hi_pi` 指针打包。
- **运行时**：`runtime/hi_rt.c` 新增 `hi_clo_new` / `hi_env_new` / `hi_env_set` / `hi_env_get`
  与 hic 用的 int64 句柄包装 `hi_clo_make` / `hi_clo_id` / `hi_clo_env` / `hi_clo_env_alloc` /
  `hi_clo_env_set` / `hi_clo_env_get` / `hi_clo_p2i` / `hi_clo_i2p` → 重新生成 `stdlib/native_rt.ll`（1450 行）。
- **hic 源码级 pass**：约 2,000 行（`hc_*` 系列）。入口 `hc_run` 在 `expand_match` 之后、
  `expand_nested_calls` 之前执行；无 `fn(` 时原样返回（自举本体走此分支）。
  lambda 降级为隐藏 `__hi_lam_N(__env: int, __p0: int...) -> int` + thunk `__hi_thunk_l_N`
  + 工厂 `__hi_mkclo_l_N`；命名函数生成 `__hi_thunk_fn_<name>` / `__hi_clo_new_fn_<name>`；
  `#HIID` 行汇总后生成 `__hi_call0..8` if 链派发表。
- **hi 端（Rust）**：parser 解析 lambda 提升为隐藏函数（带 captures）；typeck 检查 lambda 体与函数类型一致性；
  codegen 生成 thunk / 闭包对象 / 间接调用。
- **启动器静态检查**：`BUILTINS` 加 `fbits`/`fval`，`KEYWORDS` 加 `fn`；
  非调用形式出现的标识符一律视作已知，避免 `f(x)` 间接调用被误报 `[TYPECK][E10]`。
- **测试与示例**：`tests/verify_closures_0.1.8.py`（6 组双端逐字一致）、
  `examples/closure_demo.hi`；`run_all.py` 新增「闭包」组（**8 组**）。

### 验证（compiler1.4）

| 项 | 结果 |
|---|---|
| 闭包专项 | **6/6** 双端逐字一致 |
| 示例 / 标准库 | **30/30**（新增 `closure_demo.hi`）、34/34 |
| 差分 / hip | 20/20、21/21 |
| 原生类型 / 缺陷追踪 | 5/5、10/10 |
| 自举固定点 | **B == C == D**（IR md5 `850d89c4587208e5c3156b3bdb7c5abf`，4,466,662 B；本体 15,739 行 / 214 `def`，770,024 B，md5 `66770251…`） |
| 一键回归 | **8/8**（新增「闭包」组） |

详见 [`docs/技术文档/闭包与一等函数.md`](docs/技术文档/闭包与一等函数.md)。

---

## 0.2 第一步（v1.5）：原生 dict / strbuf（2026-12-14）

0.1.8 的 `dict` / `buf` 是标准库里的模拟层（定容槽位数组 / 字符串头部编码容量）。
0.2 起把它们**下沉为编译器内建能力**，两端共用同一份运行时 IR。

### 新增

- **类型 `dict` / `strbuf`**：不透明句柄（源码层是 `str` 的别名，类型位置上 `dict`/`strbuf`
  被两端重写为 `str`，跳过字符串与注释）。
- **内置函数**（无需 `use`）：
  - dict：`dict_new` / `dict_put` / `dict_get` / `dict_get_or` / `dict_has` / `dict_del` /
    `dict_len` / `dict_cap` / `dict_used` / `dict_free` / `dict_keys_join` / `dict_to_json`
  - strbuf：`strbuf_new` / `strbuf_append` / `strbuf_push` / `strbuf_append_int` /
    `strbuf_str` / `strbuf_len` / `strbuf_cap` / `strbuf_clear` / `strbuf_free`
- **运行时**：`runtime/hi_rt.c`（开放寻址哈希表：FNV-1a 64 位哈希、线性探测、墓碑删除、
  负载 > 0.7 自动扩容；可增长字符串缓冲）→ `clang -O2 -S -emit-llvm` → `runtime/gen_rt.py`
  清理为 `stdlib/native_rt.ll` + `stdlib/native_rt.decls`。
- **按需注入**：程序用到 dict/strbuf 时，两端（`native_rt.rs` / `hic` 的 `rt_*` 函数）
  做「类型名重写 + 注入 extern 声明 + IR 末尾追加运行时」；未用到的程序 IR 一字不变。
  主模块里指向 `@hi_dict_*`/`@hi_sbuf_*` 的 `declare` 会被删掉（运行时提供 `define`），
  C 库声明按 `native_rt.decls` 去重补齐。
- **`stdlib/dict.hi` 重写为兼容层**：只保留 `dict_keys_concat` / `dict_full` 两个便捷函数，
  其余 API 由内置提供；`use "dict"` 的旧调用形态逐字可运行。
- **`dict_has` 的 bool 包装**：`hic` 的 extern 返回值不带 `bool` 类型标记（直接打印是 `1/0`），
  两端统一为 `extern _hi_dict_has_raw(...) -> int` + Hi 包装 `dict_has(...) -> bool`。

### 一个设计约束

运行时 IR 由 `clang 18` 生成，里面 `attributes` 组编号从 `#0` 开始，与主模块冲突；
`gen_rt.py` 把编号整体平移 +1000，并把所有 `declare` 抽到独立文件（LLVM 禁止同符号重复 `declare`）。
拼接后主模块文本交给 `create_module_from_ir` 重新解析（`hi` 侧）/ 文本拼接（`hic` 侧）。

### 验证（v1.5）

| 项 | 结果 |
|---|---|
| 原生类型专项 | **5/5**（dict_core / dict_legacy / strbuf_grow / IR 隔离 / 10 万键基准） |
| 10 万键 put + 10 万次 has | `hi` ~43 ms、`hic` ~51 ms，输出一致 `100000 100000` |
| 示例 / 标准库双端 | **29/29**（新增 `examples/native_containers.hi`）、34/34 |
| 差分 / hip | 20/20、21/21 |
| 自举固定点 | **B == C == D**（IR md5 `e6ba42b0cbda…`；本体 686,104 B，md5 `36a12ad3…`） |
| 缺陷追踪 | 10/10 |
| 一键回归 | **7/7**（新增「原生类型」组） |

详见 [`docs/技术文档/原生类型与运行时.md`](docs/技术文档/原生类型与运行时.md)。

---

## 0.1.8（传参改为借用，hi/hic 运行时语义对齐，2026-12-14）

### 语义变更（核心）

Rust `hi` 的数组/列表**传参不再消耗实参**。此前 `f(xs)` 会把 `xs` 的槽清零（`len(xs)` 变 0），
与 `hic` 的共享语义相反，是差分用例 `c14_stats` 唯一失败项的根因。

| 机制 | 实现 |
|---|---|
| 实参借用 | 用户函数调用用 `gen_expr` 求值，不清零实参槽 |
| 形参不释放 | `VarSlot.owned=false`，`drop_scope` / `drop_all_scopes` 跳过借用槽 |
| steals 过继 | 函数体存在 `return <形参>`（含 `y = xs; return y` 别名链，由 `block_steals` 沿 `Let` 传播）时，调用点改用 `gen_value` 清零实参 |
| 别名槽 | `y = 形参` 生成 `owned=false` 的借用别名，不参与释放 |
| 临时实参回收 | 非 `Var` 的 List 实参（`f(list_new(3))`）在调用返回后由调用点 `free` |
| 借用检查放宽 | `is_move_type` 只剩 `str`；用户函数实参一律按 `check_expr` 处理 |

调试过程中发现的两个坑（已解决，记录备查）：

1. **形参不清零 + `y = 形参`** 会让局部 `y` 释放掉调用方的数据 → 后续读到垃圾、解析器死循环、
   内存 2 秒涨到 6 GB。修法是别名槽 `owned=false` 沿借用链传递。
2. **callee 不释放形参** 时，临时列表实参无人回收，编译 300 个函数即累积 6 GB。修法是调用点回收。

### 验证

示例 23/23、标准库 30/30、**差分 20/20**（已知差异清空）、hip 21/21、自举 B==C==D
（IR md5 仍为 `28c556cc339aa102bcd416da854ca41b`，3,660,527 B）。

> 语义改动不影响本体源码生成的 IR：`hic` 本体本身不依赖「传参清零」，所以固定点保持原值。

### 版本

0.1.7 → **0.1.8**，`hi` / `hic` / 字节码链 / 语言 / 标准库同步；`tests/verify_stdlib_dual_v0.1.8.py`。

### 0.1.8 修订：struct 字段（K1/K2）与 `elif`（K6）

不改版本号（`hi`/`hic`/脚本/二进制名强绑定，升号留到 0.2 一起做），只打编译器补丁。

| 项 | 改了什么 | 文件 |
|---|---|---|
| K1 | `struct` 的 `[str]` / `[int]` / `[float]` 字段读写可用 | `compiler/hic/…修复版.hi`（`expand_struct` 族） |
| K2 | `struct` 的 `str` 字段可原地写（`byte_put` 不再崩） | 同上 |
| K6 | `elif` 两端可用（`hi` 加 token/AST，`hic` 加源码级降级 pass） | `lexer/token.rs`、`parser/mod.rs`、`tests/…`、`compiler/hic/…` |

K1/K2 是五处叠加，逐条修：

1. `expand_struct` 只认 `return Ctor(...)`，`return <变量>` 时字段全返回 0 → 支持变量返回；
2. 字段函数与扁平化形参一律 `-> int` / `: int` → 新增 `SFT` 字段类型表，按声明类型发射；
3. `expand_struct` 跑在数组 pass 之后，展开出的变量不被登记为数组 → **前移到数组 pass 之前**；
4. 展开赋值缺 `: [str]` 标注 → ctor / 调用两条路径都带标注；
5. `ar_collect` 忽略变量标注 → retarr 分支尊重 `[str]` / `[float]`；
6. 返回 struct 的函数体内 `r = make(...)` 不会被展开（调用方拿到全 0）→ 函数体里也做 ctor/调用展开，
   并对实参补一次 `sf_flat_dots`（`make(label, b.n)` 里的 `b.n` 要变成 `b_n`）。

K6：`hi` 新增 `TokenKind::Elif` + `parse_elif`（解析成「else 里套 if」）；
`hic` 新增 `expand_elif`，用「(缩进, 已加深格数)」栈把 elif 链重写成嵌套 `else: / if:`，
必须早于 `typecheck`（否则先吃 `[TYPECK][E9]`）。

另外把 `expand_enum` 一起前移到 `expand_struct` 之前：`expand_struct` 的语句分支会把
所有 `x.y` 改写成 `x_y`，`Color.RED` 会被误伤成未定义变量（`match_demo` 从 green 变 red）。

顺带：`examples/struct_container.hi` 作为常驻回归样例（struct + `[str]` + `[int]` + 原地改写 + elif 链）。

#### 追加修订（v1.2）：K7 嵌套 struct + K8 整体复制

`hic` 的 `expand_struct` 只做一层扁平化，导致「struct 里放 struct」和「struct 变量赋值给另一个变量」
两条最常见写法静默失效（读回 0，`str` 字段读野指针还会段错误）。四处改动，都在 `expand_struct` 内：

1. `NESTFLAT`：声明收集后定点迭代，把 `inner: Inner` 展开成 `inner_v, inner_w`（环状声明 8 轮不收敛则保留原样）；
2. `NESTCTOR`：新增 `sx_ctor_vals`，构造实参按叶字段铺平，支持 `Outer(Inner(1,2), 9)` 与 `Outer(i, 9)`；
3. `NESTPARAM` / `NESTTMP`：形参与 `expand_nested_calls` 外提的 `__ncN` 必须在实参铺平**之前**登记；
4. `STRUCTCOPY` / `STRUCTCOPY-BODY`：`q = p` 在顶层语句与函数体内都展开成逐字段复制，
   为此新增与 `VN` 平行的类型名表 `VTY`（列表字段要回填 `: [str]` 标注，否则退化成 K1 的乱码）；
5. `SUBFIELD`：新增 `sx_sub_fields` / `sx_sub_ftype`，未登记的复合名（`t_mid`）回退到 `t` 的字段表
   按前缀取子字段 —— 于是 `f(o.item.sku)`、`x = o.item.sku`、`Top(y.mid, 3)` 都能用。
   同时把三处调用实参的 `sf_flat_dots` **挪到** `sx_flat_args` 之前（顺序反了复合名会被当未定义变量）。

新增常驻样例 `examples/struct_nested.hi`（三层嵌套 Order→Item→Sku：构造、跨函数、嵌套写、整体复制）。

#### 追加修订（v1.3）：`extern` 支持 C 定宽整数（K3，ABI 层）

**问题**：Hi 的 `int` 是 i64，POSIX 的 `int` 是 i32。`extern "close" c_close(fd: int) -> int`
生成的 `call i32 @close(i64 %fd)` 过不了 LLVM 校验；`hic` 那边则是 preamble 的
`i32 @close(i32)` 与用户声明撞车。所有 `socket` / `open` / `read` / `ioctl` 都调不了，
只能用 `arc4random_buf` 这种"全 ptr/size_t"签名的 API 绕路。

**修法：不插桩，生成包装函数。**

```llvm
declare i32 @close(i32)              ; raw：真实原型，与 preamble 一致
define i64 @c_close(i64 %0) {        ; 包装：Hi 侧唯一入口
  %abi.a = trunc i64 %0 to i32
  %abi.call = call i32 @close(i32 %abi.a)
  %abi.r = sext i32 %abi.call to i64
  ret i64 %abi.r
}
```

调用点看到的仍是 `i64 (i64, ...)`，**代码生成一行都不用改**。`hic` 有单参数 / 多参数 /
嵌套外提 / 函数体内四条调用发射路径，逐条插 `trunc`/`sext` 很容易漏——把宽度差异收敛到
一个函数体里，是这轮唯一正确的选择。

1. `hi`：新增 `Type::FfiInt { bits, signed }`，`parse_type` 支持 `i8/u8/i16/u16/i32/u32/i64/u64/size_t/ssize_t`；
   `llvm_type` / `c_abi_type` 按真实位宽落地；`codegen` 在 extern 循环里按需用 `IRBuilder` 生成包装函数；
   `typeck` 与 `func_sigs` 把 FfiInt 归一化成 `Int`（Hi 层当整数用，读写打印都是 i64）。
2. `hic`：`ext_ty` / `ext_narrow` / `ext_unsigned` 三个映射；`ext_scan` **改存原始类型名**
   （提前归一化会丢 `sext`/`zext` 的符号信息），`EXT[base+3]` 的 bit1 标记「需要包装」；
   发射段生成 declare + 包装函数，declare 前扫一遍已有 IR 去重（与 preamble 冲突是旧行为的一部分）；
   `USN` / `FRT` / `FPT` 对包装过的 extern 指向包装签名。
3. **只有窄于 64 位才包装**：`i64`/`u64`/`size_t` 在 LP64 下与 `int` 同宽，纯标注、零成本，
   既有 extern 的 IR 逐字不变 —— 自举固定点因此完全不受影响。
4. **符号方向被回归锁死**：`abs(-5)=5`（`sext`，写错成 `zext` 得 4294967291）、
   `inet_addr("255.255.255.255")=4294967295`（`zext`，写错成 `sext` 得 -1）。
5. **同名要报错**：`extern "close" close(...)` 会让包装函数与原符号撞名，两端都明确失败，
   不会静默产出坏程序。

新增常驻样例 `examples/ffi_abi.hi`（真实文件往返：open → write → close → open → read，
外加 `strchr` / `snprintf` / `toupper`，覆盖窄形参 + 指针返回 + 变参的组合）。

### 验证（本修订）

| 项 | 结果 |
|---|---|
| 示例 | **27/27**（含 `struct_container` / `struct_return_local` / `struct_nested` / `ffi_abi`） |
| 标准库双端 | **34/34** 逐字一致 |
| 差分 / hip | 20/20、21/21 |
| 自举固定点 | **B == C == D**（IR md5 `31fc73eb6467…`；本体变了 IR 必变，判据是三代相同） |
| 缺陷追踪 | **9/9**（K1/K2/K3/K6/K7/K8 fixed 护栏，K4/K5/K9 known） |

详见 [`docs/技术文档/已知缺陷与规避-v1.4.md`](docs/技术文档/已知缺陷与规避-v1.4.md)（历史 v1.3 文档已被 v1.4 取代，不随当前干净包分发）。

#### 追加修订（v1.4）：所有权收尾——K4 / K5 / K9

三条都出在「借用实参 + 堆资源」的交界处，也是 0.1.8 里仅剩的会崩溃/会误报的缺陷。

**K5 · move 分析改为分支敏感（`borrowck/mod.rs`）**

原实现单遍顺序遍历：遇到 `return b` 就把 `b` 标成 Moved，不管这条路径是否还会汇合。
于是 `if flag: return b` 之后的代码全被误判为「使用已移动的值」，`stdlib` 才被迫坚持单入单出。

| 结构 | 现在的推理 |
|---|---|
| `if` | 两分支各自从「分支前快照」出发；以 `return`/`break`/`continue` 结束的分支不参与汇合 |
| 汇合 | may-move 的对偶：所有仍在的路径都 Moved 才判 Moved |
| `while` / `for` | 与入口状态合并（可能 0 次迭代），体内 move 不外泄 |
| 终止语句之后 | 块内后续语句不可达，跳过检查 |

`cargo test borrowck` 新增 7 条用例（含「两分支都 move 仍必须报错」的反向护栏）。

**K4 · `free_str` 只释放可证明的堆串（`codegen/mod.rs`）**

`clone_value` 对 `str` 走 `_ => Ok(value)`，返回同一指针；`"abc"` 在 `.rodata`，
`free_str` 去 free 常量区 → `free(): invalid pointer`。

第一版修法是「让 `clone(str)` 做 malloc+memcpy」，**在自举上直接炸了**：
`hic` 本体有数百处 `clone(str)` 且在 lexer/parser 热路径，A 代从 689,792 B 涨到 767,616 B，
A 编译自身时 RSS 4.87 GB 被 OOM Killer 杀掉（rc=137），自举链断在 B 代。

最终修法改为**静态堆标记**：`VarSlot` 增加 `heap` 字段，只有来源可追溯到
`alloc_bytes` / `concat` / `i2s` / `read_file`（或沿别名、clone 传播）才置真；
`free_str` 仅对这类槽发射 `free`，其余 no-op，并在释放后把标记与 `owned` 一起清掉（防二次释放）。
`hic` 的 `free_str` 本来就不发射 `free`，两端由此对齐。

**K9 · struct 构造对借用实参做深拷贝（`gen_struct_lit`）**

`gen_struct_lit` 用 `gen_value` 把实参指针直接写进字段。形参是借用（`owned=false`，不参与 drop），
字段却归新 struct 所有 → 同一块 `data` 两个所有者，双方各释放一次 → double free。

现在构造时判断来源：借用槽 + 字段 `needs_drop` → 先 `clone_value` 深拷贝再写入，源槽不清零；
局部 owned 变量维持原移动语义（清零源槽、整体转移）。

**新记两条（不影响崩溃，写进缺陷文档）**

- **K10**：`D(xs, m)` 之后修改 `xs`，`hi` 看不到（深拷贝），`hic` 看得到（共享）。两端语义差异，
  计划随 0.2 的 struct 表示改造对齐；当前建议按值语义写库。
- **K11**：`hic` 的 `expand_struct` 为每个字段生成一个含完整函数体的字段函数，副作用语句被执行
  「字段数」次（原版 0.1.8 就有，非本轮回归）。规避：返回 struct 的函数体只留 `return Ctor(...)`。

### 验证（v1.4）

| 项 | 结果 |
|---|---|
| 借用检查单测 | **12/12**（新增 7 条） |
| 示例 / 标准库双端 | 28/28、34/34 逐字一致 |
| 差分 / hip | 20/20、21/21 |
| 自举固定点 | **B == C == D**（IR md5 `31fc73eb6467…`，与 v1.3 一致） |
| 缺陷追踪 | **10/10**（K1–K9 fixed 护栏，K10 known） |

详见 [`docs/技术文档/已知缺陷与规避-v1.4.md`](docs/技术文档/已知缺陷与规避-v1.4.md)。

---

## 0.1.7（json 读写双向 + canvas 文字/混合 + 未定义函数诊断，2026-12-14）

### 标准库

| 模块 | 新增 |
|---|---|
| `json`（+9） | 序列化：`json_escape` / `json_quote` / `json_num` / `json_true_false` / `json_null` / `json_array` / `json_object`；嵌套读取：`json_path` / `json_path_str`（`a.b[0].c` 语法） |
| `canvas`（+5） | 文字：`canvas_text` / `canvas_text_width` / `canvas_text_height`（内置 5x7 点阵，覆盖 0-9 / A-Z / `.` `-` `:` / 空格，无需字体文件）；混合：`canvas_blend` / `canvas_rect_blend`（alpha 0-255） |

`json` 从「只按 key 读扁平值」变为读写双向；`canvas` 具备标注坐标轴、写数值标签的能力。
模块总数保持 **32**（无新增模块，只扩充函数）。

### 编译器（hic）

| 缺陷 | 现象 | 修复 |
|---|---|---|
| **未定义函数静默为 0** | 函数名拼错、漏写 `use`、调用不存在的 API 都能"编译通过"，运行时得 0 | 新增 `[TYPECK][E10]`：白名单 = def ∪ struct ∪ enum ∪ extern ∪ 关键字 ∪ 数学内置 ∪ codegen 内置 bif，其余调用编译期报错 |
| 注释里的 `f(a, ...)` 触发 E5 | 注释中出现的函数签名被当真实调用做参数个数校验 | 注释行跳过所有语句级检查 |
| `print(f(x)[0])` 读错元素 | 外提的 `__ncN` 临时量未登记为数组，下标按标量发射，读到垃圾值 | `__ncN` 参与返回数组登记 |
| 字符串里的 `.` 误判 float 数组 | `kvs = ["v", json_quote("0.1.7")]` 被判 `[float]`，元素按 double 位模式解释 → 编译报错/段错误 | `[float]` 判定跳过字符串字面量内部 |
| `@strN` 直接存 i64 槽 | 数组字面量展开产生的 `__arN = "字面量"` 生成 `store i64 @strN`，LLVM 拒绝 | 先 `ptrtoint` 再存，与 `sval()` 还原约定一致 |

自举固定点重建：A→B→C→D，**B == C == D**，IR md5 `e55f221a…`（3,654,057 B）。

### 验证

示例 23/23（新增 `json_demo`）、标准库 30/30、差分 19/20（唯一已知差异 `c14_stats`）、hip 21/21、自举固定点成立。

### 文档

交付前二次校订：清掉 `VERSION.md` 命令输出、`bin/` 目录清单、hic-launcher/adapters 构建说明里的旧版本号；
本体规模校正为 12,482 行 / 143 `def`；`标准库函数清单` 补齐 `net` 章节，模块总览函数数按公开 `def` 重算并加口径脚注。

### 版本

0.1.6 → **0.1.7**，`hi` / `hic` / 字节码链 / 语言 / 标准库同步；IDE 与文档站编号不变。

---

## 0.1.6（标准库 32 模块 + hip 2.0 + 图形库 + 编译器健壮性，2026-12-14）

### 标准库

| 模块 | 内容 |
|---|---|
| `base64`（新） | `base64_encode` / `base64_decode` / `base64_encoded_len`，RFC 4648，带 `=` 填充 |
| `sha256`（新） | `sha256_hex` / `sha256_hex_upper`，FIPS 180-4，纯整数实现 |
| `utf8`（新） | `utf8_byte_len` / `utf8_encode` / `utf8_decode_at` / `utf8_next` / `utf8_len` / `utf8_valid` / `utf8_prefix` / `utf8_at` |
| `format`（新） | `fmt_zeropad` / `fmt_spacepad` / `fmt_thousands` / `fmt_percent` / `fmt_bytes` / `fmt_bool` / `fmt_rightpad` |
| `toml`（新） | `toml_get` / `toml_get_text` / `toml_has` / `toml_keys` / `toml_keys_text` / `toml_valid`，最小 TOML 读取器（表头、字符串、整数、布尔、注释） |
| `string`（扩充 13 个） | `str_index_of` / `str_last_index_of` / `str_count_substr` / `str_replace` / `str_replace_first` / `str_trim_left` / `str_trim_right` / `str_pad_left` / `str_pad_right` / `str_char_at` / `str_split_count` / `str_hex_encode` / `str_hex_decode` |
| `hash`（扩充 2 个） | `crc32` / `crc32_hex` |
| `color`（新） | 24 位真彩色打包与转换：`rgb` / `rgb_hex` / `hex_rgb` / `hsv_rgb` / `color_hue` / `color_blend` / `color_lighten` / `color_darken` / `color_saturate` / `color_gray` / `color_invert` / `color_distance` / `rainbow_list` / `color_css` / `ansi_fg` / `ansi_bg` |
| `canvas`（新） | 纯 Hi 软件光栅画布：`canvas_new` / `canvas_fill` / `canvas_set` / `canvas_get` / `canvas_hline` / `canvas_vline` / `canvas_line` / `canvas_rect` / `canvas_frame` / `canvas_circle` / `canvas_ring` / `canvas_rects` / `canvas_rects_c` / `canvas_dots` / `canvas_to_ppm` / `canvas_to_html` |
| `svg`（新） | SVG 矢量构建：`svg_doc` / `svg_rect(_stroke)` / `svg_circle` / `svg_ring` / `svg_line` / `svg_text` / `svg_path` / `svg_polyline` / `svg_polygon` / `svg_group` / `svg_bars` / `svg_escape` / `svg_save` |

模块总数 24 → **32**。全部纯 Hi 实现，`hi` 与 `hic` 双端输出逐字一致；新增用例并入
`tests/verify_stdlib_dual_v0.1.6.py`（30/30 通过）。

### 图形库（color / canvas / svg）

Hi 没有 DOM，也不链接任何图像库，图形能力分两条完全不同的路：

| 模块 | 渲染方式 | 产物 |
|---|---|---|
| `canvas` | **软件光栅**：Hi 直接算像素，像素存在 `[int]` 里（槽 0 宽、槽 1 高、槽 2 起 `0xRRGGBB`） | `.ppm`（P3 ASCII，GIMP/ImageMagick/PIL 可读）、`.html`（内嵌 `<canvas>` + ImageData，浏览器直接打开） |
| `svg` | **矢量文本**：每个图元返回一段 `<rect>` / `<circle>` / `<path>` 字符串 | `.svg`（浏览器/Inkscape/Figma） |

`color` 为两者提供颜色运算（打包、HTML 色值、HSV、混合、亮度、终端真彩色转义）。

设计约束（写库时踩出来的，已写进 `stdlib/README.md` 的编写约定）：

- **数组不能当可变容器反复传参**：`hi` 下 `[int]` 按值传参会转移所有权，同一画布在同一行传两次、
  或在循环体内反复 `cv = canvas_rect(cv, ...)` 都会触发所有权错误。绘制函数因此统一设计成
  「接收画布、返回画布」的链式形态，批量重复绘制用 `canvas_rects` / `canvas_rects_c` / `canvas_dots`。
- **不要依赖数组 `clone` 的语义**：`hi` 是深拷贝、`hic` 是共享句柄，clone 后分别写入结果不同。
- **函数内不要 `if cond: return arr` 后再用 `arr`**：`hi` 会把后续使用判为已移动，改用单出口。
- **`str` 形参也是 move**，无法做「输出参数」，字符串拼装一律在函数内用 `byte_put` / `concat` 完成。

验证：三个示例（`examples/{color,canvas,svg}_demo.hi`）双端输出逐字一致；画布产物经 Chromium / PIL
渲染核对（`canvas_demo` 柱状图、`svg_demo` 矢量图均正确）。

### 编译器（图形库阶段新增的两处修复，2026-12-14）

| 缺陷 | 现象 | 修法 |
|---|---|---|
| `list_new` 非字面量长度 | `cv = list_new(w * h)` 后 `len(cv)` 得到 62 / 523690 等垃圾值——`pw_atoi("w * h")` 把字母当数字累加，且 `an2 <= 0` 的兜底拦不住 | 先用 `pw_isint` 判定，非整数字面量记 `-1`（长度未知），`len()` 保留到发射阶段动态读长度槽 |
| 数组字面量作实参 | `first([7,8,9])` 在 `hic` 下静默返回 0（只认 `var = [...]`，实参位置的 `[...]` 不物化） | 新增 `expand_arrargs` pass：把 `f([..])` 改写成 `__a<偏移> = [..]` + `f(__a<偏移>)`，排在 `expand_forlit`/`expand_arrays` 之前 |

两处均不改变自举固定点性质（`B == C == D`，md5 `ea3a88b7b1ce205587a86a1fe64e413f`）。

### hip 包管理器 2.0

`tools/hip/hip_v2.0.hi`（约 560 行，纯 Hi）：

- 子命令：`new` / `init` / `install` / `remove` / `list` / `info` / `search` / `check` / `paths` / `resolve` / `config` / `doctor`。
- 清单用 `toml` 模块解析，版本约束用 `semver` 模块（`^` / `~` / `>=` / `*`）判定，`resolve` 自行选出满足约束的最高版本。
- `hip paths` 输出单行冒号分隔的包目录，直接喂给 `HI_STDLIB`：`HI_STDLIB="$(hip paths):stdlib" hi run x.hi`。
- 安装目录 `~/.hi/packages/<name>/<version>/`；`doctor` 检查工具链、目录与清单一致性。
- 全文不使用 `free_str`（形参为借用，所有权在调用方），`hi` / `hic` 编译产物行为一致。

### 编译器（`hi` 与 `hic` 同步）

| 修复 | 说明 |
|---|---|
| 内联数组 `for`（FORLIT） | `for x in ["a","b"]:` 旧版把 `for` 行当数组字面量吞掉，循环体只跑一次且 `x` 为 0。新增源级 pass `expand_forlit`（插在 `expand_arrays` 之前），先把字面量绑定到临时 `__ltN` 再展开为普通 `for ... in 变量`。 |
| `read_file` 缺失文件段错误 | Rust `hi` 的 `read_file` 对打开失败返回空指针，`fseek(NULL)` 直接 SIGSEGV。新增运行时 `@hi_read_file`：打开失败 `malloc(1)` 返回空串，`read_file` 的 codegen 改调它。 |
| 缺失模块诊断（MODMISS） | `expand_use` 改用 `test -f` 探测模块是否存在（不再靠 `read_file` 试错），缺失时打印 `[hic] 缺少模块: x.hi`；启动器识别该标记并以退出码 1 结束，不再段错误。 |
| `main` 返回 `i32`（RETTRUNC） | `def main() -> int: ... return f()`（`f` 返回 `int`，内部为 i64）旧版生成 `ret i32 %i64值`，clang 报类型错误。现在 `ret` 前插入 `trunc i64 to i32`。 |
| 返回数组的长度（RETARRLEN） | `b = make(3)` 这类「赋值右侧是返回数组的函数」旧版按静态长度 1024 注册，`len(b)` 被直接替换成 1024。改为登记长度 -1（未知），`len()` 保留到发射阶段动态读长度槽。 |
| 启动器 `HI_STDLIB` | 支持冒号分隔多路径，与 Rust `hi` 行为对齐；工作目录 `stdlib` 以 `copytree(dirs_exist_ok=True)` 合并，不再整体覆盖。 |
| 启动器重复 `extern` | 删除「模块内 `extern` 注入主源码」整段：本体自 0.1.5 起原生处理，叠加注入会导致 `invalid redefinition of function 'time'`。 |
| 静态检查白名单 | `_static_check` 的「已定义函数」白名单纳入 `HI_STDLIB` 下所有模块，`use` hip 安装的包不再误报 `[hic][E10] 未定义函数`。 |
| 所有权报错文案 | 「使用了已移动的值」的修复指引改为指向 `docs/技术文档/所有权与内存模型.md`（旧链接指向已删除文档）。 |
| IDE 默认编译器路径 | HiStudio（0.1.2，编号不变）默认编译器改为优先找 `bin/hi_v0.1.6`，回退 `hi_v0.1.5`；`bin/histudio_v0.1.2` 已用新源码重编。 |

### 启动器改用 Rust（去除 Python 依赖）

`bin/hic_v7.2` 由 1796 行 Python 脚本换成 **424 KB 的 Rust 静态单文件**，目标机不再需要 `python3`。

| 项 | 前 | 后 |
|---|---|---|
| 实现 | Python 3 | Rust（零第三方 crate，纯 std） |
| 运行时依赖 | 需 `python3` | 无 |
| 分发形态 | 脚本 + 解释器 | 单个可执行文件 |
| 启动开销 | 解释器初始化 + 字节码编译 | 直接 exec |
| 源码位置 | `bin/hic_v7.2` | `compiler/hic-launcher/src/{main,infer,irharden,staticcheck}.rs` |

移植范围（主流程实际调用的 4 个函数）：泛型实参推断 `infer_generics`、IR 除零加固 `_harden_ir`、
源码静态检查 `_static_check`（E10–E14）、平台感知链接 `_link_ir` / `_link_flags`。
Python 版里约 900 行「注释掉的兼容层」（`_fold_*`、`_lower_arrays`、`_patch_extern_ir` 等，
v0.1.5 起已由后端原生处理）不移植，源码留在 git 历史中可查。

判据：切换后自举固定点 IR 的 md5 仍为 `ea3a88b7b1ce205587a86a1fe64e413f`，`B == C == D` 成立，
说明启动器对本体源码的改写逐字恒等，未触碰自举链。

配套改动：`bin/hic_v0.1.6` 为同字节副本；`tests/{verify_stdlib_dual_v0.1.6,verify_triple_complex,verify_bootstrap_hic}.py`
改为直接执行二进制（原先用 `sys.executable` 解释）；`compiler/hic-launcher/` 含 18 个单元测试与构建说明。

### 桌面适配器

| 端 | 改动 | 状态 |
|---|---|---|
| Tauri 2 | 补齐 `Cargo.toml` / `build.rs` / `lib.rs` / `main.rs` / `icons/` / 前端 `src/index.html` / `prepare_bins.sh`；`stdlib` 路径在 dev 模式下回退仓库根；新增 `hi_run_file` 命令；修 `String + &Cow<str>`；`capabilities` 去掉未安装的 `dialog`/`fs` 权限 | ✅ `cargo build` + Xvfb 起窗 + 点「运行」回显 |
| Electron | 修二进制硬编码 `bin/hi`（实际发布名 `hi_v0.1.6`）→ 候选列表解析 + `HI_BIN`/`HIC_BIN` 覆盖；补 `main.js` / `index.html` / `package.json` / `test_host.js`；`hic` 版本改为真跑二进制（原硬编码 `v1.4`）；临时文件按 pid+序号命名 | ✅ 宿主契约 8/8 |
| Wails 3 | 修同样的二进制硬编码；`Version()` 的 `hic` 改为真跑（原硬编码 `v1.4`） | ✅ `go build` |
| 前端契约 | Tauri 2 改用 `__TAURI_INTERNALS__.invoke`，去掉 `@tauri-apps/api` 依赖；`runFile` 接 `hi_run_file` | ✅ |

三个框架调的都是同一份 `bin/hi_v0.1.6`，无编译器分支改动，不影响自举固定点。
沙箱里 npm 禁止拉远程包，Electron 运行时未安装，故 Electron 只验到宿主契约层。

### 验证

| 项 | 结果 |
|---|---|
| 自举 | A→B→C→D，**B == C == D**，IR md5 `ea3a88b7b1ce205587a86a1fe64e413f`（3,614,699 B）；A 出 IR 9.07 s / 520 MB，B 6.78 s、C 6.57 s（≈707 MB） |
| 示例 | **22/22** 与 Rust `hi` 逐字一致（hic 侧以自举产物为本体） |
| 标准库 | **30/30** 双端逐字一致 |
| 差分用例 | 19/20；唯一差异 `c14_stats` 源于 Rust `hi` 数组按值传参消耗实参，`hic` 语义正确 |
| hip | `hi` 与 `hic` 各自编译 `hip_v2.0.hi`，21 个场景输出归一化路径后逐字一致 |
| 桌面宿主 | Tauri 2 端到端跑通（构建 + 起窗 + 编译执行）；Electron 宿主契约 8/8 |
| 启动器 | Rust 版单测 **18/18**；换启动器后示例/标准库/差分/hip/自举五组结果与 Python 版完全一致 |

---

## 0.1.5（float 数组、短路求值、越界守卫、自举内存，2026-12-12）

- **`[float]` 数组**：新增内置 `fbits` / `fval`，`expand_arrays` 记录元素类型并在读写处 bitcast；支持字面量、下标读写、函数参数与 `for i in range(len(xs))` 聚合。新增 `stdlib/floatlist.hi`。
- **短路求值**：`and` / `or` 不再降级为按位运算，新增 `expand_shortcircuit` 展开为 `if` 保护的临时布尔量，`x != 0 and 100/x > 1` 不再 SIGFPE。
- **越界守卫**：运行时 `hi_arr_at`（越界写报错退出 1）/ `hi_arr_get`（越界读收敛为 0），内置 `arr_at`(35) / `arr_get`(36)。
- **嵌套 `for` 计数器**：按缩进深度命名 `__r<p>` / `__i<p>`，递增移到循环体之后，`continue` 与嵌套均正确。
- **模块内 `extern`**：`ext_scan` 后移到 `use` 展开之后，`use "clock"` 的 `now_epoch()` 不再恒 0。
- **自举 OOM**：`ext_scan` 逐行 `concat` 的 O(n²) 分配改为预分配缓冲，峰值 7.16 GB → **525 MB**，B 出 IR 11.6 s → 6.5 s。
- **Windows 数据正确性**：`@hi_rmode` 由 `"r"` 改为 `"rb"`，文本模式不再把 CRLF 压成 LF。
- **IDE HiStudio 0.1.2**：符号索引作用域感知（`scope` / `type_hint` / `signature`），补全按当前函数过滤局部变量。

---

## 0.1.4（比较/`and` 复合结果存变量，2026-12-11）

- `print(a < b and c > d)` 中比较被外提为 `__na0 = a < b`，`expand_logic` 的 `lg_scan_left` 向左扫描时未把赋值符 `=` 当边界，吞掉整个赋值，产出 `((__na0 = a < b) & ...) != 0`。
- 修复：`lg_scan_left` 识别单独赋值符 `=` 为左边界（排除 `==` / `<=` / `>=` / `!=`）。
- 回归：干净程序 IR md5 前后逐字相同，证明零副作用。

---

## 0.1.3（泛型变量推断 + 两个模块，2026-12-11）

- `infer_generics` 扩展：由形参 + 字面量赋值建立变量类型环境，`id(x)` 在类型唯一时改写为 `id::<T>(x)`；hi-rust 与 hic 启动器实现逐字一致。
- 新增 `stdlib/regex.hi`（回溯引擎，支持 `.` `*` `+` `?` `^` `$` `[a-z]` `[^]` `\d` `\w` `\s`）。
- 新增 `stdlib/clock.hi`（`now_epoch` / `now_hms` / `entropy_seed`，`extern` 调 C `time` / `getpid`）。

---

## 0.1.2（两个 P0 本体修复，2026-12-10）

- **bool 实参**：`pargs` 循环里 `true` / `false` 查符号表失败落到 `0`，补 `true→"1"` / `false→"0"`。
- **函数返回数组后下标**：`expand_arrays` 前置扫描收集 `-> [int]` / `[str]` 的用户函数名，`xs = f(...)` 动态注册为数组变量，`xs[i]` 正确降级为 `@hi_atomics` 访问。
- 澄清：此前判定的「修复破坏自举」为误判，B 代编译复杂程序慢属自举链固有特性。

---

## 0.1.1（semver 修复 + 泛型推断阶段 3，2026-12-10）

- `stdlib/semver.hi` 的 `_ver_best_add` 曾 `free_str` 函数形参（借用），触发 FREEGUARD 使整个模块无法编译；移除该释放。
- 新增源码级 pass `infer_generics`（hi: `src/infer.rs`，hic: 启动器），`id(5)` 自动推导为 `id::<int>(5)`；对本源逐字恒等，A==B 复验通过。
- 新增 `tests/verify_stdlib_dual_v0.1.1.py`。

---

## 0.1.0（统一版本体系起点，2026-12-09）

- 废止 v1.9.x / v2.x / v4.x / v5.x / v6.x / v7.x 并行编号，编译器、字节码链、语言统一为 0.1.0。
- 双编译器恒相同约束确立：`hi` 与 `hic` 任一升级必须同步。
- 字节码链 `compiler/bytecode-chain/` 去除对形参的 `free_str`，`verify_bootstrap.py` 全通过。
