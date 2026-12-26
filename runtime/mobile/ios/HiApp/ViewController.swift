import UIKit
import WebKit

/// Hi APP iOS 宿主（0.1.12 / #16）。
///
/// 用自定义 WKURLSchemeHandler（hi-app://localhost/...）托管 Bundle 内 www/ 下的
/// 应用包，使 fetch("app.wasm") 可同源加载。同步原生桥通过 WKUIDelegate 拦截
/// window.prompt("__HI_NATIVE__" + JSON) 实现，返回 JSON 字符串给 hi_app_bridge.js。
class ViewController: UIViewController, WKUIDelegate {
    private var webView: WKWebView!
    private let bridge = NativeBridge()
    private let schemeHandler = SchemeHandler()

    override func viewDidLoad() {
        super.viewDidLoad()
        let config = WKWebViewConfiguration()
        config.setURLSchemeHandler(schemeHandler, forURLScheme: "hi-app")
        webView = WKWebView(frame: view.bounds, configuration: config)
        webView.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        webView.uiDelegate = self
        view.addSubview(webView)
        if let url = URL(string: "hi-app://localhost/index.html") {
            webView.load(URLRequest(url: url))
        }
    }

    /// 同步 JS 桥：window.prompt 在 WKWebView 中同步回调此代理方法。
    func webView(_ webView: WKWebView,
                 runJavaScriptTextInputPanelWithPrompt prompt: String,
                 defaultText: String?,
                 initiatedByFrame frame: WKFrameInfo,
                 completionHandler: @escaping (String?) -> Void) {
        let prefix = "__HI_NATIVE__"
        if prompt.hasPrefix(prefix) {
            let payload = String(prompt.dropFirst(prefix.count))
            completionHandler(bridge.handlePayload(payload))
        } else {
            completionHandler("")
        }
    }
}
