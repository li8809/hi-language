#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""0.2 #12 HTTP 服务栈 + 线程池 双端验证。

覆盖：
  离线（双编译器编译运行、stdout 逐字一致）：
    1. URL 编解码 / query / form / Content-Type 推断 / 状态原因短语
    2. 请求解析：请求行、头部小写化、keep-alive/close、HTTP/1.0、Content-Length、chunked
    3. 解析错误：畸形请求 400、非法 Content-Length、chunked 的 more/ok/bad 状态
    4. 路由：静态 / :param / 多参数 / 通配 *、404、405 + Allow 聚合
    5. dispatch：handler(id, req) 调用、404/405 响应、JSON/HTML/Text/Header 响应构造
    6. multipart：boundary 提取、普通字段、文件字段与 filename
    7. 响应对象：resp_new/status/body/ct/header/json/html/text/file（存在/缺失文件）
  实时（真实 socket 客户端驱动服务进程，双端各自验证）：
    8. 基本请求 + keep-alive 多请求同连接 + 管线化
    9. 中间件链（X-MW / X-Auth 包装、鉴权 403）
   10. POST 表单 / chunked 请求体 / 回显
   11. 404 / 405 Allow / 431 头部过大 / 413 请求体过大 / 400 畸形请求
   12. 慢连接超时踢出（500ms 超时内关闭）
   13. 线程池并发（2 worker 处理 4 个并发慢请求）
   14. 优雅退出（SIGTERM：等待在途请求完成、进程退出 0 并打印 stopped）
   15. chunked 流式响应（http_stream_begin/write/end）

用法：
    python3 tests/verify_http_0.1.8.py [--hi bin/hi_v0.1.18] [--hic bin/hic_v0.1.18] [-v]
"""
import argparse
import os
import signal
import socket
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


CASES = {}

CASES["off01_codec_query"] = """
use "http"

def main():
    print(http_url_encode("a b+c/d?e=f&g"))
    print(http_url_decode_q("a%20b+c%2Bd"), "|", http_url_decode_path("a%20b+c"))
    print(http_trim("  hi \\t"), "|", http_lower("HeLLo"), "|", http_reason(404), "|", http_reason(418))
    print(http_content_type("/a/b.html"), http_content_type("x.css"), http_content_type("x.js"), http_content_type("noext"))
    q = "a=1&b=%E4%B8%AD+%E6%96%87&empty=&flag&&x=1+2"
    print(http_query_get(q, "a"), "|", http_query_get(q, "b"), "|", http_query_get(q, "empty"), "|", http_query_get(q, "flag"), "|", http_query_get(q, "x"))
    print(http_query_has(q, "empty"), http_query_has(q, "flag"), http_query_has(q, "missing"), "[" + http_query_get(q, "missing") + "]")
"""

CASES["off02_parse_requests"] = """
use "http"

def main():
    r = http_parse_request("POST /p/a%20b?k=v HTTP/1.1\\r\\nHost: demo\\r\\nConnection: keep-alive\\r\\nContent-Type: application/x-www-form-urlencoded\\r\\nContent-Length: 11\\r\\n\\r\\nname=hi&x=1")
    print(dict_get(r, "ok"), dict_get(r, "method"), dict_get(r, "path"), dict_get(r, "query"), dict_get(r, "keep"))
    print(http_req_header(r, "Host"), "|", http_req_header(r, "connection"), "|", http_form_get(r, "name"), "|", http_form_get(r, "x"))
    r10 = http_parse_request("GET /old HTTP/1.0\\r\\nHost: x\\r\\n\\r\\n")
    print(dict_get(r10, "ok"), dict_get(r10, "keep"))
    r10b = http_parse_request("GET /old HTTP/1.0\\r\\nHost: x\\r\\nConnection: keep-alive\\r\\n\\r\\n")
    print(dict_get(r10b, "keep"))
    rc = http_parse_request("POST /c HTTP/1.1\\r\\nHost: d\\r\\nTransfer-Encoding: chunked\\r\\n\\r\\n4\\r\\nWiki\\r\\n5\\r\\npedia\\r\\n0\\r\\n\\r\\nEXTRA")
    print(dict_get(rc, "ok"), dict_get(rc, "body"), "left=" + dict_get(rc, "leftover"))
    rmid = http_parse_request("GET /mid HTTP/1.1\\r\\nHost: d\\r\\nContent-Length: 0\\r\\n\\r\\nBODY")
    print(dict_get(rmid, "ok"), "[" + dict_get(rmid, "body") + "]", "left=" + dict_get(rmid, "leftover"))
"""

CASES["off03_parse_errors_chunk"] = """
use "http"

def main():
    b1 = http_parse_request("GARBAGE\\r\\n\\r\\n")
    print(dict_get(b1, "ok"), dict_get(b1, "status"))
    b2 = http_parse_request("GET / HTTP/1.1\\r\\nHost: d\\r\\nContent-Length: abc\\r\\n\\r\\n")
    print(dict_get(b2, "ok"), dict_get(b2, "status"))
    b3 = http_parse_request("GET / HTTP/1.1\\r\\nHost: d\\r\\nContent-Length: 5\\r\\n\\r\\nab")
    print(dict_get(b3, "ok"), dict_get(b3, "status"))
    b4 = http_parse_request("POST / HTTP/1.1\\r\\nHost: d\\r\\nTransfer-Encoding: chunked\\r\\n\\r\\nzz\\r\\nabc\\r\\n")
    print(dict_get(b4, "ok"), dict_get(b4, "status"))
    d1 = http_chunk_decode("3\\r\\nabc\\r\\n5\\r\\nde")
    print(dict_get(d1, "state"))
    d2 = http_chunk_decode("3\\r\\nabc\\r\\n0\\r\\n\\r\\nTAIL")
    print(dict_get(d2, "state"), dict_get(d2, "body"), dict_get(d2, "consumed"))
    d3 = http_chunk_decode("zz\\r\\nabc\\r\\n")
    print(dict_get(d3, "state"))
    d4 = http_chunk_decode("3\\r\\nabcd\\r\\n0\\r\\n\\r\\n")
    print(dict_get(d4, "state"))
    d5 = http_chunk_decode("2;ext=1\\r\\nhi\\r\\n0\\r\\nX-T: 1\\r\\n\\r\\n")
    print(dict_get(d5, "state"), dict_get(d5, "body"))
"""

CASES["off04_router_dispatch"] = """
use "http"

def handler(hid: str, req: str) -> str:
    if http_eq(hid, "show"):
        uid = http_req_param(req, "id")
        r = http_resp_new(200, "")
        r = http_resp_json(r, concat("{\\"id\\":\\"", concat(uid, "\\"}")))
        r = http_resp_header(r, "X-Route", http_req_path(req))
        return r
    if http_eq(hid, "create"):
        return http_resp_text(http_resp_new(201, "ignored"), concat("created:", http_req_body(req)))
    if http_eq(hid, "root"):
        return http_resp_html(http_resp_new(200, ""), "<h1>hi</h1>")
    return http_error(404, "nf")

def main():
    t = ""
    t = http_router_add(t, "GET", "/", "root")
    t = http_router_add(t, "GET", "/users/:id", "show")
    t = http_router_add(t, "GET", "/users/:id/posts/:pid", "show")
    t = http_router_add(t, "POST", "/users", "create")
    t = http_router_add(t, "GET", "/static/*", "root")
    m = http_route_match(t, "GET", "/")
    print(dict_get(m, "found"), dict_get(m, "id"), dict_get(m, "status"))
    m = http_route_match(t, "GET", "/users/42/posts/9")
    print(dict_get(m, "id"), http_query_get(dict_get(m, "params"), "id"), http_query_get(dict_get(m, "params"), "pid"))
    m = http_route_match(t, "DELETE", "/users/42")
    print(dict_get(m, "found"), dict_get(m, "status"), dict_get(m, "allow"))
    m = http_route_match(t, "GET", "/static/a/b/c.txt")
    print(dict_get(m, "id"), http_query_get(dict_get(m, "params"), "wildcard"))
    req = http_parse_request("GET /users/42?q=1 HTTP/1.1\\r\\nHost: d\\r\\n\\r\\n")
    resp = http_dispatch(t, handler, req)
    print(dict_get(resp, "status"), dict_get(resp, "ct"), dict_get(resp, "body"), dict_get(resp, "headers"))
    req2 = http_parse_request("DELETE /users/42 HTTP/1.1\\r\\nHost: d\\r\\n\\r\\n")
    resp2 = http_dispatch(t, handler, req2)
    print(dict_get(resp2, "status"), http_req_header(resp2, "Allow"))
    req3 = http_parse_request("GET /nope HTTP/1.1\\r\\nHost: d\\r\\n\\r\\n")
    resp3 = http_dispatch(t, handler, req3)
    print(dict_get(resp3, "status"), dict_get(resp3, "body"))
    req4 = http_parse_request("POST /users HTTP/1.1\\r\\nHost: d\\r\\nContent-Length: 3\\r\\n\\r\\nabc")
    resp4 = http_dispatch(t, handler, req4)
    print(dict_get(resp4, "status"), dict_get(resp4, "body"))
    req5 = http_parse_request("GET / HTTP/1.1\\r\\nHost: d\\r\\n\\r\\n")
    resp5 = http_dispatch(t, handler, req5)
    print(dict_get(resp5, "ct"), dict_get(resp5, "body"))
"""

CASES["off05_multipart"] = """
use "http"

def main():
    ct = "multipart/form-data; boundary=----WebKitFormBoundary"
    body = "------WebKitFormBoundary\\r\\nContent-Disposition: form-data; name=\\"field1\\"\\r\\n\\r\\nvalue1\\r\\n------WebKitFormBoundary\\r\\nContent-Disposition: form-data; name=\\"file\\"; filename=\\"a.txt\\"\\r\\nContent-Type: text/plain\\r\\n\\r\\nFILE-CONTENT\\r\\n------WebKitFormBoundary--\\r\\n"
    print("bnd=" + http_multipart_boundary(ct))
    print("f1=" + http_multipart_get(body, ct, "field1"))
    print("fn=" + http_multipart_filename(body, ct, "file"))
    print("file=" + http_multipart_get(body, ct, "file"))
    print("miss=[" + http_multipart_get(body, ct, "nope") + "]")
"""

CASES["off06_responses_file"] = """
use "http"

def main():
    r1 = http_resp_new(200, "x")
    r1 = http_resp_json(r1, "{\\"k\\":1}")
    r1 = http_resp_header(r1, "X-A", "1")
    print(dict_get(r1, "status"), dict_get(r1, "ct"), dict_get(r1, "body"), dict_get(r1, "headers"))
    r2 = http_resp_html(http_resp_new(200, ""), "<b>x</b>")
    print(dict_get(r2, "ct"), dict_get(r2, "body"))
    r3 = http_resp_text(http_resp_new(200, ""), "plain")
    print(dict_get(r3, "ct"), dict_get(r3, "body"))
    r4 = http_resp_file(http_resp_new(200, ""), "page.html")
    print(dict_get(r4, "ct"), "[" + dict_get(r4, "body") + "]")
    r5 = http_resp_file(http_resp_new(200, ""), "missing.bin")
    print(dict_get(r5, "ct"), "[" + dict_get(r5, "body") + "]")
    r6 = http_resp_status(http_resp_body(r3, "new"), 418)
    print(dict_get(r6, "status"), dict_get(r6, "body"))
"""


SERVER_SRC = """use "http"

def route_dispatcher(hid: str, req: str) -> str:
    if http_eq(hid, "hello"):
        return http_resp_text(http_resp_new(200, "ignored"), "hello")
    if http_eq(hid, "user"):
        uid = http_req_param(req, "id")
        r = http_resp_new(200, "")
        return http_resp_json(r, concat("{\\"id\\":\\"", concat(uid, "\\"}")))
    if http_eq(hid, "echo"):
        b = http_req_body(req)
        return http_resp_text(http_resp_new(200, ""), concat("echo:", b))
    if http_eq(hid, "form"):
        nm = http_form_get(req, "name")
        return http_resp_text(http_resp_new(200, ""), concat("form:", nm))
    if http_eq(hid, "secret"):
        return http_resp_text(http_resp_new(200, ""), "secret-ok")
    if http_eq(hid, "slow"):
        http_sleep_ms(250)
        return http_resp_text(http_resp_new(200, ""), "slow-done")
    return http_error(404, "nf")

def mw_log(next: fn(str) -> str) -> fn(str) -> str:
    return fn(req: str) -> str:
        resp = next(req)
        return http_resp_header(resp, "X-MW", "log")

def mw_auth(next: fn(str) -> str) -> fn(str) -> str:
    return fn(req: str) -> str:
        p = http_req_path(req)
        if http_eq(p, "/secret"):
            if http_eq(http_req_header(req, "X-Token"), "ok") == false:
                return http_error(403, "forbidden")
        resp = next(req)
        return http_resp_header(resp, "X-Auth", "yes")

def base_handler(req: str) -> str:
    routes = ""
    routes = http_router_add(routes, "GET", "/hello", "hello")
    routes = http_router_add(routes, "GET", "/users/:id", "user")
    routes = http_router_add(routes, "POST", "/echo", "echo")
    routes = http_router_add(routes, "POST", "/form", "form")
    routes = http_router_add(routes, "GET", "/secret", "secret")
    routes = http_router_add(routes, "GET", "/slow", "slow")
    return http_dispatch(routes, route_dispatcher, req)

def app_mw(req: str) -> str:
    chain = mw_auth(mw_log(base_handler))
    return chain(req)

def main():
    port = 18098
    if argc() > 1:
        port = s2i(argv(1))
    app = http_app(app_mw)
    t = spawn http_server_run_at(port, 2, 500, 200, 256, app)
    r = http_wait_stop()
    j = join(t)
    print("stopped", j)
"""

STREAM_SRC = """use "http"

def main():
    port = 18097
    if argc() > 1:
        port = s2i(argv(1))
    lfd = net_listen(port)
    if lfd < 0:
        print("bind-fail")
    else:
        cfd = net_accept(lfd)
        if cfd >= 0:
            r = http_set_timeout(cfd, 3000)
            req = http_read_request(cfd, "", 3000, 65536, 8192)
            if dict_get(req, "ok") == "1":
                a = http_stream_begin(cfd, 200, "text/plain; charset=utf-8")
                b = http_stream_write(cfd, "part1:")
                c = http_stream_write(cfd, http_req_path(req))
                d = http_stream_end(cfd)
                print("streamed", a > 0, b > 0, c > 0, d > 0)
            else:
                print("badreq", dict_get(req, "status"))
            net_close(cfd)
        else:
            print("accept-fail")
        net_close(lfd)
"""


def run_cmd(cmd, env, cwd, timeout=120):
    return subprocess.run([str(c) for c in cmd], cwd=str(cwd), env=env,
                          capture_output=True, text=True, timeout=timeout)


def free_port():
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    p = s.getsockname()[1]
    s.close()
    return p


def recv_response(sock):
    data = b""
    while True:
        chunk = sock.recv(4096)
        if not chunk:
            break
        data += chunk
        if b"\r\n\r\n" in data:
            head, body = data.split(b"\r\n\r\n", 1)
            cl = 0
            for line in head.split(b"\r\n")[1:]:
                if line.lower().startswith(b"content-length:"):
                    cl = int(line.split(b":", 1)[1])
            if len(body) >= cl:
                break
    return data


IS_WIN = os.name == "nt"


def start_server(binpath, port, args=None):
    kw = {}
    if IS_WIN:
        # 独立进程组：优雅退出测试用 CTRL_BREAK_EVENT 触发（Windows 无 SIGTERM）
        kw["creationflags"] = subprocess.CREATE_NEW_PROCESS_GROUP
    p = subprocess.Popen([str(binpath)] + (args or []), stdout=subprocess.PIPE,
                         stderr=subprocess.PIPE, text=True, **kw)
    deadline = time.time() + 5.0
    while time.time() < deadline:
        if p.poll() is not None:
            return None
        try:
            s = socket.create_connection(("127.0.0.1", port), timeout=0.2)
            s.close()
            return p
        except OSError:
            time.sleep(0.05)
    p.kill()
    p.communicate()
    return None


def stop_server(p, sig=signal.SIGTERM, timeout=5.0):
    if p is None:
        return -1, "", ""
    try:
        if sig is not None:
            if IS_WIN and sig in (signal.SIGINT, signal.SIGTERM):
                # Windows 下没有信号投递；以控制台 CTRL_BREAK 事件触发 Hi 的
                # SIGTERM 处理器（runtime/win32_compat.c 已桥接）
                p.send_signal(signal.CTRL_BREAK_EVENT)
            else:
                p.send_signal(sig)
        out, err = p.communicate(timeout=timeout)
        return p.returncode, out, err
    except subprocess.TimeoutExpired:
        p.kill()
        out, err = p.communicate()
        return -999, out, err


def live_tests(binpath, port):
    """对单个编译产物跑全部实时用例，返回 [(name, ok, detail)]。"""
    checks = []

    def add(name, ok, detail=""):
        checks.append((name, bool(ok), detail))

    p = start_server(binpath, port, [str(port)])
    if p is None:
        add("启动服务", False, "服务未就绪")
        return checks
    try:
        # 基本 + keep-alive + 中间件 + 404/405
        s = socket.create_connection(("127.0.0.1", port), timeout=3)
        s.sendall(b"GET /hello HTTP/1.1\r\nHost: t\r\nConnection: keep-alive\r\n\r\n")
        r = recv_response(s)
        add("基本请求/中间件头", b"200 OK" in r and b"hello" in r and b"X-MW: log" in r
            and b"X-Auth: yes" in r and b"Connection: keep-alive" in r, r[:200])
        s.sendall(b"GET /users/42?x=1 HTTP/1.1\r\nHost: t\r\nConnection: keep-alive\r\n\r\n")
        r = recv_response(s)
        add("keep-alive 第二请求", b'{"id":"42"}' in r, r[:200])
        s.sendall(b"DELETE /users/42 HTTP/1.1\r\nHost: t\r\nConnection: keep-alive\r\n\r\n")
        r = recv_response(s)
        add("405 + Allow", b"405" in r and b"Allow: GET" in r, r[:200])
        s.sendall(b"GET /nope HTTP/1.1\r\nHost: t\r\nConnection: close\r\n\r\n")
        r = recv_response(s)
        add("404", b"404" in r, r[:200])
        s.close()

        # 管线化
        s = socket.create_connection(("127.0.0.1", port), timeout=3)
        s.sendall(b"GET /hello HTTP/1.1\r\nHost: t\r\nConnection: keep-alive\r\n\r\n"
                  b"GET /users/5 HTTP/1.1\r\nHost: t\r\nConnection: close\r\n\r\n")
        data = b""
        while True:
            c = s.recv(4096)
            if not c:
                break
            data += c
        s.close()
        add("管线化", data.count(b"HTTP/1.1") == 2 and b"hello" in data and b'{"id":"5"}' in data, data[:160])

        # 中间件鉴权
        s = socket.create_connection(("127.0.0.1", port), timeout=3)
        s.sendall(b"GET /secret HTTP/1.1\r\nHost: t\r\nConnection: keep-alive\r\n\r\n")
        r = recv_response(s)
        add("中间件 403", b"403" in r and b"forbidden" in r, r[:200])
        s.sendall(b"GET /secret HTTP/1.1\r\nHost: t\r\nX-Token: ok\r\nConnection: close\r\n\r\n")
        r = recv_response(s)
        add("中间件放行", b"200" in r and b"secret-ok" in r and b"X-Auth: yes" in r, r[:200])
        s.close()

        # POST echo + chunked + form
        s = socket.create_connection(("127.0.0.1", port), timeout=3)
        s.sendall(b"POST /echo HTTP/1.1\r\nHost: t\r\nContent-Length: 10\r\nConnection: close\r\n\r\nhello body")
        r = recv_response(s)
        add("Content-Length 回显", b"echo:hello body" in r, r[:200])
        s.close()

        s = socket.create_connection(("127.0.0.1", port), timeout=3)
        s.sendall(b"POST /echo HTTP/1.1\r\nHost: t\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n"
                  b"5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n")
        r = recv_response(s)
        add("chunked 请求体", b"echo:hello world" in r, r[:200])
        s.close()

        s = socket.create_connection(("127.0.0.1", port), timeout=3)
        fb = b"name=%E5%BC%A0+x"
        s.sendall(b"POST /form HTTP/1.1\r\nHost: t\r\nContent-Type: application/x-www-form-urlencoded\r\n"
                  b"Content-Length: " + str(len(fb)).encode() + b"\r\nConnection: close\r\n\r\n" + fb)
        r = recv_response(s)
        add("表单解码", "form:张 x".encode() in r, r[:200])
        s.close()

        # 431 / 413 / 400
        s = socket.create_connection(("127.0.0.1", port), timeout=3)
        s.sendall(b"GET /hello HTTP/1.1\r\nHost: t\r\nX-Pad: " + b"a" * 400 + b"\r\nConnection: close\r\n\r\n")
        r = recv_response(s)
        add("431 头部过大", b"431" in r, r[:200])
        s.close()

        s = socket.create_connection(("127.0.0.1", port), timeout=3)
        s.sendall(b"POST /echo HTTP/1.1\r\nHost: t\r\nContent-Length: 300\r\nConnection: close\r\n\r\n" + b"x" * 300)
        r = recv_response(s)
        add("413 请求体过大", b"413" in r, r[:200])
        s.close()

        s = socket.create_connection(("127.0.0.1", port), timeout=3)
        s.sendall(b"BADREQUEST\r\n\r\n")
        r = recv_response(s)
        add("400 畸形请求", b"400" in r, r[:200])
        s.close()

        # 慢连接踢出
        s = socket.create_connection(("127.0.0.1", port), timeout=3)
        t0 = time.time()
        s.sendall(b"GET /hello HTTP/1.1\r\nHost: t\r\n")
        try:
            r = recv_response(s)
        except Exception as e:
            r = repr(e).encode()
        elapsed = time.time() - t0
        s.close()
        add("慢连接踢出", elapsed < 2.5 and (r == b"" or b"400" in r or b"408" in r),
            f"{elapsed:.2f}s {r[:80]!r}")

        # 线程池并发
        results = []

        def worker():
            try:
                s2 = socket.create_connection(("127.0.0.1", port), timeout=4)
                s2.sendall(b"GET /slow HTTP/1.1\r\nHost: t\r\nConnection: close\r\n\r\n")
                r2 = recv_response(s2)
                s2.close()
                results.append(b"slow-done" in r2)
            except Exception:
                results.append(False)

        ts = [threading.Thread(target=worker) for _ in range(4)]
        t0 = time.time()
        for t in ts:
            t.start()
        for t in ts:
            t.join()
        elapsed = time.time() - t0
        add("线程池并发", len(results) == 4 and all(results) and elapsed < 2.2, f"{elapsed:.2f}s {results}")

        # 优雅退出 + 在途请求
        resp_holder = {}

        def inflight():
            try:
                s3 = socket.create_connection(("127.0.0.1", port), timeout=4)
                s3.sendall(b"GET /slow HTTP/1.1\r\nHost: t\r\nConnection: close\r\n\r\n")
                r3 = recv_response(s3)
                s3.close()
                resp_holder["r"] = r3
            except Exception as e:
                resp_holder["r"] = repr(e).encode()

        th = threading.Thread(target=inflight)
        th.start()
        time.sleep(0.08)
        rc, out, err = stop_server(p, signal.SIGTERM, 5.0)
        th.join(5.0)
        add("优雅退出/在途完成", rc == 0 and "stopped" in out and b"slow-done" in resp_holder.get("r", b""),
            f"rc={rc} out={out.strip()!r} resp={resp_holder.get('r', b'')[:80]!r} err={err[:100]!r}")
    finally:
        if p.poll() is None:
            p.kill()
            p.communicate()
    return checks


def stream_test(binpath, port):
    # 流式固件只 accept 一次：不能像普通服务那样先探活（探活连接会占掉唯一的 accept）。
    p = subprocess.Popen([str(binpath), str(port)], stdout=subprocess.PIPE,
                         stderr=subprocess.PIPE, text=True)
    try:
        data = b""
        s = None
        deadline = time.time() + 5.0
        while time.time() < deadline:
            try:
                s = socket.create_connection(("127.0.0.1", port), timeout=3)
                break
            except OSError:
                if p.poll() is not None:
                    break
                time.sleep(0.05)
        if s is None:
            p.kill()
            out, err = p.communicate()
            return [("流式响应", False, f"服务未就绪 out={out!r} err={err!r}")]
        s.sendall(b"GET /stream?x=1 HTTP/1.1\r\nHost: t\r\nConnection: close\r\n\r\n")
        while True:
            c = s.recv(4096)
            if not c:
                break
            data += c
        s.close()
        rc, out, err = stop_server(p, None, 5.0)
        head, _, body = data.partition(b"\r\n\r\n")
        want = b"6\r\npart1:\r\n7\r\n/stream\r\n0\r\n\r\n"
        ok = (b"Transfer-Encoding: chunked" in head and b"text/plain" in head
              and body == want and out.strip() == "streamed True True True True" and rc == 0)
        return [("流式响应", ok, f"body={body!r} out={out.strip()!r} rc={rc}")]
    finally:
        if p.poll() is None:
            p.kill()
            p.communicate()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--hi", default=str(ROOT / "bin" / ("hi_v0.1.18" + (".exe" if sys.platform == "win32" else ""))))
    ap.add_argument("--hic", default=str(ROOT / "bin" / ("hic_v0.1.18" + (".exe" if sys.platform == "win32" else ""))))
    ap.add_argument("-v", "--verbose", action="store_true")
    a = ap.parse_args()

    hi, hic = Path(a.hi).resolve(), Path(a.hic).resolve()
    for path in (hi, hic):
        if not path.exists():
            print(f"[错误] 编译器不存在: {path}")
            return 2

    env = dict(os.environ, HI_STDLIB=str(ROOT / "stdlib"))
    total = 0
    passed = 0
    failed = []

    with tempfile.TemporaryDirectory(prefix="hihttp_") as td:
        work = Path(td)
        for name, code in CASES.items():
            total += 1
            src = work / f"{name}.hi"
            src.write_text(code, encoding="utf-8")
            outs, rcs, errs = [], [], []
            for tag, comp in (("hi", hi), ("hic", hic)):
                binp = work / f"{name}_{tag}"
                rb = run_cmd([comp, "build", src, "-o", binp], env, work)
                if rb.returncode != 0:
                    outs.append(None)
                    rcs.append(rb.returncode)
                    errs.append((rb.stdout + rb.stderr)[-200:])
                    continue
                if name == "off06_responses_file":
                    (work / "page.html").write_text("<p>page-file</p>", encoding="utf-8")
                rr = run_cmd([binp], env, work)
                outs.append(rr.stdout)
                rcs.append(rr.returncode)
                errs.append(rr.stderr[-200:])
            same = (rcs[0] == rcs[1] == 0 and outs[0] == outs[1])
            if same:
                passed += 1
                if a.verbose:
                    print(f"  [OK] {name}")
            else:
                failed.append(f"离线:{name}")
                print(f"  [DIFF] {name} rc={rcs}")
                print(f"    hi  out={outs[0]!r} err={errs[0]!r}")
                print(f"    hic out={outs[1]!r} err={errs[1]!r}")

        server_src = work / "http_server.hi"
        server_src.write_text(SERVER_SRC, encoding="utf-8")
        stream_src = work / "http_stream.hi"
        stream_src.write_text(STREAM_SRC, encoding="utf-8")

        for tag, comp in (("hi", hi), ("hic", hic)):
            sb = work / f"server_{tag}"
            rb = run_cmd([comp, "build", server_src, "-o", sb], env, work)
            if rb.returncode != 0:
                total += 1
                failed.append(f"实时:{tag}:server编译")
                print(f"  [ERROR] {tag} server 编译失败: {(rb.stdout + rb.stderr)[-300:]}")
                continue
            tb = work / f"stream_{tag}"
            rb = run_cmd([comp, "build", stream_src, "-o", tb], env, work)
            if rb.returncode != 0:
                total += 1
                failed.append(f"实时:{tag}:stream编译")
                print(f"  [ERROR] {tag} stream 编译失败: {(rb.stdout + rb.stderr)[-300:]}")
                continue
            checks = live_tests(sb, free_port())
            checks += stream_test(tb, free_port())
            for nm, ok, detail in checks:
                total += 1
                if ok:
                    passed += 1
                    if a.verbose:
                        print(f"  [OK] {tag} {nm}")
                else:
                    failed.append(f"实时:{tag}:{nm}")
                    print(f"  [FAIL] {tag} {nm}: {detail}")

    print(f"[HTTP] {passed}/{total} 通过")
    if failed:
        print("  失败:", ", ".join(failed))
    return 0 if not failed else 1


if __name__ == "__main__":
    sys.exit(main())
