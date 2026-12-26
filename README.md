# Hi 语言 · 编译器与标准库（0.1.19）

Hi 是一门静态编译语言：缩进语法、类型推断、简化所有权，直接生成 LLVM 原生码。
本仓库同时包含**两个可互相验证的编译器**、**57 个标准库模块**、**纯 Hi 编写的工具链**与完整文档。
官方网站：[hi.hitools.org](https://hi.hitools.org/)

| 项 | 值 |
|---|---|
| 语言 / 编译器 / 字节码链版本 | **0.1.19**（当前包附 Linux x86-64 ELF 0.1.19 与 Windows x64 PE64 0.1.18 双平台预编译） |
| 生产编译器 | `hi`（Rust + LLVM 18）`bin/hi_v0.1.19`（Linux）/ `bin/hi_v0.1.18.exe`（Windows，待重建） |
| 自举编译器 | `hic`（Hi 编写本体）`bin/hic_v0.1.19`（Rust 启动器）+ `bin/hic_v0.1.19_body`（Windows 随包为 `hic_v0.1.18.exe` / `hic_v0.1.18_body.exe`，待重建） |
| 自举固定点 | A→B→C→D，**B == C == D**，IR md5 `b75c65612b27770d8838f5890c4c21f5`（6,260,738 B） |
| 平台 | **Linux x86-64 ELF 0.1.19 + Windows x64 PE64 0.1.18（待 Windows 环境重建）随包**（`bin/` 仅含当前版本编译器/IDE/工具，Windows 为 `.exe`；不含历史旧二进制）。Windows 11 x64 实测 `run_all.py` 21/21 组通过，详见 [`Windows适配说明.md`](Windows适配说明.md) |
| 标准库 | **57 模块**（0.1.17 增补 `base32`/`fnmatch`/`fractions`/`calendar`/`difflib`/`primes`），纯 Hi 编写，`hi`/`hic` 双端逐字验证 + Python 标准库差分 |
| 示例回归 | **34/34** 原生示例与 Rust hi 输出逐字一致；另有 `web_todo`（Web 组）与 `app_notes`（App 组）两个 wasm 示例 |
| 标准库矩阵 | **46/46** 双端逐字一致（含 0.1.14 新模块与修复项），另有 6 个 0.1.17 新模块差分 6/6 |
| hip 包管理 | **2.4.1**：按包名从官网类 PyPI 仓库联网安装（SHA-256 校验 + 依赖自动联网拉取）+ 依赖递归安装 + URL 安装 + 可执行位保留 + `hip.lock` + `--frozen` + `pack`/`verify` + 多版本 `pin`/`active`/`outdated` + 锁清理，34 场景双端逐字一致 + 13 项断言 + 31 项联网仓库断言 + 28 项源码链接断言 + 17 项包申请审核断言 |
| IDE | HiStudio **0.1.6**、HiIDE **1.5.0**（独立编号，未改源码，不随编译器联动） |
| 双端差分 | **20/20** 与 `hic` 逐字一致（含数组传参） |
| 闭包专项 | **6/6** 双端逐字一致（`fn(T) -> R` / lambda / 间接调用） |
| Result 专项 | **7/7** 双端逐字一致（`Result<T, E>` / `?` 错误传播） |
| Spawn对象专项 | **8/8** 双端逐字一致（`spawn` 传 `str` / `[T]` / `struct`） |
| HTTP 服务栈 | **40/40** 离线+实时双端通过（`stdlib/http.hi`：协议/路由/中间件/线程池/优雅退出） |
| WASM / Web | **22/22** 双端通过（`hi/hic web build/run`：wasm32 PAL + JS 胶水，输出与 native 逐字一致） |
| Web 绑定与组件 | **15/15** 双端通过（`dom` / `ui`：DOM·事件·信号·路由·fetch·存储·JS 互操作 + Todo 示例，Chromium 实测） |
| APP 壳与原生桥 | **16/16** 双端通过（`app` + `hi/hic app build/run` + `runtime/app/hi_app_shell.js`：manifest 权限·store/clipboard/fs 沙箱/notify·无壳降级，Chromium 实测） |
| 交叉编译与移动端 | **25/25** 双端通过（`build --target` ELF/Mach-O 对象 + NDK/iOS sysroot 参数；`app build --target android\|ios` 宿主工程 + 桥脚本 + javac 桩编译） |

---

## 一、最近版本新增内容

### 0.1.19（2026-12-26）

- **用户实测 15 项缺陷全部修复**：编译器/核心/标准库 8 项（`hic` 多 `use` E9 误报、hic `print([int])` 静默错值、hi 多 `Result<str, str>` 推断串味、hic `not f(args)` 恒真、`argv(i)` 共享缓冲区覆盖、JSON 对象/混合数组、hic 大程序 `%LmNNN` 未定义、`match` 副作用重复求值）+ `hip` 2.2.1 七项（URL 安装、连字符包名、可执行位保留、相对 zip 路径、锁清理、entry 可选、版本横幅对齐）。
- **版本与产物**：`hi` / `hic` / 语言 / 标准库 / 字节码链统一 **0.1.19**，`hip` 升至 **2.4.1**（接入官网类 PyPI 联网仓库，按 `installMode` 区分「站点有源码」与「站点仅有记录、按外部源码链接取码」两类形态），网站 **1.3.10**；Linux 预编译产物 `bin/hi_v0.1.19`、`bin/hic_v0.1.19`、`bin/hic_v0.1.19_body`、`bin/hip_v2.4.1_hi/hic`、`bin/hiide_v1.5.0_hi/hic`；自举固定点 B==C==D；新增 `tests/verify_regress_0.1.19.py`（15/15），`run_all.py` 扩为 **25 组**（25/25 全通过）。
- **Windows 说明**：本构建环境无 MSVC / Windows SDK，`bin/*_v0.1.18.exe` 保留原命名，未冒充 0.1.19；在 Windows 11 x64 按 `Windows适配说明.md` §1 可重建全部 `.exe`。详见 `VERSION.md` 与 `CHANGELOG.md`。

### 0.1.18（2026-12-25）

- **0.1.17 交接项全部收敛**：`range` 1/2/3 参（含负步长，0/4 参编译期拒绝）双端一致；`hic` 二维嵌套列表 `[[T]]`（行取值、`len(a[i])`、二维下标读写、函数返回等）9 例差分全部收敛；块级作用域/未定义变量检查 E15 双端对齐；K10 结构体列表字段接借用实参改为深拷贝快照（fixed）；`byte_put` 对字符串字面量绑定双端可写（`hi` 堆副本、`hic` `concat(s, "")`）；`hi` 常量数组下标越界编译期检查对齐 `hic` E13。`tests/remaining_diff_0.1.17/` 实测 **15/15 一致**。
- **自举与后端健壮性**：修复 `hic` `continue`/`break` 误选已闭合内层 `while`（未过滤 `WON==1` 与边界等号）导致自举 B 代死循环的潜伏 bug；`STRV` 扩至 65536、`IRL` 扩至 500000；块作用域检查基于 `tc_strip_async` 前原始快照并跳过数字字面量，避免 `async def` 与 `0x` 十六进制误报。
- **版本、产物与验证**：`hi`/`hic`/语言/标准库/字节码链统一 **0.1.18**；新增 `bin/hi_v0.1.18`（110,013,424 B，纯静态 LLVM，md5 `3db657c46dfef5759caa4ff7840ccd91`）、`bin/hic_v0.1.18`（630,376 B，md5 `a240f5f3386ca02b531c68beb85ffaeb`）、`bin/hic_v0.1.18_body`（1,046,792 B，md5 `2a86049ccde265cbe6864c116174eecd`），干净包已剔除历史旧二进制与旧 IDE；固定点 B==C==D（0.1.18 IR md5 `37d51f91db677b905029b24b63cc5ff8`），字节码链 A==B（`75c23f0a…`）；新增 `tests/verify_regress_0.1.18.py`（20/20），`run_all.py` 扩为 **21 组**。
- **Windows 0.1.18 PE64 产物（2026-12-25）**：在 Windows 11 x64 用同一份 0.1.18 源码从零重建并随包附带 `bin/hi_v0.1.18.exe`（83,547,136 B，md5 `caad0a2edf24f7900d077e54f97f85ec`）、`bin/hic_v0.1.18.exe`（530,944 B，md5 `dea834db1964213f56b2d6ed9eb931d6`）、`bin/hic_v0.1.18_body.exe`（1,442,304 B，md5 `5981687e540043989809c587ea1380ed`）、`bin/hip_v2.2.0_hi.exe` / `bin/hip_v2.2.0_hic.exe`、`bin/hiide_v1.5.0_hi.exe` / `bin/hiide_v1.5.0_hic.exe`、`bin/histudio_v0.1.6.exe`；Windows 实测 `run_all.py` **21/21** 全部通过，Electron 宿主契约 8/8，详见 [`Windows适配说明.md`](Windows适配说明.md) §2/§4。

### 0.1.16（2026-12-23）

- **修复 0.1.15 实测遗留三类问题**：① `match` 恒走第一分支（`case True` 与未知标识符 `True=0`）及 `hi` 语法/类型报错（case 内嵌套 `if`/`for`/`elif`、嵌套 `match`、缺省通配时的 `pass`、2 空格缩进、多模式 `case 1, 2:`）；② `hic` 对带空格的闭包写法 `fn (x: int) -> int` / `fn (int)` 作函数参数报 E10（词法级 `normalize_tokens_fix` 统一为 `fn(`，跳过注释与字符串）；③ `hi` 打印列表/结构体等复合值把句柄当 `%s` 解引用输出乱码字节（`typeck` 限定 `print` 参数为 `int/float/bool/str`，`codegen` 去掉 `_ => "%s"` 兜底）。同时双端新增 `True`/`False` 字面量别名。
- **版本与产物**：`hi`/`hic` 0.1.15 → **0.1.16**；新增 Linux `bin/hi_v0.1.16`（104,765,488 B，md5 `faf154dd2817d711d366f8cd45c32609`）、`bin/hic_v0.1.16`（630,296 B，md5 `1c080c9aab98f4987f92f6282815e096`）、`bin/hic_v0.1.16_body`（C 代自举产物，965,320 B，md5 `c23f11127aa51c8f5d416a0c7c6c0dc2`）；`hic` 本体源码 19,532 行 / 286 `def`（954,423 B，md5 `de9a88e071e46bec327b0f72ea4f33b3`）。Windows `.exe` 预编译保留 0.1.15，同一份 0.1.16 源码可直接在 Windows 重建。
- **自举与测试**：固定点 A→B→C→D 实测 **A == B == C == D**（IR md5 `3140d35a4ffc198c7f8188ee84e015c6`，5,669,595 B，`build/bootstrap_v0.1.16/B.ll`）；新增 `tests/verify_regress_0.1.16.py`（12/12）并扩为 `run_all.py` **18 组**；核心回归（示例 34/34、标准库 46/46、差分 20/20、闭包 6/6、Result 7/7、0.1.14 回归 13/13、已知缺陷 10/10 等）全部通过；网站 `web/` 更新 0.1.16 Linux 下载包与说明，双端生成逐字一致。

### 0.1.15（2026-12-20）

- **结构体列表 `[S]` 提升为一等列表句柄**（`hic`）：`hic` 本体在运行时注册表中维护「首字段列表句柄 → 各字段列表句柄」映射，`[S]` 可作为函数返回值、形参、整体赋值传递；支持 `return [S(...)]`、`ps[i].a.n` 嵌套结构体字段、`ps[i].f = v`、`ps[i] = S(...)`、`bool` 字段按 `True/False` 输出；无标注 `ps = [S(...)]` 可推断。
- **`hi` 枚举 `match`**：`expand_enum` 将枚举类型标注改写为 `int`，`match c: case Color.RED`（形参 `c: Color`）不再报「Color 与 int 类型不匹配」。
- **`hic` 调用尾随逗号**：新增 `strip_trailing_commas`，`f(1, 2, 3,)`、`P(3,)` 与 `hi` 一致。
- **`hic` 嵌套列表 `[[T]]`**：新增 `expand_nested_arrays`，支持 `[[1, 2], [3, 4]]` 字面量与二维读写/赋值。
- **配套工程同步**：`HiStudio` 0.1.5（默认编译器候选 `bin/hi_v0.1.15` / `bin/hic_v0.1.15`，`bin/histudio_v0.1.5`）；`HiIDE` 1.4.1（新增随包 0.1.15/0.1.14 编译器探测，`bin/hiide_v1.4.1_hi/hic`）；字节码链 `verify_bootstrap.py` 默认定位 `bin/hi_v0.1.15`，复验 A == B（md5 `75c23f0a735a4edc79290a40f48fa175`），`bootstrap_verify_out/` 二进制由 0.1.15 重编。
- **版本与产物**：`hi` / `hic` 0.1.14 → **0.1.15**；新增 `bin/hi_v0.1.15`（109,980,968 B，md5 `b56e59a44fe7700cb63cdf6dd021513d`）、`bin/hic_v0.1.15`（630,264 B，md5 `41d01d57576bff5bfc0d510a1318fa35`）、`bin/hic_v0.1.15_body`（942,816 B，md5 `5be6cf7454315643ff36f8e9fd6d4e12`）；`hic` 源码 946,809 B，md5 `5c5079ec5c33dc5fab9fba7778fcc246`；自举固定点 B == C == D（IR md5 `3131176368d2ad4159cf1bbf4c2d6c3e`，5,625,291 B）。
- **Windows 0.1.15 PE64 产物（2026-12-22）**：在 Windows 11 x64（Rust + LLVM 18.1.8 + MSVC/SDK）用同一份 0.1.15 源码重建 `bin/hi_v0.1.15.exe`（83,519,488 B，md5 `3aac3d25294472c5dc420e8d1611bc99`）、`bin/hic_v0.1.15.exe`（530,432 B，md5 `c90ca160ae703fc6ec44ce3cbc4e872a`）、`bin/hic_v0.1.15_body.exe`（1,323,008 B，md5 `f01f1c611cbcd90c365f699bdd6fe423`）、`bin/hip_v2.2.0_hi.exe` / `bin/hip_v2.2.0_hic.exe`、`bin/hiide_v1.4.1_hi.exe` / `bin/hiide_v1.4.1_hic.exe`、`bin/histudio_v0.1.5.exe`；五个 Windows 归档 `*-windows-x86_64.tar.gz` 已加入 `web/downloads/` 与 `web/content/catalog.json`，下载页链接与校验值同步为 0.1.15。

### 0.1.14 Linux 重建修订（2026-12-20）

- **Linux 0.1.14 二进制**：在 Linux 上从 0.1.14 源码重建 `bin/hi_v0.1.14`、`bin/hic_v0.1.14`、`bin/hic_v0.1.14_body`、
  `bin/histudio_v0.1.4`、`bin/hip_v2.2.0_hi/hic`、`bin/hiide_v1.4.0_hi/hic`（ELF）；全部工具与 17 组回归在 Linux 原生重跑通过。
- **`hic` 本体修复**（18,188 行 / 259 `def`，md5 `835d02011d3040b6286436196a58b0d9`）：
  - **十六进制字面量**：`0x3C`、`0X3c`（双端一致）；`0b0101` / `0o17` 与 `_` 分隔符仅 Rust `hi` 支持（`hic` 仍为已知限制）；
  - **跨行列表 / 调用字面量**：`join_bracket_lines` 按括号深度合并续行，并裁剪数组字面量尾随逗号（`len` 不再多 1）；
  - **结构体列表**：`expand_struct_lists` 把 `[S(...)]`、`T: [S] = list_new(n)`、`ps[i] = ...`、`ps[i].f`、`len(ps)`、
    `for p in ps` 降级为按字段并列数组与索引循环；元素可为构造器、结构体返回值或变量；
  - **`match` / 闭包 / `Result` / `list_new`**：在新构建上双端复验逐字一致；
  - **自举容量**：`@hi_atomics` 64,000,000 → 128,000,000（修复自举 B→C 代写越界 SIGSEGV）；
  - **`hic run` 工作目录**：启动器不再把子进程 cwd 切到临时目录，`hic run` 与 `hi run` 行为一致。
- **自举固定点**：A→B→C→D，B == C == D，IR md5 `e9765601e439d1274038a6311609f661`（5,317,300 B）。
- **测试与站点**：`tests/verify_regress_0.1.14.py` 新增十六进制、跨行/尾随逗号、结构体列表、`hic run` cwd 用例；
  `web/` 升级为 **1.0.2**（后续 0.1.15 站点升级为 **1.1.0**），下载目录提供 Linux 0.1.14 各包（`hi` 以 `.tar.xz` 控制在 25 MB 内），文档站 hi/hic 双端逐字一致。

### 0.1.14（compiler2.0）—— 标准库扩充（45 模块）+ hip 2.2.0 + IDE 升级 + 编译器/标准库修复

```bash
# 标准库新增模块（纯 Hi）
#   set.hi / heap.hi / date.hi / log.hi / args.hi，并扩充 string/math/list/stats/csv/json

# hip 2.2.0：依赖递归安装 + 锁文件 + 打包/校验 + 多版本管理
HI_STDLIB=stdlib ./bin/hi_v0.1.15 build tools/hip/hip_v2.2.0.hi -o bin/hip_v2.2.0_hi
./bin/hic_v0.1.15            build tools/hip/hip_v2.2.0.hi -o bin/hip_v2.2.0_hic
./bin/hip_v2.2.0_hic new demo ./pk && ./bin/hip_v2.2.0_hic install ./pk/demo --path ./pk
./bin/hip_v2.2.0_hic pack ./pk/demo -o demo.zip && ./bin/hip_v2.2.0_hic verify
```

- **标准库（40 → 45 模块）**：
  - 新增 `set`（字符串集合：交/并/差/子集/相等）、`heap`（二叉最小堆 + 堆排序）、
    `date`（闰年/月天数/日期换算/星期/ISO/日期时间/加减天）、`log`（分级日志 + `log_kv`）、
    `args`（flag/opt/opt_int/位置参数/usage）；
  - 扩充 `string`（拼接/插入/裁剪前缀后缀/大小写判定/标题/截断/居中/编辑距离）、
    `math`（超越函数近似/组合排列/位数/反转/平方数/互质）、`list`、`stats`、`csv`、`json`
    （`json_unescape` Unicode 与代理对、`json_get_float`/`json_type_of`/`json_valid`/`json_pretty`）；
  - 修复：`str_repeat` 负数、`lcm(0,0)` 除零、`csv_field` 引号字段与负下标、
    `io.file_exists`（改为 `test -e`，消除 Rust `hi` 缺失文件段错误与 `hic` 恒 true）。
- **hip 2.2.0**（`tools/hip/hip_v2.2.0.hi`，纯 Hi，双端逐字一致）：
  - `install <dir|zip>` 递归装 `[dependencies]`（`--path`/`HIP_PATH` 找源码，先依赖后本体，深度上限 16）；
    成功后写 `hip.lock`（`name version sha256`，按名排序），`--frozen` 按锁校验版本与内容哈希且不写锁；
  - `pack <dir> [-o out.zip]` 打包 zip 并打印 sha256；`verify` 按 `hip.lock` 校验已安装包（OK/MISMATCH/MISSING）；
  - `versions` / `pin` / `active` / `outdated` / `list --all`：多版本并存，`pins.txt` 指定激活版本，
    `paths` 跟随激活版本（pin 优先，否则最高版本）；`info` 增加 `active` 与 `hash`、依赖列表；
  - 详见 [`docs/技术文档/hip包管理指南.md`](docs/技术文档/hip包管理指南.md)。
- **HiStudio 0.1.4**（`bin/histudio_v0.1.4`）：`struct` 字段成为独立符号，新增
  `variable_type` / `complete_member`，符号面板支持 `变量.` / `类型名.` 成员补全；默认编译器指向 0.1.14。
- **HiIDE 1.4.0**（`bin/hiide_v1.4.0_hi` / `bin/hiide_v1.4.0_hic`）：新增 `stat` / `find` / `grep` /
  `symbols` / `replace` / `del` / `insert` 命令；修复当前文件不存在时的崩溃。
- **编译器修复**：
  - `hic` 本体 K12（函数返回 `[str]` 数组）、K13（一元正负号与二元组合）、K14（数组变量重赋值后的 `len`）、
    K15（`while` 条件 `and`/`or` 短路求值，含越界保护；`sc_count_kw` 支持 3+ 操作数；短路展开前移到数组降级之前
    使条件内数组读取每次重算）、K17（`clone([T])` 深拷贝，逐槽复制）；
    K15 循环体缩进改为线性缓冲、数组表查找改 `ar_lookup`，避免自举 OOM/超时；
  - Rust `hi`：`main() -> int` 返回值作为进程退出码；新增 `exit(code)` 内建（codegen/typeck/borrowck/resultpass）。
- **测试**：`tests/verify_hip_v2.2.0.py`（34 场景双端逐字一致 + 13 项结果断言）、`tests/verify_regress_0.1.14.py`（9/9）、
  `tests/verify_ide_0.1.14.py`（双端会话逐字一致 + HiStudio 0.1.4 校验）；`stdlib` 矩阵 46/46；
  `run_all.py` 扩为 **17 组**；0.1.14 阶段自举 B==C==D（IR md5 `e9765601e439d1274038a6311609f661`，0.1.15 固定点为 `3131176368d2ad4159cf1bbf4c2d6c3e`）。
- **Windows x64 原生适配（随 0.1.14 发布）**：
  - 新增 `runtime/win32_compat.c`（pthread / POSIX socket / `/tmp`→`C:\tmp` / `signal` 控制台桥 / 宽字符文件 API，
    路径严格 UTF-8 失败回退 `CP_ACP` 以兼容命令行 GBK 中文路径）、`runtime/win32_curl.c`（WinHTTP 版 curl）、
    `runtime/hi_shim.c`（env / dir / fs / exec / zip / sha256 跨平台垫片，全部宽字符化）；
  - `hi` 与 `hic` 启动器：IR 符号重写 `@fopen/@open/@access/@setsockopt/@signal/@accept/@recv/@send` → `hi_win32_*`，
    链接自动附带三份 C 源与 `-lws2_32 -lwinhttp -ladvapi32 -luser32`；`read_file`/`write_file` 打开失败不再崩溃；
  - `hic` 本体新增 `host_is_win` / `host_file_exists` / `host_exe_dir` / `strip_crlf`；
    标准库 `env` / `dir` / `io` / `toml` / `net` 与 `hip` 2.2.0、HiIDE 1.4.0 全面去 shell；`HiStudio` 0.1.4 原生 cargo 构建；
  - 预编译产物全部重建为 Windows PE64：`hi_v0.1.14.exe`、`hic_v0.1.14.exe`、`hic_v0.1.14_body.exe`、`hip_v2.2.0_hi/hic.exe`、
    `hiide_v1.4.0_hi/hic.exe`、`histudio_v0.1.4.exe`；全量 17 组回归通过（详见 [`Windows适配说明.md`](Windows适配说明.md)）。

### 0.1.12（0.2 第九步 #16 / compiler1.11，上一版本）—— 交叉编译（Android NDK / iOS）+ 移动端 APP 宿主工程

```bash
# 原生交叉编译：只出目标文件（无需 NDK/Xcode），或接入 NDK/iOS SDK 链接
HI_STDLIB=stdlib ./bin/hi_v0.1.12 build app.hi --target aarch64-linux-android --emit-obj -o app_android.o
ANDROID_NDK_HOME=/opt/android-ndk ./bin/hi_v0.1.12 build app.hi --target aarch64-linux-android -o app_android
./bin/hic_v0.1.15 build app.hi --target arm64-apple-ios --emit-obj -o app_ios.o

# 生成移动端宿主工程（Android Gradle / iOS Xcode），Web 应用包不变
HI_STDLIB=stdlib ./bin/hi_v0.1.12  app build examples/app_notes.hi --target android -o dist_notes --name "Hi Notes"
HI_STDLIB=stdlib ./bin/hic_v0.1.15   app build examples/app_notes.hi --target ios -o dist_ios --name "Hi Notes"
```

- **原生交叉编译（双端）**：`build` 新增 `--target <triple>`、`--sysroot <dir>`、`--emit-obj`；
  支持 `aarch64-linux-android` / `armv7a-linux-androideabi` / `x86_64-linux-android`、
  `arm64-apple-ios` / 模拟器；NDK sysroot 自动探测、`HI_ANDROID_API`（缺省 24）、Android `-fuse-ld=lld -lm`、
  iOS `-isysroot -lm -pthread`；无 SDK 给出中文提示并建议 `--emit-obj`；
- **移动端 APP 宿主工程**：`app build --target android|ios` 在 Web 应用包外追加
  `android/`（Gradle + Java WebView + `@JavascriptInterface` 桥 + `assets/www/`）与
  `ios/`（Xcode 工程 + Swift WKWebView + `hi-app://` 方案 + prompt 同步桥 + `HiApp/www/`）；
  `runtime/mobile/hi_app_bridge.js` 统一适配为 `window.__HI_APP__`（platform=android/ios），并自动注入 `index.html`；
- **`hic` 本体未改**：自举固定点沿用 0.1.10（IR md5 `362152064b285733ad0404f900b4ed70`）；
- **测试**：`tests/verify_cross_0.1.12.py`（25/25）；`run_all.py` 新增「Cross」组（**15 组**）；
- 详见 [`docs/技术文档/交叉编译与移动端打包.md`](docs/技术文档/交叉编译与移动端打包.md)。

### 0.1.11（0.2 第八步 #15 / compiler1.10，上一版本）—— APP 壳（WebView）+ 原生桥

```bash
# 构建并运行便签示例（双端均可；--no-open 不开窗，打印 HI_APP_URL）
HI_STDLIB=stdlib ./bin/hi_v0.1.12 app build examples/app_notes.hi -o dist_notes --name "Hi Notes"
./bin/hi_v0.1.12 app run dist_notes --no-open
./bin/hic_v0.1.15   app run examples/app_notes.hi --no-open
```

```hi
use "app"

def main():
    if app_has_shell() == 1:
        app_store_set("note", "hello")
        info = app_info()               # name=... / id=... / version=... / platform=... 等
        app_file_write("notes/a.txt", app_store_get("note"))
        app_clipboard_set("copied")
        app_notify("Hi Notes", "已保存")
```

- **`stdlib/app.hi`**（第 40 个标准库模块）：`app_call / app_last_error / app_ok / app_has_shell`、
  `app_platform / app_shell / app_info / app_has_permission`、`app_store_*`、`app_clipboard_*`、
  `app_file_read/write/exists/list/remove`（`files/` 沙箱）、`app_notify / app_log`；
- **`runtime/app/hi_app_shell.js`**：Node 零依赖桌面参考壳 —— 本地 HTTP 服务提供应用包，注入
  `window.__HI_APP__` 同步 shim，`POST /__hi_native__/call` 实现原生方法；按 `manifest.json`
  的 `permissions` 逐项鉴权，数据落盘 `~/.hi-app-data/<id>/`（`store.json`、`files/`、
  `clipboard.txt`、`notifications.log`）；可选 `chromium --app=<url>` 开窗；
- **`hi app build/run` 与 `hic app build/run`**：产出 `manifest.json` + Web 产物；
  `--name/--version/--id/--permissions` 配置应用与权限；`app run` 传源文件或已构建目录；
- **运行时**：`hi_runtime.js` 新增 `hi_web_has_shell / hi_web_native_call / hi_web_native_error`，
  无壳（`web build` 页面）时 `app_platform()=="web"` 并安全降级；
- **`hic` 本体未改**：自举固定点沿用 0.1.10（IR md5 `362152064b285733ad0404f900b4ed70`）；
- **测试与示例**：`tests/verify_app_0.1.11.py`（16/16，Playwright/Chromium 经壳双端实测）、
  `examples/app_notes.hi` + `app_notes.html`、`tests/fixtures/app_probe.hi`；`run_all.py` 新增
  「App」组（**14 组**）；
- 详见 [`docs/技术文档/APP壳与原生桥.md`](docs/技术文档/APP壳与原生桥.md)。

### 0.1.10（0.2 第七步 #14 / compiler1.9，历史）—— Web 绑定层 + 前端组件框架

```bash
# 构建 Todo 示例（双端均可）并在浏览器打开
HI_STDLIB=stdlib ./bin/hi_v0.1.10 web build examples/web_todo.hi -o dist_todo
./bin/hic_v0.1.15 web build examples/web_todo.hi -o dist_todo_hic
python3 -m http.server -d dist_todo 8080
```

```hi
use "dom"
use "ui"

def main():
    cnt = ui_signal("0")
    view = fn(_x: int) -> str: "<button class='b'>+1</button><p>" + ui_get(cnt) + "</p>"
    ui_mount("#app", view)
    ui_on("#app", "button.b", "click", fn(_el: int) -> void: ui_set(cnt, i2s(s2i(ui_get(cnt)) + 1)))
```

- **`stdlib/dom.hi`**：元素句柄（int）上的 DOM 查询/创建/文本/HTML/属性/表单值/复选框/样式/classList/
  节点操作；事件（直接监听与根节点委托，回调是 Hi 闭包）；localStorage/sessionStorage；
  fetch 回调（状态/文本/错误/响应头）；JS 互操作（`dom_js_call` / `dom_js_eval` / `dom_log`）；
  定时器；hash 路由；
- **`stdlib/ui.hi`**：信号（`ui_signal/ui_get/ui_set/ui_watch`）、组件（`ui_mount/ui_refresh/ui_unmount`，
  渲染期间自动依赖收集，信号变化后微任务重渲染整块 `innerHTML`）、事件委托 `ui_on`、路由、模板工具
  `ui_esc/ui_attr/ui_h/ui_hc/ui_text`；
- **运行时**：重写 `runtime/web/hi_runtime.js`（约 650 行）+ 新增 `runtime/web_bridge.c`
  （`hi_web_alloc/free`、`hi_web_dispatch_i64/str`；`hi` 直接调用闭包结构体、`hic` 经弱符号
  `__hi_call1` 分派）；`web build` 自动导出源码全部顶层 `def`，同名 `.html` 自动作为页面模板；
- **`hic` 本体修复 5 处**：`extern/use` 行跳过嵌套调用拍平、类型标注变量名取冒号前、多参调用
  `inttoptr`、函数结束合并标签前补 `br`、局部变量优先于同名顶层函数；
- **测试与示例**：`tests/verify_web_0.1.10.py`（15/15，Node 导出函数 + Playwright/Chromium 双端实测
  + Todo 端到端）、`examples/web_todo.hi` + `examples/web_todo.html`；`run_all.py` 新增「Web」组（**13 组**）；
- 详见 [`docs/技术文档/Web绑定与组件框架.md`](docs/技术文档/Web绑定与组件框架.md)。

### 0.1.9（0.2 第六步 #13 / compiler1.8，上一版本）—— WASM 目标与 Web 构建

```bash
# 一条命令编译并用 Node 运行（输出与 native 一致）
HI_STDLIB=stdlib ./bin/hi_v0.1.10 web run examples/wasm_demo.hi
./bin/hic_v0.1.15 web run examples/wasm_demo.hi

# 生成 Web 产物目录：app.wasm / hi_runtime.js / run.js / index.html
HI_STDLIB=stdlib ./bin/hi_v0.1.10 web build examples/wasm_demo.hi -o dist
node dist/run.js            # 或在 dist/ 起静态服务用浏览器打开 index.html
```

```hi
# examples/wasm_demo.hi：纯计算 + 字符串 + 列表 + dict/strbuf，native 与 wasm 输出一致
def fib(n: int) -> int:
    if n < 2:
        return n
    return fib(n - 1) + fib(n - 2)

def main():
    print("fib(20) =", fib(20))
```

- **目标三元组**：`wasm32-unknown-unknown`（无 OS、零系统依赖）；Hi 生成目标无关 IR，
  链接期用 clang wasm32 后端追加 `runtime/wasm_pal.c`（32 MB arena 分配器、printf/sprintf 格式化、
  字符串与数学函数），只需一个 JS 导入 `env.hi_wasm_write(ptr, len)`；
- **产物**：`app.wasm`（纯计算示例约 10–15 KB）+ `hi_runtime.js`（浏览器/Node 通用胶水）+
  `run.js`（Node 入口）+ `index.html`（白/灰演示页）；
- **`hic` 无需改本体**：仍只发射目标无关 IR，`web` 子命令由 Rust 启动器实现，双端共用同一套 PAL 与胶水；
- **支持范围**：算术/字符串/列表/struct/闭包/Result/dict/strbuf；文件 IO、网络、线程等给出明确中文提示；
- **修复**：dict 墓碑哨兵 `(void*)-1` → `(void*)1`（wasm32 指针零扩展导致比较失效）；
  wasm 链接 `-mbulk-memory` 避免 `memcpy` 签名冲突；
- **测试与示例**：`tests/verify_wasm_0.1.9.py`（22/22）、`examples/wasm_demo.hi`；`run_all.py` 新增「WASM」组（**12 组**）；
- 详见 [`docs/技术文档/WASM目标与Web构建.md`](docs/技术文档/WASM目标与Web构建.md)。

### 0.2 第五步（#12 / compiler1.7，随 0.1.8 修订交付）

**HTTP/1.1 服务栈 + 路由 / 中间件 / 线程池 / 优雅退出（`stdlib/http.hi`）**

```hi
use "http"

def handler(hid: str, req: str) -> str:
    if http_eq(hid, "user"):
        uid = http_req_param(req, "id")
        return http_resp_json(http_resp_new(200, ""), concat("{\"id\":\"", concat(uid, "\"}")))
    return http_error(404, "nf")

def main():
    routes = ""
    routes = http_router_add(routes, "GET", "/users/:id", "user")
    app = http_app(fn(req: str) -> str: http_dispatch(routes, handler, req))
    t = spawn http_server_run_at(8080, 4, 5000, 1048576, 16384, app)   # 4 worker 线程池
    http_wait_stop()
    join(t)
```

- 协议层：请求读取与解析（请求行/头/Content-Length/chunked/keep-alive/管线化）、
  URL 编解码、query / form-urlencoded / multipart、响应构造、chunked 流式响应；
- 路由层：`METHOD + 路径模板`（`:param`、末尾 `*`）、`http_dispatch`、404/405 + `Allow` 聚合；
- 中间件链：`fn(str) -> str` 闭包按「包装 next」组合（日志/鉴权/短路），`http_mw_continue()` 占位；
- 并发层：固定 worker 线程池共享 `accept`、连接超时与慢连接踢出（`timeout_ms`）、
  431/413/400 限制、`SIGTERM`/`SIGINT` 或 `http_server_stop()` 优雅退出（等待在途请求完成）；
- 编译器配套：内置 `sig_stop_install`（原子槽 1023）、`net_listen` `SO_REUSEADDR`+backlog 128+失败返回 -1
  （`bind`/`listen` 出错不再返回 fd）；`hi` 子模块原生运行时注入、`hic` 闭包展开移到 `use` 展开之后；
- 测试与示例：`tests/verify_http_0.1.8.py`（40/40，含真实 socket 客户端场景）、`examples/http_demo.hi`；
  `run_all.py` 新增「HTTP」组（**11 组**）；
- 详见 [`docs/技术文档/HTTP服务栈.md`](docs/技术文档/HTTP服务栈.md)。

### 0.2 第四步（#11 / compiler1.6，随 0.1.8 修订交付）

**spawn 跨线程传对象（`str` / `[T]` / `struct`）**

```hi
struct Task:
    name: str
    weight: int

def score(t: Task) -> int:
    return t.weight * 10 + len(t.name)

def main():
    items = [1, 2, 3]
    t1 = spawn describe("sum", items)   # items 被克隆进线程
    t2 = spawn score(Task("job", 4))
    print(join(t1), join(t2), len(items))   # sum:6 43 3
```

- `spawn` 参数支持标量 / `str` / `[T]` / `struct`：`str` 复制新堆串、列表克隆元素缓冲、struct 逐字段按值（含嵌套）；
- 返回值支持标量 / `void` / `str`；聚合返回（`[T]` / `struct`）第一版暂不支持（`hi` typeck / `hic` E12 编译期报错）；
- `hi`（`dup_cstr` / `box_value` / `unbox_value`）与 `hic`（`FPK` 类别表 / `@hi_list_dup`）双端同构；
- 修复 `hic` 的 `async def` 识别（typecheck / `expand_arrays` / 启动器），新增 `tests/verify_spawn_objects_0.1.8.py`（8/8）与 `examples/spawn_objects_demo.hi`；
- 详见 [`docs/技术文档/跨线程传对象.md`](docs/技术文档/跨线程传对象.md)。

### 0.2 第三步（#10 / compiler1.5，随 0.1.8 修订交付）

**Result<T, E> / `?` 错误传播**

```hi
def div(a: int, b: int) -> Result<int, str>:
    if b == 0:
        return err("divide by zero")
    return ok(a / b)

def compute(a: int, b: int) -> Result<int, str>:
    q: int = div(a, b)?
    return ok(q + 1)

def main():
    print(unwrap_int(compute(20, 4)))        # 6
    print(unwrap_err_str(compute(20, 0)))    # divide by zero
```

- `Result<T, E>`、`ok(x)` / `err(x)`、`is_ok` / `is_err` / `unwrap_*` / `free_result` 内建；
- `?` 支持赋值、类型标注与语句形式，失败原样上抛错误句柄；
- `hi`（`resultpass.rs`）与 `hic`（`rp_*`）双端同构，运行时 `hi_res_*` 共用；
- 修复 `hi` steals 误清列表实参；新增 `tests/verify_result_0.1.8.py`（7/7）与 `examples/result_demo.hi`；
- 详见 [`docs/技术文档/Result与错误传播.md`](docs/技术文档/Result与错误传播.md)。

### 0.2 第二步（#9 / compiler1.4，随 0.1.8 修订交付）

**闭包 / 一等函数 / 间接调用**

```hi
def make_adder(n: int) -> fn(int) -> int:
    return fn(x: int) -> int: x + n

def main():
    add5 = make_adder(5)
    print(add5(10))      # 15
```

- 函数类型 `fn(T1, T2) -> R` 可用于变量、形参、返回与 `struct` 字段；
- 命名函数可直接转值，lambda 支持单行表达式体与缩进块体；
- 捕获为按值快照（标量/句柄）；间接调用按参数个数走统一 ABI（最多 8 参）；
- `hi` 与 `hic` 双端一致，新增 `tests/verify_closures_0.1.8.py`（6/6）与 `examples/closure_demo.hi`；
- 详见 [`docs/技术文档/闭包与一等函数.md`](docs/技术文档/闭包与一等函数.md)。

### 0.1.8（当前）

**传参改为借用——两个编译器运行时语义对齐**

```hi
def sum_all(xs: [int]) -> int:
    t = 0
    for v in xs:
        t += v
    return t

def main():
    xs = [2, 4, 6, 8]
    print(sum_all(xs))   # 20
    print(len(xs))       # 4  ← 0.1.7 及以前是 0（实参被 move 消耗）
```

| 改动 | 说明 |
|---|---|
| 实参借用 | 用户函数调用不再清零实参槽，调用后 `len(xs)`、`xs[i]` 均可用 |
| 形参不释放 | 形参 `owned=false`，函数退出不释放；所有权始终在调用方 |
| steals 过继 | 函数 `return 形参`（含 `y = xs; return y` 别名链）时，调用点清零实参把所有权交给返回值 |
| 别名槽 | `y = 形参` 生成借用别名槽，不参与释放，避免误杀调用方数据 |
| 临时实参回收 | `f(list_new(3))` 由调用点返回后 free，编译大程序不再按函数数累积内存 |
| 借用检查放宽 | 列表/数组/struct 不再参与移动检查，只剩 `str` 的移动提示 |

差分用例 `c14_stats` 由此修复，**20/20 全部一致**；自举固定点不变（IR md5 仍为 `28c556cc…`）。

### 0.1.7

**标准库（函数扩充，模块数维持 32）**

| 模块 | 新增 |
|---|---|
| `json` | 序列化 `json_escape` / `json_quote` / `json_num` / `json_true_false` / `json_null` / `json_array` / `json_object`；嵌套路径 `json_path` / `json_path_str`（`a.b[0].c` 语法） |
| `canvas` | 文字 `canvas_text` / `canvas_text_width` / `canvas_text_height`（内置 5x7 点阵，无需字体文件）；混合 `canvas_blend` / `canvas_rect_blend`（alpha 0-255） |

**编译器（hic）**

| 修复 | 说明 |
|---|---|
| `[TYPECK][E10]` | 未定义函数不再静默编译成 0，改为编译期报错（白名单覆盖 def / struct / enum / extern / 关键字 / 数学内置 / codegen 内置） |
| E5 注释误报 | 注释里的 `f(a, ...)` 不再被当作真实调用校验参数个数 |
| `print(f(x)[0])` | 外提的 `__ncN` 临时量登记为数组，下标读取不再拿到垃圾值 |
| 字符串内 `.` | `["v", json_quote("0.1.7")]` 不再被误判为 `[float]` 数组 |
| `@strN` 存 i64 | 数组字面量的字符串元素先 `ptrtoint` 再存，生成合法 IR |
| extern 白名单 | `c_time` / `c_getpid` 等 extern 调用不再被 E10 误报 |

### 0.1.6（上一版）

**标准库（+8 模块，string 扩充）**

| 模块 | 内容 |
|---|---|
| `base64` | `base64_encode` / `base64_decode`（RFC 4648，带 `=` 填充） |
| `sha256` | `sha256_hex` / `sha256_hex_upper`（FIPS 180-4，纯整数实现） |
| `utf8` | `utf8_len` / `utf8_at` / `utf8_encode` / `utf8_decode_at` / `utf8_valid` / `utf8_prefix` / `utf8_byte_len` / `utf8_next` |
| `format` | `fmt_thousands` / `fmt_zeropad` / `fmt_spacepad` / `fmt_percent` / `fmt_bytes` / `fmt_bool` / `fmt_rightpad` |
| `toml` | `toml_get` / `toml_get_text` / `toml_keys` / `toml_keys_text` / `toml_has` / `toml_valid`（最小 TOML 读取器） |
| `string`（扩充） | `str_index_of` / `str_last_index_of` / `str_count_substr` / `str_replace` / `str_replace_first` / `str_trim_left` / `str_trim_right` / `str_pad_left` / `str_pad_right` / `str_char_at` / `str_split_count` / `str_hex_encode` / `str_hex_decode` |
| `hash`（扩充） | `crc32` / `crc32_hex` |
| `color` | 24 位真彩色：`rgb` / `rgb_hex` / `hex_rgb` / `hsv_rgb` / `color_blend` / `color_lighten` / `color_darken` / `color_gray` / `color_distance` / `rainbow_list` / `color_css` / `ansi_fg` / `ansi_bg` |
| `canvas` | 纯 Hi 软件光栅画布：`canvas_new` / `canvas_rect` / `canvas_frame` / `canvas_line` / `canvas_circle` / `canvas_ring` / `canvas_rects(_c)` / `canvas_dots` / `canvas_to_ppm` / `canvas_to_html` |
| `svg` | SVG 矢量构建：`svg_doc` / `svg_rect` / `svg_circle` / `svg_line` / `svg_text` / `svg_path` / `svg_polyline` / `svg_polygon` / `svg_group` / `svg_bars` / `svg_save` |

**图形能力**（`color` / `canvas` / `svg`，零外部依赖）
Hi 没有 DOM，也不链接图像库，图形走两条路：`canvas` 是**软件光栅**——Hi 直接算像素，导出 P3 PPM
（GIMP/ImageMagick/PIL 可读）与单文件 HTML（内嵌 `<canvas>`，浏览器直接打开）；`svg` 是**矢量文本**——
每个图元返回一段标签字符串，拼起来就是 `.svg`。`color` 负责颜色运算与终端真彩色转义。
示例见 `examples/{color,canvas,svg}_demo.hi`。

**hip 包管理器 2.2.0**（`tools/hip/hip_v2.2.0.hi`，含 `bin/hip_v2.2.0_hi` / `bin/hip_v2.2.0_hic`）
`new / init / install(dir|zip, --frozen, --path) / remove / list(--all) / info / search / check / paths / resolve / config / doctor / pack / verify / versions / pin / active / outdated`，
用 `toml` 模块解析清单、`semver` 解析版本约束；支持依赖递归安装、`hip.lock` 锁文件、zip 分发与内容哈希校验；
`HI_STDLIB="$(hip paths):stdlib"` 即可让编译器 `use` 已安装的包。

**桌面宿主**（`adapters/`）
Tauri 2 已端到端跑通：`cargo build` → Xvfb 起窗 → 点「运行」→ sidecar `hi` 编译执行 → stdout 回显。
Electron 宿主契约 8/8 通过（`node test_host.js`），Wails 服务层 `go build` 通过。
三框架共用同一套契约（`compile/run/runFile/version`），调的都是同一份 `bin/hi_v0.1.15`。

**编译器修复**
- `for x in ["a","b"]:` 内联数组字面量（旧版 codegen 丢弃 for 行 → 循环体只跑一次）。
- `first([7,8,9])` 数组字面量直接作实参（旧版只认 `var = [...]`，实参位置静默得 0）→ 新增 `expand_arrargs` pass 物化。
- `len(cv)` 对 `list_new(w * h)` 这类非字面量长度（旧版把字母当数字累加，得到 62 / 523690）→ 记未知长度动态读。
- `read_file` 打开失败返回空串（旧版对 null `FILE*` 调 `fseek` → 段错误）。
- 缺失 `use` 模块打印 `[hic] 缺少模块: x.hi` 并让启动器以非零码退出（旧版段错误）。
- `main` 中 `return f()`（f 返回 int）的 i64→i32 截断（旧版 clang 类型错误）。
- `len(b)` 对「函数返回的数组」不再被静态填成 1024（按未知长度动态读）。
- 启动器不再重复注入模块 `extern`（旧版与本体 MODEXT 叠加导致 `time` 重复声明）。
- 启动器支持 `HI_STDLIB` 多路径（冒号分隔），`hip` 安装的包可直接被 `use`。

**版本**：`hi --version` / `hic --version` 均为 **0.1.6**，`VERSION.md` / `CHANGELOG.md` 同步。

---

## 二、快速开始

```bash
# 生产编译器（stdlib 由 HI_STDLIB 指定）
HI_STDLIB=stdlib ./bin/hi_v0.1.19 run examples/test_easy.hi

# 自举编译器（启动器自动携带 stdlib）
./bin/hic_v0.1.19 run examples/test_easy.hi

# 编译为可执行文件
./bin/hic_v0.1.19 build examples/test_easy.hi -o /tmp/easy && /tmp/easy
```

`hi` 需要 Rust 构建产物（`compiler/hi-rust`），`hic` 本体是 `bin/hic_v0.1.19_body`，由 C 代自举产物部署。

---

## 三、目录结构

```
.
├── bin/                      预编译二进制（Linux 无后缀 ELF + Windows .exe PE64，均为 0.1.18）
│   ├── hi_v0.1.18             生产编译器（Rust + LLVM 18；Windows 为 hi_v0.1.18.exe）
│   ├── hic_v0.1.18            hic 启动器（Rust，零运行时依赖；Windows 为 hic_v0.1.18.exe）
│   ├── hic_v0.1.18_body       hic 本体（Hi 编写，C 代自举产物；Windows 为 hic_v0.1.18_body.exe）
│   ├── hip_v2.2.0_hi / _hic   hip 2.2.0 包管理器（分别由 hi / hic 编译；Windows 为 .exe）
│   ├── hiide_v1.5.0_hi / _hic HiIDE 1.5.0 终端 IDE（分别由 hi / hic 编译；Windows 为 .exe）
│   └── histudio_v0.1.6       HiStudio 桌面 IDE 0.1.6（Rust / egui；Windows 为 .exe）
├── compiler/
│   ├── hi-rust/              hi 的 Rust 源码（loader/lexer/parser/typeck/codegen）
│   ├── hic/                  hic 本体源码 hic_llvm_v1.9.30_修复版.hi（21,345 行 / 316 def）
│   └── hic-launcher/         hic 启动器的 Rust 源码（infer/irharden/staticcheck，零 crate 依赖）
├── runtime/                  原生运行时 / WASM PAL / web 胶水 / app 壳（web/、app/）/ Windows 兼容层与垫片
├── stdlib/                   标准库（57 模块，单一权威副本）
├── tools/
│   ├── hip/                  hip 包管理器（v2.2.0，纯 Hi）
│   ├── hiide/                HiIDE（纯 Hi 命令行 IDE）
│   └── histudio/             HiStudio FFI 示例（历史资产）
├── adapters/                 桌面桥接（Tauri 2 / Electron / Wails 3，同一宿主契约）
├── web/                      Vercel 官网与文档站（Hi 编写的网站生成器 src/sitegen.hi + api/ + Lumina UI）与前端宿主契约（host-contract.js）
├── examples/                 示例程序（36 个：34 个纳入原生双端回归，web_todo 归 Web 组、app_notes 归 App 组）
├── tests/                    回归脚本（示例/标准库/差分/hip/自举/HTTP/WASM/Web/App/Cross/Regress/IDE）
├── run_all.py                一键全量回归
├── docs/                     技术文档 / 用户文档
├── VERSION.md                版本规范
└── CHANGELOG.md              变更记录
```

---

## 四、验证矩阵（0.1.16）

| 项 | 结果 | 命令 |
|---|---|---|
| 示例集 | **34/34** 原生双端逐字一致（Web/APP 示例跳过，由对应专项组验证） | `python3 tests/verify_examples.py` |
| 标准库 | **46/46** 用例双端一致 + 新增 C/Go/Python 差分（51 模块） | `python3 tests/verify_stdlib_dual_v0.1.8.py` |
| 差分用例 | **20/20** 逐字一致（0.1.8 起数组传参两端语义相同） | `python3 tests/verify_diff_cases.py` |
| hip 包管理 2.0 | **21/21** 场景双端逐字一致（旧版兼容回归） | `python3 tests/verify_hip_v2.0.py` |
| hip 包管理 2.2.0 | 34 场景双端逐字一致 + 13 项结果断言 | `python3 tests/verify_hip_v2.2.0.py` |
| 闭包 / 一等函数 | **6/6** 双端逐字一致 | `python3 tests/verify_closures_0.1.8.py` |
| Result / `?` | **7/7** 双端逐字一致 | `python3 tests/verify_result_0.1.8.py` |
| Spawn对象 | **8/8** 双端逐字一致 | `python3 tests/verify_spawn_objects_0.1.8.py` |
| HTTP 服务栈 | **40/40**（离线 6 + 实时 14×2） | `python3 tests/verify_http_0.1.8.py` |
| WASM / Web | **22/22** 双端 wasm 输出与 native 逐字一致 | `python3 tests/verify_wasm_0.1.9.py` |
| Web 绑定与组件 | **15/15** 双端（Node 导出 + Chromium DOM/事件/信号/路由/fetch/存储 + Todo 示例） | `python3 tests/verify_web_0.1.10.py` |
| APP 壳与原生桥 | **16/16** 双端（manifest 权限 + 原生调用全量 + fs 沙箱 + 无壳降级 + notes 示例 + `app run`） | `python3 tests/verify_app_0.1.11.py` |
| 交叉编译与移动端 | **24/24** 双端（ELF/Mach-O 对象架构 + NDK/iOS sysroot 参数 + Android/iOS 宿主工程 + 桥脚本 + javac 桩编译） | `python3 tests/verify_cross_0.1.12.py` |
| Regress 0.1.16 | **12/12**（match 嵌套/多模式/2 空格/字符串不 move/枚举、True/False 别名、fn ( 空格闭包参数、print 类型拒绝、0.1.15 六项能力确认） | `python3 tests/verify_regress_0.1.16.py` |
| Regress 0.1.14 | **13/13**（K12/K13/K14/K15/K15 多操作数/K17 + stdlib 修复 + `main` 返回码/`exit` + 0.1.15 结构体列表/枚举 match/尾随逗号/嵌套列表/十六进制/跨行列表/`hic run` cwd） | `python3 tests/verify_regress_0.1.14.py` |
| IDE | HiIDE 1.5.0 双端会话逐字一致 + HiStudio 0.1.6 符号/格式化/版本校验 | `python3 tests/verify_ide_0.1.14.py` |
| 字节码链 | A == B，md5 `75c23f0a735a4edc79290a40f48fa175`（206,972 B / 11,452 行，0.1.15 复验） | `python3 compiler/bytecode-chain/verify_bootstrap.py` |
| 自举 | A→B→C→D，B==C==D，md5 `3131176368d2ad4159cf1bbf4c2d6c3e` | `python3 tests/verify_bootstrap_hic.py` |
| 一键回归 | **17 组**全部 | `python3 run_all.py` |

自举资源：A 出 IR 约 18 s（B.ll 约 5.1 MB）；B/C 各出 IR 约 11 s；全链验证约 56 s。本机 x86-64、clang -O0。

---

## 五、已知差异与限制

- **数组传参（0.1.8 已统一）**：两端都是借用，`f(a)` 之后 `a` 仍可用。需要独立副本时用 `clone(xs)`（0.1.14 起 `hic` 也做深拷贝，两端一致）；`hic` 拒绝 `y = xs` 这种别名赋值（`[E14]`）。
- **未定义函数**：hic 自 0.1.7 起与 Rust hi 一致，未定义调用在编译期报 `[TYPECK][E10]`；闭包/函数值变量的间接调用由启动器静态检查放行。
- **闭包限制（0.2 #9 第一版）**：按值快照捕获标量/句柄，不支持捕获 struct/列表、可变引用、递归闭包，也不支持直接链式调用 `f(1)(2)`（先赋给变量）。
- **WASM/Web 限制（0.1.9 / #13 + 0.1.10 / #14）**：WASM 目标支持纯计算 / 字符串 / 列表 / struct / 闭包 / Result / dict / strbuf，以及浏览器 DOM/存储/fetch/JS 互操作/信号组件/hash 路由；不支持文件 IO、网络、线程与时钟（引用时 JS 胶水给出中文错误）；arena 只分配不回收，数学函数为近似实现。`hic` 写 Web 代码时 lambda 作实参请先赋变量。
- **APP 壳限制（0.1.11 / #15）**：`runtime/app/hi_app_shell.js` 是桌面/开发期参考壳（Node HTTP + 系统 Chromium `--app`）；原生能力仅 `app/store/clipboard/fs/notify` 五项，按 manifest 权限鉴权；数据目录明文存储（`~/.hi-app-data/<id>/`）；同步 XHR 会有一条弃用警告。
- **交叉编译与移动端限制（0.1.12 / #16）**：`build --target` 链接 Android/iOS 可执行文件需要对应 NDK / Xcode SDK（无 SDK 时可用 `--emit-obj` 出 ELF/Mach-O 目标文件）；`app build --target android|ios` 生成的是宿主工程（需本机 Gradle/Android SDK 或 macOS/Xcode 构建 APK/IPA），沙箱内已用对象头架构、假 linker 参数、`javac` 桩编译、plist/pbxproj 校验与桥脚本双分支验证；移动端宿主不含图标/签名；Android `notify` 写日志文件，iOS 同步桥基于 prompt 拦截。
- **Result 限制（0.2 #10 第一版）**：`?` 须在行尾；错误载荷不支持 float（退化 int）；句柄不自动释放需手动 `free_result`；`is_ok`/`unwrap_*` 等为保留名。
- **spawn 限制（0.2 #11 第一版）**：`spawn` 返回值只支持标量 / `void` / `str`，`[T]` / `struct` 返回编译期报错；嵌套 `str` 指针浅共享；字符串副本不自动回收。
- **Windows**：**已原生适配（x64 MSVC ABI）**。编译器、标准库（含 `dir/env/net/http`）、`hip` 2.2.0、HiIDE/HiStudio 均可在原生 Windows 上构建运行，不再需要 MSYS2/Git Bash；`runtime/win32_compat.c / win32_curl.c / hi_shim.c` 由编译器自动附带，`/tmp` 映射为 `C:\tmp`（`HI_WIN_TMP` 可覆盖），优雅退出用控制台事件（`Ctrl+C` / `CTRL_BREAK_EVENT`），交叉编译完整链接需 NDK / Xcode SDK（`--emit-obj` 不需要）。详见 [`Windows适配说明.md`](Windows适配说明.md)。
- **macOS**：无真机 SDK，未做原生验证；生成 IR 与 Linux/Windows 一致。
- **标准库边界**：`net` 需 libcurl（Windows 由 WinHTTP 兼容层提供）；`clock` 依赖 `time/getpid/clock`，结果为运行时不确值，不纳入逐字矩阵。
- **数组不是可变引用**：`hi` 下 `[int]` 形参按值转移所有权，同一数组不能在同一行传两次，也不能在循环体内反复传给绘制函数。
  `canvas` 因此设计成 `cv = canvas_rect(cv, ...)` 的返回式链，循环批量绘制用 `canvas_rects(_c)` / `canvas_dots`。
  另：`if cond: return arr` 之后再用 `arr` 会被判为已移动（请改单出口）；数组 `clone` 两端均为深拷贝（0.1.14 / K17）。

---

## 六、文档

| 文档 | 说明 |
|---|---|
| [`Windows适配说明.md`](Windows适配说明.md) | Windows x64 构建环境、产物清单、兼容层/垫片实现、修复要点、验证与限制 |
| [`docs/用户文档/START_HERE.md`](docs/用户文档/START_HERE.md) | 5 分钟上手与文档导航 |
| [`docs/用户文档/Hi语言完整指南.md`](docs/用户文档/Hi语言完整指南.md) | 语法、类型、所有权、内置函数、命令行、错误诊断 |
| [`docs/用户文档/标准库函数清单.md`](docs/用户文档/标准库函数清单.md) | 51 模块全部函数签名 |
| [`docs/技术文档/架构与自举链.md`](docs/技术文档/架构与自举链.md) | 两套编译器、pass 链、A→B→C→D |
| [`docs/技术文档/语言规格说明.md`](docs/技术文档/语言规格说明.md) | 词法/语法/语义规范 |
| [`docs/技术文档/所有权与内存模型.md`](docs/技术文档/所有权与内存模型.md) | 所有权、clone、数组句柄、hic 边界 |
| [`docs/技术文档/hip包管理指南.md`](docs/技术文档/hip包管理指南.md) | hip 2.2.0 使用、锁文件、打包与版本管理 |
| [`docs/技术文档/Result与错误传播.md`](docs/技术文档/Result与错误传播.md) | Result<T, E>、`?` 传播、运行时与双端实现 |
| [`docs/技术文档/跨线程传对象.md`](docs/技术文档/跨线程传对象.md) | spawn 传 `str` / `[T]` / `struct` 的拷贝语义与双端实现 |
| [`docs/技术文档/Web绑定与组件框架.md`](docs/技术文档/Web绑定与组件框架.md) | Web 绑定层 `dom` / 组件框架 `ui` / JS 互操作与闭包 dispatch |
| [`docs/技术文档/APP壳与原生桥.md`](docs/技术文档/APP壳与原生桥.md) | APP 包 manifest / `app` 标准库 / 壳协议与权限模型 / 移动端 WebView 对接 |
| [`CHANGELOG.md`](CHANGELOG.md) | 完整变更记录 |

> 历史版本说明已并入 `CHANGELOG.md`，不再单独维护过期文档。
