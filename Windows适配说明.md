# Hi 语言 Windows 适配与修复说明（0.1.14 原生适配 · 0.1.18 PE64 实测）

> **0.1.19 说明（2026-12-26）**：本轮 15 项缺陷修复已将 Linux 编译器/库/工具升级至 0.1.19，
> 但当前构建环境为 Linux（无 MSVC / Windows SDK），Windows PE64 产物未重建，仍保留 `bin/*_v0.1.18.exe` 原命名。
> 在 Windows 11 x64 按 §1 命令将版本号 `0.1.18` 替换为 `0.1.19`、`hip_v2.2.0` 替换为 `hip_v2.4.1` 即可从 0.1.19 源码重建全部 `.exe`。


> **0.1.18（2026-12-25，Windows 实测）**：在 Windows 11 x64（Rust 1.100 + LLVM 18.1.8 + MSVC 14.44 / SDK 10.0.26100）用 0.1.18 同源码从零重建全部 Windows PE64 产物：
> `bin\hi_v0.1.18.exe`、`bin\hic_v0.1.18.exe`、`bin\hic_v0.1.18_body.exe`、`bin\hip_v2.2.0_hi.exe` / `bin\hip_v2.2.0_hic.exe`、
> `bin\hiide_v1.5.0_hi.exe` / `bin\hiide_v1.5.0_hic.exe`、`bin\histudio_v0.1.6.exe`（大小/md5 见 §2），已直接随 `bin/` 交付，无需用户自行重建。
> 0.1.18 本体与 Rust 编译器源码均已通过自举固定点 B==C==D（IR md5 `37d51f91db677b905029b24b63cc5ff8`）与 **21/21 组** Windows 实测回归；
> `hip` 版本横幅同步为 `Hi 0.1.18`，HiIDE 1.5.0 / HiStudio 0.1.6 优先探测 `hi_v0.1.18(.exe)` / `hic_v0.1.18(.exe)`；§1 命令保留用于复现（不依赖任何旧版 `.exe`）。

> **历史版本说明（0.1.15，2026-12-22）**：Windows 兼容层、垫片与构建流程沿用 0.1.14 实测，无需改动；当轮曾在 Windows 11 x64 从 0.1.15 源码重建 `hi_v0.1.15.exe` 等 PE64（当前干净包不再附带 0.1.15 `.exe`）。相关修订（结构体列表一等化、枚举 match、尾随逗号、嵌套列表、十六进制/跨行字面量等）已全部进入 0.1.18 及本轮 Windows 产物，与 Linux 0.1.18 为同一份源码。

本说明基于 0.1.14 Windows 原生适配、0.1.15 与 0.1.18 Windows 重建实测，对应 `Hi-Language_v0.1.18/`（编译器、标准库、工具、IDE、测试、文档）。
所有验证均在 **Windows 11 x64 + MSVC ABI（`x86_64-pc-windows-msvc`）** 下完成。

---

## 1. 构建环境

| 组件 | 位置 / 版本 | 说明 |
| --- | --- | --- |
| Rust | `D:\hi-work\rust`（`RUSTUP_HOME` / `CARGO_HOME`），rustc 1.100.1 | cargo 稀疏索引走 `rsproxy.cn` 镜像 |
| LLVM 18.1.8 完整包 | `D:\hi-work\tools\llvm18-full\clang+llvm-18.1.8-x86_64-pc-windows-msvc` | `LLVM_SYS_180_PREFIX` 指向它；含 `clang.exe` 与 197 个静态 `.lib`；补了包内缺失的 `libxml2s.lib`（空桩，仅满足 `llvm-config --system-libs`） |
| MSVC / Windows SDK | `D:\VSBuildTools`（MSVC 14.44.35207 / SDK 10.0.26100.0） | `clang.exe` 自动调用 `link.exe` |
| Node.js | v22.22.2 | 运行 Web / APP / hip 桥接测试 |
| Python | 3.13.12（WorkBuddy 内置） | 回归脚本 |
| Playwright + Chromium | Python 包（user site）+ 浏览器在 `D:\hi-work\playwright` | 设 `PLAYWRIGHT_BROWSERS_PATH=D:\hi-work\playwright`；从 `cdn.npmmirror.com` 镜像下载 |

构建前需保证 `PATH` 含 `D:\hi-work\tools\llvm18-full\clang+llvm-18.1.8-x86_64-pc-windows-msvc\bin`（运行 `hi`/`hic build` 及测试时需要 `clang.exe`），`HI_STDLIB` 指向本仓库 `stdlib`。

### 重新构建命令（工程根目录下）

```bat
set PATH=D:\hi-work\tools\llvm18-full\clang+llvm-18.1.8-x86_64-pc-windows-msvc\bin;D:\hi-work\rust\cargo\bin;%PATH%
set RUSTUP_HOME=D:\hi-work\rust\rustup
set CARGO_HOME=D:\hi-work\rust\cargo
set LLVM_SYS_180_PREFIX=D:\hi-work\tools\llvm18-full\clang+llvm-18.1.8-x86_64-pc-windows-msvc
set HI_STDLIB=%CD%\stdlib

:: 1) 两个编译器
cd compiler\hi-rust && cargo build --release && cd ..\..
cd compiler\hic-launcher && cargo build --release && cd ..\..
copy /Y compiler\hi-rust\target\release\hi.exe   bin\hi_v0.1.18.exe
copy /Y compiler\hic-launcher\target\release\hic.exe bin\hic_v0.1.18.exe
copy /Y runtime\win32_compat.c runtime\win32_curl.c runtime\hi_shim.c bin\

:: 2) hic 自举本体（Hi 编写，由新 hi 构建）
bin\hi_v0.1.18.exe build compiler\hic\hic_llvm_v1.9.30_修复版.hi -o bin\hic_v0.1.18_body.exe

:: 3) hip / HiIDE（双端各一份）
bin\hi_v0.1.18.exe build tools\hip\hip_v2.2.0.hi -o bin\hip_v2.2.0_hi.exe
bin\hic_v0.1.18.exe   build tools\hip\hip_v2.2.0.hi -o bin\hip_v2.2.0_hic.exe
bin\hi_v0.1.18.exe build tools\hiide\src\hiide_v1.5.0.hi -o bin\hiide_v1.5.0_hi.exe
bin\hic_v0.1.18.exe   build tools\hiide\src\hiide_v1.5.0.hi -o bin\hiide_v1.5.0_hic.exe

:: 4) HiStudio（Rust / egui 桌面 IDE）
cd ide\histudio-rs && cargo build --release && cd ..\..
copy /Y ide\histudio-rs\target\release\histudio.exe bin\histudio_v0.1.6.exe
```

> 无后缀文件（`bin\hi_v0.1.18` 等）在本双平台混合包中承载 **Linux x86-64 ELF** 产物，Windows 请一律使用同版本 `.exe`（如 `bin\hi_v0.1.18.exe`）。Windows 可直接执行 PE 文件；构建/测试脚本均按平台选择扩展名。
> 用户程序运行时不依赖 `bin` 下的 `.c` 文件；只有 **hic 本体直接链接**（不经过启动器）时才从自身目录读取 `win32_compat.c / win32_curl.c / hi_shim.c`，因此这三个文件已随 `bin\` 一并提供。

---

## 2. Windows 产物清单（`bin/`，0.1.18 实测）

| 产物（Windows 0.1.18） | 类型 / 大小 | md5 | 说明 |
| --- | --- | --- | --- |
| `hi_v0.1.18.exe` | PE64，83,547,136 B | `caad0a2edf24f7900d077e54f97f85ec` | Rust 编写的 `hi` 编译器（静态链接 LLVM 18，MSVC ABI）；`--version` → `hi 0.1.18` |
| `hic_v0.1.18.exe` | PE64，530,944 B | `dea834db1964213f56b2d6ed9eb931d6` | `hic` 自举编译器启动器（泛型展开 + IR 加固 + 平台链接）；`--version` → `hic 0.1.18 (Hi-written LLVM backend)` |
| `hic_v0.1.18_body.exe` | PE64，1,442,304 B | `5981687e540043989809c587ea1380ed` | `hic` 本体：Hi 编写的 LLVM 后端（`hic_llvm_v1.9.30_修复版.hi` 21,345 行 / 316 def，由 `hi_v0.1.18.exe` 构建） |
| `hip_v2.2.0_hi.exe` / `hip_v2.2.0_hic.exe` | PE64，288,256 B / 279,040 B | `5646ce3243f22f6e820b9c2b15b57c9e` / `54d606dd370af4c68ac972efc9faaac0` | 包管理器 `hip` 2.2.0（分别由双端编译器构建）；`--version` → `hip 2.2.0 (Hi 0.1.18 · 本地包管理 + 依赖锁 + 打包)` |
| `hiide_v1.5.0_hi.exe` / `hiide_v1.5.0_hic.exe` | PE64，268,288 B / 253,440 B | `94b0cdada6c602c10f88a87fb95340b4` / `5e8c8534de66f981d9360f319fe6ccee` | 终端 IDE `HiIDE` 1.5.0（双端；Windows 下 `paths` 优先探测 `.exe`） |
| `histudio_v0.1.6.exe` | PE64，5,247,488 B | `0d30f375ed8deb88f2bdf7e4efa209fc` | `HiStudio` 0.1.6 桌面 IDE（Rust/egui 原生构建；默认编译器 Windows 指向 `.exe`） |
| `win32_compat.c` / `win32_curl.c` / `hi_shim.c` | C 源 | — | Windows 运行时兼容层 + libcurl(WinHTTP) 兼容层 + 跨平台运行时垫片（已随 `bin/` 提供） |

> 本 0.1.18 干净包不含官网 `web/` 与历史归档目录；Windows 产物直接位于 `bin/`，与 Linux ELF 同目录共存（无后缀为 Linux ELF，Windows 一律使用 `.exe`）。旧版 0.1.15 等 Windows `.exe` 不再随包附带。

---

## 3. 修复内容

### 3.1 编译器链接与平台适配

- **目标平台**：Windows 只能走 MSVC ABI，无 MinGW；`hi` 与 `hic` 启动器链接时统一使用 `clang.exe -target x86_64-pc-windows-msvc`，系统库 `-lws2_32 -lwinhttp -ladvapi32 -luser32`，不传 Linux 的 `-lm -pthread -lcurl`。
- **Rust `hi`（`compiler/hi-rust/src/`）**
  - `driver.rs`：链接阶段自动写临时 `win32_compat.c / win32_curl.c / hi_shim.c` 一起编译；`HI_LINK_FLAGS` 可覆盖；`--emit-obj` / 交叉目标保留原逻辑；对象与输出路径转绝对路径（避免 `/tmp/...` 被 `link.exe` 当作 `/` 选项）。
  - `driver.rs`：Windows 生成 IR 后把 `@fopen/@open/@access/@setsockopt/@signal/@accept/@recv/@send` 重命名到兼容层包装（UCRT 同名符号会 LNK2005；`recv/send` 需显式符号扩展为 i64）。
  - `main.rs`：`build` 未显式 `-o` 时输出名自动补 `.exe`。
  - `codegen/mod.rs`：`read_file` / `write_file` 打开失败时不再对空指针 `fseek/fwrite` 触发 `0xC0000409` 崩溃——`read_file` 返回空串、`write_file` 返回 0，与 `hic` 语义一致。
- **`hic` 启动器（`compiler/hic-launcher/src/main.rs`）**
  - 内嵌兼容层/垫片；Windows 宿主原生链接 `link_ir_native_win`；IR 文本级重写上述符号；`build`/`run` 临时产物自动补 `.exe`。
- **`hic` 本体（`compiler/hic/hic_llvm_v1.9.30_修复版.hi`）**
  - 新增 `host_is_win()`（argv0 以 `.exe` 结尾）、`host_file_exists()`（Windows 用 `cmd /c if exist`）、`host_exe_dir()`、`strip_crlf()`（Windows CRLF 源码/标准库会污染 `use "mod"` 模块名）。
  - 标准库模块加载、`rt_append_ir` 判断、链接命令与运行命令走 Windows 分支，并附带兼容层与垫片 C 源。
- **字节码链**（`compiler/bytecode-chain/verify_bootstrap.py`）：`/tmp` 经兼容层映射到 `C:\tmp`；Windows 可执行文件带 `.exe` 处理。自举固定点 A==B、三缺陷对照全部通过。

### 3.2 Windows 运行时兼容层

- **`runtime/win32_compat.c`**
  - `pthread_create/pthread_join` → `_beginthreadex`/`WaitForSingleObject`；`usleep` → `Sleep`；`arc4random_buf` → `rand_s`；`close` → 先 `closesocket` 失败回退 `_close`。
  - 构造函数：WSAStartup(2.2)、stdin/stdout/stderr 二进制模式（输出 LF 与 Linux 逐字节一致）、控制台输入输出切 UTF-8。
  - **路径**：`/tmp/...` → `C:\tmp\...`（`HI_WIN_TMP` 可覆盖，自动逐级建目录）；文件 API 统一把路径转 UTF-16 后调用 `_wfsopen/_wopen/_waccess`，**中文目录/文件名可用**。
  - **路径编码兼容（UTF-8 / ANSI）**：Hi 字符串为 UTF-8（源码字面量、`dir_list` 结果等），而 UCRT 的 `main(argc, argv)` 在中文 Windows 上给出的是 ANSI 代码页字节（CP936/GBK）。转换函数先按**严格 UTF-8**（`MB_ERR_INVALID_CHARS`）解析，失败再回退 `CP_ACP`，因此 `read_file(argv(2))` 等以命令行传入的中文路径（含 `hic` 自举读入 `hic_llvm_v1.9.30_修复版.hi`）与 UTF-8 字符串路径都能正确定位文件；`hi_shim.c` 的路径转换同样双编码兼容。
  - **`open` 标志翻译**：Hi 示例与 stdlib 传 POSIX 标志（`O_CREAT=0x40/O_EXCL=0x80/O_APPEND=0x400`），与 MSVC `_open` 位义冲突，检测后翻译并补 `_O_BINARY`。
  - **`setsockopt` 翻译**：`SOL_SOCKET=1`、`SO_RCVTIMEO/SO_SNDTIMEO` 的 Linux `timeval(16B)` → Win32 `DWORD` 毫秒。
  - **`accept` 超时**：Win32 的 `accept` 不受 `SO_RCVTIMEO` 约束；设了接收超时的监听 socket 改为 `select` + 非阻塞 `accept` 轮询（加临界区，避免多 worker 唤醒竞争），新连接恢复阻塞模式。
  - **`signal` 桥接**：`sig_stop_install()` 的 `signal(15/2, handler)` 接管为 `SetConsoleCtrlHandler`，`CTRL_BREAK_EVENT`/`CTRL_C_EVENT`/`CTRL_CLOSE_EVENT` 转调 Hi 处理器，HTTP 服务优雅退出可用（测试端以 `CREATE_NEW_PROCESS_GROUP` 启动并发送 `CTRL_BREAK_EVENT`）。
- **`runtime/win32_curl.c`**：用 WinHTTP 实现 `curl_easy_init/setopt/perf/getinfo/strerror` 子集（选项 10002 URL、10001 WRITEDATA、20011 WRITEFUNCTION、10018 TIMEOUT、10015 FOLLOWLOCATION、60/52/13/99 错误码、状态码 2097154），供 `stdlib/net.hi` 的 `net_get/net_post` 使用。

### 3.3 跨平台运行时垫片 `runtime/hi_shim.c`

原标准库 `env/dir/io/toml/net` 与工具 `hip/HiIDE` 依赖 `system()` 调 POSIX shell（`ls/find/cp/rm/mktemp/zip/unzip/sha256sum/grep/printf/test -e`），Windows 无这些命令。新增垫片由两个编译器在链接用户程序时自动附带（`hi`/`hic` 均内嵌，无需用户操作），提供：

- 环境变量读写（宽字符 API，中文值可用）、临时目录/唯一临时目录、系统临时路径；
- 文件/目录存在性与类型、`mkdir -p`、`rm -rf`、单文件复制、目录树复制、列目录、递归列文件（均 UTF-8→UTF-16 宽字符实现）；
- `hi_shim_exec_out`：Windows 不经 `cmd.exe` 引号规则，自行拆分命令行后 `CreateProcessW` 捕获 stdout，支持 `2>&1` / `2>nul` 标记；
- `hi_shim_read_line`：stdin 读一行（EOF 返回哨兵 `__HI_EOF__`）；
- `hi_shim_zip_dir` / `hi_shim_unzip`：Windows 用系统自带 `C:\Windows\System32\tar.exe`（bsdtar，支持 zip）`_wspawnv` 调用；POSIX 仍用 `zip/unzip`；
- `hi_shim_sha256_file`：垫片内置 SHA-256，输出小写十六进制（不再需要 `sha256sum`）。

### 3.4 标准库修改

| 文件 | 修改 |
| --- | --- |
| `stdlib/env.hi` | `env_get` 改调 `hi_shim_env_get` |
| `stdlib/dir.hi` | `dir_list/dir_make/file_remove` 改调 `hi_shim_dir_list/mkdir_p/remove_all`（`file_remove` 兼容文件与目录递归删除） |
| `stdlib/io.hi` | `file_exists` 改调 `hi_shim_path_exists`（原 `test -e`） |
| `stdlib/toml.hi` | `_t_exists` 改调 `hi_shim_is_file`；**修复 `_t_strip_comment` 注释截断位置未写 NUL 的缺陷**（原代码把终止符写在原长度处，注释后的未初始化字节被当内容，Windows 堆复用下 `hic` 偶发输出乱码，Linux 因新页为 0 掩盖） |
| `stdlib/net.hi` | 临时文件清理改调 `hi_shim_remove_all`（原 `rm -f`） |
| `stdlib/http.hi` | 源码未改：`http_set_timeout` 的 Linux `timeval`、`sig_stop_install` 的 `signal` 均由兼容层翻译处理 |

### 3.5 工具与 IDE

- **`hip` 2.2.0（`tools/hip/hip_v2.2.0.hi`）**：移除全部 `system()`/shell 调用。`ver_list` 用 `dir_list` 排序；`pkg_hash` 用 `walk_files + hi_shim_sha256_file + 纯 Hi sha256_hex`；`cmd_remove/cmd_config/cmd_doctor/cmd_pack` 改用垫片；`_unzip_to_tmp` 用唯一临时目录 + `unzip`；`pack` 用垫片 zip；`doctor` 经 `hi_shim_exec_out` 取编译器版本首行；`env` 模块路径解析跨平台。0.1.18 Windows 双端重建后 `--version` 横幅为 `hip 2.2.0 (Hi 0.1.18 · 本地包管理 + 依赖锁 + 打包)`。测试中把 Windows 路径分隔符归一化后断言（`tests/verify_hip_v2.2.0.py`）。
- **`HiIDE` 1.5.0（`tools/hiide/src/hiide_v1.5.0.hi`）**：移除 `printf/read/ls/grep` 与 `/tmp` 硬编码；按 `argv(0)` 后缀分支：Windows（`.exe`）优先探测同目录/`../bin` 的 `hi_v0.1.18.exe` / `hic_v0.1.18.exe`（避免命中双平台混合包里的无后缀 Linux ELF），Linux 使用无后缀产物。读命令改 `hi_shim_read_line`（EOF 视为 `quit`）；`check/build/run` 经 `hi_shim_exec_out`（`2>&1`）写入系统临时目录日志；`grep_workspace` 改为纯 Hi 递归遍历匹配；`list` 用 `dir_list`；构建产物后缀在 Windows 为 `.exe`。Windows 双端实测 `paths` 正确显示 `bin/../bin/hi_v0.1.18.exe` / `hic_v0.1.18.exe`。
- **`HiStudio` 0.1.6（`ide/histudio-rs`）**：Rust/egui 工程在 Windows 原生 `cargo build --release` 成功，产物 `histudio_v0.1.6.exe`（5,247,488 B）；默认编译器候选按平台补 `.exe`（Windows 优先 `bin/hi_v0.1.18.exe` / `bin/hic_v0.1.18.exe`）。`tests/verify_ide_0.1.14.py` 的 HiIDE 1.5.0 双端会话一致性与 HiStudio 0.1.6 二进制校验通过。

### 3.6 测试脚本的 Windows 适配（仅测试端，不改变被测行为）

- `tests/verify_http_0.1.8.py`：Windows 下服务器以新进程组启动，停止信号改发 `CTRL_BREAK_EVENT`（`TerminateProcess` 无法投递 SIGTERM）。
- `tests/verify_cross_0.1.12.py`：假链接器在 Windows 用 `.cmd` 包装；假 NDK 主机目录按平台取 `windows-x86_64`；命令行参数比较去引号并统一 `/`；`HI_LINKER/CC` 等环境变量清理逻辑不变。
- `tests/verify_bootstrap_hic.py`：Windows 下中间产物 `A/B/C/D` 统一带 `.exe` 后缀（`hic` 本体以 `argv[0]` 是否以 `.exe` 结尾判定宿主平台，无后缀会被误判为 Linux 导致 `ir` 子命令挂起），链接 A/B/C/D 代 IR 时附带兼容层 + 垫片 + 系统库。
- `tests/verify_web_0.1.10.py`：`timer` 与 `fetch` 完成顺序本是异步竞态，日志比较改为排序后比较（Windows 上 timer 常先到）。
- `tests/verify_hip_v2.2.0.py`：路径断言把 `\` 归一为 `/`。
- `tests/verify_net_v1.4.py`：默认编译器改为 0.1.18 平台自适应（Windows 取 `.exe`），改用新 CLI（`hic build -o`），去掉仅 Linux 有的 `date` 命令。
- 2026-12-25 0.1.18 新增适配：`tests/verify_bootstrap_hic.py`（中间产物 `A/B/C/D` 加 `.exe`）、`tests/stdlib/verify_stdlib_0.1.17.py`（`HI/HIC` 加 `.exe`、输出 `b.exe`）、`tests/stdlib/verify_cgo_py_diff.py`（二进制名加 `.exe`、测试源 UTF-8 写入）、`tests/remaining_diff_0.1.17/run_check.py`（编译器与产物扩展名）、`compiler/bytecode-chain/verify_bootstrap.py`（`hi_v0.1.18.exe` 优先候选）、`tools/hidiag/hidiag.py`（候选补 `.exe`）。

---

## 4. 验证结果（Windows x64，0.1.18 最终产物）

回归入口 `run_all.py`（**21 组**）在 Windows x64 上用 0.1.18 PE64 产物全部通过，详见 `tests/` 下各脚本输出：

| 组 | 结果（Windows 0.1.18 实测） |
| --- | --- |
| 示例 examples | 34/34 双端逐字一致 |
| 标准库 stdlib | 46/46 双端逐字一致（45 模块） |
| 差分 diff | 20/20 |
| hip 2.2.0 | 34 个场景双端一致，13 项断言通过（横幅 `Hi 0.1.18`） |
| 自举 bootstrap | A→B→C→D 固定点成立（B.ll=C.ll=D.ll，IR md5 `37d51f91db677b905029b24b63cc5ff8`），自举产物与 hi 一致 |
| 已知缺陷 known | 10/10（K1~K10 全部 fixed） |
| 原生类型 native | 通过（5/5，含 10 万键基准） |
| 闭包 closure | 6/6 |
| Result | 7/7 |
| Spawn 对象 | 8/8 |
| HTTP | 40/40（含实时服务器、慢连接踢出、优雅退出、在途完成） |
| WASM | 22/22 双端 |
| Web | 15/15（Node 导出 + Chromium DOM/路由/fetch/存储 + Todo） |
| App | 16/16（含 APP 壳与浏览器验证） |
| Cross | 24/24（ELF/Mach-O 目标文件、假 NDK/iOS 链接参数、Android/iOS 工程生成、桥脚本） |
| Regress 0.1.14 | 通过（K12~K17 / 标准库修复 / 退出码） |
| Regress 0.1.16 | 12/12 |
| Regress 0.1.18 | 20/20（剩余 15 项差分收敛 + range 1~3 参 + 后端 continue 修复） |
| IDE | 通过：HiIDE 1.5.0 双端会话一致 + `hiide_v1.5.0_hi.exe` / `hiide_v1.5.0_hic.exe` 产出一致 + `histudio_v0.1.6.exe` 二进制校验 |
| CGoPyStd | 通过：url/ini/deque/bisect/text/hmac 双端一致 + Python 标准库差分 |
| Stdlib0117 | 通过：base32/fnmatch/fractions/calendar/difflib/primes 6 模块双端 + Python 差分 |
| Electron 契约 | `node adapters/electron/test_host.js` 8/8 |

附加验证（0.1.18 Windows 实测）：

- 字节码链 `compiler/bytecode-chain/verify_bootstrap.py`：固定点 A==B，三缺陷对照（42/hi/42 vs 40/0/0）通过。
- 网络标准库 `tests/verify_net_v1.4.py`：hi / hic 输出与 Python 参考一致。
- 三重复杂场景 `tests/verify_triple_complex.py`：python / hi / hic 三端逐字一致。
- 遗留差分 `tests/remaining_diff_0.1.17/run_check.py`：15 个遗留差分 15/15 一致。
- 版本横幅：`hi_v0.1.18.exe --version` → `hi 0.1.18`；`hic_v0.1.18.exe --version` → `hic 0.1.18 (Hi-written LLVM backend)`；`hip_v2.2.0_hi.exe` / `hip_v2.2.0_hic.exe --version` → `hip 2.2.0 (Hi 0.1.18 · 本地包管理 + 依赖锁 + 打包)`；HiIDE 1.5.0 便携版 `paths` 探测到 `bin\hi_v0.1.18.exe` / `bin\hic_v0.1.18.exe`。
- 历史轮次：0.1.14 Windows 产物 17/17、0.1.15 Windows 重建 17/17 均曾实测通过；0.1.15 旧 `.exe` 不再随 0.1.18 干净包附带。

---

## 5. 使用说明与已知限制

```bat
:: 编译并运行（需 PATH 中有 clang.exe；cwd 为含 stdlib 的仓库根，或设置 HI_STDLIB）
bin\hi_v0.1.18.exe build examples\test_easy.hi -o out.exe
out.exe
bin\hic_v0.1.18.exe run examples\test_easy.hi

:: Web / APP（--target android 等交叉目标需要外部 NDK/SDK 才会完整链接）
bin\hi_v0.1.18.exe web build examples\web_todo.hi -o dist
bin\hi_v0.1.18.exe app build examples\app_notes.hi -o appdir --target android

:: 包管理器与 IDE
bin\hip_v2.2.0_hi.exe --version
bin\hip_v2.2.0_hic.exe --version
bin\hiide_v1.5.0_hi.exe bin\hi_v0.1.18.exe bin\hic_v0.1.18.exe stdlib
bin\histudio_v0.1.6.exe
```

- **交叉编译**：`--target aarch64-linux-android|arm64-apple-ios --emit-obj` 可在 Windows 生成正确架构的 ELF / Mach-O 目标文件（已验证）。完整链接仍需真实 Android NDK（`ANDROID_NDK_HOME` 或 `--sysroot`）或 macOS + Xcode SDK；无 SDK 时给出明确错误提示。
- **优雅退出**：Windows 下 `TerminateProcess`（Python `send_signal(SIGTERM)`）不会触发 Hi 的停止处理器，需以控制台事件 `CTRL_BREAK_EVENT` / `Ctrl+C` 通知（与 `stdlib/http.hi` 文档语义一致）；测试已按此方式验证。
- **次序/竞态**：`tests/verify_web_0.1.10.py` 中 `timer`/`fetch` 日志项属异步竞态，已在测试断言中按集合比较（双端仍各自一致）。
- **旧脚本**：`tests/verify_hip_v2.0.py`、`tests/verify_net_v1.4.py` 等早期脚本原本针对旧版 CLI/文件名（如 `bin/hi_v1.9.30`、`hic <src> <ll> <out>`）；`verify_net_v1.4.py` 已适配到当前 CLI，`verify_hip_v2.0.py` 为历史版本脚本未纳入 `run_all.py`。
- **临时目录**：POSIX `/tmp/...` 在 Windows 映射到 `C:\tmp\...`（可由 `HI_WIN_TMP` 覆盖）；`C:\tmp` 不可写时会失败，请设置可写目录。
- **构建磁盘**：本机 C 盘空间紧张，工具链与临时文件均放在 `D:\hi-work\`；`bin\hi_v0.1.18.exe` 因静态链接 LLVM 约 80 MB，属正常体积。
