//! 泛型单态化源码级 pass（阶段 1）。
//!
//! 设计见 docs/技术文档/泛型与trait设计_v7.2.md「阶段 1：单态化泛型」。
//!
//! 这是一个**纯源码文本变换**，位于 parser 之前：把带类型参数的泛型函数
//! `def id<T>(x: T) -> T` 与显式实例化调用 `id::<int>(5)` 降级为普通函数
//! `def id__int(x: int) -> int` 与调用 `id__int(5)`。parser / typeck / codegen
//! 完全看不到泛型语法，因此无需改动它们，也不触碰 hic 自举禁区。
//!
//! 约定（避免 `<` 与比较运算歧义）：
//!   - 类型参数只能紧跟函数名：`def name<T, U>(...)`
//!   - 实例化只能用 `name::<T, U>(...)`（双冒号）
//!   - 对不含泛型的源码，本 pass 逐字恒等返回。

use std::collections::HashMap;

/// 一个泛型函数定义
#[derive(Debug, Clone)]
struct GenericFn {
    name: String,
    /// 类型参数名，如 ["T", "U"]
    tparams: Vec<String>,
    /// 函数定义的起始行索引（含 def 行）与结束行索引（不含）
    start: usize,
    end: usize,
    /// 去掉 `<T, U>` 后的函数头（def name(...) -> ...:）
    header: String,
    /// 函数体行（不含 def 行），保留缩进
    body: Vec<String>,
}

/// 一次实例化请求：把 func 用 targs 实例化
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Instance {
    func: String,
    targs: Vec<String>,
}

impl Instance {
    /// 具体函数名：id__int / pairwise__int__str
    fn mangled(&self) -> String {
        let mut s = self.func.clone();
        for t in &self.targs {
            s.push_str("__");
            s.push_str(t);
        }
        s
    }
}

fn is_ident_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

/// 从 `def name<T, U>(` 中提取名字与类型参数列表。
/// 返回 (name, tparams, 消费掉的 "<...>" 字节范围起点在 name 之后)。
fn parse_generic_header(line: &str) -> Option<(String, Vec<String>)> {
    let t = line.trim_start();
    let indent_len = line.len() - t.len();
    if !t.starts_with("def ") {
        return None;
    }
    let rest = &t[4..];
    let name_end = rest.bytes().position(|c| !is_ident_char(c))?;
    let name = &rest[..name_end];
    let after = &rest[name_end..];
    if !after.starts_with('<') {
        return None;
    }
    // 找到配对的 '>'（泛型段内不嵌套）
    let gt = after.find('>')?;
    let inside = &after[1..gt];
    let tparams: Vec<String> = inside
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if tparams.is_empty() {
        return None;
    }
    // 确保 '>' 之后紧跟 '('
    if !after[gt + 1..].starts_with('(') {
        return None;
    }
    let _ = indent_len;
    Some((name.to_string(), tparams))
}

/// 去掉函数头中的 `<T, U>` 段：`def id<T>(x: T)` -> `def id(x: T)`
fn strip_type_params(line: &str) -> String {
    if let Some(lt) = line.find('<') {
        if let Some(gt_rel) = line[lt..].find('>') {
            let gt = lt + gt_rel;
            // 仅当 `<` 紧跟在函数名后（前面是标识符）才去掉
            let before = &line[..lt];
            if before.bytes().last().map(is_ident_char).unwrap_or(false) {
                let mut out = String::new();
                out.push_str(&line[..lt]);
                out.push_str(&line[gt + 1..]);
                return out;
            }
        }
    }
    line.to_string()
}

/// 在一段文本中把类型参数标识符替换为具体类型（按标识符边界）。
fn subst_types(text: &str, tparams: &[String], targs: &[String]) -> String {
    let map: HashMap<&str, &str> = tparams
        .iter()
        .zip(targs.iter())
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if is_ident_char(bytes[i]) {
            let start = i;
            while i < bytes.len() && is_ident_char(bytes[i]) {
                i += 1;
            }
            let word = &text[start..i];
            if let Some(rep) = map.get(word) {
                out.push_str(rep);
            } else {
                out.push_str(word);
            }
        } else {
            out.push(bytes[i] as char);
            i += 1;
        }
    }
    out
}

/// 收集源码中所有 `name::<T, U>` 实例化调用的名字与实参。
fn collect_instances(src: &str) -> Vec<Instance> {
    let bytes = src.as_bytes();
    let n = bytes.len();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < n {
        // 跳过字符串字面量，避免误扫
        if bytes[i] == b'"' || bytes[i] == b'\'' {
            let q = bytes[i];
            i += 1;
            while i < n {
                if bytes[i] == b'\\' {
                    i += 2;
                    continue;
                }
                if bytes[i] == q {
                    i += 1;
                    break;
                }
                i += 1;
            }
            continue;
        }
        // 匹配 "::<"：'::' 之前是标识符
        if bytes[i] == b':' && i + 2 < n && bytes[i + 1] == b':' && bytes[i + 2] == b'<' {
            // 向左取函数名
            let mut l = i;
            while l > 0 && is_ident_char(bytes[l - 1]) {
                l -= 1;
            }
            if l < i {
                let func = &src[l..i];
                // 向右找 '>'
                if let Some(gt_rel) = src[i + 3..].find('>') {
                    let gt = i + 3 + gt_rel;
                    let inside = &src[i + 3..gt];
                    let targs: Vec<String> = inside
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                    if !targs.is_empty() {
                        out.push(Instance {
                            func: func.to_string(),
                            targs,
                        });
                    }
                    i = gt + 1;
                    continue;
                }
            }
        }
        i += 1;
    }
    out
}

/// 把源码中所有 `name::<T, U>` 改写为 `name__T__U`。
fn rewrite_call_sites(src: &str) -> String {
    let bytes = src.as_bytes();
    let n = bytes.len();
    let mut out = String::with_capacity(src.len());
    let mut i = 0usize;
    while i < n {
        if bytes[i] == b'"' || bytes[i] == b'\'' {
            let q = bytes[i];
            out.push(bytes[i] as char);
            i += 1;
            while i < n {
                if bytes[i] == b'\\' {
                    out.push(bytes[i] as char);
                    i += 1;
                    if i < n {
                        out.push(bytes[i] as char);
                        i += 1;
                    }
                    continue;
                }
                out.push(bytes[i] as char);
                if bytes[i] == q {
                    i += 1;
                    break;
                }
                i += 1;
            }
            continue;
        }
        if bytes[i] == b':' && i + 2 < n && bytes[i + 1] == b':' && bytes[i + 2] == b'<' {
            let mut l = i;
            while l > 0 && is_ident_char(bytes[l - 1]) {
                l -= 1;
            }
            if l < i {
                if let Some(gt_rel) = src[i + 3..].find('>') {
                    let gt = i + 3 + gt_rel;
                    let inside = &src[i + 3..gt];
                    let targs: Vec<String> = inside
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                    // 输出函数名 + mangled 后缀（函数名已在 out 中，追加 __T... 并跳过 ::<...>）
                    let mut suffix = String::new();
                    for t in &targs {
                        suffix.push_str("__");
                        suffix.push_str(t);
                    }
                    out.push_str(&suffix);
                    i = gt + 1;
                    continue;
                }
            }
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out
}

/// 泛型单态化主入口。
pub fn expand_generics(src: &str) -> String {
    // 第一遍：识别泛型函数定义
    let lines: Vec<&str> = src.split('\n').collect();
    let mut generics: Vec<GenericFn> = Vec::new();
    let mut i = 0usize;
    while i < lines.len() {
        if let Some((name, tparams)) = parse_generic_header(lines[i]) {
            let header = strip_type_params(lines[i]);
            // 函数体：后续缩进行，直到遇到缩进为 0 的非空行
            let mut j = i + 1;
            let mut body = Vec::new();
            while j < lines.len() {
                let l = lines[j];
                if l.trim().is_empty() {
                    body.push(l.to_string());
                    j += 1;
                    continue;
                }
                let lead = l.len() - l.trim_start().len();
                if lead == 0 {
                    break;
                }
                body.push(l.to_string());
                j += 1;
            }
            generics.push(GenericFn {
                name,
                tparams,
                start: i,
                end: j,
                header,
                body,
            });
            i = j;
        } else {
            i += 1;
        }
    }
    if generics.is_empty() {
        return src.to_string();
    }

    // 第二遍：收集实例化请求
    let instances = collect_instances(src);

    // 为每个泛型函数的每个实例生成具体函数体
    // key: (泛型函数名, mangled 名) -> 生成的代码行
    let mut generated: HashMap<String, Vec<String>> = HashMap::new();
    for g in &generics {
        for inst in &instances {
            if inst.func != g.name || inst.targs.len() != g.tparams.len() {
                continue;
            }
            let mangle = inst.mangled();
            let key = format!("{}|{}", g.name, mangle);
            if generated.contains_key(&key) {
                continue;
            }
            let header = subst_types(&g.header, &g.tparams, &inst.targs);
            // 重写函数头里的函数名：def name( -> def mangle(
            let header = header.replacen(&format!("def {}(", g.name), &format!("def {}(", mangle), 1);
            let mut code = vec![header];
            for line in &g.body {
                code.push(subst_types(line, &g.tparams, &inst.targs));
            }
            generated.insert(key, code);
        }
    }

    // 第三遍：输出——删除泛型定义；在其位置插入所有实例；其余行改写调用点
    let mut out: Vec<String> = Vec::new();
    let mut skip_until: HashMap<String, usize> = HashMap::new();
    let mut i = 0usize;
    while i < lines.len() {
        // 跳过属于某个泛型函数的体
        if let Some(end) = skip_until.remove(&i.to_string()) {
            let _ = end;
            // 已由插入阶段处理
        }
        let mut handled = false;
        for g in &generics {
            if g.start == i {
                // 插入该泛型函数的所有实例
                for inst in &instances {
                    if inst.func != g.name || inst.targs.len() != g.tparams.len() {
                        continue;
                    }
                    let mangle = inst.mangled();
                    let key = format!("{}|{}", g.name, mangle);
                    if let Some(code) = generated.get(&key) {
                        out.extend(code.clone());
                        out.push(String::new());
                    }
                }
                i = g.end;
                handled = true;
                break;
            }
        }
        if handled {
            continue;
        }
        out.push(rewrite_call_sites(lines[i]));
        i += 1;
    }

    // 兜底：若存在对未定义泛型函数的实例化（跨模块等），保留调用点改写但不报错
    let result = out.join("\n");
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_without_generics() {
        let src = "def add(a: int, b: int) -> int:\n    return a + b\n";
        assert_eq!(expand_generics(src), src);
    }

    #[test]
    fn mono_int_and_str() {
        let src = "def id<T>(x: T) -> T:\n    return x\n\na = id::<int>(5)\nb = id::<str>(\"hi\")\n";
        let out = expand_generics(src);
        assert!(out.contains("def id__int(x: int) -> int:"), "{}", out);
        assert!(out.contains("def id__str(x: str) -> str:"), "{}", out);
        assert!(!out.contains("def id<T>"), "{}", out);
        assert!(out.contains("id__int(5)"), "{}", out);
        assert!(out.contains("id__str(\"hi\")"), "{}", out);
    }

    #[test]
    fn mono_two_params() {
        let src = "def pair<T, U>(a: T, b: U) -> T:\n    return a\n\nx = pair::<int, str>(1, \"s\")\n";
        let out = expand_generics(src);
        assert!(out.contains("def pair__int__str(a: int, b: str) -> int:"), "{}", out);
        assert!(out.contains("pair__int__str(1"), "{}", out);
    }
}
