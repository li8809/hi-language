# APP 壳（WebView）与原生桥

> 版本 **0.1.15**（复核；特性引入 0.1.12） · 0.2 第八步（#15 / compiler1.10） · `hi` 与 `hic` 双端同构
> 自动校验：`python3 tests/verify_app_0.1.11.py`（16/16）、`python3 run_all.py`（17/17，Windows x64 实测）。
> 前一步（浏览器绑定层与组件框架）见 [`Web绑定与组件框架.md`](Web绑定与组件框架.md)。

## 一、分层与数据流

```
┌──────────────────────────── Hi 应用（wasm） ────────────────────────────┐
│  use "app"  →  app_store_set("note", "hi") / app_file_write(...) / ...   │
│                ↓ extern "hi_web_native_call" (runtime/web_bridge.c 之外  │
│                  由 JS 导入 env.hi_web_native_call 提供)                 │
│           stdlib/app.hi  ≈  hi_web_native_call / native_error / has_shell│
└───────────────────────────────┬─────────────────────────────────────────┘
                                │（同步调用，返回字符串）
                     runtime/web/hi_runtime.js
                     env.hi_web_native_call(name, arg)
                                │
                     window.__HI_APP__.call(name, arg)   ← 壳注入的 shim
                                │
┌───────────────────────────────▼─────────────────────────────────────────┐
│  APP 壳（参考实现 runtime/app/hi_app_shell.js，Node 零依赖）              │
│   • 本地 HTTP 服务 127.0.0.1:<port>：静态文件 + /__hi_shell__.js（shim）  │
│     + POST /__hi_native__/call（同步 XHR 端点）                          │
│   • 权限检查（manifest.json → permissions）                              │
│   • 原生能力：app.info / store / clipboard / fs（files/ 沙箱）/ notify    │
│   • 落盘：store.json、clipboard.txt、notifications.log、files/            │
│   • 可选：chromium --app=<url> 打开无地址栏窗口                           │
└─────────────────────────────────────────────────────────────────────────┘
```

- **同步语义**：原生调用在 Hi 侧是普通函数调用（`-> str` / `-> int`），不引入
  回调或 Promise；浏览器端壳用同步 `XMLHttpRequest` 打到本地壳的端点（同源 127.0.0.1）。
- **双端一致**：`app.hi` 只声明 `extern "hi_web_*"`，`hi` 与 `hic` 编译同样的 wasm；
  `runtime/web_bridge.c` 的闭包 dispatch 已在 #14 解决，本轮无需改动 `hic` 本体，
  **自举固定点沿用 0.1.10**（`build/bootstrap_v0.1.10/`，IR md5 `362152064b285733ad0404f900b4ed70`）。
- **无壳降级**：`web build` 的产物在普通浏览器直接打开时没有 `window.__HI_APP__`，
  `app_has_shell()` 返回 `0`、`app_platform()` 返回 `"web"`，其它调用安全返回 `""` / `0`
  并把原因写入 `app_last_error()`（`"当前环境没有 APP 壳（原生桥不可用）"`）。

## 二、APP 包格式（`hi app build` / `hic app build` 产物）

```
<out_dir>/
  manifest.json      应用元数据 + 权限清单
  index.html         页面入口（源文件旁有同名 .html 时作为模板，否则内置默认页）
  app.wasm           编译产物（wasm32-unknown-unknown + PAL + web_bridge.c）
  hi_runtime.js      Web 运行时（含 hi_web_native_* 绑定）
  run.js             Node 直接运行入口（web run 用，壳不依赖）
```

`manifest.json`（`--name/--version/--id/--permissions` 可覆盖；`id` 默认取源文件 stem）：

```json
{
  "id": "app_notes",
  "name": "Hi Notes",
  "version": "1.2.3",
  "entry": "index.html",
  "wasm": "app.wasm",
  "runtime": "hi_runtime.js",
  "shell": "webview",
  "permissions": ["app", "store", "clipboard", "fs", "notify"]
}
```

| 字段 | 说明 |
|---|---|
| `id` | 应用标识，也是数据目录 `~/.hi-app-data/<id>/` 的默认子目录名 |
| `name` / `version` | 应用名与版本，`app_info()` 原样返回 |
| `entry` | 入口页（壳在请求该页时注入 `/__hi_shell__.js`） |
| `wasm` / `runtime` | 产物文件名（约定 `app.wasm` / `hi_runtime.js`） |
| `shell` | 壳类型标记（`webview`） |
| `permissions` | 已授予的原生权限子集；缺省为全部五项；`--permissions app` 即仅给应用信息 |

## 三、原生桥协议

### 3.1 壳注入的 `window.__HI_APP__`

```js
window.__HI_APP__ = {
  shell: "node-http",
  platform: "desktop",
  call: function (name, arg) {
    // 同步；返回 { ok: true, value: "..." } 或 { ok: false, error: "..." }
  }
};
```

### 3.2 运行时绑定（`runtime/web/hi_runtime.js`）

| 导入符号 | 行为 |
|---|---|
| `hi_web_has_shell() -> i32` | 存在 `options.native` / `window.__HI_APP__`（可调用 `call`）时返回 1，否则 0 |
| `hi_web_native_call(namePtr, argPtr) -> ptr` | 调 `host.call(name, arg)`；成功把 `value` 写入 wasm 堆返回指针；`{ok:false}` 或抛异常时返回 0 并记录错误 |
| `hi_web_native_error() -> ptr` | 返回上一次原生调用的错误消息（成功时为空串） |

宿主也可通过 `HiWeb.run(wasm, { native: { call } })` 注入（Node 单测用）。

### 3.3 错误语义（`stdlib/app.hi`）

- `app_call(name, arg)`：成功返回结果字符串；失败返回 `""`，原因在 `app_last_error()`。
- 高层封装：失败返回安全默认值（`""` 或 `0`）；需要区分「空值」与「失败」时读 `app_last_error()`。
  - 例：`app_store_get("missing")` 返回 `""` 且 `app_last_error()` 为 `""`（合法空值）；
    `app_file_read("notes/x.txt")` 文件不存在时返回 `""` 且 `app_last_error()` 为 `"文件不存在: notes/x.txt"`。

## 四、`stdlib/app.hi` API 清单

| 分类 | 函数 | 说明 |
|---|---|---|
| 通用 | `app_has_shell() -> int` | 是否有 APP 壳（1/0） |
| | `app_call(name, arg) -> str` | 原始调用（见 §五方法表） |
| | `app_last_error() -> str` | 最近一次失败原因 |
| | `app_ok(name, arg) -> int` | 调用成功（返回非空）则 1，否则 0 |
| 信息 | `app_platform() -> str` | `desktop`（壳）/ `web`（无壳）；移动壳可返回 `android` / `ios` |
| | `app_shell() -> str` | 壳标识：`node-http` / `none`（无壳时） |
| | `app_info() -> str` | `key=value` 多行：`name / id / version / platform / shell / permissions` |
| | `app_has_permission(perm) -> int` | 是否拥有 `app` / `store` / `clipboard` / `fs` / `notify` 权限 |
| 存储 | `app_store_get(key) -> str` / `app_store_set(key, val) -> int` / `app_store_remove(key) -> int` / `app_store_clear() -> int` | 持久键值（落盘 `store.json`），需 `store` 权限 |
| 剪贴板 | `app_clipboard_get() -> str` / `app_clipboard_set(s) -> int` | 需 `clipboard` 权限 |
| 沙箱文件 | `app_file_read(path) -> str` / `app_file_write(path, content) -> int` / `app_file_exists(path) -> int` / `app_file_list(dir) -> str` / `app_file_remove(path) -> int` | 相对 `files/` 沙箱；拒绝绝对路径与 `..`；需 `fs` 权限；列表换行分隔（目录带 `/`） |
| 通知/日志 | `app_notify(title, body) -> int` / `app_log(msg) -> int` | `notify` 写 `notifications.log` 并打印；`app_log` 不要求权限 |

> 模块独立（不 `use` 其它库），可与 `dom` / `ui` 同时使用；仅 WASM 目标可用。

## 五、壳的原生方法表（`runtime/app/hi_app_shell.js`）

| 方法 | 参数 | 成功返回值 | 权限 | 落盘 / 副作用 |
|---|---|---|---|---|
| `app.info` | — | 多行 `key=value` | — | — |
| `app.platform` | — | `desktop` | — | — |
| `app.shell` | — | `node-http` | — | — |
| `app.permission` | 权限名 | `"1"` / `"0"` | — | — |
| `app.log` | 文本 | `"1"` | — | stdout `[app] ...` |
| `store.get` | key | 值（缺失为 `""`） | `store` | — |
| `store.set` | `key\nvalue` | `"1"` | `store` | `store.json` |
| `store.remove` / `store.clear` | key / — | `"1"` | `store` | `store.json` |
| `clipboard.get` / `clipboard.set` | — / 文本 | 文本 / `"1"` | `clipboard` | `clipboard.txt` |
| `fs.read` | 相对路径 | 文件内容 | `fs` | 读 `files/` |
| `fs.write` | `path\ncontent` | `"1"` | `fs` | 写 `files/<path>`（自动建父目录） |
| `fs.exists` | 路径 | `"1"` / `"0"` | `fs` | — |
| `fs.list` | 目录（`""`/`.` 为根） | 换行分隔，目录名加 `/` | `fs` | — |
| `fs.remove` | 路径 | `"1"` | `fs` | 删除文件/子目录（不允许删根） |
| `notify` | `title\nbody` | `"1"` | `notify` | 追加 `notifications.log`，stdout `[notify] ...` |
| 未知方法 | — | `{ok:false}` | — | 错误 `未知原生方法: <name>` |
| 权限不足 | — | `{ok:false}` | — | 错误 `权限不足: 需要 <perm> 权限` |

**数据目录**（默认 `~/.hi-app-data/<id>/`，可用 `--data-dir` 或 `HI_APP_DATA` 覆盖）：

```
<data_dir>/
  store.json           键值存储
  clipboard.txt        剪贴板文本
  notifications.log    通知记录（ISO 时间 \t title \t body）
  files/               沙箱文件根（fs.* 只能访问这里）
  chrome-profile/      --open 启动的 Chromium 用户目录（隔离）
```

**命令行**：

```bash
node runtime/app/hi_app_shell.js <app_dir> [--port N] [--no-open] [--data-dir DIR]
```

启动后在 stdout 打印 `HI_APP_URL=http://127.0.0.1:<port>/`（`--port 0` 为随机端口），
有图形会话且未加 `--no-open` / `HI_NO_OPEN=1` 时尝试用 `CHROME` 或 PATH 中的
`chromium` / `chromium-browser` / `google-chrome` 以 `--app=<url>` 打开窗口（失败仅提示 URL）。

**HTTP 端点**：

| 方法与路径 | 说明 |
|---|---|
| `GET /`、`GET /index.html`（或 manifest.entry） | 入口页，在 `</head>` 前注入 `<script src="/__hi_shell__.js"></script>` |
| `GET /__hi_shell__.js` | 定义 `window.__HI_APP__` 的同步 shim（XHR POST 到 `/__hi_native__/call`） |
| `POST /__hi_native__/call` | 请求 `{name, arg}`，响应 `{ok, value}` / `{ok, error}`（HTTP 200） |
| `GET /<其它文件>` | 包内静态文件（`app.wasm`、`hi_runtime.js` 等），限定在 app 目录内 |

## 六、命令行（双端同构）

```bash
# 构建 APP 包（默认输出 dist_app；-o 覆盖；--name/--version/--id/--permissions 可选）
HI_STDLIB=stdlib ./bin/hi_v0.1.15  app build examples/app_notes.hi -o dist_notes --name "Hi Notes" --version 1.2.3
./bin/hic_v0.1.15                     app build examples/app_notes.hi -o dist_notes_hic --name "Hi Notes" --version 1.2.3

# 运行：传源文件（临时构建）或已构建的 APP 目录；--no-open 不开窗；--port / --data-dir 透传壳
./bin/hi_v0.1.15  app run examples/app_notes.hi --no-open --data-dir /tmp/notes_data
./bin/hic_v0.1.15    app run dist_notes_hic --no-open --data-dir /tmp/notes_data_hic
```

- `app build`：调用与 `web build` 相同的 WASM 流程（`build_wasm_file` / `run_web_inner`），再写 `manifest.json`。
- `app run`：已在目录中且含 `manifest.json` 则直接启动壳；否则构建到临时目录再启动。
  壳脚本内嵌在编译器中（`include_str!("runtime/app/hi_app_shell.js")`），运行只需要 `node`。
- 退出方式：Ctrl+C 或 SIGTERM（壳收到后关闭 HTTP 服务退出）。

## 七、移动端 WebView 对接约定（0.1.12 / #16 已落地：`app build --target android|ios`）

壳与 Hi 代码之间的契约只有一条：**注入一个同步的 `window.__HI_APP__`**。

| 平台 | 注入方式 | 同步返回 | 说明 |
|---|---|---|---|
| 桌面参考壳（本轮） | 注入 `/__hi_shell__.js`（同源同步 XHR → Node 壳） | ✅ | 已实测 |
| Android WebView | `webView.addJavascriptInterface(obj, "hiNative")`；在 `onPageStarted`/`loadUrl("javascript:...")` 注入 `window.__HI_APP__ = { shell:"android", platform:"android", call:(n,a)=>JSON.parse(hiNative.call(n,a)) }` | ✅ `@JavascriptInterface` 方法天然同步 | 原生侧按 §五 方法表 + manifest 权限实现即可 |
| iOS WKWebView | `WKUserScript` 注入 `window.__HI_APP__`，通过 `webkit.messageHandlers.hi.call(n, a)` | ⚠️ messageHandler 为异步 | 需在原生侧预取或改用同步桥（如本地 HTTP 端点，与桌面壳同法）；接口形状不变 |
| 其它（Electron/Tauri WebView） | preload / 初始化脚本注入 | ✅（IPC 同步或本地 HTTP） | 复用 §五 方法表 |

因此 `stdlib/app.hi` 与业务代码**不随平台改动**。0.1.12（#16）已按上述约定生成 Android / iOS 宿主工程与同步桥（`hi_app_bridge.js` + `runtime/mobile/`），详见 [`交叉编译与移动端打包.md`](交叉编译与移动端打包.md)。

## 八、示例与验证

**示例**：`examples/app_notes.hi` + `examples/app_notes.html`（便签应用）

- `app_info()` / `app_shell()` / `app_platform()` 展示应用与环境信息；
- 「保存到 store」「导出文件」「读取文件」「复制到剪贴板」「发通知」「清空」六个操作，
  结果由信号 `status` 驱动 `ui_mount` 重渲染状态行；
- 启动时用 `app_store_get("note")` 回填输入框，刷新/重启壳后内容仍在；
- 无壳（`web build` 静态页）时显示 `web（无 APP 壳）`，操作显示失败原因。

**测试**：`tests/verify_app_0.1.11.py`（`run_all.py` 第 14 组「App」），**16/16**：

| 项 | 内容 | 结果 |
|---|---|---|
| `build/{hi,hic}/artifacts` | manifest 字段 / 模板 / wasm 魔数 / 体积（hi 16,207 B、hic 15,777 B） | ✅ ✅ |
| `probe/{hi,hic}/native` | `tests/fixtures/app_probe.hi` 全部原生方法 + 错误路径 + 导出函数 `bridge_ping` | ✅ ✅ |
| `probe/hi-hic-identical` | 双端探针日志逐项相同 | ✅ |
| `shell/disk-files` | store.json / files/a/b.txt / clipboard.txt / notifications.log 实际落盘，路径穿越未越界 | ✅ |
| `limited/{hi,hic}` | `--permissions app`：store/clipboard/fs/notify 全部拒绝且不落盘 | ✅ ✅ |
| `noshell/{hi,hic}` | `web build` 静态页：`platform=web`、`has_shell=0`、错误提示「没有 APP 壳」 | ✅ ✅ |
| `notes/{hi,hic}` + `notes/hi-hic-identical` | `examples/app_notes.hi` 端到端（保存/导出/读取/复制/通知/刷新/清空） | ✅ ✅ ✅ |
| `shell/restart-persist` | 关闭并重启壳（同一 data-dir），输入框初值来自 `store.json` | ✅ |
| `app-run/hi-source` | `hi app run examples/app_notes.hi --no-open`：入口注入 shim、端点 `app.info` 可用 | ✅ |
| `app-run/hic-dir` | `hic app run <已构建目录> --no-open`：同上（name=Hi Notes） | ✅ |

示例 `examples/app_notes.hi` 构建体积：hi 19,942 B / hic 20,508 B（wasm）。

## 九、限制与约束

- 桌面参考壳是**桌面/开发期**实现（Node HTTP + 系统 Chromium）；Android/iOS 宿主工程由 0.1.12（#16）`app build --target android|ios` 生成，构建 APK/IPA 需要本机 Android SDK / Xcode。
- 同步 XHR 在 Chromium 中会打印一次弃用警告（console.warning），不影响功能；壳的端点同源 127.0.0.1。
- 壳不提供系统级文件访问以外的能力（无相机/定位/网络代理）；新增能力按 §五 方法表扩展并在
  `stdlib/app.hi` 加封装即可。
- 权限只能收窄（`--permissions`），不能在包内提权；每次调用都校验。
- 数据目录未加密（明文 JSON / 文本），仅用于本地开发与小工具。
- `app_file_*` 的路径分隔符统一用 `/`（壳会转换 `\`）；空路径、绝对路径、`..` 段一律拒绝。
