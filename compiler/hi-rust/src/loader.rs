//! 模块加载器：解析 use 语句，递归加载 .hi 文件并合并为单一 Program。
//!
//! 语法：`use "math"` 或 `use "path/to/lib.hi"`
//! 路径解析顺序：相对源文件目录 → stdlib 目录（HI_STDLIB / 可执行文件同级 / 当前工作目录）。
//! 去重：主程序符号优先；循环导入会被检测并报错。

use crate::error::{HiError, HiResult};
use crate::generics::expand_generics;
use crate::infer::infer_generics;
use crate::matchpass::expand_match;
use crate::resultpass::expand_result;
use crate::lexer::Lexer;
use crate::parser::ast::*;
use crate::parser::parse;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub struct Loader {
    /// 已加载文件的规范化路径（避免重复加载）
    loaded: HashSet<PathBuf>,
    /// 正在加载的栈（检测循环导入）
    loading: Vec<PathBuf>,
    /// 已登记的符号名（函数/struct），用于跨模块去重
    defined: HashSet<String>,
    /// 基础目录（主源文件所在目录）
    base_dir: PathBuf,
    /// 模块搜索目录
    search_dirs: Vec<PathBuf>,
    /// 原生运行时（dict/strbuf）extern 声明是否已注入（全程序一次）
    rt_decls_loaded: bool,
}

/// v7.2 ENUM: 把 `enum Name:` 常量枚举降级为整数（与 hic 的 expand_enum 同语义）。
/// - 删除 enum 块（定义行 + 缩进的变体行）
/// - `Name.VAR` 引用替换为变体序号（0,1,2...）
/// 采用逐行处理 + 逐字符扫描，保持与 hic 后端一致的文本语义。
fn expand_enum(src: &str) -> String {
    let lines: Vec<&str> = src.split('\n').collect();
    // 第一遍：收集 enum 表 (Name, Var) -> idx
    let mut table: std::collections::HashMap<String, i64> = std::collections::HashMap::new();
    let mut enums: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < lines.len() {
        let t = lines[i].trim();
        if t.starts_with("enum ") {
            let name = t[5..].trim_end_matches(':').trim().to_string();
            enums.push(name.clone());
            let mut idx = 0i64;
            let mut j = i + 1;
            while j < lines.len() {
                let line = lines[j];
                if line.trim().is_empty() { j += 1; continue; }
                let lead = line.len() - line.trim_start().len();
                if lead == 0 { break; }
                let vt = line.trim();
                let vname = vt.split('=').next().unwrap_or(vt).trim();
                table.insert(format!("{}.{}", name, vname), idx);
                idx += 1;
                j += 1;
            }
            i = j;
        } else {
            i += 1;
        }
    }
    if table.is_empty() { return src.to_string(); }
    // 第二遍：删除 enum 块，替换 Name.VAR
    let mut out: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < lines.len() {
        let t = lines[i].trim();
        if t.starts_with("enum ") {
            i += 1;
            while i < lines.len() {
                let line = lines[i];
                if line.trim().is_empty() { i += 1; continue; }
                let lead = line.len() - line.trim_start().len();
                if lead == 0 { break; }
                i += 1;
            }
            continue;
        }
        // 替换该行中的所有 Name.VAR；枚举名作为类型标注时改写为 int
        let mut res = String::new();
        let bytes = lines[i].as_bytes();
        let mut p = 0usize;
        let mut inq = false;
        while p < bytes.len() {
            let ch = bytes[p];
            if inq {
                res.push(ch as char);
                if ch == b'\\' && p + 1 < bytes.len() {
                    res.push(bytes[p + 1] as char);
                    p += 2;
                    continue;
                }
                if ch == b'"' { inq = false; }
                p += 1;
                continue;
            }
            if ch == b'"' {
                inq = true;
                res.push('"');
                p += 1;
                continue;
            }
            if ch != b'.' && (ch.is_ascii_alphabetic() || ch == b'_') {
                let st = p;
                p += 1;
                while p < bytes.len() {
                    let c = bytes[p];
                    if c.is_ascii_alphanumeric() || c == b'_' { p += 1; } else { break; }
                }
                let word = &lines[i][st..p];
                if p < bytes.len() && bytes[p] == b'.' {
                    let mut r = p + 1;
                    while r < bytes.len() {
                        let c = bytes[r];
                        if c.is_ascii_alphanumeric() || c == b'_' { r += 1; } else { break; }
                    }
                    let vr = &lines[i][p + 1..r];
                    let key = format!("{}.{}", word, vr);
                    if let Some(&v) = table.get(&key) {
                        res.push_str(&v.to_string());
                        p = r;
                        continue;
                    }
                }
                if enums.iter().any(|e| e == word) {
                    res.push_str("int");
                    continue;
                }
                res.push_str(word);
                continue;
            }
            if ch == b'.' {
                let mut l = p;
                while l > 0 {
                    let c = bytes[l - 1];
                    if c.is_ascii_alphanumeric() || c == b'_' { l -= 1; } else { break; }
                }
                let nm = &lines[i][l..p];
                let mut r = p + 1;
                while r < bytes.len() {
                    let c = bytes[r];
                    if c.is_ascii_alphanumeric() || c == b'_' { r += 1; } else { break; }
                }
                let vr = &lines[i][p + 1..r];
                let key = format!("{}.{}", nm, vr);
                if let Some(&v) = table.get(&key) {
                    let id_len = p - l;
                    let newlen = res.len().saturating_sub(id_len);
                    res.truncate(newlen);
                    res.push_str(&v.to_string());
                    p = r;
                    continue;
                }
            }
            res.push(ch as char);
            p += 1;
        }
        out.push(res);
        i += 1;
    }
    out.join("\n")
}

impl Loader {
    pub fn new(base_dir: PathBuf) -> Self {
        let mut search_dirs = vec![base_dir.clone()];
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                search_dirs.push(dir.join("stdlib"));
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            search_dirs.push(cwd.join("stdlib"));
            search_dirs.push(cwd.clone());
        }
        if let Ok(p) = std::env::var("HI_STDLIB") {
            // 支持多目录：以平台路径分隔符分隔（Linux/macOS ':'，Windows ';'）。
            // 供 hip 包管理器把多个已注册包目录注入 use 解析路径。
            let sep = if cfg!(windows) { ';' } else { ':' };
            for part in p.split(sep).filter(|s| !s.is_empty()) {
                search_dirs.push(PathBuf::from(part));
            }
        }
        Self {
            loaded: HashSet::new(),
            loading: Vec::new(),
            defined: HashSet::new(),
            base_dir,
            search_dirs,
            rt_decls_loaded: false,
        }
    }

    /// 对一份源码执行原生运行时注入：首个需要的文件注入完整声明，
    /// 其余仅做类型名重写（避免多个模块重复定义 dict_has 等包装函数）。
    fn inject_source(&mut self, src: &str) -> Option<String> {
        if self.rt_decls_loaded {
            crate::native_rt::inject_types(src)
        } else {
            let r = crate::native_rt::inject(src);
            if r.is_some() {
                self.rt_decls_loaded = true;
            }
            r
        }
    }

    /// 从源码字符串加载主程序
    pub fn load_source(&mut self, src: &str) -> HiResult<Program> {
        let injected = self.inject_source(src);
        let src2 = injected.as_deref().unwrap_or(src);
        let inferred = infer_generics(src2);
        let mono = expand_generics(&inferred);
        let matched = expand_match(&mono);
        let resulted = expand_result(&matched);
        let expanded = expand_enum(&resulted);
        let program = parse(Lexer::new(&expanded).tokenize()?)?;
        self.expand(program, true)
    }

    /// 从文件路径加载主程序
    pub fn load_file(&mut self, path: &Path) -> HiResult<Program> {
        let src = std::fs::read_to_string(path)
            .map_err(|e| HiError::io(format!("读取 '{}' 失败: {}", path.display(), e)))?;
        let canon = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        self.loaded.insert(canon.clone());
        self.loading.push(canon.clone());
        let injected = self.inject_source(&src);
        let src2 = injected.as_deref().unwrap_or(&src);
        let inferred = infer_generics(src2);
        let mono = expand_generics(&inferred);
        let matched = expand_match(&mono);
        let resulted = expand_result(&matched);
        let expanded = expand_enum(&resulted);
        let program = parse(Lexer::new(&expanded).tokenize()?)?;
        let result = self.expand(program, true);
        self.loading.pop();
        result
    }

    /// 展开 program 中的 use 语句，合并成一个扁平 Program。
    /// is_root=true 时先登记本程序顶层符号，确保主程序定义优先于被导入模块。
    fn expand(&mut self, program: Program, is_root: bool) -> HiResult<Program> {
        if is_root {
            for item in &program.items {
                if let Some(sym) = Self::symbol_name(item) {
                    self.defined.insert(sym);
                }
            }
        }

        let mut out = Vec::new();
        for item in program.items {
            match item {
                Item::Use { path, pos } => {
                    let target = self.resolve_path(&path)?;
                    // 先检测循环导入（正在栈中），再处理重复加载
                    if self.loading.contains(&target) {
                        return Err(HiError::io(format!(
                            "循环导入：{}（第 {} 行）",
                            target.display(), pos.line
                        )));
                    }
                    if self.loaded.contains(&target) {
                        continue;
                    }
                    self.loaded.insert(target.clone());
                    self.loading.push(target.clone());
                    let sub_src = std::fs::read_to_string(&target)
                        .map_err(|e| HiError::io(format!("读取模块 '{}' 失败: {}", path, e)))?;
                    let sub_injected = self.inject_source(&sub_src);
                    let sub_base = sub_injected.as_deref().unwrap_or(&sub_src);
                    let sub_inferred = infer_generics(sub_base);
                    let sub_mono = expand_generics(&sub_inferred);
                    let sub_matched = expand_match(&sub_mono);
                    let sub_result = expand_result(&sub_matched);
                    let sub_program = parse(Lexer::new(&sub_result).tokenize()?)?;
                    let expanded = self.expand(sub_program, false)?;
                    // expand(sub, false) 内部已完成跨模块去重并登记符号，这里直接合并
                    out.extend(expanded.items);
                    self.loading.pop();
                }
                other => {
                    let sym = Self::symbol_name(&other);
                    if !is_root {
                        if let Some(ref s) = sym {
                            if self.defined.contains(s) {
                                continue;
                            }
                            self.defined.insert(s.clone());
                        }
                    }
                    out.push(other);
                }
            }
        }
        Ok(Program { items: out })
    }

    fn symbol_name(item: &Item) -> Option<String> {
        match item {
            Item::Function(f) => Some(f.name.clone()),
            Item::Struct(s) => Some(s.name.clone()),
            Item::Extern(e) => Some(e.name.clone()),
            Item::Use { .. } => None,
        }
    }

    fn resolve_path(&self, name: &str) -> HiResult<PathBuf> {
        let file = if name.ends_with(".hi") {
            name.to_string()
        } else {
            format!("{}.hi", name)
        };
        let p = Path::new(&file);
        // 含路径分隔符时相对源文件目录解析
        if file.contains('/') || file.contains('\\') {
            let cand = self.base_dir.join(p);
            if cand.exists() {
                return Ok(std::fs::canonicalize(&cand).unwrap_or(cand));
            }
        }
        for dir in &self.search_dirs {
            let cand = dir.join(p);
            if cand.exists() {
                return Ok(std::fs::canonicalize(&cand).unwrap_or(cand));
            }
        }
        Err(HiError::io(format!("找不到模块 '{}'", name)))
    }
}

/// 便捷函数：从源码加载并展开模块（base_dir 为当前工作目录）
pub fn load_source(src: &str) -> HiResult<Program> {
    let base = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    Loader::new(base).load_source(src)
}

/// 便捷函数：从文件路径加载并展开模块
pub fn load_file(path: &Path) -> HiResult<Program> {
    let base = path.parent().unwrap_or(Path::new(".")).to_path_buf();
    Loader::new(base).load_file(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item_names(p: &Program) -> Vec<String> {
        p.items.iter().map(|it| match it {
            Item::Function(f) => f.name.clone(),
            Item::Struct(s) => s.name.clone(),
            Item::Extern(e) => e.name.clone(),
            Item::Use { .. } => "USE".into(),
        }).collect()
    }

    #[test]
    fn hi_stdlib_multi_dir_resolution() {
        // hip 包管理器通过 ':' 分隔的多目录注入 HI_STDLIB（v1.8.2）。
        // 验证第 2 个目录中的包能被 use 解析到。
        use std::sync::Mutex;
        static ENV_LOCK: Mutex<()> = Mutex::new(());
        let _g = ENV_LOCK.lock().unwrap();
        let tmp = std::env::temp_dir().join(format!("hi_hip_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let pkg = tmp.join("pkg_b");
        std::fs::create_dir_all(&pkg).unwrap();
        std::fs::write(pkg.join("helper.hi"),
            "def hip_helper(x: int) -> int:\n    return x + 100\n").unwrap();
        let d1 = tmp.join("empty_a");
        std::fs::create_dir_all(&d1).unwrap();

        let sep = if cfg!(windows) { ';' } else { ':' };
        let paths = format!("{}{}{}", d1.display(), sep, pkg.display());
        std::env::set_var("HI_STDLIB", &paths);
        let src = "use \"helper\"\n\ndef main():\n    print(hip_helper(5))\n";
        let result = load_source(src);
        std::env::remove_var("HI_STDLIB");
        let _ = std::fs::remove_dir_all(&tmp);

        let p = result.expect("use 应从 HI_STDLIB 第 2 个目录解析到 helper");
        assert!(item_names(&p).contains(&"hip_helper".to_string()));
    }

    #[test]
    fn use_expands_stdlib_module() {
        let src = "use \"math\"\n\ndef main():\n    print(abs(-3))\n";
        let p = load_source(src).unwrap();
        let names = item_names(&p);
        assert!(names.contains(&"abs".to_string()), "stdlib math 的 abs 应被导入");
        assert!(names.contains(&"gcd".to_string()));
        assert!(names.contains(&"main".to_string()));
        assert!(!names.contains(&"USE".to_string()), "use 节点应被移除");
    }

    #[test]
    fn local_definition_overrides_module() {
        // 主程序自定义 abs 应覆盖 stdlib 的 abs
        let src = "use \"math\"\n\ndef abs(x: int) -> int:\n    return 999\n\ndef main():\n    print(abs(1))\n";
        let p = load_source(src).unwrap();
        let abss: Vec<_> = p.items.iter().filter(|it| matches!(it, Item::Function(f) if f.name == "abs")).collect();
        assert_eq!(abss.len(), 1, "abs 不应重复定义");
    }
}
