# Hi 桌面适配器

三大桌面框架的原生桥接层。前端统一契约见 `web/hi-webcore/host-contract.js`，
架构与分发说明见 [`docs/技术文档/桌面集成.md`](../docs/技术文档/桌面集成.md)。

## 状态（0.1.7 实测）

| 框架 | 宿主代码 | 端到端窗口 | 说明 |
| --- | --- | --- | --- |
| **Tauri 2** | `src-tauri/src/hi_host.rs` | ✅ **已跑通** | `cargo build` 成功；Xvfb 上启动窗口，点「运行」后 `hi` 编译执行并把 stdout 回显（见 `tauri/screenshot.png`） |
| **Electron** | `host.js` + `preload.js` | ⬜ 未起窗 | 宿主契约 8/8 通过（`node test_host.js`，真调 hi/hic）；沙箱 npm 禁拉远程包，Electron 运行时装不上，窗口未实机 |
| **Wails 3** | `hi_service.go` | ⬜ 未起窗 | 服务层 `go build` 通过；缺 `wails3` CLI 生成的骨架，接法见 `wails/README.md` |

> 三个框架调的都是**同一份 `bin/hi_v0.1.7`**，没有为桌面另做编译器分支。
> 所以「框架能不能用」只取决于宿主层，不取决于语言本身。

## 统一宿主契约

前端代码跨框架复用，切换框架不改业务代码：

```js
host.compile(source) -> { ok, artifact, diagnostics }
host.run(source)     -> { stdout, stderr, exitCode }
host.runFile(path)   -> { stdout, stderr, exitCode }
host.version()       -> { hi, hic, stdlib }
```

`host-contract.js` 自动探测运行环境：

| 环境 | 探测特征 | 调用通道 |
| --- | --- | --- |
| Electron | `window.host`（preload 注入） | `ipcRenderer.invoke` |
| Tauri 2 | `window.__TAURI_INTERNALS__.invoke` | 内部 IPC，**不需要 `@tauri-apps/api`** |
| Wails 3 | `window.go.main.HiService` | 生成的绑定 |
| 浏览器 | 以上都没有 | L1 JS 内核 |

## 二进制命名

仓库里的发布名是 `hi_v0.1.7`、`hic_v7.2`；打包时通常改名为 `hi`、`hic`。
三份适配器都按**候选列表**解析，两种命名都能命中：

```js
const HI_CANDIDATES  = ['hi', 'hi_v0.1.7'];
const HIC_CANDIDATES = ['hic', 'hic_v7.2'];
```

也可以用环境变量显式指定：`HI_BIN` / `HIC_BIN`。

## 各框架准备

**Tauri**（已完成，可复现）

```sh
cd adapters/tauri && sh prepare_bins.sh          # 生成 src-tauri/binaries/hi-<triple>
cd src-tauri && cargo run                         # dev 模式直接跑
```

Linux 需要 `libwebkit2gtk-4.1-dev`（`apt install libwebkit2gtk-4.1-dev`）。
`stdlib` 在 dev 模式回退到仓库根，打包时通过 `bundle.resources` 落到 `resource_dir/stdlib`。

**Electron**

```sh
cd adapters/electron && npm install && npm start  # 需先把 bin/、stdlib/ 放到 resources/
node test_host.js                                 # 不起窗，只验宿主契约
```

**Wails**：见 `wails/README.md`。

## 契约回归

```sh
cd adapters/electron && node test_host.js
```

覆盖：二进制解析、stdlib 定位、版本、run、stdlib 模块（base64）、语法错诊断、build 落产物、缺失文件不崩。
