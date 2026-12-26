//! 泛型实参类型推断：把 `id(5)` 改写为 `id::<int>(5)`。
//!
//! 与 Rust `hi` 的 `infer.rs` 逻辑一致；对不含泛型定义的源码逐字恒等
//! （这一点很关键——hic 本体源码里泛型只出现在注释中，所以自举链不受影响）。

use std::collections::HashMap;

/// 简单标识符：首字符为字母或下划线，其余为字母数字下划线。
fn is_ident_simple(s: &str) -> bool {
    let mut it = s.chars();
    match it.next() {
        None => false,
        Some(c) if c.is_alphabetic() || c == '_' => it.all(|c| c.is_alphanumeric() || c == '_'),
        _ => false,
    }
}

/// 可参与推断的基础类型（泛型参数名 T/U 不在其中）。
fn is_base_type(t: &str) -> bool {
    matches!(t, "int" | "float" | "bool" | "str")
}

/// 推断单个字面量/变量名的类型，失败返回 None。
fn lit_type(s: &str) -> Option<String> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    let first = t.chars().next().unwrap();
    if first == '"' || first == '\'' {
        return Some("str".into());
    }
    if t == "true" || t == "false" {
        return Some("bool".into());
    }
    let num = if let Some(rest) = t.strip_prefix('-') { rest } else { t };
    if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit() || c == '.') {
        if num.contains('.') {
            return Some("float".into());
        }
        if num.chars().all(|c| c.is_ascii_digit()) {
            return Some("int".into());
        }
    }
    None
}

/// 按顶层逗号切分（忽略字符串字面量与嵌套括号）。
fn split_top(s: &str) -> Vec<String> {
    let c: Vec<char> = s.chars().collect();
    let n = c.len();
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0i32;
    let mut i = 0usize;
    while i < n {
        let ch = c[i];
        if ch == '"' || ch == '\'' {
            let q = ch;
            i += 1;
            while i < n {
                if c[i] == '\\' {
                    i += 2;
                    continue;
                }
                if c[i] == q {
                    i += 1;
                    break;
                }
                i += 1;
            }
            continue;
        }
        if ch == '(' || ch == '[' || ch == '{' {
            depth += 1;
            i += 1;
        } else if ch == ')' || ch == ']' || ch == '}' {
            depth -= 1;
            i += 1;
        } else if ch == ',' && depth == 0 {
            out.push(c[start..i].iter().collect::<String>().trim().to_string());
            start = i + 1;
            i += 1;
        } else {
            i += 1;
        }
    }
    out.push(c[start..].iter().collect::<String>().trim().to_string());
    out
}

/// 找顶层赋值号的字符下标（忽略 ==/!=/>=/<=、字符串、括号）。
fn find_top_assign(s: &str) -> Option<usize> {
    let c: Vec<char> = s.chars().collect();
    let n = c.len();
    let mut depth = 0i32;
    let mut i = 0usize;
    while i < n {
        let ch = c[i];
        if ch == '"' || ch == '\'' {
            let q = ch;
            i += 1;
            while i < n {
                if c[i] == '\\' {
                    i += 2;
                    continue;
                }
                if c[i] == q {
                    i += 1;
                    break;
                }
                i += 1;
            }
            continue;
        }
        if ch == '(' || ch == '[' || ch == '{' {
            depth += 1;
            i += 1;
        } else if ch == ')' || ch == ']' || ch == '}' {
            depth -= 1;
            i += 1;
        } else if ch == '=' && depth == 0 {
            if i + 1 < n && c[i + 1] == '=' {
                i += 2;
                continue;
            }
            if i > 0 && matches!(c[i - 1], '!' | '>' | '<') {
                i += 1;
                continue;
            }
            return Some(i);
        } else {
            i += 1;
        }
    }
    None
}

/// 观察一次变量类型；同名观察到不同类型则标记为放弃（从结果中剔除）。
fn observe_var(env: &mut HashMap<String, Option<String>>, name: &str, ty: &str) {
    match env.get_mut(name) {
        None => {
            env.insert(name.to_string(), Some(ty.to_string()));
        }
        Some(slot) => {
            if let Some(existing) = slot {
                if existing != ty {
                    *slot = None;
                }
            }
        }
    }
}

/// 收集变量类型：函数形参 `def f(a: int)` 与简单赋值 `x = <literal>`。
fn collect_var_types(src: &str) -> HashMap<String, String> {
    let mut env: HashMap<String, Option<String>> = HashMap::new();
    for line in src.split('\n') {
        let t = line.trim();
        if t.starts_with('#') {
            continue;
        }
        if t.starts_with("def ") {
            if let Some(lp) = t.find('(') {
                let chars: Vec<char> = t.chars().collect();
                // 找到与 lp 对应的右括号（按字符下标）
                let lp_idx = t[..lp].chars().count();
                let mut depth = 0i32;
                let mut rp: Option<usize> = None;
                for (k, ch) in chars.iter().enumerate().skip(lp_idx) {
                    if *ch == '(' {
                        depth += 1;
                    } else if *ch == ')' {
                        depth -= 1;
                        if depth == 0 {
                            rp = Some(k);
                            break;
                        }
                    }
                }
                if let Some(rp) = rp {
                    let inner: String = chars[lp_idx + 1..rp].iter().collect();
                    for part in split_top(&inner) {
                        if let Some(colon) = part.find(':') {
                            let name = part[..colon].trim();
                            let ty = part[colon + 1..].trim();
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
            let chars: Vec<char> = t.chars().collect();
            let name: String = chars[..eq].iter().collect();
            let rhs: String = chars[eq + 1..].iter().collect();
            let name = name.trim();
            if is_ident_simple(name) {
                if let Some(lt) = lit_type(&rhs) {
                    observe_var(&mut env, name, &lt);
                }
            }
        }
    }
    env.into_iter()
        .filter_map(|(k, v)| v.map(|ty| (k, ty)))
        .collect()
}

/// 从 `def name<T,U>(a: T, b: U) -> T:` 解析出 (name, 类型参数, 形参类型)。
fn parse_sig(line: &str) -> Option<(String, Vec<String>, Vec<String>)> {
    let t = line.trim_start();
    if !t.starts_with("def ") {
        return None;
    }
    let rest: Vec<char> = t[4..].chars().collect();
    let mut name_end = 0usize;
    while name_end < rest.len() && (rest[name_end].is_alphanumeric() || rest[name_end] == '_') {
        name_end += 1;
    }
    if name_end == 0 {
        return None;
    }
    let name: String = rest[..name_end].iter().collect();
    let mut pos = name_end;
    while pos < rest.len() && rest[pos] == ' ' {
        pos += 1;
    }

    let mut tparams: Vec<String> = Vec::new();
    if pos < rest.len() && rest[pos] == '<' {
        let mut gt: Option<usize> = None;
        for k in pos + 1..rest.len() {
            if rest[k] == '>' {
                gt = Some(k);
                break;
            }
        }
        let gt = gt?;
        let inner: String = rest[pos + 1..gt].iter().collect();
        tparams = inner
            .split(',')
            .map(|x| x.trim().to_string())
            .filter(|x| !x.is_empty())
            .collect();
        pos = gt + 1;
        while pos < rest.len() && rest[pos] == ' ' {
            pos += 1;
        }
    }
    if tparams.is_empty() {
        return None;
    }
    if pos >= rest.len() || rest[pos] != '(' {
        return None;
    }

    let lp = pos;
    let mut depth = 0i32;
    let mut rp: Option<usize> = None;
    for (k, ch) in rest.iter().enumerate().skip(lp) {
        if *ch == '(' {
            depth += 1;
        } else if *ch == ')' {
            depth -= 1;
            if depth == 0 {
                rp = Some(k);
                break;
            }
        }
    }
    let rp = rp?;

    let inner: String = rest[lp + 1..rp].iter().collect();
    let mut param_types = Vec::new();
    for p in split_top(&inner) {
        if let Some(colon) = p.find(':') {
            let ty = p[colon + 1..].trim();
            if !ty.is_empty() {
                param_types.push(ty.to_string());
            }
        }
    }
    Some((name, tparams, param_types))
}

/// 主入口：改写带泛型定义的源码中的调用点。无泛型定义时原样返回。
pub fn infer_generics(src: &str) -> String {
    let mut sigs: HashMap<String, (Vec<String>, Vec<String>)> = HashMap::new();
    for line in src.split('\n') {
        if line.trim_start().starts_with('#') {
            continue;
        }
        if let Some((name, tparams, ptypes)) = parse_sig(line) {
            sigs.insert(name, (tparams, ptypes));
        }
    }
    if sigs.is_empty() {
        return src.to_string();
    }

    let var_types = collect_var_types(src);
    let c: Vec<char> = src.chars().collect();
    let n = c.len();
    let mut out = String::with_capacity(src.len() + 16);
    let mut i = 0usize;

    while i < n {
        let ch = c[i];

        // 注释：整段原样带到行尾
        if ch == '#' {
            while i < n && c[i] != '\n' {
                out.push(c[i]);
                i += 1;
            }
            continue;
        }

        // 字符串 / 字符字面量：整段原样带过
        if ch == '"' || ch == '\'' {
            let q = ch;
            out.push(ch);
            i += 1;
            while i < n {
                if c[i] == '\\' {
                    out.push(c[i]);
                    i += 1;
                    if i < n {
                        out.push(c[i]);
                        i += 1;
                    }
                    continue;
                }
                out.push(c[i]);
                if c[i] == q {
                    i += 1;
                    break;
                }
                i += 1;
            }
            continue;
        }

        // 标识符
        if (ch.is_alphanumeric() || ch == '_') && !ch.is_ascii_digit() {
            let start = i;
            while i < n && (c[i].is_alphanumeric() || c[i] == '_') {
                i += 1;
            }
            let word: String = c[start..i].iter().collect();

            let mut j = i;
            while j < n && c[j] == ' ' {
                j += 1;
            }
            let is_call = j < n && c[j] == '(';
            let prev = if start > 0 { c[start - 1] } else { ' ' };

            if is_call && prev != ':' {
                if let Some((tparams, ptypes)) = sigs.get(&word) {
                    // 扫描实参列表，找配对的右括号
                    let lp = j;
                    let mut depth = 0i32;
                    let mut rp: Option<usize> = None;
                    let mut k = lp;
                    while k < n {
                        let ck = c[k];
                        if ck == '"' || ck == '\'' {
                            let q = ck;
                            k += 1;
                            while k < n {
                                if c[k] == '\\' {
                                    k += 2;
                                    continue;
                                }
                                if c[k] == q {
                                    k += 1;
                                    break;
                                }
                                k += 1;
                            }
                            continue;
                        }
                        if ck == '(' {
                            depth += 1;
                            k += 1;
                        } else if ck == ')' {
                            depth -= 1;
                            if depth == 0 {
                                rp = Some(k);
                                break;
                            }
                            k += 1;
                        } else {
                            k += 1;
                        }
                    }

                    if let Some(rp) = rp {
                        let inner: String = c[lp + 1..rp].iter().collect();
                        let args = split_top(&inner);
                        let mut inferred: HashMap<String, String> = HashMap::new();
                        let mut ok = true;

                        for (idx, ty) in ptypes.iter().enumerate() {
                            if !tparams.iter().any(|t| t == ty) {
                                continue;
                            }
                            if idx >= args.len() {
                                ok = false;
                                break;
                            }
                            let lt = match lit_type(&args[idx]) {
                                Some(x) => x,
                                None => match var_types.get(args[idx].trim()) {
                                    Some(x) => x.clone(),
                                    None => {
                                        ok = false;
                                        break;
                                    }
                                },
                            };
                            match inferred.get(ty) {
                                Some(existing) if *existing != lt => {
                                    ok = false;
                                    break;
                                }
                                Some(_) => {}
                                None => {
                                    inferred.insert(ty.clone(), lt);
                                }
                            }
                        }
                        if ok {
                            for tp in tparams.iter() {
                                if !inferred.contains_key(tp) {
                                    ok = false;
                                    break;
                                }
                            }
                        }

                        if ok {
                            // 用 ", " 分隔，与已验证的显式写法一致；无空格会触发
                            // 本体 expand_generics 的实例去重缺陷（重复 define）。
                            let suffix = tparams
                                .iter()
                                .map(|tp| inferred[tp].as_str())
                                .collect::<Vec<_>>()
                                .join(", ");
                            out.push_str(&word);
                            out.push_str("::<");
                            out.push_str(&suffix);
                            out.push('>');
                            let tail: String = c[i..rp + 1].iter().collect();
                            out.push_str(&tail);
                            i = rp + 1;
                            continue;
                        }
                    }
                }
            }

            out.push_str(&word);
            continue;
        }

        out.push(ch);
        i += 1;
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_generic_is_identity() {
        let src = "def main():\n    print(1)\n";
        assert_eq!(infer_generics(src), src);
    }

    #[test]
    fn rewrite_int_call() {
        let src = "def id<T>(x: T) -> T:\n    return x\n\ndef main():\n    print(id(5))\n";
        assert!(infer_generics(src).contains("id::<int>(5)"));
    }

    #[test]
    fn rewrite_str_call() {
        let src = "def id<T>(x: T) -> T:\n    return x\n\ndef main():\n    print(id(\"hi\"))\n";
        assert!(infer_generics(src).contains("id::<str>(\"hi\")"));
    }

    #[test]
    fn explicit_generic_untouched() {
        let src = "def id<T>(x: T) -> T:\n    return x\n\ndef main():\n    print(id::<int>(5))\n";
        assert!(!infer_generics(src).contains("id::<int>::<int>"));
    }

    #[test]
    fn two_params_infer() {
        let src = "def pair<A, B>(a: A, b: B) -> A:\n    return a\n\ndef main():\n    print(pair(1, \"x\"))\n";
        assert!(infer_generics(src).contains("pair::<int, str>(1, \"x\")"));
    }

    #[test]
    fn var_type_fallback() {
        let src = "def id<T>(x: T) -> T:\n    return x\n\ndef main():\n    n = 42\n    print(id(n))\n";
        assert!(infer_generics(src).contains("id::<int>(n)"));
    }
}
