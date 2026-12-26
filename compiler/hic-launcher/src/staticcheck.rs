//! 保守源码静态检查（只做零误报的检查）。
//!
//! 覆盖：
//!   E10 调用未定义的函数
//!   E11 空数组字面量 `[]`
//!   E12 同一任务句柄被 join 多次
//!   E13 常量下标越界（针对字面量数组变量）
//!   E14 数组直接别名赋值 `b = a`
//!
//! 这些检查的意义：Rust `hi` 在编译期会报错，`hic` 后端会静默产生错误代码。
//! 两端语义对齐后，同一份源码在哪个后端都不会「编译成功但结果错」。

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

const BUILTINS: &[&str] = &[
    "abort", "absf", "acos", "alloc_bytes", "argc", "argv", "asin", "atan", "atan2", "bool",
    "byte", "byte_put", "calloc", "cbrt", "ceil", "char", "clone", "concat", "cos", "exit", "exp",
    "f64", "fabs", "float", "floor", "fmod", "fopen", "fclose", "fread", "fwrite", "fseek",
    "ftell", "getenv", "i2s", "i32", "int", "len", "log", "log10", "log2", "malloc", "memcpy",
    "memmove", "memset", "net_accept", "net_close", "net_get", "net_listen", "net_post",
    "net_recv", "net_send", "net_status", "pow", "powf", "print", "printf", "println",
    "pthread_create", "pthread_join", "range", "read_file", "realloc", "round", "s2i", "seq",
    "sin", "snprintf", "sprintf", "sqrt", "strcmp", "str_find", "strlen", "strstr", "strtod",
    "strtoll", "substr_new", "sval", "system", "tan", "trunc", "write_file", "free", "free_str",
    "spawn", "join", "atomic_new", "atomic_add", "atomic_load", "atomic_store", "input", "str",
    "True", "False", "abs", "min", "max", "list_new", "arr_get", "arr_at", "fbits", "fval", "sig_stop_install",
    // 0.2 原生运行时：dict / strbuf 内置（编译器自动注入 extern 声明）
    "dict_new", "dict_put", "dict_get", "dict_get_or", "dict_has", "dict_del",
    "dict_len", "dict_cap", "dict_used", "dict_free", "dict_keys_join", "dict_to_json",
    "strbuf_new", "strbuf_append", "strbuf_push", "strbuf_append_int",
    "strbuf_str", "strbuf_len", "strbuf_cap", "strbuf_clear", "strbuf_free",
    // 0.2 #10 Result<T, E> / ?：由源码级降级 pass 注入（编译器自动补 def/包装）
    "ok", "err", "is_ok", "is_err",
    "unwrap_int", "unwrap_float", "unwrap_str", "unwrap_bool",
    "unwrap_err_int", "unwrap_err_str", "free_result",
];

const KEYWORDS: &[&str] = &[
    "if", "while", "for", "return", "def", "fn", "spawn", "Result", "join", "not", "and", "or", "struct", "use",
    "print", "elif", "else", "in", "parallel", "async",
];

fn is_ident_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}

fn is_ident_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// 从 s 开头取一个标识符，返回 (标识符, 消耗的字节数)。
fn take_ident(s: &str) -> Option<(String, usize)> {
    let mut chars = s.char_indices();
    match chars.next() {
        Some((_, c)) if is_ident_start(c) => {}
        _ => return None,
    }
    let mut end = s.len();
    for (i, c) in chars {
        if !is_ident_char(c) {
            end = i;
            break;
        }
    }
    Some((s[..end].to_string(), end))
}

/// 把字符串字面量与 `#` 注释内容替换为等长空格，便于符号扫描不误报。
fn strip_strings_comments(src: &str) -> String {
    let c: Vec<char> = src.chars().collect();
    let n = c.len();
    let mut out = String::with_capacity(src.len());
    let mut i = 0usize;
    let mut inq = false;
    let mut esc = false;
    while i < n {
        let ch = c[i];
        if inq {
            if esc {
                esc = false;
                out.push(' ');
                i += 1;
                continue;
            }
            if ch == '\\' {
                esc = true;
                out.push(' ');
                i += 1;
                continue;
            }
            if ch == '"' {
                inq = false;
                out.push('"');
                i += 1;
                continue;
            }
            out.push(' ');
            i += 1;
            continue;
        }
        if ch == '"' {
            inq = true;
            out.push('"');
            i += 1;
            continue;
        }
        if ch == '#' {
            while i < n && c[i] != '\n' {
                out.push(' ');
                i += 1;
            }
            continue;
        }
        out.push(ch);
        i += 1;
    }
    out
}

/// 匹配 `def NAME(`，返回函数名。
fn match_def(line: &str) -> Option<String> {
    let t = line.trim_start();
    let t = if let Some(r) = t.strip_prefix("async") {
        if r.starts_with(|c: char| c.is_whitespace()) { r.trim_start() } else { t }
    } else { t };
    let rest = t.strip_prefix("def")?;
    if !rest.starts_with(|c: char| c.is_whitespace()) {
        return None;
    }
    let rest = rest.trim_start();
    let (name, used) = take_ident(rest)?;
    if rest[used..].trim_start().starts_with('(') {
        Some(name)
    } else {
        None
    }
}

/// 匹配 `struct NAME`，返回结构体名。
fn match_struct(line: &str) -> Option<String> {
    let t = line.trim_start();
    let rest = t.strip_prefix("struct")?;
    if !rest.starts_with(|c: char| c.is_whitespace()) {
        return None;
    }
    let (name, _) = take_ident(rest.trim_start())?;
    Some(name)
}

/// 匹配 `extern ["C" ]NAME(`，返回符号名。
fn match_extern(line: &str) -> Option<String> {
    let t = line.trim_start();
    let rest = t.strip_prefix("extern")?;
    if !rest.starts_with(|c: char| c.is_whitespace()) {
        return None;
    }
    let mut rest = rest.trim_start();
    // 可选 ABI 字符串
    if rest.starts_with('"') {
        let close = rest[1..].find('"')? + 1;
        rest = rest[close + 1..].trim_start();
    }
    let (name, used) = take_ident(rest)?;
    if rest[used..].trim_start().starts_with('(') {
        Some(name)
    } else {
        None
    }
}

/// 扫描一行里所有 `NAME(` 形式的调用，返回标识符列表。
fn scan_calls(line: &str) -> Vec<String> {
    let c: Vec<char> = line.chars().collect();
    let n = c.len();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < n {
        // 跳过字符串字面量（clean 行里字符串已被空格替换，这里仍做防御）
        if c[i] == '"' {
            i += 1;
            while i < n {
                if c[i] == '\\' {
                    i += 2;
                    continue;
                }
                if c[i] == '"' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            continue;
        }
        if is_ident_start(c[i]) {
            let start = i;
            while i < n && is_ident_char(c[i]) {
                i += 1;
            }
            let word: String = c[start..i].iter().collect();
            let mut j = i;
            while j < n && c[j].is_whitespace() {
                j += 1;
            }
            if j < n && c[j] == '(' {
                out.push(word);
            }
            continue;
        }
        i += 1;
    }
    out
}

/// 判断行是否以 `def` / `struct` / `extern` + 空白 开头。
fn is_decl_line(line: &str) -> bool {
    let t = line.trim_start();
    let t = if let Some(r) = t.strip_prefix("async") {
        if r.starts_with(|c: char| c.is_whitespace()) { r.trim_start() } else { t }
    } else { t };
    for kw in ["def", "struct", "extern"] {
        if let Some(rest) = t.strip_prefix(kw) {
            if rest.starts_with(|c: char| c.is_whitespace()) {
                return true;
            }
        }
    }
    false
}

/// 匹配 `NAME = [ ... ]`（右方括号后仅剩空白），返回 (变量名, 内部文本)。
fn match_array_literal(line: &str) -> Option<(String, String)> {
    let t = line.trim_start();
    let (name, used) = take_ident(t)?;
    let rest = t[used..].trim_start();
    let rest = rest.strip_prefix('=')?.trim_start();
    let rest = rest.strip_prefix('[')?;
    // 右括号必须是行末的最后一个 ']'
    let trimmed = rest.trim_end();
    let inner = trimmed.strip_suffix(']')?;
    Some((name, inner.to_string()))
}

/// 统计字面量数组的顶层元素个数（逗号数 + 1）。
fn count_elems(inner: &str) -> usize {
    let mut depth = 0i32;
    let mut inq = false;
    let mut cnt = 1usize;
    for ch in inner.chars() {
        if ch == '"' {
            inq = !inq;
        } else if !inq {
            if ch == '[' || ch == '(' {
                depth += 1;
            } else if ch == ']' || ch == ')' {
                depth -= 1;
            } else if ch == ',' && depth == 0 {
                cnt += 1;
            }
        }
    }
    cnt
}

/// 扫描 `NAME[123]` 形式的常量下标，返回 (数组名, 下标值)。
fn scan_const_index(line: &str) -> Vec<(String, usize)> {
    let c: Vec<char> = line.chars().collect();
    let n = c.len();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < n {
        if is_ident_start(c[i]) {
            let start = i;
            while i < n && is_ident_char(c[i]) {
                i += 1;
            }
            let name: String = c[start..i].iter().collect();
            if i < n && c[i] == '[' {
                let mut j = i + 1;
                let dstart = j;
                while j < n && c[j].is_ascii_digit() {
                    j += 1;
                }
                if j > dstart && j < n && c[j] == ']' {
                    let digits: String = c[dstart..j].iter().collect();
                    if let Ok(k) = digits.parse::<usize>() {
                        out.push((name, k));
                    }
                    i = j + 1;
                    continue;
                }
            }
            continue;
        }
        i += 1;
    }
    out
}

/// 匹配整行只有一个 `NAME = NAME`。
fn match_alias(line: &str) -> Option<(String, String)> {
    let t = line.trim_start();
    let (lhs, used) = take_ident(t)?;
    let rest = t[used..].trim_start();
    let rest = rest.strip_prefix('=')?.trim_start();
    let (rhs, used2) = take_ident(rest)?;
    if rest[used2..].trim().is_empty() {
        Some((lhs, rhs))
    } else {
        None
    }
}

/// 行尾是否为 `= [ ]` 形式的空数组。
fn is_empty_array(line: &str) -> bool {
    let t = line.trim_end();
    if !t.ends_with(']') {
        return false;
    }
    let t = t[..t.len() - 1].trim_end();
    if !t.ends_with('[') {
        return false;
    }
    let t = t[..t.len() - 1].trim_end();
    t.ends_with('=')
}

/// 从一行里抽出所有 `join(NAME)`。
fn scan_join(line: &str) -> Vec<String> {
    let c: Vec<char> = line.chars().collect();
    let n = c.len();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < n {
        if is_ident_start(c[i]) {
            let start = i;
            while i < n && is_ident_char(c[i]) {
                i += 1;
            }
            let word: String = c[start..i].iter().collect();
            if word == "join" {
                let mut j = i;
                while j < n && c[j].is_whitespace() {
                    j += 1;
                }
                if j < n && c[j] == '(' {
                    j += 1;
                    while j < n && c[j].is_whitespace() {
                        j += 1;
                    }
                    let s2 = j;
                    while j < n && is_ident_char(c[j]) {
                        j += 1;
                    }
                    if j > s2 {
                        let arg: String = c[s2..j].iter().collect();
                        let mut k = j;
                        while k < n && c[k].is_whitespace() {
                            k += 1;
                        }
                        if k < n && c[k] == ')' {
                            out.push(arg);
                            i = k + 1;
                            continue;
                        }
                    }
                }
            }
            continue;
        }
        i += 1;
    }
    out
}

/// 从 stdlib 目录里收集所有 `def` 名。
fn collect_defs_from_dir(dir: &Path, known: &mut HashSet<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()) != Some("hi") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&p) else {
            continue;
        };
        for line in text.split('\n') {
            if let Some(n) = match_def(line) {
                known.insert(n);
            }
        }
    }
}

/// 定位 stdlib 目录：从 exe 所在目录向上最多 5 级找含 `string.hi` 的 `stdlib`。
pub fn locate_stdlib(exe_dir: &Path) -> Option<PathBuf> {
    let mut base = exe_dir.to_path_buf();
    for _ in 0..5 {
        let cand = base.join("stdlib");
        if cand.join("string.hi").exists() {
            return Some(cand);
        }
        match base.parent() {
            Some(p) => base = p.to_path_buf(),
            None => break,
        }
    }
    None
}

/// 主入口。返回错误列表（空 = 通过）。
pub fn check(src: &str, exe_dir: &Path, extra_std_dirs: &[PathBuf]) -> Vec<String> {
    let mut errors: Vec<String> = Vec::new();
    let clean = strip_strings_comments(src);
    let lines: Vec<&str> = clean.split('\n').collect();

    let mut known: HashSet<String> = BUILTINS.iter().map(|s| s.to_string()).collect();

    // extern 声明（在原始源码上扫，因为 ABI 字符串在 clean 里被空格替换了）
    for line in src.split('\n') {
        if let Some(n) = match_extern(line) {
            known.insert(n);
        }
    }
    for line in &lines {
        if let Some(n) = match_def(line) {
            known.insert(n);
        }
        if let Some(n) = match_struct(line) {
            known.insert(n);
        }
    }

    // stdlib 与 HI_STDLIB 目录里的函数名都算已定义
    if let Some(std_dir) = locate_stdlib(exe_dir) {
        collect_defs_from_dir(&std_dir, &mut known);
    }
    for dir in extra_std_dirs {
        collect_defs_from_dir(dir, &mut known);
    }

    // 闭包/函数值：凡是在源码里以非调用形式出现的标识符（局部变量、
    // 函数值变量、参数、结构体字段等）都视作已知，避免把 `f(1)` 误报为 E10。
    {
        let c: Vec<char> = clean.chars().collect();
        let n = c.len();
        let mut i = 0usize;
        while i < n {
            if is_ident_start(c[i]) {
                let start = i;
                while i < n && is_ident_char(c[i]) {
                    i += 1;
                }
                let word: String = c[start..i].iter().collect();
                let mut j = i;
                while j < n && c[j].is_whitespace() {
                    j += 1;
                }
                if !(j < n && c[j] == '(') {
                    known.insert(word);
                }
                continue;
            }
            i += 1;
        }
    }

    // E10：未定义函数调用（按首次出现去重）
    let kw: HashSet<&str> = KEYWORDS.iter().copied().collect();
    let mut seen: HashSet<String> = HashSet::new();
    for (idx, line) in lines.iter().enumerate() {
        if is_decl_line(line) {
            continue;
        }
        for name in scan_calls(line) {
            if !known.contains(&name) && !kw.contains(name.as_str()) && !seen.contains(&name) {
                seen.insert(name.clone());
                errors.push(format!(
                    "[hic][E10] 未定义的函数 '{}'（第{}行）",
                    name,
                    idx + 1
                ));
            }
        }
    }

    // 字面量数组变量及其长度
    let mut arr_len: HashMap<String, usize> = HashMap::new();
    for line in &lines {
        if let Some((name, inner)) = match_array_literal(line) {
            if inner.trim().is_empty() {
                continue;
            }
            arr_len.insert(name, count_elems(&inner));
        }
    }

    // E13：常量下标越界
    for (idx, line) in lines.iter().enumerate() {
        for (name, k) in scan_const_index(line) {
            if let Some(&len) = arr_len.get(&name) {
                if k >= len {
                    errors.push(format!(
                        "[hic][E13] 数组 '{}' 越界：下标 {} >= 长度 {}（第{}行）",
                        name,
                        k,
                        len,
                        idx + 1
                    ));
                }
            }
        }
    }

    // E14：数组别名赋值
    for (idx, line) in lines.iter().enumerate() {
        if let Some((lhs, rhs)) = match_alias(line) {
            if lhs != rhs && arr_len.contains_key(&rhs) {
                errors.push(format!(
                    "[hic][E14] 数组别名赋值 '{} = {}'（第{}行）：不支持数组直接别名，请用 clone() 或逐元素复制",
                    lhs,
                    rhs,
                    idx + 1
                ));
            }
        }
    }

    // E11：空数组字面量
    for (idx, line) in lines.iter().enumerate() {
        if is_empty_array(line) {
            errors.push(format!(
                "[hic][E11] 不支持空数组字面量 []（第{}行）：请先给至少一个元素",
                idx + 1
            ));
        }
    }

    // E12：同一句柄 join 多次
    let mut join_vars: HashMap<String, Vec<usize>> = HashMap::new();
    for (idx, line) in lines.iter().enumerate() {
        for v in scan_join(line) {
            join_vars.entry(v).or_default().push(idx + 1);
        }
    }
    for (v, locs) in join_vars {
        if locs.len() > 1 {
            let joined = locs
                .iter()
                .map(|x| x.to_string())
                .collect::<Vec<_>>()
                .join("/");
            errors.push(format!(
                "[hic][E12] 任务句柄 '{}' 被 join {} 次（第{}行）：每个任务只能 join 一次",
                v,
                locs.len(),
                joined
            ));
        }
    }

    errors
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(src: &str) -> Vec<String> {
        check(src, Path::new("/nonexistent"), &[])
    }

    #[test]
    fn clean_program_passes() {
        assert!(run("def main():\n    print(1)\n").is_empty());
    }

    #[test]
    fn undefined_fn_reported() {
        let e = run("def main():\n    nosuch(1)\n");
        assert!(e.iter().any(|x| x.contains("E10") && x.contains("nosuch")));
    }

    #[test]
    fn empty_array_reported() {
        let e = run("def main():\n    xs = []\n");
        assert!(e.iter().any(|x| x.contains("E11")));
    }

    #[test]
    fn out_of_bounds_reported() {
        let e = run("def main():\n    xs = [1, 2]\n    print(xs[5])\n");
        assert!(e.iter().any(|x| x.contains("E13")));
    }

    #[test]
    fn alias_reported() {
        let e = run("def main():\n    a = [1, 2]\n    b = a\n");
        assert!(e.iter().any(|x| x.contains("E14")));
    }

    #[test]
    fn join_twice_reported() {
        let e = run("def main():\n    t = spawn f()\n    join(t)\n    join(t)\n");
        assert!(e.iter().any(|x| x.contains("E12")));
    }

    #[test]
    fn string_content_ignored() {
        let e = run("def main():\n    print(\"nosuch(1)\")\n");
        assert!(e.is_empty());
    }
}
