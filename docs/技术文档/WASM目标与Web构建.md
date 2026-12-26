# WASM 目标与 Web 构建（`hi web`）

> 版本 **0.1.15**（复核；特性引入 0.1.12） · 0.2 第六步（#13 / compiler1.8）+ 第七步（#14 / compiler1.9）+ 第八步（#15 / compiler1.10） · `hi` 与 `hic` 双端同一套 PAL 与 JS 胶水
> 自动校验：`python3 tests/verify_wasm_0.1.9.py`（22/22）、`python3 tests/verify_web_0.1.10.py`（15/15）、`python3 tests/verify_app_0.1.11.py`（16/16）、`python3 run_all.py`（17/17）。
> 浏览器绑定层与组件框架（DOM / 事件 / 存储 / fetch / JS 互操作 / 信号 / 路由）见 [`Web绑定与组件框架.md`](Web绑定与组件框架.md)。

---

## 1. 一眼看懂

```bash
# 1) 一条命令编译 + 用 Node 运行（输出与 native 逐字一致）
HI_STDLIB=stdlib ./bin/hi_v0.1.19  web run examples/wasm_demo.hi
HI_STDLIB=stdlib ./bin/hic_v0.1.19   web run examples/wasm_demo.hi

# 2) 生成 Web 产物目录（app.wasm + JS 胶水 + 演示页）
HI_STDLIB=stdlib ./bin/hi_v0.1.19  web build examples/wasm_demo.hi -o dist
HI_STDLIB=stdlib ./bin/hic_v0.1.19   web build examples/wasm_demo.hi -o dist

# 3) Node 直接运行 / 浏览器打开
node dist/run.js
python3 -m http.server -d dist 8080     # 浏览器访问 http://localhost:8080/
```

产物目录固定四件：

| 文件 | 说明 |
|---|---|
| `app.wasm` | wasm32-unknown-unknown 二进制（无 OS、零系统依赖，纯计算示例约 10–15 KB） |
| `hi_runtime.js` | 浏览器 / Node 通用胶水：加载 wasm、桥接 `env.hi_wasm_write`、调用入口、错误提示 |
| `run.js` | Node 入口：`node run.js` 把输出写到 stdout |
| `index.html` | 白/灰简洁演示页，自动运行 `app.wasm` 并显示输出 |

---

## 2. 构建链路

```
.hi 源码 ──前端（词法/语法/类型/所有权）──▶ 目标无关 LLVM IR
                                              │
               clang --target=wasm32-unknown-unknown
               -O2 -mbulk-memory -fno-builtin -ffreestanding -nostdlib
               -Wl,--no-entry -Wl,--export=hi_main|main -Wl,--export-memory
               -Wl,--allow-undefined -Wl,-z,stack-size=1048576
                                              │
                     追加 runtime/wasm_pal.c（PAL 的 wasm 实现）
                                              ▼
                                          app.wasm
                                              +
                           hi_runtime.js / run.js / index.html
```

- **目标三元组**：`wasm32-unknown-unknown`（由 clang 链接期切换；Hi 的 IR 本身不含 triple）。
- **入口导出**：`hi` 的 IR 入口是 `hi_main`（C `main` 包装器另存），`hic` 的 IR 入口就是 `main`；
  JS 胶水兼容两者（`exp.hi_main || exp.main`，按函数元数决定是否补 `(0, 0)` 参数）。
- **导入函数**：只依赖 `env.hi_wasm_write(ptr, len)`（输出字节流）；`--allow-undefined` 让未实现的外部符号
  不阻塞链接，由运行时检查 `WebAssembly.Module.imports` 给出明确中文错误（见 §5）。
- **`hi` / `hic` 共用 PAL 与胶水**：0.1.9 的 `hic` 未改本体，`web` 子命令由 Rust 启动器
  （`compiler/hic-launcher`）实现，走与 `hic build` 相同的「后端出 IR → IR 加固 → 源码静态检查」流程，
  只是链接目标换成 wasm32。0.1.10 为 Web 绑定修复了 `hic` 本体 5 处并新增 `runtime/web_bridge.c`
  （闭包 dispatch 双端抹平），链接时自动附上并导出 `hi_web_*` 与源码全部顶层 `def`。

---

## 3. PAL：`runtime/wasm_pal.c`

Hi 的 IR 把长度/`size_t` 写成 `i64`，而 wasm32 的 C ABI `size_t` 是 32 位。PAL 用
`-fno-builtin -ffreestanding` 编译，按 Hi 的调用约定提供真正的 `i64` 签名：

| 类别 | 提供符号 | 说明 |
|---|---|---|
| 分配 | `malloc` / `free` / `calloc` / `realloc` | 32 MB 静态 arena + 16 字节块头（size + magic），bump 分配；`free` 只清 magic 不回收；`realloc` 复制旧长度；越界返回 NULL |
| 输出 | `printf` / `sprintf` / `snprintf` / `putchar` / `puts` | 自实现格式化：`%s %c %d/%i %u %x/%X %p %f %g %e`、`ll` 长度修饰、宽度/精度/`-`/`0`/`#`；输出统一走 `hi_wasm_write` |
| 字符串 | `strlen` / `strcmp` / `strstr` / `memcpy` / `memset` / `memmove` / `strtoll` | 与 Hi IR 中的签名一致（长度 `i64`） |
| 数学 | `sqrt` / `fabs` / `floor` / `ceil` / `round` / `trunc` / `sin` / `cos` / `tan` / `exp` / `log` / `log2` / `log10` / `pow` | `sqrt` 用 wasm 指令；三角/指数用展开式近似（演示够用，非 libm 精度） |
| 退出 | `exit` / `abort` | `__builtin_trap()` |

**两个必须踩过的坑**

1. **dict 墓碑哨兵宽度**：`runtime/hi_rt.c` 原先用 `(char *)(intptr_t)-1` 作墓碑。64 位下
   `ptrtoint ptr → i64` 得 `-1`；wasm32 下指针只有 32 位，零扩展后得到 `4294967295`，
   与 `i64 -1` 比较失败 → `hi_dict_free` 误把 `0xFFFFFFFF` 当有效键 `free()` 触发越界。
   0.1.9 把哨兵改为 **`(void *)1`**（malloc 返回 16 字节对齐，1 永远不是合法指针），
   并重新生成 `stdlib/native_rt.ll`。该修复对 64 位行为无影响，只是内部哨兵值变化。
2. **`llvm.memcpy` 降级签名**：`native_rt.ll` 中的 `llvm.memcpy.p0.p0.i64` 在 wasm32 下
   默认降级为调用 `memcpy(i32,i32,i32)`，与 Hi IR 直接调用的 `memcpy(ptr,ptr,i64)` 签名冲突
   （wasm-ld 报 signature mismatch）。链接时启用 `-mbulk-memory`，让 intrinsic 直接降级为
   wasm `memory.copy` 指令，既消除冲突又更快。

---

## 4. JS 胶水（`runtime/web/`）

`hi_runtime.js`（UMD，浏览器挂 `window.HiWeb`，Node 走 `module.exports`）：

```js
// 浏览器
HiWeb.run("app.wasm", { onWrite: function (s) { out.textContent += s; } });

// Node
const HiWeb = require("./hi_runtime.js");
HiWeb.run(new Uint8Array(fs.readFileSync("app.wasm")),
          { onWrite: s => process.stdout.write(s) });
```

流程：读取字节 → `WebAssembly.compile` → 检查 imports（只允许 `env.hi_wasm_write`，
其余给出「WASM 目标不支持该特性（需要原生能力 xxx）」）→ 实例化 →
`exp.hi_main || exp.main`，两参时传 `(0, 0)` → 返回 `{instance, exports}`。
输出用 `TextDecoder("utf-8")` 解码（无 TextDecoder 时有纯 JS 回退）。

`run.js` 是 Node 端入口，直接 `require("./hi_runtime.js")` 并读同目录 `app.wasm`；
`index.html` 是白/灰简洁演示页（仅引用 `hi_runtime.js` 与 `app.wasm`，无外部资源）。

---

## 5. 支持范围与限制

**支持**：算术 / 递归 / 循环 / 分支、`int` `float` `bool` `str` `[int]` `[str]`、列表、
struct（含嵌套、整体复制）、闭包与间接调用、`Result<T, E>` / `?`、`dict` / `strbuf` 原生类型
（`stdlib/native_rt.ll` 整份可运行）、标准库中不依赖 OS 的纯函数（如 `math` / `sort` / `bits` / `utf8` 等）。

**不支持**（引用到时 JS 胶水报明确中文错误，退出码 1）：

- 文件 IO（`read_file` / `write_file` / `fopen` 等）、`system()`
- 网络（`net_*`、`net_get` / `net_post`、`stdlib/http.hi` 的服务端）
- 线程（`spawn` / `join` / pthread）、时钟/随机（`clock.hi`）
- 动态链接 / 外部库（`extern` 自定义符号）

**其他限制**：

- arena 只分配不回收（`free` 空操作），长生命周期循环需注意 32 MB 上限；
- 数学函数为近似实现（`sin/cos` 展开 12 项、`log/exp` 归约 + 级数），非严格 libm 精度；
- 生成的 wasm 不含调试信息；体积预算：纯计算示例约 10–15 KB（验证脚本上限 200 KB）。

---

## 6. 验证

`tests/verify_wasm_0.1.9.py`（`run_all.py` 第 12 组「WASM」）共 **22 项**；
Web 绑定与组件另由 `tests/verify_web_0.1.10.py`（第 13 组「Web」）**15 项**覆盖；
APP 壳与原生桥（`hi/hic app build/run`、`stdlib/app.hi`、`runtime/app/hi_app_shell.js`）
由 `tests/verify_app_0.1.11.py`（第 14 组「App」）**16 项**覆盖，详见 [`APP壳与原生桥.md`](APP壳与原生桥.md)：

| 用例 | 覆盖 |
|---|---|
| `w01_arith` | 递归 fib、float/bool 打印、整除/取模/负数 |
| `w02_strings` | 拼接、长度、比较、`i2s`、循环拼串 |
| `w03_arrays` | 列表字面量、遍历、最大值/求和、下标写 |
| `w04_closure` | 闭包捕获 + 一等函数间接调用 |
| `w05_result` | `Result<T, E>` + `?` 传播（含错误短路径） |
| `w06_dict_strbuf` | dict 增改删查/长度/墓碑回收 + strbuf 增长 |

每个用例分别在 `hi` 与 `hic` 下：

1. 先 native `run` 得到基线（并确认双端逐字一致）；
2. `web build` 到独立目录 → 检查四件产物齐全、`app.wasm` 魔数、胶水内容；
3. `node run.js` 输出必须与 native **逐字一致**；
4. 检查双端 `hi_runtime.js` / `run.js` / `index.html` 逐字相同、wasm < 200 KB；
5. 另测 `web run` 端到端与「`net_listen` 不支持」提示。

示例：`examples/wasm_demo.hi`（斐波那契 + 素数 + 列表 + dict + strbuf，native 与 wasm 输出一致）。
