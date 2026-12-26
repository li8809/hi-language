# 标准库（57 模块）

Hi 标准库，单一权威副本（`stdlib/`），全部纯 Hi 编写，`hi` 与 `hic` 双端逐字验证。

> **0.1.8 增补**：新增 `buf` / `dict` / `secure` / `errors` 四个模块，
> 分别用于消除 O(n²) 字符串拼接、替代 `map.hi` 的线性写入、补齐安全随机、统一错误码约定。
>
> **0.1.13 增补**：新增 `set` / `heap` / `date` / `log` / `args` 五个模块（40 → 45），
> 并扩充 `string` / `math` / `list` / `stats` / `csv` / `json` 的常用函数；修复 `str_repeat` 负数、
> `lcm(0,0)` 除零、`csv_field` 引号字段与负下标、`json_unescape` Unicode 代理对、`io.file_exists` 崩溃/误报。
> **0.1.16 增补**：对照 C 标准库（`bsearch` 等）、Go 标准库（`net/url`、`crypto/hmac`、`container`）与 Python 标准库
> （`urllib.parse`、`configparser`、`collections.deque`、`bisect`、`textwrap`、`hmac`），新增
> `url` / `ini` / `deque` / `bisect` / `text` / `hmac` 六个自包含模块（45 → 51），全部通过 `hi` / `hic` 双端一致性
> 及 Python 官方标准库差分测试。
>
> **0.1.17 增补**：新增 `base32` / `fnmatch` / `fractions` / `calendar` / `difflib` / `primes` 六个自包含模块
> （51 → 57），分别对照 Python `base64.b32*`、`fnmatch`、`fractions`、`calendar`、`difflib.SequenceMatcher` 与数论工具；
> 全部通过 `hi` / `hic` 双端逐字一致与 Python 标准库差分（`run_all.py` 第 20 组 `stdlib-0117`）。
完整函数签名见 [`docs/用户文档/标准库函数清单.md`](../docs/用户文档/标准库函数清单.md)。

| 模块 | 功能 |
|---|---|
| `math.hi` | 数学运算 |
| `io.hi` | 文件与标准输入输出 |
| `string.hi` | 字符串操作（查找/替换/裁剪/填充/切分/十六进制编解码） |
| `list.hi` | 列表操作 |
| `convert.hi` | 类型转换（`s2i`/`i2s`/`f2s` 等） |
| `sort.hi` | 排序 |
| `stats.hi` | 统计（均值/方差/中位数/最大最小） |
| `bits.hi` | 位运算 |
| `path.hi` | 路径拼接、取目录/文件名/扩展名 |
| `json.hi` | JSON 读写：读取 `json_get_*` / `json_array_*` / `json_path`；写出 `json_quote` / `json_num` / `json_array` / `json_object` |
| `env.hi` | 环境变量读取 |
| `dir.hi` | 目录列举、创建、存在性判断 |
| `net.hi` | 客户端 GET/POST（libcurl）+ 服务端 socket 封装 |
| `map.hi` | 字符串键值容器（`|k=v|...` 编码） |
| `semver.hi` | 语义版本：`ver_cmp` / `ver_satisfies` / `ver_select`（精确 / `*` / 比较 / `^` / `~` / 逗号 AND） |
| `hash.hi` | 字符串哈希：`fnv1a32` / `djb2` / `checksum8` / `hash_pair` / `crc32` / `crc32_hex` |
| `cli.hi` | 命令行解析：`arg_count` / `arg_at` / `has_flag` / `option_value` / `first_positional` |
| `random.hi` | 确定性伪随机：`rng_next` / `rng_below` / `rng_float` / `rng_sequence` / `lcg_next` |
| `csv.hi` | CSV 行解析：`csv_fields` / `csv_field` / `csv_has_quotes` |
| `uuid.hi` | 确定性 UUID v4 风格串：`uuid_from_seed` |
| `time.hi` | 时间换算：`time_hms` / `time_hour` / `time_elapsed` / `time_is_leap` / `time_days_in_month` |
| `regex.hi` | 轻量回溯正则：`regex_match` / `regex_search`（`.` `*` `+` `?` `^` `$` `[a-z]` `[^]` `\d` `\w` `\s`） |
| `clock.hi` | 真实时间与熵源：`now_epoch` / `now_hms` / `entropy_seed`（`extern` 调 C `time`/`getpid`/`clock`） |
| `floatlist.hi` | `[float]` 容器：`flt_sum` / `flt_mean` / `flt_max` / `flt_min` / `flt_dot` / `flt_index_of` / `flt_sum_squares` |
| **`base64.hi`** |（0.1.6）`base64_encode` / `base64_decode` / `base64_encoded_len`，RFC 4648 带 `=` 填充 |
| **`sha256.hi`** |（0.1.6）`sha256_hex` / `sha256_hex_upper`，FIPS 180-4，纯整数实现 |
| **`utf8.hi`** |（0.1.6）`utf8_len` / `utf8_at` / `utf8_byte_len` / `utf8_encode` / `utf8_decode_at` / `utf8_next` / `utf8_valid` / `utf8_prefix` |
| **`format.hi`** |（0.1.6）`fmt_zeropad` / `fmt_spacepad` / `fmt_thousands` / `fmt_percent` / `fmt_bytes` / `fmt_bool` / `fmt_rightpad` |
| **`toml.hi`** |（0.1.6）`toml_get` / `toml_get_text` / `toml_has` / `toml_keys` / `toml_keys_text` / `toml_valid` |
| **`color.hi`** |（0.1.6）24 位真彩色：`rgb` / `rgb_hex` / `hex_rgb` / `hsv_rgb` / `color_hue` / `color_blend` / `color_lighten` / `color_darken` / `color_gray` / `color_distance` / `rainbow_list` / `color_css` / `ansi_fg` / `ansi_bg` |
| **`canvas.hi`** |（0.1.7）纯 Hi 软件光栅画布：`canvas_new` / `canvas_set` / `canvas_rect` / `canvas_frame` / `canvas_line` / `canvas_circle` / `canvas_ring` / `canvas_rects` / `canvas_rects_c` / `canvas_dots` / `canvas_text` / `canvas_blend` / `canvas_rect_blend` / `canvas_to_ppm` / `canvas_to_html` |
| **`svg.hi`** |（0.1.6）SVG 矢量构建：`svg_doc` / `svg_rect` / `svg_circle` / `svg_ring` / `svg_line` / `svg_text` / `svg_path` / `svg_polyline` / `svg_polygon` / `svg_group` / `svg_bars` / `svg_escape` / `svg_save` |
| **`buf.hi`** |（0.1.8+）预分配字符串构建器：`buf_new` / `buf_append` / `buf_append_byte` / `buf_append_int` / `buf_str` / `buf_grow` / `buf_room` / `buf_fits` / `buf_clear` / `buf_ok`；消除循环 `concat` 的 O(n²) |
| **`dict.hi`** |（0.1.8+）哈希探测字典（定长槽 + 墓碑）：`dict_new` / `dict_put` / `dict_get` / `dict_has` / `dict_del` / `dict_keys_join` / `dict_to_json`；3000 键写入比 `map.hi` 快约 90 倍 |
| **`secure.hi`** |（0.1.8+）系统熵源（`arc4random_buf`）与令牌：`secure_bytes` / `secure_u32` / `secure_hex` / `secure_token` / `secure_grouped` / `secure_eq`（常量时间比较） |
| **`errors.hi`** |（0.1.8+）错误码约定：`err_ok` / `err_not_found` / `err_internal` 等常量，`err_is_client` / `err_retryable` 判定，`err_reason` / `err_reason_zh` 文案 |
| **`http.hi`** |（0.2 #12）HTTP/1.1 服务端协议栈 + 路由 + 中间件 + 线程池 + 优雅退出：`http_parse_request` / `http_read_request` / `http_resp_*` / `http_send_response` / `http_stream_*` / `http_router_add` / `http_route_match` / `http_dispatch` / `http_app` / `http_server_run_at` 等，详见 [`docs/技术文档/HTTP服务栈.md`](../docs/技术文档/HTTP服务栈.md) |
| **`dom.hi`** |（0.2 #14 / 0.1.10，仅 wasm 目标）浏览器 DOM 绑定层：查询/创建/文本/HTML/属性/表单/样式/classList/节点/事件（含委托）/localStorage·sessionStorage/fetch/JS 互操作/定时器/hash 路由，详见 [`docs/技术文档/Web绑定与组件框架.md`](../docs/技术文档/Web绑定与组件框架.md) |
| **`ui.hi`** |（0.2 #14 / 0.1.10，仅 wasm 目标）响应式信号与组件：`ui_signal/ui_get/ui_set/ui_watch`、`ui_mount/ui_refresh/ui_unmount`、事件委托 `ui_on`、路由、模板 `ui_esc/ui_attr/ui_h/ui_hc/ui_text` |
| **`app.hi`** |（0.2 #15 / 0.1.11，仅 wasm 目标）APP 壳原生桥：`app_call/app_last_error/app_ok/app_has_shell`、`app_platform/app_shell/app_info/app_has_permission`、`app_store_*`、`app_clipboard_*`、`app_file_read/write/exists/list/remove`、`app_notify/app_log`，详见 [`docs/技术文档/APP壳与原生桥.md`](../docs/技术文档/APP壳与原生桥.md) |
| **`set.hi`** |（0.1.13）字符串集合：`set_new` / `set_add` / `set_has` / `set_del` / `set_len` / `set_clear` / `set_keys` / `set_union` / `set_inter` / `set_diff` / `set_is_subset` / `set_equal` / `set_show` |
| **`heap.hi`** |（0.1.13）二叉堆与堆排序：`heap_push` / `heap_peek` / `heap_pop` / `heap_from` / `heap_sort` |
| **`date.hi`** |（0.1.13）日期计算：`date_is_leap` / `date_days_in_month` / `date_is_valid` / `date_to_days` / `date_year/month/day/weekday` / `date_weekday_name` / `date_iso` / `date_datetime` / `date_add_days_iso` |
| **`log.hi`** |（0.1.13）分级日志：`log_new` / `log_set_level` / `log_get_level` / `log_init` / `log_level_from_str` / `log_level_name` / `log_enabled` / `log_debug/info/warn/error` / `log_kv` |
| **`args.hi`** |（0.1.13）命令行参数：`args_count` / `args_raw` / `args_all` / `args_flag` / `args_opt` / `args_opt_int` / `args_pos_count` / `args_pos` / `args_pos_all` / `args_usage` |
| **`url.hi`** |（0.1.16）URL 编解码与结构拆分：`url_quote` / `url_quote_plus` / `url_unquote` / `url_unquote_plus` / `url_query_count` / `url_query_key` / `url_query_get` / `url_scheme` / `url_host` / `url_port` / `url_path` / `url_query` / `url_fragment` / `url_build` |
| **`ini.hi`** |（0.1.16）INI 配置解析：`ini_get` / `ini_get_int` / `ini_get_bool` / `ini_has_key` / `ini_has_section` / `ini_sections_count` / `ini_section_at` / `ini_keys_count` / `ini_key_at` / `ini_to_json` |
| **`deque.hi`** |（0.1.16）定容环形双端队列：`deque_new` / `deque_from` / `deque_len` / `deque_cap` / `deque_is_empty` / `deque_is_full` / `deque_push_back` / `deque_push_front` / `deque_pop_front` / `deque_pop_back` / `deque_peek_front` / `deque_peek_back` / `deque_clear` / `deque_to_array` |
| **`bisect.hi`** |（0.1.16）二分查找与有序插入：`bisect_left` / `bisect_right` / `bisect_contains` / `bisect_ins_left` / `bisect_ins_right` |
| **`text.hi`** |（0.1.16）文本折行与缩进：`text_wrap` / `text_wrap_count` / `text_indent` / `text_dedent` / `text_trim_lines` |
| **`hmac.hi`** |（0.1.16）HMAC-SHA256：`hmac_sha256_hex` / `hmac_sha256_verify` |
| **`base32.hi`** |（0.1.17）RFC 4648 Base32：`b32_encoded_len` / `b32_encode` / `b32_decode` |
| **`fnmatch.hi`** |（0.1.17）通配符匹配：`fnm_match` / `fnm_count` / `fnm_join`（`*` `?` `[a-z]` `[!0-9]`） |
| **`fractions.hi`** |（0.1.17）精确有理数：`frac_make` / `frac_parse` / `frac_num` / `frac_den` / `frac_add` / `frac_sub` / `frac_mul` / `frac_div` / `frac_inv` / `frac_cmp` / `frac_str` / `frac_float` |
| **`calendar.hi`** |（0.1.17）公历与月历：`cal_is_leap` / `cal_days_in_month` / `cal_days_before_month` / `cal_days_before_year` / `cal_year_days` / `cal_weekday` / `cal_month_day` / `cal_format_month` |
| **`difflib.hi`** |（0.1.17）序列差异：`diff_lcs_len` / `diff_lcs` / `diff_ratio` / `diff_matching_blocks` |
| **`primes.hi`** |（0.1.17）素数与整除：`prm_is_prime` / `prm_next_prime` / `prm_nth_prime` / `prm_divisors` / `prm_factor` / `prm_totient` |

## 使用方式

```bash
# 生产编译器：用 HI_STDLIB 指目录（可多目录，冒号分隔）
HI_STDLIB=stdlib ./bin/hi_v0.1.18 run examples/test_easy.hi

# 自举编译器：启动器自动携带 stdlib
./bin/hic_v0.1.18 run examples/test_easy.hi
```

`hip` 安装的包与 stdlib 可同时可用：`HI_STDLIB="$(hip paths):stdlib"`。

## 编写约定（新增模块请遵守）

1. **纯函数优先**：只依赖内置（`len`/`byte`/`concat`/`i2s`/`s2i`/`byte_put`）与既有模块，不引入新依赖。
2. **形参不释放**：形参是借用，`free_str(形参)` 会破坏调用方；只释放自己 `concat`/`read_file` 出来的串。
3. **单入单出**：函数尽量只有末尾一个 `return`，减少 `hic` 的源码 pass 处理面。
4. **返回数组要显式**：返回 `[int]`/`[str]` 的函数在签名上写明，接收方才能正确注册为数组变量。
5. **`[int]` 字面量初始化避免依赖**：`hic` 下 `[int]` 字面量在部分位置读成 0，常量表用 `if i == n: return K` 链更稳
   （`sha256.hi` 的轮常量即此写法）。
6. **双端验证**：新模块必须加入 `tests/verify_stdlib_dual_v0.1.8.py` 用例，`hi` 与 `hic` 输出逐字一致。
7. **可变容器用「接收–返回」串联**：`cv = canvas_rect(cv, ...)` 是推荐写法。0.1.8 起传参是借用，
   同一画布可以连续当实参传、也可以放进循环（`while i < n: cv = canvas_rect(cv, ...)`），
   不必再改写成批量接口。批量接口（`canvas_rects` 等）仍适合「一次画很多」的场景，减少调用开销。

## 维护注意

- **嵌套 `use`**：双端均支持（`hic` 迭代展开 ≤16 轮，`hi` loader 递归去重）。
- **函数返回数组后直接下标**：`xs = make(n); xs[i]` 双端一致（`hic` 用 `expand_arrays` 前置扫描识别返回数组的函数）。
- **模块内 `extern`**：`hic` 本体在 `use` 全展开之后统一登记，无需启动器注入（0.1.5 起）。
- **列表传参（0.1.8 已统一）**：两端都是借用，`f(xs)` 之后 `xs` 仍可用，不再需要 `clone(xs)` 兜底。
- **数组 `clone`（0.1.13 已统一）**：`hic` 本体 K17 起 `ys = clone(xs)` 生成逐槽复制循环，
  与 `hi` 的深拷贝语义一致：改 `ys` 不影响 `xs`，两端长度与元素都独立。
- **数组别名赋值**：`y = xs` 在 `hic` 下报 `[E14]`；跨端代码统一写 `y = clone(xs)` 或逐元素复制。
- **所有权**：`str` 是 move 语义，多处使用需 `clone()`；不可 `free_str` 形参或字面量（`hi` 的 FREEGUARD 规则）。

## 验证

```bash
python3 tests/verify_stdlib_dual_v0.1.8.py      # 46 组用例，双端逐字一致
python3 tests/stdlib/verify_stdlib_0.1.17.py    # 0.1.17 六模块双端 + Python 差分
python3 run_all.py                              # 含标准库组的全量回归
```
