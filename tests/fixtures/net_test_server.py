#!/usr/bin/env python3
"""Hi 网络内置确定性测试服务器：固定端口 + 固定响应，便于双编译器对照。"""
import http.server
import socketserver
import sys

PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 18765

class Handler(http.server.BaseHTTPRequestHandler):
    def _send(self, code, body: bytes):
        self.send_response(code)
        self.send_header("Content-Type", "text/plain; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        if self.path == "/hello":
            self._send(200, b"HELLO_FROM_HI_NET")
        elif self.path == "/notfound":
            self._send(404, b"NOT_FOUND_BODY")
        elif self.path == "/binary":
            self._send(200, bytes(range(1, 256)))
        else:
            self._send(200, b"OK:" + self.path.encode())

    def do_POST(self):
        n = int(self.headers.get("Content-Length", "0"))
        data = self.rfile.read(n)
        self._send(200, b"ECHO:" + data)

    def log_message(self, *args):
        pass

with socketserver.TCPServer(("127.0.0.1", PORT), Handler) as httpd:
    print(f"READY {PORT}", flush=True)
    httpd.serve_forever()
