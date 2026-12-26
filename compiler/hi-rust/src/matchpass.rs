//! match 语句降级 pass（源码级）。
//!
//! 把 Python 风格的 match/case 降级为嵌套 if/else（两端公共子集不含 elif）。
//! 位于 parser 之前，对无 match 的源码逐字恒等。
//!
//! 语法：
//!   match <expr>:
//!       case <pattern>:       # pattern 为整数/枚举常量/字符串/变量/布尔/_
//!           <statements>
//!       case p1, p2:          # 多模式（顶层逗号分隔，支持括号/字符串内逗号）
//!           <statements>
//!       case _:               # 通配，等价 else
//!           <statements>
//!
//! 修复要点（0.1.16）：
//!   - 自适应 case 缩进（不硬编码 match_indent + 4）；
//!   - case 体按最小公共缩进剥除后保留相对缩进，嵌套 if/for/while 不再崩坏；
//!   - 递归处理嵌套 match；
//!   - 空分支或缺省通配时使用赋值空操作，不再输出语言中不存在的 `pass`；
//!   - scrutinee 以内联括号 `(<expr>)` 比较，避免 `tmp = s` 触发字符串所有权 move。

/// 语言无 `pass` 关键字，使用无副作用赋值作空操作占位。
const NOOP_STMT: &str = "__hi_match_noop = 0";

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

fn is_blank_or_comment(line: &str) -> bool {
    let t = line.trim_start();
    t.is_empty() || t.starts_with('#')
}

fn is_match_line(line: &str) -> bool {
    let t = line.trim();
    t.starts_with("match ") && t.ends_with(':') && !t.starts_with('#')
}

fn case_pattern(line: &str) -> Option<String> {
    let t = line.trim();
    if t.starts_with('#') || !t.starts_with("case ") || !t.ends_with(':') {
        return None;
    }
    Some(t[5..t.len() - 1].trim().to_string())
}

#[derive(Clone)]
struct Case {
    pat: String,
    wildcard: bool,
    body: Vec<String>,
}

/// 按顶层逗号拆分多模式，忽略引号内与括号内的逗号。
fn split_multi_pat(pat: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut depth = 0usize;
    for ch in pat.chars() {
        if let Some(q) = quote {
            cur.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '\'' | '"' => {
                quote = Some(ch);
                cur.push(ch);
            }
            '(' | '[' => {
                depth += 1;
                cur.push(ch);
            }
            ')' | ']' => {
                depth = depth.saturating_sub(1);
                cur.push(ch);
            }
            ',' if depth == 0 => {
                let p = cur.trim();
                if !p.is_empty() {
                    parts.push(p.to_string());
                }
                cur.clear();
            }
            _ => cur.push(ch),
        }
    }
    let last = cur.trim();
    if !last.is_empty() {
        parts.push(last.to_string());
    }
    if parts.is_empty() {
        parts.push(pat.trim().to_string());
    }
    parts
}

fn make_cond(expr: &str, pat: &str) -> String {
    let parts = split_multi_pat(pat);
    let conds: Vec<String> = parts
        .iter()
        .map(|p| format!("({}) == ({})", expr, p))
        .collect();
    conds.join(" or ")
}

fn emit_cases(out: &mut Vec<String>, cases: &[Case], idx: usize, expr: &str, indent: usize) {
    if idx >= cases.len() {
        out.push(format!("{}{}", " ".repeat(indent), NOOP_STMT));
        return;
    }
    let cur = &cases[idx];
    let pad = " ".repeat(indent);
    if cur.wildcard {
        if cur.body.is_empty() {
            out.push(format!("{}{}", pad, NOOP_STMT));
        } else {
            for l in &cur.body {
                out.push(format!("{}{}", pad, l));
            }
        }
        return;
    }
    out.push(format!("{}if {}:", pad, make_cond(expr, &cur.pat)));
    if cur.body.is_empty() {
        out.push(format!("{}{}", " ".repeat(indent + 4), NOOP_STMT));
    } else {
        for l in &cur.body {
            out.push(format!("{}{}", " ".repeat(indent + 4), l));
        }
    }
    out.push(format!("{}else:", pad));
    emit_cases(out, cases, idx + 1, expr, indent + 4);
}

fn is_plain_ident(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn expand_lines(lines: &[String], seq: &mut usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < lines.len() {
        if !is_match_line(&lines[i]) {
            out.push(lines[i].clone());
            i += 1;
            continue;
        }

        let t = lines[i].trim();
        let expr = t[6..t.len() - 1].trim().to_string();
        let match_indent = indent_of(&lines[i]);

        // 找 match 块结束：第一个非空且缩进 <= match_indent 的非注释行
        let mut block_end = i + 1;
        while block_end < lines.len() {
            let l = &lines[block_end];
            if !is_blank_or_comment(l) && indent_of(l) <= match_indent {
                break;
            }
            block_end += 1;
        }

        // 自适应 case 缩进：取块内所有 case 头的最小缩进
        let mut case_indent: Option<usize> = None;
        for l in &lines[i + 1..block_end] {
            if case_pattern(l).is_some() {
                let ind = indent_of(l);
                case_indent = Some(case_indent.map_or(ind, |c| c.min(ind)));
            }
        }

        let mut cases: Vec<Case> = Vec::new();
        if let Some(ci) = case_indent {
            let mut headers: Vec<(usize, String)> = Vec::new();
            for (k, l) in lines[i + 1..block_end].iter().enumerate() {
                if indent_of(l) == ci {
                    if let Some(pat) = case_pattern(l) {
                        headers.push((i + 1 + k, pat));
                    }
                }
            }
            for h in 0..headers.len() {
                let start = headers[h].0 + 1;
                let end = if h + 1 < headers.len() {
                    headers[h + 1].0
                } else {
                    block_end
                };
                let raw: &[String] = &lines[start..end];
                // 按非空非注释行的最小缩进剥除前导空格，保留内部相对缩进
                let mut min_lead: Option<usize> = None;
                for l in raw {
                    if !is_blank_or_comment(l) {
                        let ind = indent_of(l);
                        min_lead = Some(min_lead.map_or(ind, |m| m.min(ind)));
                    }
                }
                let mut body: Vec<String> = Vec::new();
                if let Some(ml) = min_lead {
                    for l in raw {
                        if l.trim().is_empty() {
                            continue;
                        }
                        let lead = indent_of(l);
                        let cut = lead.min(ml);
                        body.push(l[cut..].to_string());
                    }
                }
                // 递归展开 case 体内的嵌套 match
                let body = expand_lines(&body, seq);
                let pat = headers[h].1.clone();
                let wildcard = pat == "_";
                cases.push(Case { pat, wildcard, body });
                if wildcard {
                    break;
                }
            }
        }

        let base = " ".repeat(match_indent);
        if cases.is_empty() {
            out.push(format!("{}{}", base, NOOP_STMT));
        } else {
            // 0.1.19 BUG-008: 带副作用（函数调用/算术）的 scrutinee 先求值一次，
            // 避免内联比较在每个 case 分支重复求值；纯标识符保持内联以免触发 str move。
            let cmp_expr = if is_plain_ident(&expr) {
                expr.clone()
            } else {
                *seq += 1;
                let tmp = format!("__hi_match_s{}", *seq);
                out.push(format!("{}{} = {}", base, tmp, expr));
                tmp
            };
            emit_cases(&mut out, &cases, 0, &cmp_expr, match_indent);
        }
        // 块末尾空行不属于最后一个 case 的语句体，留给外层循环原样保留
        while block_end > i + 1 && lines[block_end - 1].trim().is_empty() {
            block_end -= 1;
        }
        i = block_end;
    }
    out
}

/// match 降级主入口。
pub fn expand_match(src: &str) -> String {
    if !src.contains("match ") {
        return src.to_string();
    }
    let lines: Vec<String> = src.split('\n').map(|s| s.to_string()).collect();
    if !lines.iter().any(|l| is_match_line(l)) {
        return src.to_string();
    }
    let mut seq = 0usize;
    expand_lines(&lines, &mut seq).join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_without_match() {
        let src = "fn main() -> int:\n    x = 1\n    return x\n";
        assert_eq!(expand_match(src), src);
    }

    #[test]
    fn basic_match() {
        let src = "match x:\n    case 1:\n        print(\"a\")\n    case _:\n        print(\"b\")\n";
        let out = expand_match(src);
        assert_eq!(
            out,
            "if (x) == (1):\n    print(\"a\")\nelse:\n    print(\"b\")\n"
        );
    }

    #[test]
    fn no_pass_and_preserve_nested_indent() {
        let src = "fn f(n: int) -> int:\n  match n:\n    case 1:\n      if n > 0:\n        print(\"pos\")\n      else:\n        print(\"neg\")\n    case _:\n  return 0\n";
        let out = expand_match(src);
        assert!(!out.contains("pass"), "不应输出 pass: {}", out);
        assert!(out.contains("  if (n) == (1):"));
        assert!(out.contains("      if n > 0:"));
        assert!(out.contains("      else:"));
        assert!(out.contains("  else:\n      __hi_match_noop = 0"), "实际输出:\n{}", out);
    }

    #[test]
    fn recursive_nested_match() {
        let src = "match a:\n    case 1:\n        match b:\n            case 2:\n                print(\"a1b2\")\n            case _:\n                print(\"a1other\")\n    case _:\n        print(\"other\")\n";
        let out = expand_match(src);
        assert!(!out.contains("match "), "内层 match 应被递归展开: {}", out);
        assert!(out.contains("if (a) == (1):"));
        assert!(out.contains("    if (b) == (2):"));
        assert!(out.contains("        print(\"a1b2\")"));
        assert!(out.contains("    print(\"a1other\")"));
    }

    #[test]
    fn multi_pattern_comma_not_in_string() {
        assert_eq!(split_multi_pat("1, 2"), vec!["1", "2"]);
        assert_eq!(split_multi_pat("\"a,b\""), vec!["\"a,b\""]);
        assert_eq!(split_multi_pat("Point(1, 2), 3"), vec!["Point(1, 2)", "3"]);
        assert_eq!(split_multi_pat("'x,y', \"z\""), vec!["'x,y'", "\"z\""]);
        let cond = make_cond("x", "1, 2");
        assert_eq!(cond, "(x) == (1) or (x) == (2)");
    }
}
