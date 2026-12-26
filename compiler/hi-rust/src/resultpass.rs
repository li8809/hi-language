//! 0.2 #10：Result<T, E> 与 `?` 的源码级降级 pass。
//!
//! 设计（与 hic 端 `rp_*` 完全同构）：
//!   - 类型 `Result<T, E>` 在类型位置重写为 `int`（不透明句柄，值语义、可复制）；
//!   - `ok(x)` / `err(x)` 按实参类型重写为运行时包装函数调用
//!     （int / float 位模式 / str / bool）；
//!   - `x = f(...)?`（或 `x: T = f(...)?` / `f(...)?` 语句）降级为：
//!         __hi_res_tmpN = f(...)
//!         if not is_ok(__hi_res_tmpN):
//!             return __hi_res_tmpN
//!         x = unwrap_<T>(__hi_res_tmpN)
//!   - 源码前置一组包装 def（`is_ok` / `is_err` / `unwrap_*` / `free_result`），
//!     运行时本体在 `stdlib/native_rt.ll`（`hi_res_*`，两端共用）。
//!
//! 无 `Result<` / `ok(` / `err(` / `?` 的源码逐字恒等返回（自举本体走此分支）。

use std::collections::HashMap;

const PRELUDE: &str = "\
# ---- Hi Result 运行时（编译器自动注入）：Result<T, E> / ? ----
extern \"hi_res_ok_int\" __hi_res_ok_int_raw(v: int) -> int
def __hi_rt_res_ok_int(v: int) -> int:
    __r: int = __hi_res_ok_int_raw(v)
    return __r
extern \"hi_res_ok_fb\" __hi_res_ok_fb_raw(v: int) -> int
def __hi_rt_res_ok_fb(v: int) -> int:
    __r: int = __hi_res_ok_fb_raw(v)
    return __r
extern \"hi_res_ok_str\" __hi_res_ok_str_raw(s: str) -> int
def __hi_rt_res_ok_str(s: str) -> int:
    __r: int = __hi_res_ok_str_raw(s)
    return __r
extern \"hi_res_ok_bool\" __hi_res_ok_bool_raw(v: int) -> int
def __hi_rt_res_ok_bool(v: bool) -> int:
    __b: int = 0
    if v:
        __b = 1
    __r: int = __hi_res_ok_bool_raw(__b)
    return __r
extern \"hi_res_err_int\" __hi_res_err_int_raw(v: int) -> int
def __hi_rt_res_err_int(v: int) -> int:
    __r: int = __hi_res_err_int_raw(v)
    return __r
extern \"hi_res_err_str\" __hi_res_err_str_raw(s: str) -> int
def __hi_rt_res_err_str(s: str) -> int:
    __r: int = __hi_res_err_str_raw(s)
    return __r
extern \"hi_res_err_bool\" __hi_res_err_bool_raw(v: int) -> int
def __hi_rt_res_err_bool(v: bool) -> int:
    __b: int = 0
    if v:
        __b = 1
    __r: int = __hi_res_err_bool_raw(__b)
    return __r
extern \"hi_res_is_ok\" __hi_res_is_ok_raw(r: int) -> int
def is_ok(r: int) -> bool:
    __b: int = __hi_res_is_ok_raw(r)
    return __b != 0
extern \"hi_res_is_err\" __hi_res_is_err_raw(r: int) -> int
def is_err(r: int) -> bool:
    __b: int = __hi_res_is_err_raw(r)
    return __b != 0
extern \"hi_res_val_int\" __hi_res_val_int_raw(r: int) -> int
def unwrap_int(r: int) -> int:
    __r: int = __hi_res_val_int_raw(r)
    return __r
extern \"hi_res_val_fb\" __hi_res_val_fb_raw(r: int) -> int
def unwrap_float(r: int) -> float:
    __b: int = __hi_res_val_fb_raw(r)
    return fval(__b)
extern \"hi_res_val_str\" __hi_res_val_str_raw(r: int) -> str
def unwrap_str(r: int) -> str:
    __r: str = __hi_res_val_str_raw(r)
    return __r
extern \"hi_res_val_bool\" __hi_res_val_bool_raw(r: int) -> int
def unwrap_bool(r: int) -> bool:
    __b: int = __hi_res_val_bool_raw(r)
    return __b != 0
extern \"hi_res_get_err_int\" __hi_res_get_err_int_raw(r: int) -> int
def unwrap_err_int(r: int) -> int:
    __r: int = __hi_res_get_err_int_raw(r)
    return __r
extern \"hi_res_get_err_str\" __hi_res_get_err_str_raw(r: int) -> str
def unwrap_err_str(r: int) -> str:
    __r: str = __hi_res_get_err_str_raw(r)
    return __r
extern \"hi_res_free\" __hi_res_free_raw(r: int) -> int
def free_result(r: int) -> int:
    __r: int = __hi_res_free_raw(r)
    return __r
";

fn is_ident_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

fn is_ident_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_'
}

/// 跳过字符串字面量（i 指向开引号），返回闭引号之后的位置。
fn skip_str(b: &[u8], mut i: usize) -> usize {
    let n = b.len();
    if i >= n || b[i] != b'"' {
        return i;
    }
    i += 1;
    while i < n {
        if b[i] == b'\\' && i + 1 < n {
            i += 2;
            continue;
        }
        if b[i] == b'"' {
            return i + 1;
        }
        i += 1;
    }
    n
}

/// 拆分行内注释（`#` 到行尾，跳过字符串）。返回（代码, 含 # 的注释或空串）。
fn split_comment(line: &str) -> (&str, &str) {
    let b = line.as_bytes();
    let n = b.len();
    let mut i = 0usize;
    while i < n {
        let c = b[i];
        if c == b'"' {
            i = skip_str(b, i);
            continue;
        }
        if c == b'#' {
            return (&line[..i], &line[i..]);
        }
        i += 1;
    }
    (line, "")
}

/// 是否含触发 pass 的语法（跳过字符串与注释）。
pub fn needs_pass(src: &str) -> bool {
    let b = src.as_bytes();
    let n = b.len();
    let mut i = 0usize;
    while i < n {
        let c = b[i];
        if c == b'"' {
            i = skip_str(b, i);
            continue;
        }
        if c == b'#' {
            while i < n && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if c == b'?' {
            return true;
        }
        if is_ident_start(c) {
            let st = i;
            while i < n && is_ident_char(b[i]) {
                i += 1;
            }
            let w = &src[st..i];
            let is_word = w == "Result" || w == "ok" || w == "err" || w == "is_ok" || w == "is_err"
                || w == "unwrap_int" || w == "unwrap_float" || w == "unwrap_str"
                || w == "unwrap_bool" || w == "unwrap_err_int" || w == "unwrap_err_str"
                || w == "free_result";
            if is_word {
                let mut p = i;
                while p < n && (b[p] == b' ' || b[p] == b'\t') {
                    p += 1;
                }
                let nc = if p < n { b[p] } else { 0 };
                if w == "Result" {
                    if nc == b'<' {
                        return true;
                    }
                } else if nc == b'(' {
                    return true;
                }
            }
            continue;
        }
        i += 1;
    }
    false
}

/// 把 `Result<...>` 类型片段替换为 `int`（支持嵌套尖括号）。
pub fn rw_result_types(code: &str) -> String {
    let b = code.as_bytes();
    let n = b.len();
    let mut out = String::with_capacity(code.len());
    let mut i = 0usize;
    while i < n {
        let c = b[i];
        if c == b'"' {
            let j = skip_str(b, i);
            out.push_str(&code[i..j]);
            i = j;
            continue;
        }
        if is_ident_start(c) {
            let st = i;
            while i < n && is_ident_char(b[i]) {
                i += 1;
            }
            let w = &code[st..i];
            if w == "Result" {
                let mut p = i;
                while p < n && (b[p] == b' ' || b[p] == b'\t') {
                    p += 1;
                }
                if p < n && b[p] == b'<' {
                    let mut depth = 0i32;
                    let mut q = p;
                    let mut end = None;
                    while q < n {
                        let d = b[q];
                        if d == b'"' {
                            q = skip_str(b, q);
                            continue;
                        }
                        if d == b'<' {
                            depth += 1;
                        } else if d == b'>' {
                            depth -= 1;
                            if depth == 0 {
                                end = Some(q + 1);
                                break;
                            }
                        }
                        q += 1;
                    }
                    if let Some(e) = end {
                        out.push_str("int");
                        i = e;
                        continue;
                    }
                }
            }
            out.push_str(w);
            continue;
        }
        out.push(c as char);
        i += 1;
    }
    out
}

/// 解析 `Result<T, E>` 的 T（首个顶层逗号前，去空白）。非 Result 返回 None。
pub fn result_payload(ty: &str) -> Option<String> {
    let t = ty.trim();
    if !t.starts_with("Result") {
        return None;
    }
    let rest = t[6..].trim_start();
    if !rest.starts_with('<') {
        return None;
    }
    let b = rest.as_bytes();
    let mut depth = 0i32;
    let mut start = 1usize;
    let mut i = 1usize;
    let mut comma = None;
    while i < b.len() {
        let c = b[i];
        if c == b'<' {
            depth += 1;
        } else if c == b'>' {
            if depth == 0 {
                if comma.is_none() {
                    comma = Some(i);
                }
                break;
            }
            depth -= 1;
        } else if c == b',' && depth == 0 && comma.is_none() {
            comma = Some(i);
        }
        i += 1;
    }
    let end = comma.unwrap_or(i);
    let inner = rest[start..end].trim();
    start = 0;
    let _ = start;
    if inner.is_empty() {
        None
    } else {
        Some(inner.to_string())
    }
}

/// 0.1.19 BUG-003: 提取 Result<T, E> 的 E 类型，使 err(...) 严格按声明签名包装，
/// 不再受同文件多个 Result 函数的局部变量推断串味影响。
pub fn result_err_payload(ty: &str) -> Option<String> {
    let t = ty.trim();
    if !t.starts_with("Result") {
        return None;
    }
    let rest = t[6..].trim_start();
    if !rest.starts_with('<') {
        return None;
    }
    let b = rest.as_bytes();
    let mut depth = 0i32;
    let mut comma = None;
    let mut i = 1usize;
    while i < b.len() {
        let c = b[i];
        if c == b'<' {
            depth += 1;
        } else if c == b'>' {
            if depth == 0 {
                break;
            }
            depth -= 1;
        } else if c == b',' && depth == 0 && comma.is_none() {
            comma = Some(i);
        }
        i += 1;
    }
    let c = comma?;
    let mut end = i;
    let mut d = 0i32;
    let mut j = c + 1;
    while j < b.len() {
        let ch = b[j];
        if ch == b'<' { d += 1; }
        else if ch == b'>' {
            if d == 0 { end = j; break; }
            d -= 1;
        }
        j += 1;
    }
    let inner = rest[c + 1..end].trim();
    if inner.is_empty() { None } else { Some(inner.to_string()) }
}

fn norm_type(ty: &str) -> String {
    let t = ty.trim();
    if let Some(p) = result_payload(t) {
        return format!("Result<{}>", p);
    }
    match t {
        "int" | "float" | "bool" | "str" | "void" => t.to_string(),
        _ => {
            if t.starts_with("fn(") {
                "int".to_string()
            } else {
                "int".to_string()
            }
        }
    }
}

fn simple_payload(ty: &str) -> String {
    let t = ty.trim();
    match t {
        "float" => "float".to_string(),
        "bool" => "bool".to_string(),
        "str" => "str".to_string(),
        _ => "int".to_string(),
    }
}

/// 在顶层逗号处切分（尊重 ()[]{}<> 与字符串）。
fn split_top(s: &str, sep: u8) -> Vec<String> {
    let b = s.as_bytes();
    let n = b.len();
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut st = 0usize;
    let mut i = 0usize;
    while i < n {
        let c = b[i];
        if c == b'"' {
            i = skip_str(b, i);
            continue;
        }
        if c == b'(' || c == b'[' || c == b'{' || c == b'<' {
            depth += 1;
        } else if c == b')' || c == b']' || c == b'}' || c == b'>' {
            if depth > 0 {
                depth -= 1;
            }
        } else if c == sep && depth == 0 {
            out.push(s[st..i].to_string());
            st = i + 1;
        }
        i += 1;
    }
    out.push(s[st..].to_string());
    out
}

/// 找到顶层赋值 `=`（排除 == != <= >= += 等与括号内）。
fn find_assign(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    let n = b.len();
    let mut depth = 0i32;
    let mut i = 0usize;
    while i < n {
        let c = b[i];
        if c == b'"' {
            i = skip_str(b, i);
            continue;
        }
        if c == b'(' || c == b'[' || c == b'{' {
            depth += 1;
        } else if c == b')' || c == b']' || c == b'}' {
            if depth > 0 {
                depth -= 1;
            }
        } else if c == b'=' && depth == 0 {
            let prev = if i > 0 { b[i - 1] } else { 0 };
            let next = if i + 1 < n { b[i + 1] } else { 0 };
            if next == b'=' || prev == b'=' || prev == b'!' || prev == b'<' || prev == b'>'
                || prev == b'+' || prev == b'-' || prev == b'*' || prev == b'/' || prev == b'%'
            {
                if next == b'=' {
                    i += 2;
                    continue;
                }
                i += 1;
                continue;
            }
            return Some(i);
        }
        i += 1;
    }
    None
}

/// 拆 `name: Type`，无标注时 type 为 None。
fn split_annotation(lhs: &str) -> (String, Option<String>) {
    let t = lhs.trim();
    if let Some(p) = t.find(':') {
        let name = t[..p].trim().to_string();
        let ty = t[p + 1..].trim().to_string();
        if name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !name.is_empty() {
            return (name, Some(ty));
        }
    }
    (t.to_string(), None)
}

/// 解析 def 行：返回 (函数名, [(参数名, 参数类型)], 返回类型原文)。
fn parse_def(line: &str) -> Option<(String, Vec<(String, String)>, String)> {
    let t = line.trim();
    let t = if let Some(r) = t.strip_prefix("async def ") {
        r
    } else if let Some(r) = t.strip_prefix("def ") {
        r
    } else {
        return None;
    };
    let b = t.as_bytes();
    let n = b.len();
    let mut i = 0usize;
    while i < n && is_ident_char(b[i]) {
        i += 1;
    }
    let name = t[..i].to_string();
    while i < n && b[i] != b'(' {
        i += 1;
    }
    if i >= n {
        return None;
    }
    // 找匹配的 ')'
    let mut depth = 0i32;
    let mut j = i;
    let mut close = None;
    while j < n {
        let c = b[j];
        if c == b'(' {
            depth += 1;
        } else if c == b')' {
            depth -= 1;
            if depth == 0 {
                close = Some(j);
                break;
            }
        } else if c == b'"' {
            j = skip_str(b, j);
            continue;
        }
        j += 1;
    }
    let close = close?;
    let params_raw = &t[i + 1..close];
    let mut params = Vec::new();
    for part in split_top(params_raw, b',') {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        let (pn, pt) = split_annotation(p);
        let ty = pt.unwrap_or_else(|| "int".to_string());
        params.push((pn, ty.trim().to_string()));
    }
    let rest = &t[close + 1..];
    let ret = if let Some(ap) = rest.find("->") {
        let after = &rest[ap + 2..];
        let r = after.trim_end();
        let r = r.trim_end_matches(':').trim();
        r.to_string()
    } else {
        "void".to_string()
    };
    Some((name, params, ret))
}

fn builtin_ret(name: &str) -> Option<&'static str> {
    match name {
        "concat" | "i2s" | "char" | "read_file" | "argv" | "net_recv" | "substr_new"
        | "sval" | "strbuf_str" | "strbuf_new" | "strbuf_append" | "strbuf_push"
        | "strbuf_append_int" | "strbuf_clear" | "dict_get" | "dict_get_or"
        | "dict_keys_join" | "dict_to_json" | "dict_new" | "dict_put" | "dict_del"
        | "alloc_bytes" | "unwrap_str" | "unwrap_err_str" => Some("str"),
        "fval" | "sqrt" | "sin" | "cos" | "tan" | "log" | "log2" | "exp" | "floor"
        | "ceil" | "round" | "absf" | "powf" | "f64" | "unwrap_float" => Some("float"),
        "is_ok" | "is_err" | "unwrap_bool" | "dict_has" => Some("bool"),
        "len" | "byte" | "s2i" | "argc" | "system" | "net_get" | "net_post"
        | "net_status" | "net_listen" | "net_accept" | "net_send" | "net_close"
        | "fbits" | "i32" | "dict_len" | "dict_cap" | "dict_used" | "dict_free"
        | "strbuf_len" | "strbuf_cap" | "strbuf_free" | "write_file" | "unwrap_int"
        | "unwrap_err_int" | "free_result" => Some("int"),
        "print" | "println" | "free_str" | "byte_put" | "exit" => Some("void"),
        _ => None,
    }
}

/// 表达式里是否包含浮点字面量或浮点变量/调用（粗略但足够源码级推断）。
fn expr_has_float(ex: &str, var_ty: &HashMap<String, String>, fn_ret: &HashMap<String, String>) -> bool {
    let b = ex.as_bytes();
    let n = b.len();
    let mut i = 0usize;
    while i < n {
        let c = b[i];
        if c == b'"' {
            i = skip_str(b, i);
            continue;
        }
        if c.is_ascii_digit() {
            while i < n && (b[i].is_ascii_digit() || b[i] == b'_') {
                i += 1;
            }
            if i < n && b[i] == b'.' && i + 1 < n && b[i + 1].is_ascii_digit() {
                return true;
            }
            continue;
        }
        if is_ident_start(c) {
            let st = i;
            while i < n && is_ident_char(b[i]) {
                i += 1;
            }
            let w = &ex[st..i];
            if let Some(t) = var_ty.get(w) {
                if t == "float" {
                    return true;
                }
            }
            if builtin_ret(w) == Some("float") {
                return true;
            }
            if let Some(t) = fn_ret.get(w) {
                if norm_type(t) == "float" {
                    return true;
                }
            }
            continue;
        }
        i += 1;
    }
    false
}

fn has_bool_op(ex: &str) -> bool {
    let b = ex.as_bytes();
    let n = b.len();
    let mut i = 0usize;
    let mut depth = 0i32;
    while i < n {
        let c = b[i];
        if c == b'"' {
            i = skip_str(b, i);
            continue;
        }
        if c == b'(' || c == b'[' || c == b'{' {
            depth += 1;
            i += 1;
            continue;
        }
        if c == b')' || c == b']' || c == b'}' {
            if depth > 0 {
                depth -= 1;
            }
            i += 1;
            continue;
        }
        if depth == 0 {
            if i + 1 < n {
                let two = &b[i..i + 2];
                if two == b"==" || two == b"!=" || two == b"<=" || two == b">=" {
                    return true;
                }
            }
            if c == b'<' || c == b'>' {
                return true;
            }
        }
        if is_ident_start(c) {
            let st = i;
            while i < n && is_ident_char(b[i]) {
                i += 1;
            }
            let w = &ex[st..i];
            if depth == 0 && (w == "and" || w == "or" || w == "not") {
                return true;
            }
            continue;
        }
        i += 1;
    }
    false
}

fn is_number_lit(e: &str) -> bool {
    let mut s = e.trim();
    if let Some(r) = s.strip_prefix('-') {
        s = r.trim();
    }
    if s.is_empty() {
        return false;
    }
    let mut dot = false;
    let mut digit = false;
    for c in s.chars() {
        if c.is_ascii_digit() {
            digit = true;
        } else if c == '.' && !dot {
            dot = true;
        } else if c == 'e' || c == 'E' || c == '+' || c == '-' {
            // 科学计数法：交给粗略判断
            if digit {
                continue;
            } else {
                return false;
            }
        } else {
            return false;
        }
    }
    digit && !s.contains('+') && !(s.contains('-') && !s.starts_with('-'))
}

fn is_ident_only(s: &str) -> bool {
    let b = s.as_bytes();
    if b.is_empty() || !is_ident_start(b[0]) {
        return false;
    }
    b.iter().all(|c| is_ident_char(*c))
}

/// 若 ex 整体是 `name(...)` 调用，返回 name。
fn call_name(ex: &str) -> Option<String> {
    let e = ex.trim();
    let b = e.as_bytes();
    let n = b.len();
    if n == 0 || !is_ident_start(b[0]) {
        return None;
    }
    let mut i = 0usize;
    while i < n && is_ident_char(b[i]) {
        i += 1;
    }
    let name = e[..i].to_string();
    while i < n && (b[i] == b' ' || b[i] == b'\t') {
        i += 1;
    }
    if i >= n || b[i] != b'(' {
        return None;
    }
    // 匹配右括号，且之后无残留
    let mut depth = 0i32;
    let mut j = i;
    while j < n {
        let c = b[j];
        if c == b'"' {
            j = skip_str(b, j);
            continue;
        }
        if c == b'(' {
            depth += 1;
        } else if c == b')' {
            depth -= 1;
            if depth == 0 {
                let tail = e[j + 1..].trim();
                if tail.is_empty() {
                    return Some(name);
                }
                return None;
            }
        }
        j += 1;
    }
    None
}

fn call_inner(ex: &str) -> String {
    let e = ex.trim();
    if let Some(p) = e.find('(') {
        let b = e.as_bytes();
        let mut depth = 0i32;
        let mut i = p;
        let n = b.len();
        let mut end = n;
        while i < n {
            let c = b[i];
            if c == b'"' {
                i = skip_str(b, i);
                continue;
            }
            if c == b'(' {
                depth += 1;
            } else if c == b')' {
                depth -= 1;
                if depth == 0 {
                    end = i;
                    break;
                }
            }
            i += 1;
        }
        if p + 1 <= end {
            return e[p + 1..end].to_string();
        }
    }
    String::new()
}

fn infer_expr(
    ex: &str,
    var_ty: &HashMap<String, String>,
    fn_ret: &HashMap<String, String>,
) -> String {
    let mut e = ex.trim().to_string();
    // 去掉整体包裹的括号
    loop {
        if e.starts_with('(') && e.ends_with(')') {
            let inner = &e[1..e.len() - 1];
            // 确保括号配对
            let b = inner.as_bytes();
            let mut depth = 0i32;
            let mut ok = true;
            let mut i = 0usize;
            while i < b.len() {
                let c = b[i];
                if c == b'"' {
                    i = skip_str(b, i);
                    continue;
                }
                if c == b'(' {
                    depth += 1;
                } else if c == b')' {
                    depth -= 1;
                    if depth < 0 {
                        ok = false;
                        break;
                    }
                }
                i += 1;
            }
            if ok && depth == 0 {
                e = inner.trim().to_string();
                continue;
            }
        }
        break;
    }
    if e.is_empty() {
        return "int".to_string();
    }
    let b = e.as_bytes();
    if b[0] == b'"' || b[0] == b'\'' {
        return "str".to_string();
    }
    if e == "true" || e == "false" {
        return "bool".to_string();
    }
    if is_number_lit(&e) {
        if e.contains('.') || e.contains('e') || e.contains('E') {
            return "float".to_string();
        }
        return "int".to_string();
    }
    if is_ident_only(&e) {
        if let Some(t) = var_ty.get(&e) {
            let t = norm_type(t);
            if t.starts_with("Result<") {
                return "int".to_string();
            }
            return t;
        }
        return "int".to_string();
    }
    if let Some(nm) = call_name(&e) {
        if let Some(r) = fn_ret.get(&nm) {
            let t = norm_type(r);
            if t.starts_with("Result<") {
                return "int".to_string();
            }
            return t;
        }
        if let Some(r) = builtin_ret(&nm) {
            return r.to_string();
        }
        return "int".to_string();
    }
    if has_bool_op(&e) {
        return "bool".to_string();
    }
    if expr_has_float(&e, var_ty, fn_ret) {
        return "float".to_string();
    }
    // 字符串字面量 / 字符串函数调用
    let mut i = 0usize;
    let n = b.len();
    while i < n {
        let c = b[i];
        if c == b'"' {
            return "str".to_string();
        }
        if is_ident_start(c) {
            let st = i;
            while i < n && is_ident_char(b[i]) {
                i += 1;
            }
            let w = &e[st..i];
            if builtin_ret(w) == Some("str") {
                if let Some(t) = fn_ret.get(w) {
                    if norm_type(t) == "str" {
                        return "str".to_string();
                    }
                } else {
                    return "str".to_string();
                }
            }
            continue;
        }
        i += 1;
    }
    "int".to_string()
}

fn rw_constructors(
    code: &str,
    var_ty: &HashMap<String, String>,
    fn_ret: &HashMap<String, String>,
    decl_ok: &str,
    decl_err: &str,
) -> String {
    let b = code.as_bytes();
    let n = b.len();
    let mut out = String::with_capacity(code.len());
    let mut i = 0usize;
    while i < n {
        let c = b[i];
        if c == b'"' {
            let j = skip_str(b, i);
            out.push_str(&code[i..j]);
            i = j;
            continue;
        }
        if is_ident_start(c) {
            let st = i;
            while i < n && is_ident_char(b[i]) {
                i += 1;
            }
            let w = &code[st..i];
            if (w == "ok" || w == "err") && (st == 0 || (b[st - 1] != b'.' && !is_ident_char(b[st - 1])))
            {
                let mut p = i;
                while p < n && (b[p] == b' ' || b[p] == b'\t') {
                    p += 1;
                }
                if p < n && b[p] == b'(' {
                    // 找匹配右括号
                    let mut depth = 0i32;
                    let mut q = p;
                    let mut close = None;
                    while q < n {
                        let d = b[q];
                        if d == b'"' {
                            q = skip_str(b, q);
                            continue;
                        }
                        if d == b'(' {
                            depth += 1;
                        } else if d == b')' {
                            depth -= 1;
                            if depth == 0 {
                                close = Some(q);
                                break;
                            }
                        }
                        q += 1;
                    }
                    if let Some(cl) = close {
                        let inner_raw = &code[p + 1..cl];
                        let inner = rw_constructors(inner_raw, var_ty, fn_ret, decl_ok, decl_err);
                        let inferred = infer_expr(inner.trim(), var_ty, fn_ret);
                        let declared = if w == "ok" { decl_ok } else { decl_err };
                        // 0.1.19 兼容：实参为明确的数字/bool 字面量且与声明 payload 冲突时，
                        // 保留字面量自身类型（历史宽松行为，如 Result<int, str> 中 err(404)），
                        // 其余情况严格按函数声明的 Result<T, E> 包装，避免 BUG-003 推断串味。
                        let e = inner.trim();
                        let lit_conflict = !declared.is_empty()
                            && declared != inferred
                            && (is_number_lit(e) || e == "true" || e == "false");
                        let ty = if !declared.is_empty() && !lit_conflict {
                            declared.to_string()
                        } else {
                            inferred
                        };
                        let call = if w == "ok" {
                            match ty.as_str() {
                                "str" => format!("__hi_rt_res_ok_str({})", inner),
                                "float" => format!("__hi_rt_res_ok_fb(fbits({}))", inner),
                                "bool" => format!("__hi_rt_res_ok_bool({})", inner),
                                _ => format!("__hi_rt_res_ok_int({})", inner),
                            }
                        } else {
                            match ty.as_str() {
                                "str" => format!("__hi_rt_res_err_str({})", inner),
                                "bool" => format!("__hi_rt_res_err_bool({})", inner),
                                _ => format!("__hi_rt_res_err_int({})", inner),
                            }
                        };
                        out.push_str(&call);
                        i = cl + 1;
                        continue;
                    }
                }
            }
            out.push_str(w);
            continue;
        }
        out.push(c as char);
        i += 1;
    }
    out
}

/// 去掉行尾 `?`（跳过字符串），返回 (去掉后的代码, 是否有 ?)。
fn strip_trailing_qmark(code: &str) -> (String, bool) {
    let b = code.as_bytes();
    let n = b.len();
    let mut last = n;
    while last > 0 && (b[last - 1] == b' ' || b[last - 1] == b'\t' || b[last - 1] == b'\r') {
        last -= 1;
    }
    if last == 0 || b[last - 1] != b'?' {
        return (code.to_string(), false);
    }
    // 确认该 ? 不在字符串内
    let mut i = 0usize;
    while i < last - 1 {
        if b[i] == b'"' {
            let j = skip_str(b, i);
            if j > last {
                return (code.to_string(), false);
            }
            i = j;
            continue;
        }
        i += 1;
    }
    let mut s = String::new();
    s.push_str(&code[..last - 1]);
    s.push_str(&code[last..]);
    (s, true)
}

fn rhs_result_payload(
    rhs: &str,
    var_ty: &HashMap<String, String>,
    fn_res_t: &HashMap<String, String>,
    fn_ret: &HashMap<String, String>,
    var_res_t: &HashMap<String, String>,
) -> String {
    let e = rhs.trim();
    if let Some(nm) = call_name(e) {
        if let Some(t) = fn_res_t.get(&nm) {
            return simple_payload(t);
        }
        if nm == "ok" {
            let inner = call_inner(e);
            return simple_payload(&infer_expr(inner.trim(), var_ty, fn_ret));
        }
        return "int".to_string();
    }
    if is_ident_only(e) {
        if let Some(t) = var_res_t.get(e) {
            return simple_payload(t);
        }
    }
    if e.starts_with("ok(") {
        let inner = call_inner(e);
        return simple_payload(&infer_expr(inner.trim(), var_ty, fn_ret));
    }
    "int".to_string()
}

fn unwrap_name(t: &str) -> &'static str {
    match t {
        "float" => "unwrap_float",
        "str" => "unwrap_str",
        "bool" => "unwrap_bool",
        _ => "unwrap_int",
    }
}

/// 主入口：把源码中的 Result / ? 降级。无触发语法时原样返回。
pub fn expand_result(src: &str) -> String {
    if !needs_pass(src) {
        return src.to_string();
    }
    let mut fn_ret: HashMap<String, String> = HashMap::new();
    let mut fn_res_t: HashMap<String, String> = HashMap::new();
    let mut fn_params: HashMap<String, Vec<(String, String)>> = HashMap::new();
    for line in src.split('\n') {
        let (code, _) = split_comment(line);
        if let Some((name, params, ret)) = parse_def(code) {
            fn_params.insert(name.clone(), params);
            if let Some(t) = result_payload(&ret) {
                fn_res_t.insert(name.clone(), simple_payload(&t));
                fn_ret.insert(name, "Result".to_string());
            } else {
                fn_ret.insert(name, norm_type(&ret));
            }
        }
    }

    let mut var_ty: HashMap<String, String> = HashMap::new();
    let mut var_res_t: HashMap<String, String> = HashMap::new();
    let mut decl_ok = String::new();
    let mut decl_err = String::new();
    let mut tmp = 0usize;
    let mut out: Vec<String> = Vec::new();

    for line in src.split('\n') {
        let (code, comment) = split_comment(line);
        let trimmed = code.trim();
        // 首个非空白前导
        let lead = code.len() - code.trim_start().len();
        let indent = &code[..lead.min(code.len())];

        if let Some(def) = parse_def(code) {
            let (name, params, ret) = def;
            var_ty.clear();
            var_res_t.clear();
            decl_ok = result_payload(&ret).map(|t| simple_payload(&t)).unwrap_or_default();
            decl_err = result_err_payload(&ret).map(|t| simple_payload(&t)).unwrap_or_default();
            if let Some(ps) = fn_params.get(&name) {
                for (pn, pt) in ps {
                    if let Some(t) = result_payload(pt) {
                        var_ty.insert(pn.clone(), "int".to_string());
                        var_res_t.insert(pn.clone(), simple_payload(&t));
                    } else {
                        var_ty.insert(pn.clone(), norm_type(pt));
                    }
                }
            }
            let mut nl = rw_result_types(code);
            if !comment.is_empty() {
                nl.push_str(comment);
            }
            out.push(nl);
            continue;
        }

        if trimmed.is_empty() {
            out.push(line.to_string());
            continue;
        }

        // 1) 处理行尾 `?`
        let (code_noq, has_q) = strip_trailing_qmark(code);
        if has_q {
            let (lhs_opt, rhs_raw) = match find_assign(&code_noq) {
                Some(p) => (Some(code_noq[..p].trim().to_string()), code_noq[p + 1..].trim().to_string()),
                None => (None, code_noq.trim().to_string()),
            };
            let rhs = rw_constructors(&rhs_raw, &var_ty, &fn_ret, &decl_ok, &decl_err);
            let rhs = rw_result_types(&rhs);
            let tname = format!("__hi_res_tmp{}", tmp);
            tmp += 1;
            if let Some(lhs_s) = lhs_opt {
                let (vname, ann) = split_annotation(&lhs_s);
                let t: String = if let Some(a) = &ann {
                    let a = rw_result_types(a);
                    if let Some(p) = result_payload(a.trim()) {
                        simple_payload(&p)
                    } else {
                        simple_payload(&a)
                    }
                } else {
                    rhs_result_payload(&rhs_raw, &var_ty, &fn_res_t, &fn_ret, &var_res_t)
                };
                let lhs_rw = rw_result_types(&lhs_s);
                out.push(format!("{}{} = {}", indent, tname, rhs));
                out.push(format!("{}if not is_ok({}):", indent, tname));
                out.push(format!("{}    return {}", indent, tname));
                out.push(format!("{}{} = {}({})", indent, lhs_rw, unwrap_name(&t), tname));
                var_ty.insert(vname.clone(), simple_payload(&t));
                var_res_t.remove(&vname);
                if !comment.is_empty() {
                    if let Some(last) = out.last_mut() {
                        last.push_str(comment);
                    }
                }
            } else {
                out.push(format!("{}{} = {}", indent, tname, rhs));
                out.push(format!("{}if not is_ok({}):", indent, tname));
                out.push(format!("{}    return {}", indent, tname));
                if !comment.is_empty() {
                    if let Some(last) = out.last_mut() {
                        last.push_str(comment);
                    }
                }
            }
            continue;
        }

        // 2) 普通行：类型重写 + 构造器重写
        let rw = rw_constructors(code, &var_ty, &fn_ret, &decl_ok, &decl_err);
        let rw = rw_result_types(&rw);

        // 先记录变量类型（用原始行 + 旧环境推断 RHS）
        if let Some(p) = find_assign(code) {
            let lhs_s = code[..p].trim().to_string();
            let rhs_s = code[p + 1..].trim().to_string();
            let (vname, ann) = split_annotation(&lhs_s);
            if is_ident_only(&vname) {
                if let Some(a) = &ann {
                    if let Some(pt) = result_payload(a) {
                        var_ty.insert(vname.clone(), "int".to_string());
                        var_res_t.insert(vname.clone(), simple_payload(&pt));
                    } else if is_ident_only(a) || a.contains('<') || a.contains('[') || a.starts_with("fn(") {
                        var_ty.insert(vname.clone(), norm_type(a));
                        var_res_t.remove(&vname);
                    } else {
                        var_ty.insert(vname.clone(), norm_type(a));
                        var_res_t.remove(&vname);
                    }
                } else {
                    let inf = infer_expr(&rhs_s, &var_ty, &fn_ret);
                    // RHS 若是 Result 函数返回值，记录 payload
                    let is_res_call = call_name(&rhs_s)
                        .map(|n| fn_res_t.contains_key(&n))
                        .unwrap_or(false);
                    if is_res_call {
                        var_ty.insert(vname.clone(), "int".to_string());
                        var_res_t.insert(
                            vname.clone(),
                            fn_res_t.get(&call_name(&rhs_s).unwrap()).cloned().unwrap_or_else(|| "int".to_string()),
                        );
                    } else if is_ident_only(&rhs_s) && var_res_t.contains_key(&rhs_s) {
                        let t = var_res_t.get(&rhs_s).cloned().unwrap_or_else(|| "int".to_string());
                        var_ty.insert(vname.clone(), "int".to_string());
                        var_res_t.insert(vname.clone(), t);
                    } else {
                        var_ty.insert(vname.clone(), inf);
                        var_res_t.remove(&vname);
                    }
                }
            }
        }
        let mut nl = rw;
        if !comment.is_empty() {
            nl.push_str(comment);
        }
        out.push(nl);
    }

    let mut res = String::new();
    res.push_str(PRELUDE);
    res.push_str(&out.join("\n"));
    res
}
