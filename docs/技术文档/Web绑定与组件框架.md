# Web 绑定层与组件框架（0.2 第七步 #14 / 0.1.10）

> 版本 **0.1.15**（复核；特性引入 0.1.12 / compiler1.9）。在 0.1.9 的 WASM 目标（`hi/hic web build/run`）之上，
> 为浏览器提供**零依赖 DOM 绑定层**（`stdlib/dom.hi` + `runtime/web/hi_runtime.js` + `runtime/web_bridge.c`）
> 与**极简响应式组件框架**（`stdlib/ui.hi`），覆盖 DOM 查询/属性/样式/事件/classList、
> fetch、localStorage/sessionStorage、JS 互操作（双向）、信号驱动的组件重渲染、hash 路由与模板拼装。

## 一、结构总览

```
Hi 源码 (use "dom" / use "ui")
        │
        ▼
app.wasm  ── 导出 hi_main/main、hi_web_alloc/free、hi_web_dispatch_i64 / hi_web_dispatch_str、所有顶层 def
        │
        ▼  导入 env.hi_wasm_write、env.hi_web_*
hi_runtime.js（浏览器与 Node 通用）
  ├─ elements[] + WeakMap     ：元素句柄（int，0 表示不存在）
  ├─ signals[] / components[] ：信号与组件实例
  ├─ responses[]              ：fetch 响应句柄
  ├─ listeners[]              ：事件/路由/定时器登记表
  └─ 闭包回到 Hi：dispatchI64 / dispatchStr
        │
        ▼
web_bridge.c（编译期与 IR 一起链接进 wasm）
  ├─ hi_web_alloc / hi_web_free
  └─ hi_web_dispatch_i64 / hi_web_dispatch_str
        │   双端闭包 ABI 差异在这里抹平：
        │   • hi ：闭包是指向 {fnptr, env} 的指针，直接调用 fnptr(env, arg)
        │   • hic：闭包是 {id, env} 句柄，经弱符号 __hi_call1(id, arg) 分派
        │          （未定义时解析为 0，不引入额外 WASM 导入）
```

构建命令（与 0.1.9 相同，新增绑定后**链接期自动带上 `web_bridge.c` 并导出全部顶层 def**）：

```bash
HI_STDLIB=stdlib ./bin/hi_v0.1.19 web build app.hi -o dist
./bin/hic_v0.1.19 web build app.hi -o dist_hic
node dist/run.js                 # 纯计算/无 DOM 也可在 Node 跑
# 将 dist/ 交给任意静态服务器，在浏览器打开 index.html
```

产物目录仍为四件：`app.wasm`、`hi_runtime.js`、`run.js`、`index.html`。
若 `app.hi` 同目录存在 `app.html`，构建时把它复制为 `index.html`（自定义页面模板）；
否则使用内嵌白/灰默认页。

## 二、`stdlib/dom.hi` API

元素用 `int` 句柄表示（`0` 表示不存在）；`str` 为 UTF-8 字符串。

### 1. 查询与创建

| 函数 | 说明 |
|---|---|
| `dom_query(sel) -> int` | `querySelector` |
| `dom_count(sel) -> int` | `querySelectorAll(...).length` |
| `dom_nth(sel, idx) -> int` | 第 idx 个匹配元素（0 起） |
| `dom_by_id(id) -> int` | `getElementById` |
| `dom_body() -> int` | `<body>` 句柄 |
| `dom_create(tag) -> int` | 创建（未挂载）元素 |

### 2. 内容 / 属性 / 表单 / 样式 / class

| 函数 | 说明 |
|---|---|
| `dom_text(el)` / `dom_set_text(el, s)` | `textContent` 读写 |
| `dom_html(el)` / `dom_set_html(el, s)` | `innerHTML` 读写 |
| `dom_attr(el, n)` / `dom_set_attr(el, n, v)` / `dom_remove_attr(el, n)` | 属性 |
| `dom_value(el)` / `dom_set_value(el, v)` | 表单值 |
| `dom_checked(el)->int` / `dom_set_checked(el, on)` | 复选框状态 |
| `dom_style(el, prop, val)` / `dom_style_get(el, prop)` | 行内样式 |
| `dom_add_class` / `dom_remove_class` / `dom_toggle_class -> int` / `dom_has_class -> int` / `dom_set_class` | classList |

### 3. 节点操作

`dom_append(parent, child) -> int`、`dom_prepend`、`dom_remove(el)`、`dom_clear(el)`、
`dom_parent(el) -> int`、`dom_focus(el)`。

### 4. 事件

| 函数 | 说明 |
|---|---|
| `dom_on(el, ev, cb) -> int` | 直接监听；回调 `fn(int) -> void`，参数是事件目标元素句柄 |
| `dom_off(el, listener_id)` | 移除监听 |
| `dom_on_delegate(root, sel, ev, cb) -> int` | 根节点事件委托；命中 `sel` 时以匹配元素句柄回调，`submit` 自动 `preventDefault` |
| `dom_on_click(el, cb)` | `dom_on` 的 click 简写 |

> 直接挂在元素上的监听会在该元素被 `innerHTML` 替换后失效；列表/按钮等会被重绘的内容请用
> `dom_on_delegate` / `ui_on`。

### 5. 存储、fetch、JS 互操作、定时器、路由

- 存储：`dom_storage_get/set/remove/clear`、`dom_session_get/set/remove/clear`
- fetch：`dom_fetch(url, method, body, cb) -> int`（响应句柄），`dom_fetch_get/post`，
  `dom_fetch_status(resp) -> int`、`dom_fetch_text(resp) -> str`、`dom_fetch_error(resp) -> str`、
  `dom_fetch_header(resp, name) -> str`；成功或失败后在微任务/事件循环中以响应句柄回调 `cb`
- JS 互操作：`dom_js_call(name, arg) -> str`（支持点分路径如 `Math.sqrt`，一律按字符串传参/返回）、
  `dom_js_call0(name)`、`dom_js_eval(code)`、`dom_log(s)`
- 定时器：`dom_timeout(ms, cb) -> int`、`dom_clear_timeout(id)`
- 路由（hash）：`dom_route_get() -> str`（默认 `"/"`）、`dom_route_navigate(path)`、
  `dom_route_on(cb) -> int`、`dom_route_off(id)`

## 三、`stdlib/ui.hi` API

`ui.hi` 是**独立模块**（自带所需 extern 声明，不 `use "dom"`）：`hic` 的 `use` 展开不跨模块去重，
保持独立可避免用户同时 `use "dom"` 时重复定义函数。

### 1. 信号与组件

| 函数 | 说明 |
|---|---|
| `ui_signal(v: str) -> int` | 创建值为 `v` 的信号 |
| `ui_get(sig) -> str` / `ui_set(sig, v)` | 读 / 写信号；值未变化不触发更新 |
| `ui_watch(sig, cb) -> int` | 渲染之外订阅，回调 `fn(int) -> void`，参数为信号句柄 |
| `ui_mount(sel, view) -> int` | 挂载组件到选择器；`view: fn(int) -> str` 返回 HTML，立即渲染一次 |
| `ui_mount_el(el, view)` | 挂载到元素句柄 |
| `ui_refresh(comp)` / `ui_unmount(comp)` | 手动重绘 / 卸载 |

**响应式模型**：组件渲染期间调用 `ui_get` 会自动把当前组件登记为该信号的依赖；
`ui_set` 改变值后，所有依赖组件在**微任务**里重渲染（重置依赖 → 重新调用 `view` → 用返回值替换
挂载点 `innerHTML`）。整块替换保证视图是状态的纯函数；配合根节点事件委托，重绘后事件仍然有效。

### 2. 事件委托与路由

- `ui_on(root_sel, selector, ev, cb) -> int`：根节点常驻委托
- `ui_route() -> str`、`ui_navigate(path)`、`ui_on_route(cb) -> int`、`ui_route_off(id)`

### 3. 模板工具

- `ui_esc(s)`：转义 `& < > " '`
- `ui_attr(name, val)`：输出 ` name="escaped"`
- `ui_h(tag, attrs, body)`、`ui_hc(tag, cls, body)`、`ui_text(tag, text)`

## 四、JS ↔ Hi 导入导出约定

**WASM 导入白名单**：`hi_runtime.js` 只放行 `hi_wasm_write` 与 `hi_web_*`，其它原生能力
（文件/网络/线程）在实例化前抛出中文错误提示。

**导出**：`web build` 解析源码里的顶层 `def` / `async def` 行，链接时逐个 `-Wl,--export=<name>`
（跳过 `main`、去重），JS 侧通过 `WebAssembly.instantiate` 结果调用：

```js
HiWeb.run("app.wasm", {}).then(function (r) {
  const sum = r.exports.add(2n, 3n);            // i64 参数/返回值用 BigInt
  const p = r.allocString("q");                 // JS 字符串写入 wasm 堆
  const s = r.readString(r.exports.tag(p));     // str 返回值（指针）读出 UTF-8
  // 另提供 r.instance / r.exports.memory
});
```

`hi_web_alloc(n)` / `hi_web_free(p)` 以 i64/malloc 签名返回 32 位线性内存指针；
JS 写入 NUL 结尾 UTF-8 字符串后，Hi 侧直接当作 `str` 使用。

**闭包回调**：JS 侧只持有 32 位闭包句柄，通过 `hi_web_dispatch_i64(clo, arg)` /
`hi_web_dispatch_str(clo, arg)` 回到 Hi；`web_bridge.c` 用编译期宏 `HI_COMPILER_HIC`
区分两端闭包表示（见 §一 图）。

## 五、`hic` 本体在 0.1.10 的五处修复

绑定层把闭包作为参数/返回值跨模块传递，暴露出 `hic` 源码级 pass 与 codegen 的若干缺陷，
本轮一并修复（`compiler/hic/hic_llvm_v1.9.30_修复版.hi`，仍 246 个 `def`）：

1. **`expand_nested_calls` 跳过 `extern ` / `use ` 行**：此前会拍平
   `extern "hi_web_*" f(cb: fn(int) -> void)` 中的 `fn(...)` 类型标注，typecheck 报 E10 未定义函数 `fn`。
2. **typecheck 变量名收集对 `x: T = ...` 取冒号前标识符**：修复 lambda 形参带类型标注时
   `print(x)` 被误报 E2 未定义变量。
3. **多参调用实参指针化**：形参类型表记为 `ptr`（函数值/闭包）而实参 i64 句柄时，
   补 `inttoptr i64 %v to ptr`，修复向 `extern` 传闭包时的 `bitcast_invalid`/unreachable 陷阱。
4. **函数结束补发块合并标签前补 `br`（RETFIX2）**：当函数/lambda 以无 `else` 的 `if` 结尾且
   最后一条指令是普通 `call` 时，`LmN:` 前缺 terminator，LLVM 报
   `expected instruction opcode`。
5. **局部变量/形参优先于同名顶层函数（SHADOWFIX）**：`hc_rw_expr` 把与顶层 `def` 同名的
   普通实参（如 `dom_create(tag: str)` 的 `tag`，用户恰好定义了 `def tag`）误替换为
   `__hi_clo_new_fn_tag(0)` 闭包字面量；修复为先查局部变量表，命中则按变量处理。

### `hic` 使用约束（写 Web 代码时注意）

- `hic` 的 `use` 展开不跨模块去重：`ui.hi` 做成独立模块；用户代码若同时 `use "dom"` 和 `use "ui"` 正常。
- 暂不支持直接把**字面 lambda** 作为实参传给某些函数（如 `dom_fetch_get(url, fn(...) ...)` 报 E5）；
  先把 lambda 赋给变量再传（`onfetch = fn(...)` 后 `dom_fetch_get(url, onfetch)`）。
- 闭包形参在 `hic` 中不能带类型标注直接调用；标准库已用无条件包装
  `w = fn(x: int) -> void: __cb(x)` 规避。
- 标准库中函数值形参统一命名为 `__cb` / `__vf`，避免与用户顶层函数同名。

## 六、示例与验证

- 示例：`examples/web_todo.hi` + `examples/web_todo.html` —— 极简 Todo：
  信号列表、事件委托增/删/切换、`#/all` `#/active` `#/done` hash 路由过滤、
  `localStorage` 持久化、`ui_esc` 防注入。
- 专项测试：`tests/verify_web_0.1.10.py`（**15/15**，双端）：
  - 纯导出函数在 Node 中经 `allocString/readString` 验证 `add(2n,3n) == 5n`、`tag("q") == "[q]"`；
  - 无头 Chromium 加载 `tests/fixtures/web_app.hi`（配 `web_app.html`）：DOM 全 API、
    事件监听与委托（重绘后仍生效）、信号订阅、存储、fetch、JS 互操作、模板、hash 路由、定时器、
    浏览器内调用导出函数；
  - `examples/web_todo.hi` 端到端交互与刷新后持久化；
  - `hi` 与 `hic` 产物行为逐项一致，wasm 体积预算 < 200 KB（实测综合页约 20–25 KB）。
- 构建数据：本体 `17155` 行 / `246` 个 `def`，与 0.1.9 相比新增 5 处修复；
  自举固定点见 `VERSION.md` / `build/bootstrap_v0.1.10/`。
