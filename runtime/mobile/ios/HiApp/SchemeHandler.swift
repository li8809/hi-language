import Foundation
import WebKit

/// 托管 Bundle 内 www/ 的 hi-app:// 方案处理器（等效于桌面壳/Android 的本地静态服务）。
class SchemeHandler: NSObject, WKURLSchemeHandler {
    private let mime: [String: String] = [
        "html": "text/html; charset=utf-8",
        "js": "application/javascript; charset=utf-8",
        "wasm": "application/wasm",
        "json": "application/json; charset=utf-8",
        "css": "text/css; charset=utf-8",
        "txt": "text/plain; charset=utf-8",
        "svg": "image/svg+xml",
        "png": "image/png",
        "jpg": "image/jpeg",
        "jpeg": "image/jpeg",
        "ico": "image/x-icon",
    ]

    func webView(_ webView: WKWebView, start urlSchemeTask: WKURLSchemeTask) {
        guard let url = urlSchemeTask.request.url else {
            urlSchemeTask.didFailWithError(NSError(domain: "HiApp", code: 400, userInfo: nil))
            return
        }
        var rel = (url.path.removingPercentEncoding ?? url.path)
        if rel.isEmpty || rel == "/" {
            rel = "/index.html"
        }
        if rel.hasPrefix("/") {
            rel.removeFirst()
        }
        let parts = rel.split(separator: "/").map(String.init)
        if parts.contains("..") {
            respond(urlSchemeTask, status: 403, body: Data("forbidden".utf8), type: "text/plain; charset=utf-8")
            return
        }
        let fileName = parts.last ?? "index.html"
        let ns = fileName as NSString
        let base = ns.deletingPathExtension
        let ext = ns.pathExtension
        let subdir = (["www"] + parts.dropLast()).joined(separator: "/")
        guard let fileURL = Bundle.main.url(forResource: base,
                                            withExtension: ext.isEmpty ? nil : ext,
                                            subdirectory: subdir),
              let data = try? Data(contentsOf: fileURL) else {
            respond(urlSchemeTask, status: 404, body: Data("not found".utf8), type: "text/plain; charset=utf-8")
            return
        }
        let type = mime[ext.lowercased()] ?? "application/octet-stream"
        respond(urlSchemeTask, status: 200, body: data, type: type)
    }

    func webView(_ webView: WKWebView, stop urlSchemeTask: WKURLSchemeTask) {}

    private func respond(_ task: WKURLSchemeTask, status: Int, body: Data, type: String) {
        let headers = [
            "Content-Type": type,
            "Content-Length": String(body.count),
            "Cache-Control": "no-store",
            "Access-Control-Allow-Origin": "*",
        ]
        guard let url = task.request.url,
              let response = HTTPURLResponse(url: url, statusCode: status, httpVersion: "HTTP/1.1", headerFields: headers) else {
            task.didFailWithError(NSError(domain: "HiApp", code: 500, userInfo: nil))
            return
        }
        task.didReceive(response)
        task.didReceive(body)
        task.didFinish()
    }
}
