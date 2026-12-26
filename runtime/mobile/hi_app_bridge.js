/* Hi APP 移动端桥接脚本（0.1.12 / #16 交叉编译与移动端打包）
 *
 * 由 `hi app build --target android|ios` 注入 index.html（位于 hi_runtime.js 之前）。
 * 对上层暴露与桌面参考壳完全相同的同步接口：
 *     window.__HI_APP__ = { shell, platform, call(name, arg) -> { ok, value } | { ok, error } }
 *
 * 两种宿主适配：
 *   - Android WebView：window.hiNative.call(name, arg)（@JavascriptInterface，天然同步）
 *   - iOS WKWebView：window.prompt("__HI_NATIVE__" + JSON)，由 WKUIDelegate 的
 *     runJavaScriptTextInputPanelWithPrompt 同步返回结果
 */
(function () {
  "use strict";
  function parse(s) {
    try {
      var o = JSON.parse(String(s));
      if (o && typeof o === "object") return o;
    } catch (e) { /* fall through */ }
    return { ok: false, error: "原生桥返回格式错误" };
  }
  if (typeof hiNative !== "undefined" && hiNative && typeof hiNative.call === "function") {
    window.__HI_APP__ = {
      shell: "android-webview",
      platform: "android",
      call: function (name, arg) {
        try {
          return parse(hiNative.call(String(name), String(arg)));
        } catch (e) {
          return { ok: false, error: String(e && e.message ? e.message : e) };
        }
      }
    };
    return;
  }
  if (window.webkit && window.webkit.messageHandlers && window.webkit.messageHandlers.hi) {
    window.__HI_APP__ = {
      shell: "ios-wkwebview",
      platform: "ios",
      call: function (name, arg) {
        try {
          var r = window.prompt("__HI_NATIVE__" + JSON.stringify([String(name), String(arg)]));
          return parse(r);
        } catch (e) {
          return { ok: false, error: String(e && e.message ? e.message : e) };
        }
      }
    };
  }
})();
