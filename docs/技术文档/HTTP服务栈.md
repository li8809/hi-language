# HTTP 服务栈（`stdlib/http.hi`）

> 版本 **0.1.15**（复核；特性引入 0.1.12） · 0.2 第五步（#12 / compiler1.7） · 纯 Hi 实现，`hi` / `hic` 双端同一份源码、逐字一致
> 自动校验：`python3 tests/verify_http_0.1.8.py`（40/40）、`python3 run_all.py`（17/17，含 Windows x64 适配）。
> 示例：`examples/http_demo.hi`（离线演示；`./http_demo serve 8080` 可启动真实服务）。

`stdlib/http.hi` 在 `stdlib/net.hi` 的 socket 内置之上提供完整的 HTTP/1.1 **服务端**协议栈：
请求解析、响应构造、路由、中间件链、线程池、连接超时与慢连接踢出、优雅退出。

## 1. 设计约定

- **请求 / 响应对象**是原生 `dict` 句柄（键值均为字符串）。在函数 ABI 里句柄按 `str` 传递，
  对 `dict_*` 内置完全等价；handler / 中间件签名统一用 `str`。
- **请求对象是线程私有的**：随连接请求创建、处理完由连接循环释放；不要跨线程保留。
- **路由表**是不可变字符串（每行 `METHOD|pattern|handler_id\n`），`http_router_add` 返回新表，
  跨线程按值复制，无共享写竞争。
- **响应头**集中在字符串 `"headers"`（`Name: value\r\n` 序列），`Content-Type` 单独存 `"ct"`。
- **优雅退出标志**占用原子槽 `1023`（`@hi_atomics[1023]`，0=运行 1=停止）；其余 `atomic_new`
  从 0 递增分配，正常服务不会触达 1023。
- **超时踢出**：连接 socket 设置 `SO_RCVTIMEO` / `SO_SNDTIMEO`；慢连接（请求头/体迟迟不发完）
  会在 `timeout_ms` 后结束连接（读取超时处返回 400 或直接关闭连接）。

## 2. 快速开始

```hi
use "http"

def handler(hid: str, req: str) -> str:
    if http_eq(hid, "hello"):
        return http_resp_text(http_resp_new(200, ""), "hello")
    if http_eq(hid, "user"):
        uid = http_req_param(req, "id")
        return http_resp_json(http_resp_new(200, ""), concat("{\"id\":\"", concat(uid, "\"}")))
    return http_error(404, "Not Found")

def main():
    routes = ""
    routes = http_router_add(routes, "GET", "/hello", "hello")
    routes = http_router_add(routes, "GET", "/users/:id", "user")
    # 最终处理函数：req 句柄 -> 响应句柄
    # （直接 http_dispatch(routes, handler, req) 也可，handler 的派生用闭包包装）
    app = http_app(fn(req: str) -> str: http_dispatch(routes, handler, req))
    t = spawn http_server_run_at(8080, 4, 5000, 1048576, 16384, app)
    http_wait_stop()
    join(t)
```

## 3. 协议层 API

### 3.1 基础工具

| 函数 | 说明 |
|---|---|
| `http_find(s, needle, start) -> int` | 子串查找，找不到返回 -1 |
| `http_sub(s, start, cnt) -> str` | 截取子串（新堆串） |
| `http_copy(s) -> str` | 复制字符串（共享指针语义下等价 `clone`） |
| `http_eq(a, b) -> bool` | 字符串相等 |
| `http_startswith(s, p) -> bool` / `http_contains(s, sub) -> bool` | 前缀 / 包含 |
| `http_lower(s) -> str` / `http_trim(s) -> str` | 小写 / 去首尾空白 |
| `http_is_digit(c) -> int` / `http_is_number(s) -> int` | 数字判断 |
| `http_url_decode_q(s) -> str` | query 解码（`+` 视为空格，`%XX`） |
| `http_url_decode_path(s) -> str` | 路径解码（`+` 保留） |
| `http_url_encode(s) -> str` | URL 编码（保留 `A-Za-z0-9-_.~`） |
| `http_reason(code) -> str` | 状态码原因短语（常见 2xx/3xx/4xx/5xx，未知返回 `OK`） |
| `http_content_type(path) -> str` | 按扩展名推断 Content-Type（html/css/js/json/svg/png/jpg/jpeg/txt，缺省 `application/octet-stream`） |
| `http_set_timeout(fd, ms) -> int` | 设置 socket 读写超时（`SO_RCVTIMEO`/`SO_SNDTIMEO`） |
| `http_sleep_ms(ms) -> void` / `http_time_s() -> int` | 毫秒睡眠 / 秒级时间戳 |

### 3.2 URL 编码与构造辅助（内部共用）

`http_put64` / `http_hexval` / `http_hexchar` / `http_hex_str` 为底层小工具，一般不直接调用。

## 4. 响应构造与发送

| 函数 | 说明 |
|---|---|
| `http_resp_new(status, body) -> dict` | 新建响应（默认 `text/plain; charset=utf-8`） |
| `http_error(status, msg) -> dict` | 错误响应（正文为 msg） |
| `http_resp_status(r, status)` / `http_resp_body(r, body)` / `http_resp_ct(r, ct)` | 修改字段（返回句柄） |
| `http_resp_header(r, name, value)` | 追加响应头（`name: value\r\n`） |
| `http_resp_json(r, json_text)` / `http_resp_html(r, html)` / `http_resp_text(r, text)` | 设置正文并切 Content-Type |
| `http_resp_file(r, path)` | 读取文件作为正文并推断 Content-Type；文件不存在时正文为空串（不崩溃） |
| `http_send_all(fd, s) -> int` | 完整发送（处理部分写） |
| `http_send_response(fd, resp, keep) -> int` | 发送完整响应（自动 Content-Length / Connection） |
| `http_stream_begin(fd, status, ct) -> int` | 开始 chunked 流式响应头 |
| `http_stream_write(fd, chunk) -> int` | 写入一个 chunk |
| `http_stream_end(fd) -> int` | 写结束块 `0\r\n\r\n` |

> 流式响应直接写 socket fd，适用于自建 `net_listen`/`net_accept` 循环或自定义处理函数；
> `http_send_response` 会把 `status` 为空或 `"0"` 的响应原样发送，中间件链的最终处理函数
> 不要返回 `http_mw_continue()`。

## 5. query / form / multipart

| 函数 | 说明 |
|---|---|
| `http_query_get(query, key) -> str` | 取 query 参数（URL 解码，不存在返回空串） |
| `http_query_has(query, key) -> int` | 是否存在（区分 `key=` 空值与缺失） |
| `http_form_get(req, key) -> str` | 从 `application/x-www-form-urlencoded` 正文解码取值 |
| `http_multipart_boundary(ct) -> str` | 从 `Content-Type` 提取 boundary |
| `http_multipart_get(body, ct, field) -> str` | 取 multipart 字段/文件内容 |
| `http_multipart_filename(body, ct, field) -> str` | 取文件字段的 filename |

## 6. 请求读取与解析

| 函数 | 说明 |
|---|---|
| `http_parse_request(raw) -> dict` | 离线解析完整原始请求（含 chunked） |
| `http_read_request(fd, leftover, timeout_ms, max_body, max_header) -> dict` | 从 socket 读取一个请求（保留管线化 leftover） |
| `http_parse_header_block(hdr) -> dict` | 解析头部块 |
| `http_chunk_decode(raw) -> dict` | chunked 解码状态机：`state = ok / more / bad` |
| `http_bad_req(status) -> dict` | 失败请求对象（`ok="0"`） |

请求字典字段：`ok`（"1"/"0"）、`status`、`method`、`target`、`path`（已解码）、`query`、
`version`、`params`（路由参数）、`keep`（"1"/"0"）、`clen`、`chunked`、`body`、`leftover`、
`headers` 以 `h:<小写名>` 键存放。

访问器：`http_req_method` / `http_req_path` / `http_req_query` / `http_req_body` /
`http_req_header(req, name)`（大小写不敏感）/ `http_req_param(req, name)`（路径参数）。

**限制与错误码**：请求头超过 `max_header` → 431；请求体超过 `max_body` → 413；
畸形请求行 / 非法 Content-Length / 坏 chunk → 400；慢连接读超时 → 关闭连接（已有部分数据时 400）。

## 7. 路由

| 函数 | 说明 |
|---|---|
| `http_router_add(table, method, pattern, handler_id) -> str` | 追加路由 |
| `http_path_match(pattern, path) -> dict` | 路径模板匹配（`:name` 参数、末尾 `*` 通配存入 `wildcard`） |
| `http_route_match(table, method, path) -> dict` | 返回 `found` / `id` / `pattern` / `params` / `allow` / `status` |
| `http_dispatch(routes, handler, req) -> dict` | 路由分发：命中调 `handler(id, req)`；否则 404/405（405 带 `Allow`） |

- `:param` 匹配单个路径段，参数值经 query 编码存放（用 `http_query_get(params, name)` 读取）；
- `*` 只允许出现在末尾，匹配剩余路径；
- 同一路径存在其他 method 时返回 405，并将全部允许方法聚合到 `Allow` 响应头。

## 8. 中间件链

中间件类型是 `fn(str) -> str`（入参与返回都是请求/响应句柄，ABI 上为 `str`）：

```hi
def mw_log(next: fn(str) -> str) -> fn(str) -> str:
    return fn(req: str) -> str:
        resp = next(req)
        return http_resp_header(resp, "X-MW", "log")

def mw_auth(next: fn(str) -> str) -> fn(str) -> str:
    return fn(req: str) -> str:
        if http_eq(http_req_path(req), "/secret"):
            if http_eq(http_req_header(req, "X-Token"), "ok") == false:
                return http_error(403, "forbidden")
        resp = next(req)
        return http_resp_header(resp, "X-Auth", "yes")

def app_entry(req: str) -> str:
    chain = mw_auth(mw_log(base_handler))
    return chain(req)
```

- 组合方式是「包装 next」：工厂函数接收 `next` 闭包，返回新的闭包；
- 中间件可提前短路返回响应（如 401/403/429），否则 `return next(req)` 继续；
- `http_mw_continue()` 返回状态 0 的占位响应，供中间件表达「继续」；
- `http_app(mw)` 把最终中间件包装成 `HttpApp` 交给服务器。

## 9. 服务器、线程池与优雅退出

| 函数 | 说明 |
|---|---|
| `http_server_config(port, workers, timeout_ms, max_body, max_header) -> dict` | 组装配置 |
| `http_server_run_at(port, workers, timeout_ms, max_body, max_header, app) -> int` | 阻塞运行（1~32 worker；0 用默认值） |
| `http_server_run(cfg, app) -> int` | 按配置字典运行 |
| `http_server_stop() -> int` | 置停止标志（程序内主动停止） |
| `http_server_stopping() -> int` / `http_wait_stop() -> int` | 查询停止标志 / 阻塞等待停止 |
| `http_server_reset_stop() -> int` | 复位停止标志 |

- `http_server_run_at` 可被 `spawn` 到后台线程；内部安装 `SIGTERM`/`SIGINT` 处理器（`sig_stop_install()`），
  并监听 `net_listen`（`SO_REUSEADDR`、backlog 128）。
- **worker 模型**：`workers` 个线程递归 `spawn`，共享同一个监听 fd，各自 `net_accept`（带 100ms 超时轮询停止标志）；
  每个连接在 worker 内跑 keep-alive 循环（连接超时生效）。
- **优雅退出**：`http_server_stop()` 或 `SIGTERM`/`SIGINT` 置原子槽 1023 → worker 停止 accept →
  当前在途请求处理完成并回包 → 连接循环退出 → `join` 所有 worker → `http_server_run_at` 返回。
- **Windows 说明**：`std::net` 侧经 `win32_compat.c` 适配——`accept` 超时由 `select` + 非阻塞轮询实现（不受 Win32 `SO_RCVTIMEO` 约束的 `accept` 问题），`setsockopt` 做 Linux → Win32 选项翻译，`signal(15/2)` 由 `SetConsoleCtrlHandler` 桥接：`Ctrl+C` / `CTRL_BREAK_EVENT` / 关闭控制台都会置停止标志，完成与 Linux 相同的优雅退出流程（测试端以 `CREATE_NEW_PROCESS_GROUP` 启动并发送 `CTRL_BREAK_EVENT`）。
- 默认值：`workers=4`（上限 32）、`timeout_ms=5000`、`max_body=1048576`、`max_header=16384`。

## 10. 验证

| 项 | 命令 | 结果 |
|---|---|---|
| HTTP 专项（离线 6 + 实时 14×2） | `python3 tests/verify_http_0.1.8.py` | **40/40** |
| 示例回归 | `python3 tests/verify_examples.py` | **34/34**（含 `http_demo.hi`） |
| 全量回归 | `python3 run_all.py` | **17/17** |
| 自举固定点 | `python3 tests/verify_bootstrap_hic.py` | B == C == D，IR md5 `3131176368d2ad4159cf1bbf4c2d6c3e`（0.1.15） |

实时用例覆盖：keep-alive 多请求、管线化、中间件头与鉴权 403、Content-Length/chunked 请求体、
表单解码、404/405 + Allow、431/413/400、慢连接踢出、2 worker 并发 4 慢请求、SIGTERM 等待在途请求并退出 0、
chunked 流式响应。

## 11. 编译器配套改动（#12）

- `net_listen`：`SO_REUSEADDR`、backlog 8→128、`bind`/`listen` 失败返回 `-1`（不再返回 fd）；
- `net_recv`：`recv()` 返回 -1（含超时）收敛为 `0`，避免负长度写坏堆；
- 新增内置 `sig_stop_install()`：安装 `SIGTERM(15)`/`SIGINT(2)` 处理器，写 `@hi_atomics[1023] = 1`；
- `hi` 加载器：`use` 子模块也会执行原生运行时（dict/strbuf）类型名重写与一次性声明注入；
- `hic`：`hc_run`（闭包/函数类型展开）移到 `use` 展开之后，使模块内 `fn(...)` 形参/字段可用；
  E4 返回类型检查只把「以引号开头」的表达式当作字符串字面量，修复 `return send_all(fd, "0\r\n")` 误报；
- `http_resp_file` 通过 `access(path, R_OK)` 先判存在，避免缺失文件触发 `read_file` 崩溃。
