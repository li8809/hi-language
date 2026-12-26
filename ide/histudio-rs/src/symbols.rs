//! Hi 语言轻量符号索引：为 IDE 提供作用域感知的自动补全与跳转定义。
//!
//! 不依赖 LSP server 的本地方案：扫描当前工作区所有标签页的源码与 use 模块，
//! 建立符号表（函数/结构体/extern/变量/枚举），提供：
//!   - 作用域级补全候选（当前函数的局部变量/形参优先，全局函数次之）
//!   - 类型提示（`name: type` 的 type 被记录并显示在补全列表）
//!   - 跳转定义（符号 -> 文件 + 行号）
//!
//! v0.1.2（语义增强）：新增 `scope`（所属函数）与 `type_hint`（类型标注），
//! 补全时按当前光标所在函数过滤局部变量，避免跨函数变量污染候选。
//! 断点调试（DAP/gdb）见 docs/技术文档/IDE能力说明.md。

use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub enum SymbolKind {
    Function,
    Struct,
    Extern,
    Variable,
    Enum,
    Parameter,
    /// struct 字段（0.1.3 成员补全）
    Field,
}

#[derive(Debug, Clone)]
pub struct Symbol {
    pub name: String,
    pub kind: SymbolKind,
    /// 1-based 行号
    pub line: usize,
    /// 定义所在文件路径（None 表示未保存的标签页）
    pub file: Option<PathBuf>,
    /// 标签页序号（用于未保存文件定位；usize::MAX 表示来自 use 模块）
    pub tab: usize,
    /// 所属函数名（顶层函数定义域用其自身名；模块级符号为 None）
    pub scope: Option<String>,
    /// 显式类型标注（如 `x: int` -> Some("int")）
    pub type_hint: Option<String>,
    /// 函数的签名摘要（如 `(int, str) -> bool`），仅函数符号有
    pub signature: Option<String>,
}

impl Symbol {
    fn display(&self) -> String {
        let k = match self.kind {
            SymbolKind::Function => "def",
            SymbolKind::Struct => "struct",
            SymbolKind::Extern => "extern",
            SymbolKind::Variable => "var",
            SymbolKind::Enum => "enum",
            SymbolKind::Parameter => "param",
            SymbolKind::Field => "field",
        };
        let mut s = format!("{} {}", k, self.name);
        if let Some(sig) = &self.signature {
            s.push_str(sig);
        }
        if let Some(ty) = &self.type_hint {
            s.push_str(": ");
            s.push_str(ty);
        }
        s.push_str(&format!(" :{}", self.line));
        s
    }
}

/// 从一行 `def name(params) -> ret:` 中提取函数名、参数与返回类型签名。
fn parse_def(line: &str) -> Option<(String, Vec<(String, Option<String>)>, Option<String>)> {
    let t = line.trim_start();
    let rest = t.strip_prefix("def ").or_else(|| t.strip_prefix("async def "))?;
    let lp = rest.find('(')?;
    let name = rest[..lp].trim().to_string();
    if name.is_empty() {
        return None;
    }
    // 参数列表到配对的 ')'
    let mut depth = 0i32;
    let mut rp = None;
    for (i, ch) in rest[lp..].char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    rp = Some(lp + i);
                    break;
                }
            }
            _ => {}
        }
    }
    let rp = rp?;
    let params_str = &rest[lp + 1..rp];
    let mut params = Vec::new();
    for part in split_top(params_str, ',') {
        let p = part.trim();
        if p.is_empty() || p == "self" {
            continue;
        }
        if let Some(col) = p.find(':') {
            let pn = p[..col].trim().to_string();
            let ty = p[col + 1..].trim();
            let ty = ty.split('=').next().unwrap_or(ty).trim();
            if !pn.is_empty() {
                params.push((pn, if ty.is_empty() { None } else { Some(ty.to_string()) }));
            }
        } else {
            let pn = p.split('=').next().unwrap_or(p).trim().to_string();
            if !pn.is_empty() {
                params.push((pn, None));
            }
        }
    }
    // 返回类型 `-> type:`
    let after = rest[rp + 1..].trim();
    let ret = if let Some(r) = after.strip_prefix("->") {
        let r = r.trim().trim_end_matches(':').trim();
        if r.is_empty() { None } else { Some(r.to_string()) }
    } else {
        None
    };
    Some((name, params, ret))
}

/// 按顶层分隔符切分（跳过括号/方括号内部）。
fn split_top(s: &str, sep: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut st = 0usize;
    for (i, ch) in s.char_indices() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            c if c == sep && depth == 0 => {
                out.push(s[st..i].to_string());
                st = i + ch.len_utf8();
            }
            _ => {}
        }
    }
    out.push(s[st..].to_string());
    out
}

fn signature_text(params: &[(String, Option<String>)], ret: &Option<String>) -> String {
    let ps: Vec<String> = params.iter().map(|(n, t)| match t {
        Some(ty) => format!("{}: {}", n, ty),
        None => n.clone(),
    }).collect();
    let mut s = format!("({})", ps.join(", "));
    if let Some(r) = ret {
        s.push_str(" -> ");
        s.push_str(r);
    }
    s
}

/// 从一段源码中提取符号定义（作用域感知）。
pub fn scan_source(src: &str, file: Option<PathBuf>, tab: usize, out: &mut Vec<Symbol>) {
    let mut cur_fn: Option<String> = None;
    let mut cur_struct: Option<String> = None;
    for (idx, line) in src.lines().enumerate() {
        let line_no = idx + 1;
        let t = line.trim_start();
        let lead = line.len() - t.len();

        // 函数定义（含形参、返回类型签名）
        if t.starts_with("def ") || t.starts_with("async def ") {
            cur_struct = None;
            if let Some((name, params, ret)) = parse_def(line) {
                cur_fn = Some(name.clone());
                out.push(Symbol {
                    name: name.clone(), kind: SymbolKind::Function, line: line_no,
                    file: file.clone(), tab, scope: None,
                    type_hint: ret.clone(),
                    signature: Some(signature_text(&params, &ret)),
                });
                // 形参作为 Parameter 符号，归属该函数作用域
                for (pn, pty) in params {
                    out.push(Symbol {
                        name: pn, kind: SymbolKind::Parameter, line: line_no,
                        file: file.clone(), tab, scope: Some(name.clone()),
                        type_hint: pty, signature: None,
                    });
                }
            }
            continue;
        }
        if let Some(rest) = t.strip_prefix("struct ") {
            let name = rest.trim_end_matches(':').trim();
            if !name.is_empty() {
                out.push(Symbol { name: name.to_string(), kind: SymbolKind::Struct, line: line_no, file: file.clone(), tab, scope: None, type_hint: None, signature: None });
                if lead == 0 { cur_struct = Some(name.to_string()); }
            }
            continue;
        }
        if let Some(rest) = t.strip_prefix("enum ") {
            let name = rest.trim_end_matches(':').trim();
            if !name.is_empty() {
                out.push(Symbol { name: name.to_string(), kind: SymbolKind::Enum, line: line_no, file: file.clone(), tab, scope: None, type_hint: None, signature: None });
            }
            cur_struct = None;
            continue;
        }
        if t.starts_with("extern ") {
            let rest = t[7..].trim();
            let rest = if rest.starts_with('"') {
                if let Some(end) = rest[1..].find('"') { rest[end + 2..].trim() } else { rest }
            } else { rest };
            if let Some(name) = rest.split(|c: char| !c.is_alphanumeric() && c != '_').next() {
                if !name.is_empty() {
                    // extern 的返回类型可从 `-> type` 提取
                    let ret = rest.find("->").map(|i| rest[i + 2..].trim().trim_end_matches(':').trim().to_string()).filter(|s| !s.is_empty());
                    out.push(Symbol { name: name.to_string(), kind: SymbolKind::Extern, line: line_no, file: file.clone(), tab, scope: None, type_hint: ret, signature: None });
                }
            }
            cur_struct = None;
            continue;
        }
        // 0.1.3：struct 体内的缩进行解析为字段（成员补全数据源）。
        if lead > 0 {
            if let Some(sname) = cur_struct.clone() {
                let body = t.trim_end_matches(':').trim();
                let body = body.split('#').next().unwrap_or(body).trim();
                if let Some(col) = body.find(':') {
                    let fname = body[..col].trim();
                    let fty = body[col + 1..].trim();
                    if !fname.is_empty()
                        && fname.chars().next().map(|c| c.is_alphabetic() || c == '_').unwrap_or(false)
                        && fname.chars().all(|c| c.is_alphanumeric() || c == '_')
                        && !is_keyword(fname)
                    {
                        out.push(Symbol {
                            name: fname.to_string(), kind: SymbolKind::Field, line: line_no,
                            file: file.clone(), tab, scope: Some(sname),
                            type_hint: Some(fty.to_string()).filter(|s| !s.is_empty()), signature: None,
                        });
                    }
                }
                continue;
            }
        } else if !t.is_empty() && !t.starts_with('#') {
            cur_struct = None;
            if !t.starts_with("use ") {
                cur_fn = None;
            }
        }
        if lead > 0 {
            // 局部变量：`name =` 或 `name: type =`
            let body = t;
            if let Some(eq) = body.find('=') {
                let lhs = body[..eq].trim();
                let (name, ty) = if let Some(col) = lhs.find(':') {
                    (lhs[..col].trim(), Some(lhs[col + 1..].trim().to_string()).filter(|s| !s.is_empty()))
                } else {
                    (lhs, None)
                };
                if !name.is_empty()
                    && name.chars().next().map(|c| c.is_alphabetic() || c == '_').unwrap_or(false)
                    && name.chars().all(|c| c.is_alphanumeric() || c == '_')
                    && !is_keyword(name)
                {
                    out.push(Symbol { name: name.to_string(), kind: SymbolKind::Variable, line: line_no, file: file.clone(), tab, scope: cur_fn.clone(), type_hint: ty, signature: None });
                }
            }
        }
    }
}

fn is_keyword(s: &str) -> bool {
    matches!(s, "if" | "else" | "while" | "for" | "in" | "return" | "def" | "struct" | "enum" | "extern" | "use" | "match" | "case" | "and" | "or" | "not")
}

/// 从源码中提取 `use "module"` 引用的模块名。
pub fn scan_use_modules(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in src.lines() {
        let t = line.trim_start();
        if let Some(rest) = t.strip_prefix("use ") {
            let rest = rest.trim();
            if rest.starts_with('"') {
                if let Some(end) = rest[1..].find('"') {
                    let name = &rest[1..1 + end];
                    if !name.is_empty() { out.push(name.to_string()); }
                }
            }
        }
    }
    out
}

/// 判断某行是否位于名为 `fname` 的函数体内（启发式：向上找最近的 `def fname`）。
pub fn function_at_line(src: &str, line_no: usize) -> Option<String> {
    let mut cur: Option<String> = None;
    for (idx, line) in src.lines().enumerate() {
        if idx + 1 > line_no { break; }
        let t = line.trim_start();
        if t.starts_with("def ") || t.starts_with("async def ") {
            if let Some((name, _, _)) = parse_def(line) { cur = Some(name); }
        }
    }
    cur
}

/// 符号索引：跨标签页 + use 模块的符号表。
#[derive(Default)]
pub struct SymbolIndex {
    pub symbols: Vec<Symbol>,
    pub module_files: Vec<(String, PathBuf)>,
}

impl SymbolIndex {
    pub fn rebuild_with(tabs: &[crate::Tab], stdlib_dir: Option<&PathBuf>) -> Self {
        let mut symbols = Vec::new();
        let mut module_files: Vec<(String, PathBuf)> = Vec::new();
        for (i, tab) in tabs.iter().enumerate() {
            scan_source(&tab.content, tab.path.clone(), i, &mut symbols);
        }
        let mut wanted: Vec<String> = Vec::new();
        for tab in tabs.iter() {
            for m in scan_use_modules(&tab.content) {
                if !wanted.contains(&m) { wanted.push(m); }
            }
        }
        let local_dir = tabs.iter().find_map(|t| t.path.as_ref().and_then(|p| p.parent().map(|d| d.to_path_buf())));
        for m in wanted {
            let mut found: Option<PathBuf> = None;
            if let Some(dir) = local_dir.as_ref() {
                let p = dir.join(format!("{}.hi", m));
                if p.is_file() { found = Some(p); }
            }
            if found.is_none() {
                if let Some(dir) = stdlib_dir {
                    let p = dir.join(format!("{}.hi", m));
                    if p.is_file() { found = Some(p); }
                }
            }
            if let Some(p) = found {
                if let Ok(content) = std::fs::read_to_string(&p) {
                    let pseudo_tab = usize::MAX;
                    scan_source(&content, Some(p.clone()), pseudo_tab, &mut symbols);
                    module_files.push((m.clone(), p));
                }
            }
        }
        Self { symbols, module_files }
    }

    pub fn rebuild(tabs: &[crate::Tab]) -> Self { Self::rebuild_with(tabs, None) }

    fn kind_rank(k: &SymbolKind) -> u8 {
        match k {
            SymbolKind::Parameter => 0,
            SymbolKind::Variable => 1,
            SymbolKind::Function => 2,
            SymbolKind::Struct => 3,
            SymbolKind::Enum => 4,
            SymbolKind::Extern => 5,
            SymbolKind::Field => 6,
        }
    }

    /// 作用域级补全：当前函数内的局部变量/形参优先，全局定义次之，
    /// 其他函数内的局部变量降权（避免跨作用域污染候选）。
    pub fn complete_in_scope(&self, prefix: &str, current_fn: Option<&str>, limit: usize) -> Vec<Symbol> {
        let mut seen = std::collections::HashSet::new();
        let mut out: Vec<Symbol> = self.symbols.iter()
            .filter(|s| s.name.starts_with(prefix) && seen.insert(s.name.clone()))
            .cloned()
            .collect();
        let score = |s: &Symbol| -> (u8, u8) {
            let local = match s.scope.as_deref() {
                Some(sc) => {
                    if Some(sc) == current_fn {
                        // 当前函数的局部变量/形参：最高优先
                        if matches!(s.kind, SymbolKind::Variable | SymbolKind::Parameter) { 0 } else { 2 }
                    } else {
                        // 别的函数的局部变量：降到最后
                        if matches!(s.kind, SymbolKind::Variable | SymbolKind::Parameter) { 9 } else { 2 }
                    }
                }
                None => Self::kind_rank(&s.kind),
            };
            (local, Self::kind_rank(&s.kind))
        };
        out.sort_by(|a, b| score(a).cmp(&score(b)).then(a.name.cmp(&b.name)));
        out.truncate(limit);
        out
    }

    /// 兼容旧调用：不带作用域的补全。
    pub fn complete(&self, prefix: &str, limit: usize) -> Vec<Symbol> {
        self.complete_in_scope(prefix, None, limit)
    }

    /// 当前作用域内变量/形参的类型标注（用于 `p.` 成员补全）。
    pub fn variable_type(&self, name: &str, current_fn: Option<&str>) -> Option<String> {
        // 优先当前函数的局部变量/形参
        for s in self.symbols.iter() {
            if s.name == name && matches!(s.kind, SymbolKind::Variable | SymbolKind::Parameter) {
                if s.scope.as_deref() == current_fn {
                    if let Some(ty) = &s.type_hint { return Some(ty.clone()); }
                }
            }
        }
        for s in self.symbols.iter() {
            if s.name == name && matches!(s.kind, SymbolKind::Variable | SymbolKind::Parameter) {
                if let Some(ty) = &s.type_hint { return Some(ty.clone()); }
            }
        }
        None
    }

    /// 成员补全：给出结构体 `type_name` 的字段列表，按前缀过滤。
    pub fn complete_member(&self, type_name: &str, prefix: &str, limit: usize) -> Vec<Symbol> {
        let base = type_name.trim().trim_start_matches('[').trim_end_matches(']').trim();
        let mut out: Vec<Symbol> = self.symbols.iter()
            .filter(|s| s.kind == SymbolKind::Field
                && s.scope.as_deref() == Some(base)
                && s.name.starts_with(prefix))
            .cloned()
            .collect();
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out.truncate(limit);
        out
    }

    pub fn find_definition(&self, name: &str) -> Option<&Symbol> {
        self.symbols.iter().find(|s| s.name == name && matches!(s.kind, SymbolKind::Function | SymbolKind::Struct | SymbolKind::Enum | SymbolKind::Extern))
    }

    pub fn completion_labels(&self, prefix: &str, limit: usize) -> Vec<String> {
        self.complete(prefix, limit).iter().map(|s| s.display()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_definitions() {
        let src = "def foo(x: int) -> int:\n    y = x + 1\n    return y\nstruct Point:\n    x: int\n";
        let mut out = Vec::new();
        scan_source(src, None, 0, &mut out);
        assert!(out.iter().any(|s| s.name == "foo" && s.kind == SymbolKind::Function && s.signature.as_deref() == Some("(x: int) -> int")));
        assert!(out.iter().any(|s| s.name == "Point" && s.kind == SymbolKind::Struct));
        assert!(out.iter().any(|s| s.name == "y" && s.kind == SymbolKind::Variable && s.scope.as_deref() == Some("foo")));
        assert!(out.iter().any(|s| s.name == "x" && s.kind == SymbolKind::Parameter && s.type_hint.as_deref() == Some("int")));
    }

    #[test]
    fn complete_prefix() {
        let src = "def foo():\n    return 0\ndef foobar():\n    return 1\n";
        let mut out = Vec::new();
        scan_source(src, None, 0, &mut out);
        let idx = SymbolIndex { symbols: out, module_files: Vec::new() };
        let c = idx.complete("foo", 10);
        assert_eq!(c.len(), 2);
    }

    #[test]
    fn scope_aware_complete() {
        let src = "def alpha():\n    apple = 1\n    return apple\ndef beta():\n    banana = 2\n    return banana\n";
        let mut out = Vec::new();
        scan_source(src, None, 0, &mut out);
        let idx = SymbolIndex { symbols: out, module_files: Vec::new() };
        // 在 beta 作用域补全 "a"：alpha 的 apple 应排在 beta 的局部之后（此处只有 apple 匹配前缀）
        let c = idx.complete_in_scope("a", Some("beta"), 10);
        assert!(c.iter().any(|s| s.name == "apple"));
        // 函数符号的签名带类型
        let c2 = idx.complete_in_scope("beta", None, 10);
        assert!(c2[0].signature.is_some());
    }

    #[test]
    fn function_at_line_test() {
        let src = "def alpha():\n    x = 1\ndef beta():\n    y = 2\n";
        assert_eq!(function_at_line(src, 2).as_deref(), Some("alpha"));
        assert_eq!(function_at_line(src, 4).as_deref(), Some("beta"));
    }

    #[test]
    fn struct_fields_and_member_complete() {
        let src = "struct Point:\n    x: int\n    y: int\n\ndef main():\n    p: Point = Point(1, 2)\n    print(p.x)\n";
        let mut out = Vec::new();
        scan_source(src, None, 0, &mut out);
        assert!(out.iter().any(|s| s.kind == SymbolKind::Field && s.name == "x" && s.scope.as_deref() == Some("Point")));
        assert!(out.iter().any(|s| s.kind == SymbolKind::Field && s.name == "y" && s.type_hint.as_deref() == Some("int")));
        let idx = SymbolIndex { symbols: out, module_files: Vec::new() };
        let vt = idx.variable_type("p", Some("main"));
        assert_eq!(vt.as_deref(), Some("Point"));
        let m = idx.complete_member("Point", "", 10);
        assert_eq!(m.len(), 2);
        let m2 = idx.complete_member("Point", "y", 10);
        assert_eq!(m2.len(), 1);
        assert_eq!(m2[0].name, "y");
    }

    #[test]
    fn scan_use_lines() {
        let src = "# comment\nuse \"math\"\nuse \"string\"\ndef main():\n    print(1)\n";
        let mods = scan_use_modules(src);
        assert_eq!(mods, vec!["math".to_string(), "string".to_string()]);
    }
}
