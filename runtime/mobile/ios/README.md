# Hi APP iOS 工程（自动生成）

由 `hi app build <file.hi> --target ios`（或 `hic`）生成，结构：

```
ios/
  HiApp.xcodeproj/project.pbxproj
  HiApp/AppDelegate.swift          UIWindow 启动
  HiApp/ViewController.swift       WKWebView + WKUIDelegate 同步 prompt 桥
  HiApp/SchemeHandler.swift        hi-app:// 自定义方案托管 www/
  HiApp/NativeBridge.swift         原生能力（store/clipboard/fs/notify，按 manifest 鉴权）
  HiApp/Info.plist
  HiApp/www/                       应用包（index.html / app.wasm / hi_runtime.js / hi_app_bridge.js / manifest.json）
```

构建（需要 macOS + Xcode 15+）：

```bash
cd ios
xcodebuild -project HiApp.xcodeproj -scheme HiApp -configuration Debug \
  -sdk iphoneos -derivedDataPath build CODE_SIGNING_ALLOWED=NO
# 模拟器：把 -sdk iphoneos 换成 -sdk iphonesimulator
```

说明：
- 页面通过 `hi-app://localhost/index.html` 加载，由 `SchemeHandler` 返回 `HiApp/www/` 资源并附带 CORS 头，`fetch("app.wasm")` 可用；
- `hi_app_bridge.js` 用 `window.prompt("__HI_NATIVE__" + JSON)` 走 `WKUIDelegate` 同步回调 `NativeBridge`，返回 `{ok, value}` / `{ok, error}`；
- 数据落在应用沙盒 `Documents/<id>/`（`store` 用 UserDefaults，`clipboard` 用 UIPasteboard，`notify` 写 `notifications.log`，`fs` 限制在 `files/` 子目录）；
- 真机安装需在 Xcode 中配置签名 Team 与 Bundle Identifier。
