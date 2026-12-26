#!/usr/bin/env node
/* Hi APP 壳（桌面参考实现，0.2 第八步 #15 / 0.1.11）
 *
 * 把 `hi app build` 产出的应用包（manifest.json + index.html + app.wasm + hi_runtime.js）
 * 以「WebView 壳 + 原生桥」方式运行起来：
 *
 *   1. 本地 HTTP 服务（127.0.0.1，随机端口或 --port），提供包内静态文件；
 *   2. 服务 index.html 时注入 /__hi_shell__.js，定义同步原生桥
 *        window.__HI_APP__ = { shell: "node-http", platform: "desktop", call(name, arg) }
 *      call 经同步 XHR 打到 POST /__hi_native__/call，返回 { ok, value } / { ok, error }；
 *   3. 原生能力：app.info / app.platform / app.shell / app.permission / app.log、
 *      store.get/set/remove/clear、clipboard.get/set、notify、
 *      fs.read/write/exists/list/remove（限制在数据目录 files/ 沙箱内）；
 *      每项能力受 manifest.json 的 permissions 约束；
 *   4. 有图形会话时尝试以 `chromium --app=<url>` 打开无地址栏窗口（--no-open / HI_NO_OPEN=1 可关）。
 *
 * 用法：
 *   node runtime/app/hi_app_shell.js <app_dir> [--port N] [--no-open] [--data-dir DIR]
 *
 * 启动后 stdout 输出一行 `HI_APP_URL=http://127.0.0.1:<port>/`，便于脚本/CI 捕获。
 * 零依赖：只用 Node 内置模块（http / fs / path / os / child_process）。
 */
"use strict";

const http = require("http");
const fs = require("fs");
const path = require("path");
const os = require("os");
const { spawn } = require("child_process");

const DEFAULT_PERMISSIONS = ["app", "store", "clipboard", "fs", "notify"];
const MIME = {
  ".html": "text/html; charset=utf-8",
  ".htm": "text/html; charset=utf-8",
  ".js": "application/javascript; charset=utf-8",
  ".mjs": "application/javascript; charset=utf-8",
  ".wasm": "application/wasm",
  ".json": "application/json; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".txt": "text/plain; charset=utf-8",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".jpg": "image/jpeg",
  ".ico": "image/x-icon",
};

function parseArgs(argv) {
  const out = { dir: "", port: 0, open: true, dataDir: "" };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--port") { out.port = parseInt(argv[++i], 10) || 0; }
    else if (a === "--no-open") { out.open = false; }
    else if (a === "--data-dir") { out.dataDir = argv[++i] || ""; }
    else if (a === "-h" || a === "--help") { out.help = true; }
    else if (!a.startsWith("--") && !out.dir) { out.dir = a; }
  }
  return out;
}

function whichSync(name) {
  if (name.includes(path.sep)) return fs.existsSync(name) ? name : "";
  const dirs = (process.env.PATH || "").split(path.delimiter);
  for (const d of dirs) {
    if (!d) continue;
    const p = path.join(d, name);
    try {
      fs.accessSync(p, fs.constants.X_OK);
      if (fs.statSync(p).isFile()) return p;
    } catch (e) { /* try next */ }
  }
  return "";
}

function main() {
  const args = parseArgs(process.argv.slice(2));
  if (args.help || !args.dir) {
    console.log("用法: node hi_app_shell.js <app_dir> [--port N] [--no-open] [--data-dir DIR]");
    process.exit(args.help ? 0 : 1);
  }
  const appDir = path.resolve(args.dir);
  if (!fs.existsSync(appDir) || !fs.statSync(appDir).isDirectory()) {
    console.error("[shell] 应用目录不存在: " + appDir);
    process.exit(1);
  }
  const manifestPath = path.join(appDir, "manifest.json");
  let manifest = {};
  if (fs.existsSync(manifestPath)) {
    try {
      manifest = JSON.parse(fs.readFileSync(manifestPath, "utf8"));
    } catch (e) {
      console.error("[shell] manifest.json 解析失败: " + e.message);
      process.exit(1);
    }
  }
  const appId = String(manifest.id || path.basename(appDir));
  const entry = String(manifest.entry || "index.html");
  const permissions = Array.isArray(manifest.permissions) ? manifest.permissions.map(String) : DEFAULT_PERMISSIONS.slice();
  const info = {
    name: String(manifest.name || appId),
    id: appId,
    version: String(manifest.version || "0.0.0"),
    platform: "desktop",
    shell: "node-http",
  };

  const dataDir = path.resolve(
    args.dataDir || process.env.HI_APP_DATA || path.join(os.homedir() || os.tmpdir(), ".hi-app-data", appId)
  );
  const filesRoot = path.join(dataDir, "files");
  const storePath = path.join(dataDir, "store.json");
  const clipPath = path.join(dataDir, "clipboard.txt");
  const notifPath = path.join(dataDir, "notifications.log");
  fs.mkdirSync(filesRoot, { recursive: true });

  function loadStore() {
    try {
      const o = JSON.parse(fs.readFileSync(storePath, "utf8"));
      return o && typeof o === "object" && !Array.isArray(o) ? o : {};
    } catch (e) {
      return {};
    }
  }
  function saveStore(o) {
    fs.writeFileSync(storePath, JSON.stringify(o, null, 2), "utf8");
  }
  function hasPerm(p) {
    return permissions.indexOf(p) >= 0;
  }
  function fail(msg) { return { ok: false, error: String(msg) }; }
  function ok(v) { return { ok: true, value: v === undefined || v === null ? "" : String(v) }; }

  /* 沙箱路径：相对 filesRoot；拒绝绝对路径、空路径、.. 段 */
  function sandboxPath(rel) {
    if (typeof rel !== "string" || rel.length === 0) return null;
    if (rel.indexOf("\0") >= 0) return null;
    if (rel.startsWith("/") || rel.startsWith("\\") || /^[A-Za-z]:/.test(rel)) return null;
    const parts = rel.replace(/\\/g, "/").split("/");
    for (const seg of parts) {
      if (seg === "..") return null;
    }
    const p = path.normalize(path.join(filesRoot, rel));
    if (p !== filesRoot && !p.startsWith(filesRoot + path.sep)) return null;
    return p;
  }

  function splitFirst(s) {
    const i = s.indexOf("\n");
    if (i < 0) return [s, ""];
    return [s.slice(0, i), s.slice(i + 1)];
  }

  function dispatch(name, arg) {
    arg = arg === undefined || arg === null ? "" : String(arg);
    switch (name) {
      case "app.info":
        return ok(
          "name=" + info.name + "\n" +
          "id=" + info.id + "\n" +
          "version=" + info.version + "\n" +
          "platform=" + info.platform + "\n" +
          "shell=" + info.shell + "\n" +
          "permissions=" + permissions.join(",")
        );
      case "app.platform": return ok(info.platform);
      case "app.shell": return ok(info.shell);
      case "app.permission":
        return ok(hasPerm(arg) ? "1" : "0");
      case "app.log":
        console.log("[app] " + arg);
        return ok("1");

      case "store.get": {
        if (!hasPerm("store")) return fail("权限不足: 需要 store 权限");
        const st = loadStore();
        return ok(Object.prototype.hasOwnProperty.call(st, arg) ? st[arg] : "");
      }
      case "store.set": {
        if (!hasPerm("store")) return fail("权限不足: 需要 store 权限");
        const kv = splitFirst(arg);
        if (kv[0].length === 0) return fail("store.set: 键不能为空");
        const st = loadStore();
        st[kv[0]] = kv[1];
        saveStore(st);
        return ok("1");
      }
      case "store.remove": {
        if (!hasPerm("store")) return fail("权限不足: 需要 store 权限");
        const st = loadStore();
        delete st[arg];
        saveStore(st);
        return ok("1");
      }
      case "store.clear": {
        if (!hasPerm("store")) return fail("权限不足: 需要 store 权限");
        saveStore({});
        return ok("1");
      }

      case "clipboard.get": {
        if (!hasPerm("clipboard")) return fail("权限不足: 需要 clipboard 权限");
        try { return ok(fs.readFileSync(clipPath, "utf8")); } catch (e) { return ok(""); }
      }
      case "clipboard.set": {
        if (!hasPerm("clipboard")) return fail("权限不足: 需要 clipboard 权限");
        fs.writeFileSync(clipPath, arg, "utf8");
        return ok("1");
      }

      case "notify": {
        if (!hasPerm("notify")) return fail("权限不足: 需要 notify 权限");
        const tb = splitFirst(arg);
        const title = tb[0];
        const body = tb[1];
        const line = new Date().toISOString() + "\t" + title + "\t" + body.replace(/\r?\n/g, " ") + "\n";
        fs.appendFileSync(notifPath, line, "utf8");
        console.log("[notify] " + title + (body ? " - " + body.replace(/\r?\n/g, " ") : ""));
        return ok("1");
      }

      case "fs.read": {
        if (!hasPerm("fs")) return fail("权限不足: 需要 fs 权限");
        const p = sandboxPath(arg);
        if (!p) return fail("fs.read: 非法路径（不允许绝对路径或 ..）");
        if (!fs.existsSync(p) || !fs.statSync(p).isFile()) return fail("文件不存在: " + arg);
        return ok(fs.readFileSync(p, "utf8"));
      }
      case "fs.write": {
        if (!hasPerm("fs")) return fail("权限不足: 需要 fs 权限");
        const pc = splitFirst(arg);
        const p = sandboxPath(pc[0]);
        if (!p) return fail("fs.write: 非法路径（不允许绝对路径或 ..）");
        fs.mkdirSync(path.dirname(p), { recursive: true });
        fs.writeFileSync(p, pc[1], "utf8");
        return ok("1");
      }
      case "fs.exists": {
        if (!hasPerm("fs")) return fail("权限不足: 需要 fs 权限");
        const p = sandboxPath(arg);
        if (!p) return fail("fs.exists: 非法路径（不允许绝对路径或 ..）");
        return ok(fs.existsSync(p) ? "1" : "0");
      }
      case "fs.list": {
        if (!hasPerm("fs")) return fail("权限不足: 需要 fs 权限");
        const rel = arg === "" || arg === "." ? "." : arg;
        const p = sandboxPath(rel);
        if (!p) return fail("fs.list: 非法路径（不允许绝对路径或 ..）");
        if (!fs.existsSync(p) || !fs.statSync(p).isDirectory()) return fail("目录不存在: " + arg);
        const names = fs.readdirSync(p, { withFileTypes: true })
          .map((d) => (d.isDirectory() ? d.name + "/" : d.name))
          .sort();
        return ok(names.join("\n"));
      }
      case "fs.remove": {
        if (!hasPerm("fs")) return fail("权限不足: 需要 fs 权限");
        const p = sandboxPath(arg);
        if (!p || p === filesRoot) return fail("fs.remove: 非法路径（不允许绝对路径或 ..）");
        if (!fs.existsSync(p)) return fail("文件不存在: " + arg);
        fs.rmSync(p, { recursive: true, force: true });
        return ok("1");
      }

      default:
        return fail("未知原生方法: " + name);
    }
  }

  const shim = `(function () {
  function call(name, arg) {
    try {
      var xhr = new XMLHttpRequest();
      xhr.open("POST", "/__hi_native__/call", false);
      xhr.setRequestHeader("Content-Type", "application/json");
      xhr.send(JSON.stringify({ name: String(name), arg: String(arg) }));
      if (xhr.status !== 200) return { ok: false, error: "shell HTTP " + xhr.status };
      return JSON.parse(xhr.responseText);
    } catch (e) {
      return { ok: false, error: String(e && e.message ? e.message : e) };
    }
  }
  window.__HI_APP__ = { shell: "node-http", platform: "desktop", call: call };
})();
`;

  function injectShim(html) {
    const tag = '<script src="/__hi_shell__.js"></script>';
    const i = html.toLowerCase().indexOf("</head>");
    if (i >= 0) return html.slice(0, i) + tag + "\n" + html.slice(i);
    return tag + "\n" + html;
  }

  function send(res, status, type, body) {
    res.writeHead(status, {
      "Content-Type": type,
      "Cache-Control": "no-store",
      "Content-Length": Buffer.byteLength(body),
    });
    res.end(body);
  }

  function handleNative(req, res) {
    let size = 0;
    const chunks = [];
    req.on("data", (c) => {
      size += c.length;
      if (size > 16 * 1024 * 1024) { req.destroy(); return; }
      chunks.push(c);
    });
    req.on("end", () => {
      let out;
      try {
        const body = JSON.parse(Buffer.concat(chunks).toString("utf8") || "{}");
        out = dispatch(String(body.name || ""), body.arg);
      } catch (e) {
        out = fail("shell 请求解析失败: " + (e && e.message ? e.message : e));
      }
      send(res, 200, "application/json; charset=utf-8", JSON.stringify(out));
    });
  }

  function handleStatic(req, res, pathname) {
    let rel = decodeURIComponent(pathname);
    if (rel === "/") rel = "/" + entry;
    if (rel.endsWith("/")) rel += entry;
    const target = path.normalize(path.join(appDir, rel));
    if (target !== appDir && !target.startsWith(appDir + path.sep)) {
      return send(res, 403, "text/plain; charset=utf-8", "forbidden");
    }
    let st;
    try { st = fs.statSync(target); } catch (e) { st = null; }
    if (!st) return send(res, 404, "text/plain; charset=utf-8", "not found: " + rel);
    if (st.isDirectory()) {
      const idx = path.join(target, "index.html");
      if (!fs.existsSync(idx)) return send(res, 404, "text/plain; charset=utf-8", "not found: " + rel);
      return sendEntry(idx, res);
    }
    if (path.basename(target) === entry) return sendEntry(target, res);
    const ext = path.extname(target).toLowerCase();
    const type = MIME[ext] || "application/octet-stream";
    res.writeHead(200, { "Content-Type": type, "Cache-Control": "no-store" });
    fs.createReadStream(target).pipe(res);
  }

  function sendEntry(file, res) {
    let html;
    try { html = fs.readFileSync(file, "utf8"); }
    catch (e) { return send(res, 404, "text/plain; charset=utf-8", "not found: " + file); }
    send(res, 200, "text/html; charset=utf-8", injectShim(html));
  }

  const server = http.createServer((req, res) => {
    const u = new URL(req.url, "http://127.0.0.1");
    const p = u.pathname;
    if (req.method === "POST" && p === "/__hi_native__/call") return handleNative(req, res);
    if (req.method === "GET" && p === "/__hi_shell__.js") {
      return send(res, 200, "application/javascript; charset=utf-8", shim);
    }
    if (req.method === "GET") return handleStatic(req, res, p);
    send(res, 405, "text/plain; charset=utf-8", "method not allowed");
  });

  server.on("error", (e) => {
    console.error("[shell] 服务启动失败: " + e.message);
    process.exit(1);
  });

  server.listen(args.port, "127.0.0.1", () => {
    const port = server.address().port;
    const url = "http://127.0.0.1:" + port + "/";
    console.log("HI_APP_URL=" + url);
    console.log("[shell] " + info.name + " " + info.version + "（id=" + info.id + "，权限: " + permissions.join(",") + "）");
    console.log("[shell] 数据目录: " + dataDir);
    if (args.open && process.env.HI_NO_OPEN !== "1") openWindow(url);
  });

  function openWindow(url) {
    if (process.platform === "linux" && !process.env.DISPLAY && !process.env.WAYLAND_DISPLAY) {
      console.log("[shell] 未检测到图形会话（DISPLAY 为空），不自动开窗；请手动打开 " + url);
      return;
    }
    const cands = [process.env.CHROME, "chromium", "chromium-browser", "google-chrome", "google-chrome-stable"]
      .filter(Boolean);
    for (const c of cands) {
      const exe = whichSync(c);
      if (!exe) continue;
      try {
        spawn(exe, [
          "--app=" + url,
          "--user-data-dir=" + path.join(dataDir, "chrome-profile"),
          "--no-first-run",
          "--no-default-browser-check",
        ], { stdio: "ignore", detached: true }).unref();
        console.log("[shell] 已启动 WebView 窗口: " + exe);
        return;
      } catch (e) { /* try next */ }
    }
    console.log("[shell] 未找到 Chromium/Chrome，请手动打开 " + url);
  }

  function shutdown() {
    try { server.close(); } catch (e) { /* ignore */ }
    process.exit(0);
  }
  process.on("SIGINT", shutdown);
  process.on("SIGTERM", shutdown);
}

main();
