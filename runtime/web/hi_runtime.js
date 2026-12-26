/* Hi Web 运行时胶水（由 Hi 编译器生成，零依赖，浏览器 / Node 通用）
 *
 * 用法（浏览器）：
 *   <script src="hi_runtime.js"></script>
 *   <script>
 *     HiWeb.run("app.wasm", { onWrite: function (s) { ... } }).then(function (r) {
 *       // r.exports 里有导出的 Hi 函数（hi web build 自动导出源码里的所有 def）
 *     });
 *   </script>
 *
 * 用法（Node）：
 *   const HiWeb = require("./hi_runtime.js");
 *   HiWeb.run(fs.readFileSync("app.wasm"), { onWrite: s => process.stdout.write(s) });
 *
 * WASM 侧约定：
 *   - 导入 env.hi_wasm_write(ptr, len)：输出字节（UTF-8）送这里
 *   - 导入 env.hi_web_*：Web 绑定层（DOM / 事件 / 存储 / fetch / JS 互操作 / 信号 / 组件 / 路由），
 *     由 stdlib/dom.hi 与 stdlib/ui.hi 的 extern 声明引用；
 *     env.hi_web_native_call / native_error / has_shell 为 APP 壳原生桥，供 stdlib/app.hi 使用
 *   - 导出 memory、hi_main（Rust hi）或 main（hic）、hi_web_alloc / hi_web_free /
 *     hi_web_dispatch_i64 / hi_web_dispatch_str（runtime/web_bridge.c）
 */
(function (root, factory) {
  if (typeof module === "object" && module.exports) {
    module.exports = factory();
  } else {
    root.HiWeb = factory();
  }
})(typeof globalThis !== "undefined" ? globalThis : this, function () {
  "use strict";

  function utf8Decode(u8) {
    if (typeof TextDecoder !== "undefined") {
      return new TextDecoder("utf-8").decode(u8);
    }
    var s = "";
    for (var i = 0; i < u8.length; i++) s += String.fromCharCode(u8[i]);
    return decodeURIComponent(escape(s));
  }

  function utf8Encode(str) {
    if (typeof TextEncoder !== "undefined") {
      return new TextEncoder().encode(String(str));
    }
    var out = [];
    for (var i = 0; i < str.length; i++) {
      var c = str.charCodeAt(i);
      if (c < 0x80) {
        out.push(c);
      } else if (c < 0x800) {
        out.push(0xc0 | (c >> 6), 0x80 | (c & 0x3f));
      } else {
        out.push(0xe0 | (c >> 12), 0x80 | ((c >> 6) & 0x3f), 0x80 | (c & 0x3f));
      }
    }
    return new Uint8Array(out);
  }

  function loadBytes(input) {
    if (input instanceof Uint8Array) return Promise.resolve(input);
    if (typeof input === "string") {
      if (typeof fetch === "function") {
        return fetch(input).then(function (r) {
          if (!r.ok) throw new Error("hi_runtime: 加载 wasm 失败 " + r.status + " " + input);
          return r.arrayBuffer();
        }).then(function (b) { return new Uint8Array(b); });
      }
      if (typeof require === "function") {
        var fs = require("fs");
        return Promise.resolve(new Uint8Array(fs.readFileSync(input)));
      }
    }
    return Promise.reject(new Error("hi_runtime: 不支持的 wasm 输入（需要 Uint8Array / URL）"));
  }

  function run(input, options) {
    options = options || {};
    var onWrite = options.onWrite || function (s) {
      if (typeof console !== "undefined") {
        if (console.log) console.log(s.replace(/\n$/, "")); else console.log(s);
      }
    };
    var doc = options.document || (typeof document !== "undefined" ? document : null);
    var win = options.window || (typeof window !== "undefined" ? window : null);
    var globalObj = options.global || (win || (typeof globalThis !== "undefined" ? globalThis : root));

    var instance = null;
    var elements = [null];
    var elementIds = (typeof WeakMap === "function") ? new WeakMap() : null;
    var listeners = [null];
    var responses = [null];
    var signals = [null];
    var components = [null];
    var currentComp = null;
    var timers = {};

    function memU8() {
      return new Uint8Array(instance.exports.memory.buffer);
    }

    /* 读 wasm 内存里的 NUL 结尾 UTF-8 字符串 */
    function readStr(ptr) {
      if (!ptr) return "";
      var u8 = memU8();
      var start = ptr >>> 0;
      var end = start;
      while (end < u8.length && u8[end] !== 0) end++;
      return utf8Decode(u8.subarray(start, end));
    }

    /* 把 JS 字符串写进 wasm 内存并返回指针（Hi 代码把它当 str 使用） */
    function allocStr(s) {
      s = (s === undefined || s === null) ? "" : String(s);
      var bytes = utf8Encode(s);
      var ptr = instance.exports.hi_web_alloc(bytes.length + 1);
      if (!ptr) throw new Error("hi_runtime: WASM 堆内存不足（32 MB arena），无法写入字符串");
      var u8 = memU8();
      u8.set(bytes, ptr >>> 0);
      u8[(ptr >>> 0) + bytes.length] = 0;
      return ptr;
    }

    function requireDoc() {
      if (!doc) throw new Error("hi_runtime: 当前环境没有 DOM（Node 下请通过 options.document 注入）");
      return doc;
    }

    function regEl(el) {
      if (!el) return 0;
      if (elementIds) {
        var h = elementIds.get(el);
        if (h) return h;
        h = elements.length;
        elements.push(el);
        elementIds.set(el, h);
        return h;
      }
      for (var i = 1; i < elements.length; i++) {
        if (elements[i] === el) return i;
      }
      elements.push(el);
      return elements.length - 1;
    }

    function getEl(h) {
      return elements[h >>> 0] || null;
    }

    function reportError(e) {
      if (options.onError) {
        try { options.onError(e); return; } catch (ignore) { /* fallthrough */ }
      }
      if (typeof console !== "undefined" && console.error) console.error(e);
    }

    function dispatchI64(clo, arg) {
      if (!clo) return 0;
      try {
        var r = instance.exports.hi_web_dispatch_i64(clo >>> 0, arg >>> 0);
        return typeof r === "bigint" ? Number(r) : r;
      } catch (e) {
        reportError(e);
        return 0;
      }
    }

    function dispatchStr(clo, arg) {
      if (!clo) return 0;
      return instance.exports.hi_web_dispatch_str(clo >>> 0, arg >>> 0) >>> 0;
    }

    function addListener(target, ev, fn) {
      if (!target || !target.addEventListener) return 0;
      target.addEventListener(ev, fn);
      var id = listeners.length;
      listeners.push({ target: target, ev: ev, fn: fn });
      return id;
    }

    function removeListener(id) {
      var l = listeners[id >>> 0];
      if (!l) return;
      if (l.target && l.target.removeEventListener) l.target.removeEventListener(l.ev, l.fn);
      listeners[id >>> 0] = null;
    }

    function storageOf(session) {
      if (!win) throw new Error("hi_runtime: 当前环境没有 localStorage / sessionStorage");
      try {
        var s = session ? win.sessionStorage : win.localStorage;
        if (!s) throw new Error("unavailable");
        return s;
      } catch (e) {
        throw new Error("hi_runtime: 浏览器禁用了本地存储（localStorage / sessionStorage）");
      }
    }

    function getSignalSubs(s) {
      if (!s.subs) s.subs = [];
      return s.subs;
    }

    function detachComponent(comp) {
      for (var i = 0; i < comp.deps.length; i++) {
        var arr = getSignalSubs(comp.deps[i]);
        for (var j = arr.length - 1; j >= 0; j--) {
          if (arr[j] === comp) arr.splice(j, 1);
        }
      }
      comp.deps = [];
    }

    function renderComponent(comp) {
      if (!comp || comp.dead) return;
      if (!comp.root) throw new Error("hi_runtime: 组件挂载点不存在");
      detachComponent(comp);
      var prev = currentComp;
      currentComp = comp;
      var ptr = 0;
      try {
        ptr = dispatchStr(comp.viewClo, 0);
      } finally {
        currentComp = prev;
      }
      var html = ptr ? readStr(ptr) : "";
      if (typeof comp.root.innerHTML === "string") {
        comp.root.innerHTML = html;
      } else {
        comp.root.textContent = html;
      }
    }

    function scheduleComponent(comp) {
      if (comp.dead || comp.pending) return;
      comp.pending = true;
      var runIt = function () {
        comp.pending = false;
        try {
          renderComponent(comp);
        } catch (e) {
          reportError(e);
        }
      };
      if (typeof Promise !== "undefined") Promise.resolve().then(runIt);
      else setTimeout(runIt, 0);
    }

    function mountComponent(rootEl, viewClo) {
      if (!rootEl) throw new Error("hi_runtime: 组件挂载点不存在");
      if (!viewClo) throw new Error("hi_runtime: ui_mount 的视图函数为空");
      var comp = { root: rootEl, viewClo: viewClo >>> 0, deps: [], pending: false, dead: false };
      var h = components.length;
      components.push(comp);
      renderComponent(comp);
      return h;
    }

    function currentRoute() {
      var h = (win && win.location && win.location.hash) ? win.location.hash : "";
      if (h.charAt(0) === "#") h = h.substring(1);
      if (!h) h = "/";
      if (h.charAt(0) !== "/") h = "/" + h;
      return h;
    }

    function resolveJsPath(name) {
      var parts = String(name).split(".");
      var fn = globalObj;
      var ctx = globalObj;
      for (var i = 0; i < parts.length; i++) {
        if (fn === null || fn === undefined) return { ctx: null, fn: null };
        ctx = fn;
        fn = fn[parts[i]];
      }
      return { ctx: ctx, fn: fn };
    }

    var env = {};
    env.hi_wasm_write = function (ptr, len) {
      if (!instance || len <= 0) return;
      var mem = new Uint8Array(instance.exports.memory.buffer, ptr, len);
      onWrite(utf8Decode(mem));
    };

    /* ---------------- DOM ---------------- */
    env.hi_web_query = function (selPtr) {
      return regEl(requireDoc().querySelector(readStr(selPtr)));
    };
    env.hi_web_query_count = function (selPtr) {
      return requireDoc().querySelectorAll(readStr(selPtr)).length;
    };
    env.hi_web_query_nth = function (selPtr, idx) {
      var list = requireDoc().querySelectorAll(readStr(selPtr));
      return regEl(list[idx >>> 0] || null);
    };
    env.hi_web_by_id = function (idPtr) {
      return regEl(requireDoc().getElementById(readStr(idPtr)));
    };
    env.hi_web_body = function () {
      return regEl(requireDoc().body);
    };
    env.hi_web_create = function (tagPtr) {
      return regEl(requireDoc().createElement(readStr(tagPtr)));
    };
    env.hi_web_text_get = function (el) {
      var x = getEl(el);
      return allocStr(x ? (x.textContent || "") : "");
    };
    env.hi_web_text_set = function (el, sPtr) {
      var x = getEl(el);
      if (x) x.textContent = readStr(sPtr);
    };
    env.hi_web_html_get = function (el) {
      var x = getEl(el);
      return allocStr(x ? (x.innerHTML || "") : "");
    };
    env.hi_web_html_set = function (el, sPtr) {
      var x = getEl(el);
      if (x) x.innerHTML = readStr(sPtr);
    };
    env.hi_web_attr_get = function (el, namePtr) {
      var x = getEl(el);
      if (!x || !x.getAttribute) return allocStr("");
      var v = x.getAttribute(readStr(namePtr));
      return allocStr(v === null || v === undefined ? "" : v);
    };
    env.hi_web_attr_set = function (el, namePtr, valPtr) {
      var x = getEl(el);
      if (x && x.setAttribute) x.setAttribute(readStr(namePtr), readStr(valPtr));
    };
    env.hi_web_attr_remove = function (el, namePtr) {
      var x = getEl(el);
      if (x && x.removeAttribute) x.removeAttribute(readStr(namePtr));
    };
    env.hi_web_value_get = function (el) {
      var x = getEl(el);
      return allocStr(x && x.value !== undefined ? x.value : "");
    };
    env.hi_web_value_set = function (el, sPtr) {
      var x = getEl(el);
      if (x) x.value = readStr(sPtr);
    };
    env.hi_web_checked_get = function (el) {
      var x = getEl(el);
      return x && x.checked ? 1 : 0;
    };
    env.hi_web_checked_set = function (el, on) {
      var x = getEl(el);
      if (x) x.checked = !!on;
    };
    env.hi_web_style_set = function (el, propPtr, valPtr) {
      var x = getEl(el);
      if (x && x.style) x.style.setProperty(readStr(propPtr), readStr(valPtr));
    };
    env.hi_web_style_get = function (el, propPtr) {
      var x = getEl(el);
      if (!x || !x.style) return allocStr("");
      var p = readStr(propPtr);
      var v = x.style.getPropertyValue ? x.style.getPropertyValue(p) : x.style[p];
      return allocStr(v || "");
    };
    env.hi_web_class_add = function (el, cPtr) {
      var x = getEl(el);
      if (x && x.classList) x.classList.add(readStr(cPtr));
    };
    env.hi_web_class_remove = function (el, cPtr) {
      var x = getEl(el);
      if (x && x.classList) x.classList.remove(readStr(cPtr));
    };
    env.hi_web_class_toggle = function (el, cPtr) {
      var x = getEl(el);
      if (!x || !x.classList) return 0;
      return x.classList.toggle(readStr(cPtr)) ? 1 : 0;
    };
    env.hi_web_class_has = function (el, cPtr) {
      var x = getEl(el);
      if (!x || !x.classList) return 0;
      return x.classList.contains(readStr(cPtr)) ? 1 : 0;
    };
    env.hi_web_class_set = function (el, sPtr) {
      var x = getEl(el);
      if (x && x.className !== undefined) x.className = readStr(sPtr);
    };
    env.hi_web_append = function (parent, child) {
      var p = getEl(parent), c = getEl(child);
      if (p && c && p.appendChild) p.appendChild(c);
      return child;
    };
    env.hi_web_prepend = function (parent, child) {
      var p = getEl(parent), c = getEl(child);
      if (p && c && p.insertBefore) p.insertBefore(c, p.firstChild);
      return child;
    };
    env.hi_web_remove = function (el) {
      var x = getEl(el);
      if (!x) return;
      if (x.remove) x.remove();
      else if (x.parentNode) x.parentNode.removeChild(x);
    };
    env.hi_web_clear = function (el) {
      var x = getEl(el);
      if (x) x.innerHTML = "";
    };
    env.hi_web_parent = function (el) {
      var x = getEl(el);
      return regEl(x ? x.parentNode : null);
    };
    env.hi_web_focus = function (el) {
      var x = getEl(el);
      if (x && x.focus) x.focus();
    };
    env.hi_web_on = function (el, evPtr, clo) {
      var target = getEl(el);
      if (!target) return 0;
      var ev = readStr(evPtr);
      var fn = function (e) {
        var t = (e && e.target) ? e.target : target;
        dispatchI64(clo, regEl(t));
      };
      return addListener(target, ev, fn);
    };
    env.hi_web_off = function (el, id) {
      removeListener(id);
    };
    env.hi_web_on_delegate = function (rootEl, selPtr, evPtr, clo) {
      var r = getEl(rootEl);
      if (!r) return 0;
      var sel = readStr(selPtr);
      var ev = readStr(evPtr);
      var fn = function (e) {
        var t = e && e.target;
        var m = null;
        if (t && t.closest) m = t.closest(sel);
        else if (t && t.matches) m = t.matches(sel) ? t : null;
        if (!m) return;
        if (r.contains && !r.contains(m) && m !== r) return;
        if (ev === "submit" && e.preventDefault) e.preventDefault();
        dispatchI64(clo, regEl(m));
      };
      return addListener(r, ev, fn);
    };

    /* ---------------- 存储 ---------------- */
    env.hi_web_storage_get = function (keyPtr, session) {
      var v;
      try { v = storageOf(session).getItem(readStr(keyPtr)); } catch (e) { reportError(e); return allocStr(""); }
      return allocStr(v === null || v === undefined ? "" : v);
    };
    env.hi_web_storage_set = function (keyPtr, valPtr, session) {
      try { storageOf(session).setItem(readStr(keyPtr), readStr(valPtr)); } catch (e) { reportError(e); }
    };
    env.hi_web_storage_remove = function (keyPtr, session) {
      try { storageOf(session).removeItem(readStr(keyPtr)); } catch (e) { reportError(e); }
    };
    env.hi_web_storage_clear = function (session) {
      try { storageOf(session).clear(); } catch (e) { reportError(e); }
    };

    /* ---------------- fetch ---------------- */
    env.hi_web_fetch = function (urlPtr, methodPtr, bodyPtr, clo) {
      var url = readStr(urlPtr);
      var method = readStr(methodPtr) || "GET";
      var body = readStr(bodyPtr);
      var h = responses.length;
      var st = { status: 0, text: "", headers: {}, err: "", done: false };
      responses.push(st);
      var fetchFn = options.fetch || (win && win.fetch ? win.fetch.bind(win) :
        (typeof fetch === "function" ? fetch : null));
      var p;
      if (!fetchFn) {
        st.err = "fetch 不可用";
        st.done = true;
        setTimeout(function () { dispatchI64(clo, h); }, 0);
        return h;
      }
      try {
        var opt = { method: method };
        var up = method.toUpperCase();
        if (up !== "GET" && up !== "HEAD") opt.body = body;
        p = fetchFn(url, opt);
      } catch (e) {
        p = Promise.reject(e);
      }
      Promise.resolve(p).then(function (res) {
        var headers = {};
        if (res.headers && res.headers.forEach) {
          res.headers.forEach(function (v, k) { headers[String(k).toLowerCase()] = v; });
        }
        return res.text().then(function (t) {
          st.status = res.status;
          st.headers = headers;
          st.text = t;
          st.done = true;
          dispatchI64(clo, h);
        });
      }).catch(function (err) {
        st.err = String(err && err.message ? err.message : err);
        st.done = true;
        dispatchI64(clo, h);
      });
      return h;
    };
    env.hi_web_fetch_status = function (h) {
      var r = responses[h >>> 0];
      return r ? r.status : 0;
    };
    env.hi_web_fetch_text = function (h) {
      var r = responses[h >>> 0];
      return allocStr(r ? r.text : "");
    };
    env.hi_web_fetch_error = function (h) {
      var r = responses[h >>> 0];
      return allocStr(r ? r.err : "");
    };
    env.hi_web_fetch_header = function (h, namePtr) {
      var r = responses[h >>> 0];
      var n = readStr(namePtr).toLowerCase();
      return allocStr(r && r.headers[n] !== undefined ? r.headers[n] : "");
    };

    /* ---------------- JS 互操作 ---------------- */
    env.hi_web_js_call = function (namePtr, argPtr) {
      var r = resolveJsPath(readStr(namePtr));
      if (typeof r.fn !== "function") throw new Error("hi_runtime: JS 函数不存在: " + readStr(namePtr));
      var out = r.fn.call(r.ctx, readStr(argPtr));
      return allocStr(out === undefined || out === null ? "" : String(out));
    };
    env.hi_web_js_call0 = function (namePtr) {
      var r = resolveJsPath(readStr(namePtr));
      if (typeof r.fn !== "function") throw new Error("hi_runtime: JS 函数不存在: " + readStr(namePtr));
      var out = r.fn.call(r.ctx);
      return allocStr(out === undefined || out === null ? "" : String(out));
    };
    env.hi_web_js_eval = function (codePtr) {
      var out = (0, eval)(readStr(codePtr));
      return allocStr(out === undefined || out === null ? "" : String(out));
    };
    env.hi_web_log = function (sPtr) {
      var s = readStr(sPtr);
      if (options.onLog) options.onLog(s);
      else if (typeof console !== "undefined" && console.log) console.log(s);
    };

    /* ---------------- APP 壳原生桥（0.1.11 / #15） ----------------
     * 壳注入 window.__HI_APP__ = { shell, platform, call(name, arg) }。
     * call 同步返回 { ok: true, value } 或 { ok: false, error }；
     * 失败返回空指针，错误串由 hi_web_native_error() 取回（stdlib/app.hi 封装）。 */
    var lastNativeError = "";
    function nativeHost() {
      if (options.native && typeof options.native.call === "function") return options.native;
      if (win && win.__HI_APP__ && typeof win.__HI_APP__.call === "function") return win.__HI_APP__;
      if (globalObj && globalObj.__HI_APP__ && typeof globalObj.__HI_APP__.call === "function") {
        return globalObj.__HI_APP__;
      }
      return null;
    }
    env.hi_web_has_shell = function () {
      return nativeHost() ? 1 : 0;
    };
    env.hi_web_native_call = function (namePtr, argPtr) {
      lastNativeError = "";
      var host = nativeHost();
      var name = readStr(namePtr);
      if (!host) {
        lastNativeError = "当前环境没有 APP 壳（原生桥不可用）";
        return 0;
      }
      try {
        var res = host.call(name, readStr(argPtr));
        if (res && typeof res === "object") {
          if (res.ok === false) {
            lastNativeError = String(res.error || ("原生调用失败: " + name));
            return 0;
          }
          return allocStr(res.value === undefined || res.value === null ? "" : String(res.value));
        }
        return allocStr(res === undefined || res === null ? "" : String(res));
      } catch (e) {
        lastNativeError = String(e && e.message ? e.message : e);
        return 0;
      }
    };
    env.hi_web_native_error = function () {
      return allocStr(lastNativeError || "");
    };

    /* ---------------- 定时器 ---------------- */
    env.hi_web_timeout = function (ms, clo) {
      var id = setTimeout(function () {
        delete timers[id];
        dispatchI64(clo, 0);
      }, ms >>> 0);
      timers[id] = true;
      return id;
    };
    env.hi_web_clear_timeout = function (id) {
      clearTimeout(id);
      delete timers[id];
    };

    /* ---------------- 路由（hash 路由，file:// 与 http 均可用） ---------------- */
    env.hi_web_route_get = function () {
      return allocStr(currentRoute());
    };
    env.hi_web_route_navigate = function (pathPtr) {
      var p = readStr(pathPtr);
      if (p.charAt(0) !== "/") p = "/" + p;
      if (win && win.location) win.location.hash = "#" + p;
    };
    env.hi_web_route_on = function (clo) {
      if (!win) return 0;
      return addListener(win, "hashchange", function () {
        dispatchI64(clo, 0);
      });
    };
    env.hi_web_route_off = function (id) {
      removeListener(id);
    };

    /* ---------------- 信号 / 组件 ---------------- */
    env.hi_web_signal_new = function (valPtr) {
      var h = signals.length;
      signals.push({ value: readStr(valPtr), subs: [] });
      return h;
    };
    env.hi_web_signal_get = function (h) {
      var s = signals[h >>> 0];
      if (!s) return allocStr("");
      if (currentComp) {
        var arr = getSignalSubs(s);
        if (arr.indexOf(currentComp) < 0) {
          arr.push(currentComp);
          currentComp.deps.push(s);
        }
      }
      return allocStr(s.value);
    };
    env.hi_web_signal_set = function (h, valPtr) {
      var s = signals[h >>> 0];
      if (!s) return;
      var v = readStr(valPtr);
      if (v === s.value) return;
      s.value = v;
      var subs = getSignalSubs(s).slice();
      for (var i = 0; i < subs.length; i++) {
        var sub = subs[i];
        if (sub && sub.root) {
          if (!sub.pending) scheduleComponent(sub);
        } else if (sub && sub.closure) {
          dispatchI64(sub.closure, h >>> 0);
        }
      }
    };
    env.hi_web_signal_sub = function (h, clo) {
      var s = signals[h >>> 0];
      if (!s) return 0;
      var arr = getSignalSubs(s);
      arr.push({ closure: clo >>> 0 });
      return arr.length;
    };
    env.hi_web_ui_mount = function (selPtr, viewClo) {
      var sel = readStr(selPtr);
      var el = requireDoc().querySelector(sel);
      if (!el) throw new Error("hi_runtime: ui_mount 找不到挂载点 " + sel);
      return mountComponent(el, viewClo);
    };
    env.hi_web_ui_mount_el = function (elHandle, viewClo) {
      var el = getEl(elHandle);
      if (!el) throw new Error("hi_runtime: ui_mount_el 的元素句柄无效");
      return mountComponent(el, viewClo);
    };
    env.hi_web_ui_refresh = function (h) {
      var comp = components[h >>> 0];
      if (comp) renderComponent(comp);
    };
    env.hi_web_ui_unmount = function (h) {
      var comp = components[h >>> 0];
      if (!comp) return;
      detachComponent(comp);
      comp.dead = true;
      components[h >>> 0] = null;
    };

    var imports = { env: env };

    function loadModule(bytes) {
      return WebAssembly.compile(bytes).then(function (mod) {
        var wanted = WebAssembly.Module.imports(mod);
        for (var i = 0; i < wanted.length; i++) {
          var imp = wanted[i];
          if (imp.module === "env" && typeof imports.env[imp.name] === "function" &&
              (imp.name === "hi_wasm_write" || imp.name.indexOf("hi_web_") === 0)) {
            continue;
          }
          throw new Error("hi_runtime: WASM 目标不支持该特性（需要原生能力 " + imp.name +
            "；纯计算 / Web 绑定用 use \"dom\" / use \"ui\"，文件 IO / 网络 / 线程不支持）");
        }
        return WebAssembly.instantiate(mod, imports);
      });
    }

    return loadBytes(input).then(function (bytes) {
      return loadModule(bytes);
    }).then(function (inst) {
      instance = inst;
      var exportsObj = instance.exports;
      var entry = exportsObj.hi_main || exportsObj.main;
      if (typeof entry !== "function") {
        throw new Error("hi_runtime: wasm 没有导出入口 hi_main/main");
      }
      if (entry.length >= 2) entry(0, 0); else entry();
      return {
        instance: instance,
        exports: exportsObj,
        allocString: allocStr,
        readString: readStr
      };
    });
  }

  return { run: run };
});
