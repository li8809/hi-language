# Hi APP Android 工程（自动生成）

由 `hi app build <file.hi> --target android`（或 `hic`）生成，结构：

```
android/
  settings.gradle / build.gradle
  app/build.gradle
  app/src/main/AndroidManifest.xml
  app/src/main/res/values/strings.xml
  app/src/main/java/dev/hi/app/MainActivity.java   WebView + 虚拟源（appassets.androidplatform.net）
  app/src/main/java/dev/hi/app/NativeBridge.java   @JavascriptInterface 同步原生桥
  app/src/main/assets/www/                         应用包（index.html / app.wasm / hi_runtime.js / hi_app_bridge.js / manifest.json）
```

构建 APK（需要 JDK 17+ 与 Android SDK，设置 `ANDROID_HOME` 或写 `local.properties` 的 `sdk.dir`）：

```bash
cd android
gradle assembleDebug          # 产物 app/build/outputs/apk/debug/app-debug.apk
adb install -r app/build/outputs/apk/debug/app-debug.apk
```

说明：
- WebView 以 `https://appassets.androidplatform.net/index.html` 加载应用包，同源 `fetch("app.wasm")` 正常；
- `hi_app_bridge.js` 把 `hiNative.call(name, arg)` 适配为 `window.__HI_APP__`（platform=android / shell=android-webview）；
- 原生能力（store / clipboard / fs / notify）按 `assets/www/manifest.json` 的 `permissions` 鉴权，数据落在应用私有目录 `files/hi-app-data/<id>/`；
- `gradle` 不可用时可使用 Android Studio 打开本目录同步构建。
