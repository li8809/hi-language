//! 泛型实参类型推断 pass（阶段 3）。
//!
//! 在 `expand_generics` 之前运行：把对**已知泛型函数**且**全部实参为字面量**的调用
//! `id(5)` 改写为显式实例化 `id::<int>(5)`，从而免写 `::<T>`。
//!
//! 设计约束（与 hic 端 `bin/hic_v0.1.15` 的 Python 实现保持逐字一致）：
//!   - 只推断能 100% 确定的场景；任何歧义（变量实参、嵌套表达式、类型冲突、类型参数
//!     未被任何字面量形参覆盖）都不改写——用户仍可显式写 `::<T>`。
//!   - 只收集源码中**实际定义**的泛型函数签名作为推断依据；对不含泛型函数定义的
//!     源码逐字恒等返回。这是保护 hic 自举本体的关键（本体源码中 `def f<T>`
//!     仅出现在注释里，不会被收集）。
//!   - 位于 parser 之前的纯源码文本变换，不触碰 typeck/codegen，不进入自举禁区。

use std::collections::HashMap;

fn is_ident_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

/// 泛型函数签名：类型参数列表 + 形参类型列表（按形参位置一一对应）。
#[derive(Debug, Clone)]
struct GenericSig {
    tparams: Vec<String>,
    param_types: Vec<String>,
}

/// 按"顶层逗号"切分（忽略字符串字面量与嵌套 ()/[]/{}）。
fn split_top(s: &str) -> Vec<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0i32;
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'"' | b'\'' => {
                let q = bytes[i];
                i += 1;
                while i < bytes.len() {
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
            }
            b'(' | b'[' | b'{' => {
                depth += 1;
                i += 1;
            }
            b')' | b']' | b'}' => {
                depth -= 1;
                i += 1;
            }
            b',' if depth == 0 => {
                out.push(s[start..i].trim().to_string());
                start = i + 1;
                i += 1;
            }
            _ => i += 1,
        }
    }
    out.push(s[start..].trim().to_string());
    out
}

/// 从 `def name<T,U>(a: T, b: U) -> T:` 解析出 (name, 签名)。非泛型返回 None。
fn parse_generic_sig(line: &str) -> Option<(String, GenericSig)> {
    let t = line.trim_start();
    if !t.starts_with("def ") {
        return None;
    }
    let rest = &t[4..];
    let name_end = rest.bytes().position(|c| !is_ident_char(c))?;
    let name = &rest[..name_end];

    let mut pos = name_end;
    while pos < rest.len() && rest.as_bytes()[pos] == b' ' {
        pos += 1;
    }

    let mut tparams = Vec::new();
    if pos < rest.len() && rest.as_bytes()[pos] == b'<' {
        let gt_rel = rest[pos + 1..].find('>')?;
        let gt = pos + 1 + gt_rel;
        let inside = &rest[pos + 1..gt];
        tparams = inside
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        pos = gt + 1;
        while pos < rest.len() && rest.as_bytes()[pos] == b' ' {
            pos += 1;
        }
    }
    if tparams.is_empty() {
        return None;
    }
    if pos >= rest.len() || rest.as_bytes()[pos] != b'(' {
        return None;
    }
    let lp = pos;
    let mut depth = 0i32;
    let mut rp = None;
    for (k, ch) in rest.bytes().enumerate().skip(lp) {
        match ch {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    rp = Some(k);
                    break;
                }
            }
            _ => {}
        }
    }
    let rp = rp?;
    let inside = &rest[lp + 1..rp];
    let param_types: Vec<String> = split_top(inside)
        .into_iter()
        .filter_map(|p| {
            let colon = p.find(':')?;
            let ty = p[colon + 1..].trim().to_string();
            if ty.is_empty() {
                None
            } else {
                Some(ty)
            }
        })
        .collect();

    Some((name.to_string(), GenericSig { tparams, param_types }))
}

/// 推断单个字面量实参的类型；无法推断返回 None。
fn infer_literal_type(s: &str) -> Option<&'static str> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    if t.starts_with('"') || t.starts_with('\'') {
        return Some("str");
    }
    if t == "true" || t == "false" {
        return Some("bool");
    }
    let num = t.strip_prefix('-').unwrap_or(t);
    if !num.is_empty() && num.bytes().all(|c| c.is_ascii_digit() || c == b'.') {
        if num.contains('.') {
            return Some("float");
        }
        if num.bytes().all(|c| c.is_ascii_digit()) {
            return Some("int");
        }
    }
    None
}

/// 简单标识符（不能数字开头）。
fn is_ident_simple(s: &str) -> bool {
    !s.is_empty()
        && s.bytes().enumerate().all(|(i, c)| {
            if i == 0 {
                c.is_ascii_alphabetic() || c == b'_'
            } else {
                is_ident_char(c)
            }
        })
}

/// 是否为可推断的基础类型（排除泛型参数名 T/U 等）。
fn is_base_type(t: &str) -> bool {
    matches!(t, "int" | "float" | "bool" | "str")
}

/// 找顶层赋值号位置（忽略 == / != / >= / <=、字符串、括号）。
fn find_top_assign(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    let mut i = 0usize;
    let mut depth = 0i32;
    while i < b.len() {
        match b[i] {
            b'"' | b'\'' => {
                let q = b[i];
                i += 1;
                while i < b.len() {
                    if b[i] == b'\\' {
                        i += 2;
                        continue;
                    }
                    if b[i] == q {
                        i += 1;
                        break;
                    }
                    i += 1;
                }
            }
            b'(' | b'[' | b'{' => {
                depth += 1;
                i += 1;
            }
            b')' | b']' | b'}' => {
                depth -= 1;
                i += 1;
            }
            b'=' if depth == 0 => {
                if i + 1 < b.len() && b[i + 1] == b'=' {
                    i += 2;
                    continue;
                }
                if i > 0 && matches!(b[i - 1], b'!' | b'>' | b'<') {
                    i += 1;
                    continue;
                }
                return Some(i);
            }
            _ => i += 1,
        }
    }
    None
}

/// 观察一次变量类型；同名冲突则标记为 None（放弃推断）。
fn observe_var(env: &mut HashMap<String, Option<String>>, name: &str, ty: &str) {
    match env.get(name) {
        None => {
            env.insert(name.to_string(), Some(ty.to_string()));
        }
        Some(Some(prev)) if prev == ty => {}
        Some(_) => {
            env.insert(name.to_string(), None);
        }
    }
}

/// 收集变量类型环境：函数形参 `def f(a: int)` 与简单赋值 `x = <literal>`。
/// 同名变量观察到多个不同类型则丢弃（保守，避免误推断）。
fn collect_var_types(src: &str) -> HashMap<String, String> {
    let mut env: HashMap<String, Option<String>> = HashMap::new();
    for line in src.split('\n') {
        let t = line.trim();
        if t.starts_with('#') {
            continue;
        }
        if t.starts_with("def ") {
            if let Some(lp) = t.find('(') {
                let rest = &t[lp..];
                let mut depth = 0i32;
                let mut rp = None;
                for (k, ch) in rest.bytes().enumerate() {
                    match ch {
                        b'(' => depth += 1,
                        b')' => {
                            depth -= 1;
                            if depth == 0 {
                                rp = Some(k);
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                if let Some(rp) = rp {
                    for p in split_top(&rest[1..rp]) {
                        if let Some(colon) = p.find(':') {
                            let name = p[..colon].trim();
                            let ty = p[colon + 1..].trim();
                            if is_ident_simple(name) && is_base_type(ty) {
                                observe_var(&mut env, name, ty);
                            }
                        }
                    }
                }
            }
            continue;
        }
        if let Some(eq) = find_top_assign(t) {
            let name = t[..eq].trim();
            let rhs = t[eq + 1..].trim();
            if is_ident_simple(name) {
                if let Some(lt) = infer_literal_type(rhs) {
                    observe_var(&mut env, name, lt);
                }
            }
        }
    }
    env.into_iter()
        .filter_map(|(k, v)| v.map(|ty| (k, ty)))
        .collect()
}

/// 类型推断主入口。
pub fn infer_generics(src: &str) -> String {
    // 第一遍：收集泛型签名（跳过注释行）。
    let mut sigs: std::collections::HashMap<String, GenericSig> = std::collections::HashMap::new();
    for line in src.split('\n') {
        if line.trim_start().starts_with('#') {
            continue;
        }
        if let Some((name, sig)) = parse_generic_sig(line) {
            sigs.insert(name, sig);
        }
    }
    if sigs.is_empty() {
        return src.to_string();
    }

    // 变量类型环境：函数形参 + 简单字面量赋值（支持变量实参推断）。
    let var_types = collect_var_types(src);

    // 第二遍：扫描并改写"实参类型可确定"的泛型调用（字面量或已知类型变量）。
    let bytes = src.as_bytes();
    let n = bytes.len();
    let mut out = String::with_capacity(src.len());
    let mut i = 0usize;
    while i < n {
        // 行注释：原样复制到行尾。
        if bytes[i] == b'#' {
            let nl = src[i..].find('\n').map(|k| i + k).unwrap_or(n);
            out.push_str(&src[i..nl]);
            i = nl;
            continue;
        }
        // 字符串字面量：原样复制。
        if bytes[i] == b'"' || bytes[i] == b'\'' {
            let q = bytes[i];
            out.push(q as char);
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
        // 标识符：可能是泛型函数调用。
        if is_ident_char(bytes[i]) && !bytes[i].is_ascii_digit() {
            let start = i;
            while i < n && is_ident_char(bytes[i]) {
                i += 1;
            }
            let word = &src[start..i];

            let mut j = i;
            while j < n && bytes[j] == b' ' {
                j += 1;
            }
            let is_call = j < n && bytes[j] == b'(';
            // 前面是 ':' 说明是 `id::<...>` 显式实例化，跳过。
            let prev = if start > 0 { bytes[start - 1] } else { b' ' };

            if is_call && prev != b':' {
                if let Some(sig) = sigs.get(word) {
                    let lp = j;
                    // 找配对的 ')'（忽略字符串与嵌套括号）。
                    let mut depth = 0i32;
                    let mut rp = None;
                    let mut k = lp;
                    while k < n {
                        match bytes[k] {
                            b'"' | b'\'' => {
                                let q = bytes[k];
                                k += 1;
                                while k < n {
                                    if bytes[k] == b'\\' {
                                        k += 2;
                                        continue;
                                    }
                                    if bytes[k] == q {
                                        k += 1;
                                        break;
                                    }
                                    k += 1;
                                }
                            }
                            b'(' => {
                                depth += 1;
                                k += 1;
                            }
                            b')' => {
                                depth -= 1;
                                if depth == 0 {
                                    rp = Some(k);
                                    break;
                                }
                                k += 1;
                            }
                            _ => k += 1,
                        }
                    }
                    if let Some(rp) = rp {
                        let args = split_top(&src[lp + 1..rp]);
                        let mut inferred: std::collections::HashMap<String, String> =
                            std::collections::HashMap::new();
                        let mut ok = true;
                        for (idx, ty) in sig.param_types.iter().enumerate() {
                            if sig.tparams.contains(ty) {
                                if idx >= args.len() {
                                    ok = false;
                                    break;
                                }
                                // 先试字面量，再查变量类型环境（保守：查不到就放弃）。
                                let arg_ty = infer_literal_type(&args[idx]).map(|s| s.to_string())
                                    .or_else(|| var_types.get(args[idx].trim()).cloned());
                                match arg_ty {
                                    Some(lt) => {
                                        if let Some(prev_ty) = inferred.get(ty) {
                                            if prev_ty != &lt {
                                                ok = false;
                                                break;
                                            }
                                        } else {
                                            inferred.insert(ty.clone(), lt);
                                        }
                                    }
                                    None => {
                                        ok = false;
                                        break;
                                    }
                                }
                            }
                        }
                        for tp in &sig.tparams {
                            if !inferred.contains_key(tp) {
                                ok = false;
                                break;
                            }
                        }
                        if ok {
                            out.push_str(word);
                            out.push_str("::<");
                            for (ti, tp) in sig.tparams.iter().enumerate() {
                                if ti > 0 {
                                    // 与 hic 端保持一致的显式写法 `int, str`（带空格），
                                    // 复用已验证的 expand_generics 路径（无空格会触发
                                    // hic 本体 expand_generics 的实例去重缺陷）。
                                    out.push_str(", ");
                                }
                                out.push_str(inferred[tp].as_str());
                            }
                            out.push('>');
                            out.push_str(&src[i..=rp]); // 从标识符后到 ')'（含空格与括号）
                            i = rp + 1;
                            continue;
                        }
                    }
                }
            }
            out.push_str(word);
            continue;
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_without_generics() {
        let src = "def add(a: int, b: int) -> int:\n    return a + b\n\nx = add(1, 2)\n";
        assert_eq!(infer_generics(src), src);
    }

    #[test]
    fn infer_int_and_str() {
        let src = "def id<T>(x: T) -> T:\n    return x\n\na = id(5)\nb = id(\"hi\")\n";
        let out = infer_generics(src);
        assert!(out.contains("id::<int>(5)"), "{}", out);
        assert!(out.contains("id::<str>(\"hi\")"), "{}", out);
    }

    #[test]
    fn infer_two_params() {
        let src = "def pair<T, U>(a: T, b: U) -> T:\n    return a\n\np = pair(7, \"x\")\n";
        let out = infer_generics(src);
        assert!(out.contains("pair::<int, str>(7, \"x\")"), "{}", out);
    }

    #[test]
    fn skip_explicit() {
        let src = "def id<T>(x: T) -> T:\n    return x\n\na = id::<int>(5)\n";
        let out = infer_generics(src);
        assert!(out.contains("id::<int>(5)"), "{}", out);
        assert!(!out.contains("id::<int>::<"), "{}", out);
    }

    #[test]
    fn infer_variable_assignment_legacy() {
        // 0.1.3：变量实参现在可由简单赋值推断（原 0.1.1 行为是放弃推断）。
        let src = "def id<T>(x: T) -> T:\n    return x\n\na = 3\nb = id(a)\n";
        let out = infer_generics(src);
        assert!(out.contains("id::<int>(a)"), "{}", out);
    }

    #[test]
    fn skip_type_conflict() {
        let src = "def eq<T>(a: T, b: T) -> bool:\n    return true\n\nx = eq(1, \"s\")\n";
        let out = infer_generics(src);
        assert!(out.contains("eq(1, \"s\")"), "{}", out);
        assert!(!out.contains("eq::<"), "{}", out);
    }

    #[test]
    fn infer_variable_from_assignment() {
        let src = "def id<T>(x: T) -> T:\n    return x\n\na = 5\nb = id(a)\n";
        let out = infer_generics(src);
        assert!(out.contains("id::<int>(a)"), "{}", out);
    }

    #[test]
    fn infer_variable_from_param() {
        let src = "def id<T>(x: T) -> T:\n    return x\n\ndef use(n: int):\n    v = id(n)\n    return v\n";
        let out = infer_generics(src);
        assert!(out.contains("id::<int>(n)"), "{}", out);
    }

    #[test]
    fn skip_variable_conflict() {
        // x 同时被赋值为 int 与 str → 冲突 → 放弃推断
        let src = "def id<T>(x: T) -> T:\n    return x\n\nx = 5\nx = \"s\"\ny = id(x)\n";
        let out = infer_generics(src);
        assert!(out.contains("id(x)"), "{}", out);
        assert!(!out.contains("id::<"), "{}", out);
    }

    #[test]
    fn skip_unknown_variable() {
        // z 无任何赋值/形参来源 → 放弃推断
        let src = "def id<T>(x: T) -> T:\n    return x\n\ny = id(z)\n";
        let out = infer_generics(src);
        assert!(out.contains("id(z)"), "{}", out);
        assert!(!out.contains("id::<"), "{}", out);
    }
}
