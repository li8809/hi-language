//! 原生运行时（dict / strbuf）的源码注入与 IR 追加。
//!
//! 0.2 第一步（#8）：dict（开放寻址哈希表）与 strbuf（可增长字符串）
//! 下沉为编译器自带能力。实现分三层：
//!   1. 句柄类型 `dict` / `strbuf` 是不透明指针，在源码层是 `str` 的别名；
//!   2. 所有 API 是内置 extern：`dict_new` / `dict_put` / ... 直接可用，
//!      不需要 `use`，也不需要宿主层写包装；
//!   3. 运行时本体是一份手写的 LLVM IR（`stdlib/native_rt.ll`，由
//!      `runtime/hi_rt.c` + `runtime/gen_rt.py` 生成），只在本程序用到时
//!      追加到输出模块末尾；没用到 dict/strbuf 的程序 IR 一字不变。
//!
//! 两端（Rust hi 与自举 hic）共用同一份 `native_rt.ll`，因此行为逐字一致。

/// 内置函数名（Hi 层可见的名字）。
const RT_NAMES: &[&str] = &[
    "dict_new", "dict_put", "dict_get", "dict_get_or", "dict_has", "dict_del",
    "dict_len", "dict_cap", "dict_used", "dict_free", "dict_keys_join", "dict_to_json",
    "strbuf_new", "strbuf_append", "strbuf_push", "strbuf_append_int",
    "strbuf_str", "strbuf_len", "strbuf_cap", "strbuf_clear", "strbuf_free",
];

/// 内置 extern 声明（(Hi 名, 声明文本)；按实际用到的名字过滤后注入）。
/// 注意 dict_has：C 侧返回 int，Hi 侧包一层 `!= 0` 得到真正的 bool
/// （hic 的 extern 返回值不带 bool 类型标记，直接打印会变成 1/0）。
const EXTERN_DECLS: &[(&str, &str)] = &[
    ("dict_new", "extern \"hi_dict_new\" dict_new(cap: int) -> str"),
    ("dict_put", "extern \"hi_dict_put\" dict_put(d: str, k: str, v: str) -> str"),
    ("dict_get", "extern \"hi_dict_get\" dict_get(d: str, k: str) -> str"),
    ("dict_get_or", "extern \"hi_dict_get_or\" dict_get_or(d: str, k: str, fb: str) -> str"),
    (
        "dict_has",
        "extern \"hi_dict_has\" _hi_dict_has_raw(d: str, k: str) -> int\ndef dict_has(d: str, k: str) -> bool:\n    return _hi_dict_has_raw(d, k) != 0",
    ),
    ("dict_del", "extern \"hi_dict_del\" dict_del(d: str, k: str) -> str"),
    ("dict_len", "extern \"hi_dict_len\" dict_len(d: str) -> int"),
    ("dict_cap", "extern \"hi_dict_cap\" dict_cap(d: str) -> int"),
    ("dict_used", "extern \"hi_dict_used\" dict_used(d: str) -> int"),
    ("dict_free", "extern \"hi_dict_free\" dict_free(d: str) -> int"),
    ("dict_keys_join", "extern \"hi_dict_keys_join\" dict_keys_join(d: str, sep: int) -> str"),
    ("dict_to_json", "extern \"hi_dict_to_json\" dict_to_json(d: str) -> str"),
    ("strbuf_new", "extern \"hi_sbuf_new\" strbuf_new(cap: int) -> str"),
    ("strbuf_append", "extern \"hi_sbuf_append\" strbuf_append(b: str, s: str) -> str"),
    ("strbuf_push", "extern \"hi_sbuf_push\" strbuf_push(b: str, c: int) -> str"),
    ("strbuf_append_int", "extern \"hi_sbuf_append_int\" strbuf_append_int(b: str, n: int) -> str"),
    ("strbuf_str", "extern \"hi_sbuf_str\" strbuf_str(b: str) -> str"),
    ("strbuf_len", "extern \"hi_sbuf_len\" strbuf_len(b: str) -> int"),
    ("strbuf_cap", "extern \"hi_sbuf_cap\" strbuf_cap(b: str) -> int"),
    ("strbuf_clear", "extern \"hi_sbuf_clear\" strbuf_clear(b: str) -> str"),
    ("strbuf_free", "extern \"hi_sbuf_free\" strbuf_free(b: str) -> int"),
];

fn is_ident(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

/// 源码是否用到了原生运行时；若用到，返回「替换类型名 + 前置 extern 声明」后的源码。
/// 没用到时返回 None（调用方保持原文，IR 一字不变）。
fn rewrite_body(src: &str) -> Option<String> {
    let b = src.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(b.len() + 256);
    let mut used: Vec<String> = Vec::new();
    let mut type_used = false;
    let mut i = 0usize;
    let mut in_str = false;
    let mut in_cmt = false;
    while i < b.len() {
        let c = b[i];
        if in_cmt {
            out.push(c);
            if c == b'\n' { in_cmt = false; }
            i += 1;
            continue;
        }
        if in_str {
            if c == b'\\' && i + 1 < b.len() {
                out.push(c);
                out.push(b[i + 1]);
                i += 2;
                continue;
            }
            out.push(c);
            if c == b'"' { in_str = false; }
            i += 1;
            continue;
        }
        if c == b'"' { in_str = true; out.push(c); i += 1; continue; }
        if c == b'#' { in_cmt = true; out.push(c); i += 1; continue; }
        if c.is_ascii_alphabetic() || c == b'_' {
            let start = i;
            while i < b.len() && is_ident(b[i]) { i += 1; }
            let id = &src[start..i];
            // 判断是否处于类型位置：前一个非空白字符是 ':'，或 "->" 的 '>'
            let mut k = out.len();
            while k > 0 && (out[k - 1] == b' ' || out[k - 1] == b'\t') { k -= 1; }
            let mut is_type_pos = false;
            if k > 0 {
                let p = out[k - 1];
                if p == b':' {
                    is_type_pos = true;
                } else if p == b'>' {
                    let mut m = k - 1;
                    while m > 0 && (out[m - 1] == b' ' || out[m - 1] == b'\t') { m -= 1; }
                    if m > 0 && out[m - 1] == b'-' { is_type_pos = true; }
                }
            }
            if (id == "dict" || id == "strbuf") && is_type_pos {
                out.extend_from_slice(b"str");
                type_used = true;
            } else {
                out.extend_from_slice(id.as_bytes());
                if RT_NAMES.contains(&id) && !used.iter().any(|u| u == id) {
                    used.push(id.to_string());
                }
            }
            continue;
        }
        out.push(c);
        i += 1;
    }
    if used.is_empty() && !type_used {
        return None;
    }
    let _ = &used;
    match std::str::from_utf8(&out) {
        Ok(s) => Some(s.to_string()),
        Err(_) => Some(src.to_string()),
    }
}

/// 仅重写类型名（dict/strbuf -> str），不注入 extern 声明。
/// 用于 use 展开的子模块：声明由主模块统一注入一次，避免重复 def。
pub fn inject_types(src: &str) -> Option<String> {
    rewrite_body(src)
}

/// 重写类型名并前置 extern 声明（主模块用）。
pub fn inject(src: &str) -> Option<String> {
    let body = rewrite_body(src)?;
    let mut res = String::new();
    res.push_str("# ---- Hi 原生运行时（编译器自动注入）：dict / strbuf ----\n");
    for (_name, text) in EXTERN_DECLS {
        res.push_str(text);
        res.push('\n');
    }
    res.push_str(&body);
    Some(res)
}

/// 从 declare 行里取符号名（@ 后面到 '(' 之前）。
fn decl_name(line: &str) -> Option<&str> {
    let at = line.find('@')?;
    let rest = &line[at + 1..];
    let end = rest.find('(')?;
    Some(&rest[..end])
}

/// 把 native_rt.ll 追加到模块文本末尾：
/// 1. 主模块里对 `@hi_dict_*` / `@hi_sbuf_*` 的 declare 要删掉——
///    运行时文本里会给它们提供 define，declare + define 同符号会被 LLVM 判为重复定义；
/// 2. native_rt.decls 里的 C 库声明只在主模块尚未声明该符号时才补
///    （LLVM 禁止重复 declare）。
pub fn append_rt(module_text: &str) -> String {
    let rt = include_str!("../../../stdlib/native_rt.ll");
    let decls = include_str!("../../../stdlib/native_rt.decls");
    let mut out = String::with_capacity(module_text.len() + rt.len() + 4096);
    // 过滤主模块中指向运行时符号的 declare 行
    let mut kept: Vec<&str> = Vec::new();
    for ln in module_text.lines() {
        let t = ln.trim_start();
        if t.starts_with("declare ") && (ln.contains("@hi_dict_") || ln.contains("@hi_sbuf_") || ln.contains("@hi_res_")) {
            continue;
        }
        kept.push(ln);
    }
    let main_text = kept.join("\n");
    out.push_str(main_text.trim_end());
    out.push('\n');
    for ln in decls.lines() {
        let s = ln.trim();
        if s.is_empty() {
            continue;
        }
        if let Some(nm) = decl_name(s) {
            if main_text.contains(&format!("@{}(", nm)) {
                continue;
            }
        }
        out.push_str(s);
        out.push('\n');
    }
    for ln in rt.lines() {
        let s = ln.trim();
        if s.is_empty() {
            continue;
        }
        out.push_str(ln);
        out.push('\n');
    }
    out
}

/// program 是否含原生运行时的内置 extern。
pub fn program_uses_rt(program: &crate::parser::ast::Program) -> bool {
    program.items.iter().any(|it| match it {
        crate::parser::ast::Item::Extern(e) => {
            e.link_name.starts_with("hi_dict_") || e.link_name.starts_with("hi_sbuf_")
                || e.link_name.starts_with("hi_res_")
        }
        _ => false,
    })
}
