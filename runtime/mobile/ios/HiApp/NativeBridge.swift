import Foundation
import UIKit

/// Hi APP 原生桥（iOS 实现，0.1.12 / #16）。
/// 方法名、参数/返回格式与 runtime/app/hi_app_shell.js（桌面参考壳）一致；
/// 每项能力按 Bundle 内 www/manifest.json 的 permissions 鉴权。
class NativeBridge {
    private let appId: String
    private let appName: String
    private let appVersion: String
    private let permissions: [String]
    private let dataDir: URL
    private let filesRoot: URL
    private let defaults = UserDefaults.standard

    init() {
        var info: [String: Any] = [:]
        if let url = Bundle.main.url(forResource: "manifest", withExtension: "json", subdirectory: "www"),
           let data = try? Data(contentsOf: url),
           let obj = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any] {
            info = obj
        }
        let id = (info["id"] as? String) ?? "app"
        appId = id
        appName = (info["name"] as? String) ?? id
        appVersion = (info["version"] as? String) ?? "0.0.0"
        permissions = (info["permissions"] as? [String]) ?? ["app", "store", "clipboard", "fs", "notify"]
        let docs = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
        dataDir = docs.appendingPathComponent(id, isDirectory: true)
        filesRoot = dataDir.appendingPathComponent("files", isDirectory: true)
        try? FileManager.default.createDirectory(at: filesRoot, withIntermediateDirectories: true)
    }

    func handlePayload(_ payload: String) -> String {
        guard let data = payload.data(using: .utf8),
              let arr = (try? JSONSerialization.jsonObject(with: data)) as? [Any],
              arr.count >= 1 else {
            return fail("原生桥请求解析失败")
        }
        let method = (arr[0] as? String) ?? ""
        let arg = arr.count >= 2 ? ((arr[1] as? String) ?? "") : ""
        return dispatch(method, arg)
    }

    private func hasPerm(_ p: String) -> Bool {
        return permissions.contains(p)
    }

    private func ok(_ v: String) -> String {
        let obj: [String: Any] = ["ok": true, "value": v]
        if let d = try? JSONSerialization.data(withJSONObject: obj),
           let s = String(data: d, encoding: .utf8) {
            return s
        }
        return "{\"ok\":true,\"value\":\"\"}"
    }

    private func fail(_ msg: String) -> String {
        let obj: [String: Any] = ["ok": false, "error": msg]
        if let d = try? JSONSerialization.data(withJSONObject: obj),
           let s = String(data: d, encoding: .utf8) {
            return s
        }
        return "{\"ok\":false,\"error\":\"native error\"}"
    }

    private func splitFirst(_ s: String) -> [String] {
        let parts = s.split(separator: "\n", maxSplits: 1, omittingEmptySubsequences: false)
        let a = parts.count > 0 ? String(parts[0]) : ""
        let b = parts.count > 1 ? String(parts[1]) : ""
        return [a, b]
    }

    private func dispatch(_ name: String, _ arg: String) -> String {
        switch name {
        case "app.info":
            return ok("name=" + appName + "\n" +
                      "id=" + appId + "\n" +
                      "version=" + appVersion + "\n" +
                      "platform=ios\n" +
                      "shell=ios-wkwebview\n" +
                      "permissions=" + permissions.joined(separator: ","))
        case "app.platform":
            return ok("ios")
        case "app.shell":
            return ok("ios-wkwebview")
        case "app.permission":
            return ok(hasPerm(arg) ? "1" : "0")
        case "app.log":
            print("[app] " + arg)
            return ok("1")

        case "store.get":
            if !hasPerm("store") { return fail("权限不足: 需要 store 权限") }
            let v = defaults.string(forKey: "hi.store." + arg) ?? ""
            return ok(v)
        case "store.set":
            if !hasPerm("store") { return fail("权限不足: 需要 store 权限") }
            let kv = splitFirst(arg)
            if kv[0].isEmpty { return fail("store.set: 键不能为空") }
            defaults.set(kv[1], forKey: "hi.store." + kv[0])
            return ok("1")
        case "store.remove":
            if !hasPerm("store") { return fail("权限不足: 需要 store 权限") }
            defaults.removeObject(forKey: "hi.store." + arg)
            return ok("1")
        case "store.clear":
            if !hasPerm("store") { return fail("权限不足: 需要 store 权限") }
            for k in defaults.dictionaryRepresentation().keys where k.hasPrefix("hi.store.") {
                defaults.removeObject(forKey: k)
            }
            return ok("1")

        case "clipboard.get":
            if !hasPerm("clipboard") { return fail("权限不足: 需要 clipboard 权限") }
            return ok(UIPasteboard.general.string ?? "")
        case "clipboard.set":
            if !hasPerm("clipboard") { return fail("权限不足: 需要 clipboard 权限") }
            UIPasteboard.general.string = arg
            return ok("1")

        case "notify":
            if !hasPerm("notify") { return fail("权限不足: 需要 notify 权限") }
            let tb = splitFirst(arg)
            let body = tb[1].replacingOccurrences(of: "\r", with: " ").replacingOccurrences(of: "\n", with: " ")
            let ts = ISO8601DateFormatter().string(from: Date())
            let line = ts + "\t" + tb[0] + "\t" + body + "\n"
            let url = dataDir.appendingPathComponent("notifications.log")
            do {
                if FileManager.default.fileExists(atPath: url.path) {
                    let h = try FileHandle(forWritingTo: url)
                    h.seekToEndOfFile()
                    h.write(Data(line.utf8))
                    h.closeFile()
                } else {
                    try FileManager.default.createDirectory(at: dataDir, withIntermediateDirectories: true)
                    try line.write(to: url, atomically: true, encoding: .utf8)
                }
            } catch {
                return fail("notify 写入失败: " + error.localizedDescription)
            }
            return ok("1")

        case "fs.read":
            if !hasPerm("fs") { return fail("权限不足: 需要 fs 权限") }
            guard let u = sandbox(arg) else { return fail("fs.read: 非法路径（不允许绝对路径或 ..）") }
            guard FileManager.default.fileExists(atPath: u.path) else { return fail("文件不存在: " + arg) }
            do {
                return ok(try String(contentsOf: u, encoding: .utf8))
            } catch {
                return fail("fs.read 失败: " + error.localizedDescription)
            }
        case "fs.write":
            if !hasPerm("fs") { return fail("权限不足: 需要 fs 权限") }
            let pc = splitFirst(arg)
            guard let u = sandbox(pc[0]) else { return fail("fs.write: 非法路径（不允许绝对路径或 ..）") }
            do {
                try FileManager.default.createDirectory(at: u.deletingLastPathComponent(), withIntermediateDirectories: true)
                try pc[1].write(to: u, atomically: true, encoding: .utf8)
                return ok("1")
            } catch {
                return fail("fs.write 失败: " + error.localizedDescription)
            }
        case "fs.exists":
            if !hasPerm("fs") { return fail("权限不足: 需要 fs 权限") }
            guard let u = sandbox(arg) else { return fail("fs.exists: 非法路径（不允许绝对路径或 ..）") }
            return ok(FileManager.default.fileExists(atPath: u.path) ? "1" : "0")
        case "fs.list":
            if !hasPerm("fs") { return fail("权限不足: 需要 fs 权限") }
            let rel = (arg.isEmpty || arg == ".") ? "." : arg
            guard let u = sandbox(rel) else { return fail("fs.list: 非法路径（不允许绝对路径或 ..）") }
            var isDir: ObjCBool = false
            if !FileManager.default.fileExists(atPath: u.path, isDirectory: &isDir) || !isDir.boolValue {
                return fail("目录不存在: " + arg)
            }
            do {
                let names = try FileManager.default.contentsOfDirectory(atPath: u.path)
                let out = names.map { n -> String in
                    var d: ObjCBool = false
                    FileManager.default.fileExists(atPath: u.appendingPathComponent(n).path, isDirectory: &d)
                    return d.boolValue ? n + "/" : n
                }.sorted()
                return ok(out.joined(separator: "\n"))
            } catch {
                return fail("fs.list 失败: " + error.localizedDescription)
            }
        case "fs.remove":
            if !hasPerm("fs") { return fail("权限不足: 需要 fs 权限") }
            guard let u = sandbox(arg) else { return fail("fs.remove: 非法路径（不允许绝对路径或 ..）") }
            if u.standardizedFileURL.path == filesRoot.standardizedFileURL.path {
                return fail("fs.remove: 非法路径（不允许绝对路径或 ..）")
            }
            if !FileManager.default.fileExists(atPath: u.path) { return fail("文件不存在: " + arg) }
            do {
                try FileManager.default.removeItem(at: u)
                return ok("1")
            } catch {
                return fail("fs.remove 失败: " + error.localizedDescription)
            }

        default:
            return fail("未知原生方法: " + name)
        }
    }

    private func sandbox(_ rel: String) -> URL? {
        if rel.isEmpty || rel.contains("\0") { return nil }
        if rel.hasPrefix("/") || rel.hasPrefix("\\") { return nil }
        let normalized = rel.replacingOccurrences(of: "\\", with: "/")
        for seg in normalized.split(separator: "/") {
            if seg == ".." { return nil }
        }
        let root = filesRoot.standardizedFileURL
        let target = root.appendingPathComponent(normalized).standardizedFileURL
        let prefix = root.path.hasSuffix("/") ? root.path : root.path + "/"
        if target.path != root.path && !target.path.hasPrefix(prefix) { return nil }
        return target
    }
}
