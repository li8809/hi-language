# Hi APP 壳（桌面参考实现）

`hi_app_shell.js`（Node，零依赖，桌面参考壳；Android/iOS 宿主模板见 `runtime/mobile/`）把 `hi app build` 产出的应用包作为「WebView 壳 + 原生桥」运行：
本地 HTTP 服务提供静态文件并注入 `window.__HI_APP__`，同步 shim 打到 `/__hi_native__/call`，
按 `manifest.json` 的 `permissions` 提供 store / clipboard / fs（`files/` 沙箱）/ notify 等能力。

```bash
# 构建 + 运行（双端均可）
HI_STDLIB=stdlib bin/hi_v0.1.13  app build examples/app_notes.hi -o dist_notes
bin/hi_v0.1.13  app run dist_notes --no-open        # 打印 HI_APP_URL=...
bin/hic_v7.2    app run examples/app_notes.hi --no-open

# 单独启动壳
node runtime/app/hi_app_shell.js <app_dir> [--port N] [--no-open] [--data-dir DIR]
```

`hi` / `hic` 的 `app run` 会把本脚本（编译期 `include_str!`）写到临时文件交给 `node`，
所以分发二进制时不需要随包携带本目录；直接调试或自建壳时可用本文件。

协议、方法表、数据目录布局与移动端 WebView 对接约定见
[`docs/技术文档/APP壳与原生桥.md`](../../docs/技术文档/APP壳与原生桥.md)。
