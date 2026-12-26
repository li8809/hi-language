# 技术文档

> 版本 **0.1.19** · 面向想理解实现细节的读者：语言机制、两个编译器、自举链、包管理与工具链。
> 面向使用者的教程在 [`../用户文档/`](../用户文档/)。

## 文档清单

| 文档 | 讲什么 | 什么时候看 |
|---|---|---|
| [`../../Windows适配说明.md`](../../Windows适配说明.md) | **Windows x64 原生适配**：MSVC ABI 目标、`win32_compat.c`/`win32_curl.c`/`hi_shim.c`、IR 符号重写、构建/打包命令、产物清单与限制 | 在 Windows 上构建、使用或修改兼容层 |
| [`架构与自举链.md`](架构与自举链.md) | 两个编译器的分工、`hi` 流水线、`hic` 的源级 pass 链、内置编号表、A→B→C→D 固定点与复现步骤（含 §8 Windows 适配） | 想知道「编译出来的东西为什么一致」 |
| [`语言规格说明.md`](语言规格说明.md) | 词法、类型、语法、内置函数、模块、并发、FFI、CLI 的规范性描述 | 查语法/语义的准确边界 |
| [`所有权与内存模型.md`](所有权与内存模型.md) | move / 借用 / `clone()` / 自动释放 / `free_str`，以及两个编译器的检查强度差异 | 遇到「使用了已移动的值」 |
| [`泛型与trait.md`](泛型与trait.md) | 单态化泛型的语法与实现位置、实参推断、trait 的等价能力与未实现原因 | 写泛型函数或想找「接口」方案 |
| [`并发编程指南.md`](并发编程指南.md) | `spawn`/`join`、原子槽、`parallel for`、编译到 pthread 的原理与性能实测 | 写多线程程序 |
| [`跨线程传对象.md`](跨线程传对象.md) | 0.2 第四步（#11）：`spawn` 传 `str`/`[T]`/struct 的按值深拷贝、双端实现与限制 | 跨线程传字符串/列表/结构体，或想改 spawn codegen |
| [`网络支持说明.md`](网络支持说明.md) | `net_get`/`net_post` 客户端内置、`net_listen` 等 socket 服务端内置、链接参数 | 做 HTTP 请求或写服务端 |
| [`HTTP服务栈.md`](HTTP服务栈.md) | 0.2 第五步（#12）：`stdlib/http.hi` 协议解析/路由/中间件/响应/线程池/优雅退出与编译器配套改动 | 写 HTTP 服务端，或想改 http 标准库 |
| [`WASM目标与Web构建.md`](WASM目标与Web构建.md) | 0.2 第六步（#13）：`web build/run`、wasm32 PAL、JS 胶水、支持范围与限制 | 编译到 WebAssembly 或在浏览器/Node 里跑 Hi |
| [`Web绑定与组件框架.md`](Web绑定与组件框架.md) | 0.2 第七步（#14）：`dom` / `ui` API、闭包 dispatch、信号组件模型、路由、hic 约束与 5 处本体修复 | 写浏览器应用，或想改 Web 绑定/组件框架 |
| [`APP壳与原生桥.md`](APP壳与原生桥.md) | 0.2 第八步（#15）：APP 包 manifest、`app.hi` 原生桥、壳协议与权限模型、`hi/hic app build/run`、桌面壳 | 打包 APP、写原生能力，或想改壳/桥 |
| [`交叉编译与移动端打包.md`](交叉编译与移动端打包.md) | 0.2 第九步（#16）：`build --target`（Android NDK / iOS）、`--sysroot/--emit-obj`、`app build --target android\|ios` 宿主工程与同步桥 | 交叉编译原生程序、生成 APK/IPA 宿主工程，或想改交叉链接/移动端模板 |
| [`hip包管理指南.md`](hip包管理指南.md) | `hip` 2.4.1 的 19 条命令、官网 `hi.hitools.org` 联网仓库与站点两类包形态（`site-code` 站点有源码 / `source-link` 站点仅有记录）、依赖递归安装与 `hip.lock`、`--frozen`、打包校验、版本管理、`HI_STDLIB` 对接 | 装包、发包、组织多包项目 |
| [`IDE能力说明.md`](IDE能力说明.md) | HiStudio 0.1.6 与 HiIDE 1.5.0（`find`/`grep`/`symbols`/`replace` 等）的能力、实现与边界 | 用 IDE 或想扩展它 |
| [`原生类型与运行时.md`](原生类型与运行时.md) | 0.2 第一步：内建 `dict` / `strbuf` 的 API、语义、注入机制与 10 万键基准 | 用字典/可变字符串写库、或想改原生运行时 |
| [`闭包与一等函数.md`](闭包与一等函数.md) | 0.2 第二步（#9）：`fn(T) -> R` 函数类型、lambda、按值捕获、统一 ABI 与两端实现 | 写回调/工厂函数、或想改闭包 pass |
| [`Result与错误传播.md`](Result与错误传播.md) | 0.2 第三步（#10）：`Result<T, E>`、`ok/err`、`?` 传播、`unwrap_*`、运行时与两端实现 | 写可失败函数、或想改 result pass |
| [`已知缺陷与规避-v1.4.md`](已知缺陷与规避-v1.4.md) | K1~K17 与 0.1.15~0.1.19 补记：已修复的根因与修法、K1~K10 fixed 护栏（原剩余 15+2 项差分已于 0.1.19 收敛）、验收命令 | 遇到「两端不一致」或准备改编译器 |
| [`示例代码/`](示例代码/) | 可运行的小程序（hello / fib / loops / point / concurrent / parallel / stdlib 综合） | 想快速看某个特性的写法 |

## 与代码的对应关系

| 目录 | 内容 |
|---|---|
| `compiler/hi-rust/` | `hi` 的全部 Rust 源码（loader / lexer / parser / typeck / infer / borrowck / codegen） |
| `compiler/hic/` | `hic` 本体源码 `hic_llvm_v1.9.30_修复版.hi`（21,345 行 / 316 个 `def`，含 `normalize_tokens_fix`、`str_list_new_pass`、`bool_arr_mark_pass`、0.1.19 新增块级作用域 `tc_check_block_scope`、重写 `expand_rangefor` / `expand_nested_arrays` 与 `expand_str_lit_assign` 等） |
| `compiler/bytecode-chain/` | 早期字节码 VM 与自举验证（逻辑版本随编译器为 0.1.19；A == B md5 `75c23f0a…`，非现行 LLVM 编译路径） |
| `stdlib/` | **57 个标准库模块**（单一权威副本；0.1.16 增 `url`/`ini`/`deque`/`bisect`/`text`/`hmac`，0.1.17 增 `base32`/`fnmatch`/`fractions`/`calendar`/`difflib`/`primes`）+ `native_rt.ll` / `native_rt.decls`（原生运行时 IR） |
| `runtime/` | 原生运行时源码 `hi_rt.c`、生成脚本 `gen_rt.py`、WASM PAL `wasm_pal.c`、Web 闭包桥 `web_bridge.c`、JS 胶水 `web/`（`hi_runtime.js` / `run.js` / `index.html`）与 APP 壳 `app/hi_app_shell.js`、移动端宿主模板 `mobile/`；**Windows 兼容层 `win32_compat.c`、WinHTTP 版 curl `win32_curl.c`、跨平台垫片 `hi_shim.c`** |
| `bin/` | 只含**当前 0.1.19 版本**产物：Linux x86-64 ELF（`hi_v0.1.19` 纯静态 LLVM、`hic_v0.1.19` 启动器、`hic_v0.1.19_body` 本体、`histudio_v0.1.6`、`hiide_v1.5.0_hi/hic`、`hip_v2.4.1_hi/hic`）+ **Windows x64 PE64 0.1.18** `.exe`（`hi_v0.1.18.exe`、`hic_v0.1.18.exe`、`hic_v0.1.18_body.exe`、`histudio_v0.1.6.exe`、`hiide_v1.5.0_hi/hic.exe`、`hip_v2.2.0_hi/hic.exe`，待 Windows 环境重建为 0.1.19）+ Windows 兼容层 C 源副本；**不含历史归档**。Windows `.exe` 随包附带，重建步骤见 [`Windows适配说明.md`](../../Windows适配说明.md) §1。详见 [`../../bin/README.md`](../../bin/README.md) |
| `tools/hip/` | `hip` 2.4.1 包管理器（纯 Hi；`hip_v2.4.1.hi`，默认仓库 `https://hi.hitools.org/api/packages`） |
| `ide/histudio-rs/` | HiStudio GUI IDE（Rust / egui，0.1.6） |

## 阅读建议

- **只写业务代码**：读 [`../用户文档/Hi语言完整指南.md`](../用户文档/Hi语言完整指南.md)，本目录按需查。
- **写库 / 跨编译器代码**：先读《所有权与内存模型》，再读《架构与自举链》§7「已知差异」。
- **改编译器**：读《架构与自举链》全文，尤其是 pass 顺序与固定点复现；改完必须重跑 `python3 run_all.py`。

> 逐版本变更见仓库根 [`CHANGELOG.md`](../../CHANGELOG.md)，版本规则见 [`VERSION.md`](../../VERSION.md)。
