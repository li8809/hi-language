//! Hi 语言语法高亮：为 egui TextEdit 提供 layouter。
//! 白灰主题配色，避免彩色霓虹；关键字/类型/字符串/注释/数字分色。

use eframe::egui;
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId, Galley, TextStyle};
use std::sync::Arc;

const KW: Color32 = Color32::from_rgb(0x70, 0x30, 0xA0);   // 关键字 紫
const TY: Color32 = Color32::from_rgb(0x00, 0x6E, 0x82);   // 类型 青
const ST: Color32 = Color32::from_rgb(0xA0, 0x5A, 0x1E);   // 字符串 棕橙
const CO: Color32 = Color32::from_rgb(0x6A, 0x7A, 0x88);   // 注释 灰蓝
const NU: Color32 = Color32::from_rgb(0x14, 0x5A, 0xB8);   // 数字 蓝
const FN: Color32 = Color32::from_rgb(0x1A, 0x4F, 0x9C);   // 函数名 深蓝
const DF: Color32 = Color32::from_rgb(0x2B, 0x2B, 0x2B);   // 默认 深灰

// 对齐 Hi 0.1.16 词法表（token.rs）与上下文关键字（match/case/enum/fn）
const KEYWORDS: &[&str] = &[
    "def", "return", "if", "elif", "else", "while", "for", "in", "not", "and", "or",
    "struct", "enum", "match", "case", "use", "extern", "parallel", "async", "spawn", "join",
    "break", "continue", "true", "false", "True", "False", "fn",
];
const TYPES: &[&str] = &["int", "str", "f64", "float", "bool", "ptr", "void", "byte", "i32", "i64"];

fn color_of_word(word: &str, followed_by_paren: bool) -> Color32 {
    if KEYWORDS.contains(&word) {
        KW
    } else if TYPES.contains(&word) {
        TY
    } else if followed_by_paren {
        FN
    } else {
        DF
    }
}

fn push(job: &mut LayoutJob, text: &str, color: Color32, font: &FontId) {
    job.append(
        text,
        0.0,
        TextFormat {
            font_id: font.clone(),
            color,
            ..Default::default()
        },
    );
}

/// 对整个 source 做高亮布局。
pub fn highlight(ui: &egui::Ui, source: &str, wrap_width: f32) -> Arc<Galley> {
    let mut job = LayoutJob::default();
    let font = TextStyle::Monospace.resolve(ui.style());

    for line in source.split_inclusive('\n') {
        let bytes = line.as_bytes();
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0usize;
        while i < chars.len() {
            let c = chars[i];
            // 注释：# 到行尾
            if c == '#' {
                let rest: String = chars[i..].iter().collect();
                push(&mut job, &rest, CO, &font);
                break;
            }
            // 字符串：识别转义
            if c == '"' {
                let mut s = String::new();
                s.push(c);
                i += 1;
                let mut esc = false;
                while i < chars.len() {
                    let d = chars[i];
                    s.push(d);
                    i += 1;
                    if esc {
                        esc = false;
                    } else if d == '\\' {
                        esc = true;
                    } else if d == '"' {
                        break;
                    }
                }
                push(&mut job, &s, ST, &font);
                continue;
            }
            // 数字
            if c.is_ascii_digit() {
                let mut s = String::new();
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                    s.push(chars[i]);
                    i += 1;
                }
                push(&mut job, &s, NU, &font);
                continue;
            }
            // 标识符
            if c.is_alphabetic() || c == '_' {
                let mut s = String::new();
                while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                    s.push(chars[i]);
                    i += 1;
                }
                // 后面（跳过空白）是否为 '('
                let mut j = i;
                while j < chars.len() && chars[j].is_whitespace() {
                    j += 1;
                }
                let followed = j < chars.len() && chars[j] == '(';
                let color = color_of_word(&s, followed);
                push(&mut job, &s, color, &font);
                continue;
            }
            // 其他单字符
            let s = c.to_string();
            push(&mut job, &s, DF, &font);
            i += 1;
        }
        let _ = bytes;
    }

    job.wrap.max_width = wrap_width;
    ui.fonts(|f| f.layout_job(job))
}
