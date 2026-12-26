//! LLVM IR 安全后处理：
//!   `%t = sdiv i64 A, B` → `%t = call i64 @hi_chkdiv(i64 A, i64 B)`
//!   `%t = srem i64 A, B` → `%t = call i64 @hi_chkrem(i64 A, i64 B)`
//! 并在 IR 末尾注入 helper（除零时打印错误并 exit(1)）。
//!
//! 只替换「指令型」的 sdiv/srem，不碰 helper 自身的实现。

/// 把 Rust 字符串转成 LLVM c-string 字面量内容，返回 (转义结果, 含结尾 NUL 的字节数)。
fn llvm_cstr(s: &str) -> (String, usize) {
    let raw = s.as_bytes();
    let mut out = String::new();
    for &b in raw {
        match b {
            b'\n' => out.push_str("\\0A"),
            b'\r' => out.push_str("\\0D"),
            b'\t' => out.push_str("\\09"),
            b'"' => out.push_str("\\22"),
            b'\\' => out.push_str("\\5C"),
            32..=126 => out.push(b as char),
            _ => out.push_str(&format!("\\{:02X}", b)),
        }
    }
    (out, raw.len() + 1)
}

/// 解析 `  %dst = sdiv i64 A, B`，返回 (缩进, 目标寄存器, A, B)。
fn parse_binop(line: &str, op: &str) -> Option<(String, String, String, String)> {
    let indent_len = line.len() - line.trim_start().len();
    let indent = &line[..indent_len];
    let t = line.trim_start().trim_end();

    let after_pct = t.strip_prefix('%')?;
    let dst_len = after_pct
        .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.'))
        .unwrap_or(after_pct.len());
    if dst_len == 0 {
        return None;
    }
    let dst = &after_pct[..dst_len];

    let mut rest = after_pct[dst_len..].trim_start();
    rest = rest.strip_prefix('=')?.trim_start();

    let after_op = rest.strip_prefix(op)?;
    // op 后必须是空白，避免把 sdivx 之类当指令
    if !after_op.starts_with(|c: char| c.is_whitespace()) {
        return None;
    }
    let rest = after_op.trim_start();

    let after_ty = rest.strip_prefix("i64")?;
    if !after_ty.starts_with(|c: char| c.is_whitespace()) {
        return None;
    }
    let rest = after_ty.trim_start();

    let comma = rest.find(',')?;
    let a = rest[..comma].trim();
    let b = rest[comma + 1..].trim();
    if a.is_empty() || b.is_empty() {
        return None;
    }

    Some((
        indent.to_string(),
        format!("%{}", dst),
        a.to_string(),
        b.to_string(),
    ))
}

/// 检查 IR 里是否已声明 `declare <ret> @<name>(`。
fn has_decl(text: &str, ret: &str, name: &str) -> bool {
    let pat = format!("@{}", name);
    for line in text.split('\n') {
        let t = line.trim_start();
        let Some(after_kw) = t.strip_prefix("declare") else {
            continue;
        };
        let rest = after_kw.trim_start();
        let Some(after_ret) = rest.strip_prefix(ret) else {
            continue;
        };
        let rest = after_ret.trim_start();
        if let Some(after_at) = rest.strip_prefix(&pat) {
            if after_at.trim_start().starts_with('(') {
                return true;
            }
        }
    }
    false
}

/// 主入口：返回加固后的 IR。没有除法指令时原样返回。
pub fn harden(text: &str) -> String {
    if text.is_empty() {
        return text.to_string();
    }

    let mut new_lines: Vec<String> = Vec::with_capacity(text.lines().count() + 1);
    let mut ndiv = 0usize;
    let mut nrem = 0usize;

    // text.split('\n') 与 Python 一致（保留尾部空串语义），最后再 join
    for line in text.split('\n') {
        if let Some((ind, dst, a, b)) = parse_binop(line, "sdiv") {
            new_lines.push(format!("{}{} = call i64 @hi_chkdiv(i64 {}, i64 {})", ind, dst, a, b));
            ndiv += 1;
            continue;
        }
        if let Some((ind, dst, a, b)) = parse_binop(line, "srem") {
            new_lines.push(format!("{}{} = call i64 @hi_chkrem(i64 {}, i64 {})", ind, dst, a, b));
            nrem += 1;
            continue;
        }
        new_lines.push(line.to_string());
    }

    if ndiv == 0 && nrem == 0 {
        return text.to_string();
    }

    let out = new_lines.join("\n");

    let (d0, n0) = llvm_cstr("[Hi 运行时错误] 整数除零\n");
    let (d1, n1) = llvm_cstr("[Hi 运行时错误] 整数取模除零\n");

    let mut decls = String::new();
    if !has_decl(&out, "i32", "printf") {
        decls.push_str("declare i32 @printf(ptr, ...)\n");
    }
    if !has_decl(&out, "void", "exit") {
        decls.push_str("declare void @exit(i32)\n");
    }

    let helper = format!(
        "\n; ---- v3.0 SAFETY: checked div/rem helpers ----\n\
{decls}\
@hi_fmt_div0 = private unnamed_addr constant [{n0} x i8] c\"{d0}\\00\", align 1\n\
@hi_fmt_div1 = private unnamed_addr constant [{n1} x i8] c\"{d1}\\00\", align 1\n\
define i64 @hi_chkdiv(i64 %a, i64 %b) {{\n\
hcd.entry:\n\
  %z = icmp eq i64 %b, 0\n\
  br i1 %z, label %hcd.err, label %hcd.ok\n\
hcd.err:\n\
  %fp = call i32 (ptr, ...) @printf(ptr @hi_fmt_div0)\n\
  call void @exit(i32 1)\n\
  unreachable\n\
hcd.ok:\n\
  %r = sdiv i64 %a, %b\n\
  ret i64 %r\n\
}}\n\
define i64 @hi_chkrem(i64 %a, i64 %b) {{\n\
hcr.entry:\n\
  %z = icmp eq i64 %b, 0\n\
  br i1 %z, label %hcr.err, label %hcr.ok\n\
hcr.err:\n\
  %fp = call i32 (ptr, ...) @printf(ptr @hi_fmt_div1)\n\
  call void @exit(i32 1)\n\
  unreachable\n\
hcr.ok:\n\
  %r = srem i64 %a, %b\n\
  ret i64 %r\n\
}}\n"
    );

    out + &helper
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_div_is_identity() {
        let ir = "define i32 @main() {\n  ret i32 0\n}\n";
        assert_eq!(harden(ir), ir);
    }

    #[test]
    fn sdiv_rewritten() {
        let ir = "  %t1 = sdiv i64 %a, %b\n";
        let out = harden(ir);
        assert!(out.contains("%t1 = call i64 @hi_chkdiv(i64 %a, i64 %b)"));
        assert!(out.contains("@hi_chkdiv(i64 %a, i64 %b) {"));
        assert!(out.contains("@hi_fmt_div0"));
    }

    #[test]
    fn srem_rewritten() {
        let ir = "  %t2 = srem i64 %x, 3\n";
        let out = harden(ir);
        assert!(out.contains("%t2 = call i64 @hi_chkrem(i64 %x, i64 3)"));
        assert!(out.contains("@hi_fmt_div1"));
    }

    #[test]
    fn existing_decl_not_duplicated() {
        let ir = "declare i32 @printf(ptr, ...)\n  %t = sdiv i64 %a, %b\n";
        let out = harden(ir);
        assert_eq!(out.matches("declare i32 @printf").count(), 1);
    }

    #[test]
    fn indent_preserved() {
        let ir = "    %q = sdiv i64 10, %y\n";
        let out = harden(ir);
        assert!(out.starts_with("    %q = call i64 @hi_chkdiv"));
    }
}
