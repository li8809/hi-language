//! 词法分析器：字符流 → Token 流，含 Python 风格缩进处理。

pub mod token;

use crate::error::{HiError, HiResult, SourcePos};
use token::{Token, TokenKind};

/// Hi 词法分析器
pub struct Lexer {
    chars: Vec<char>,
    idx: usize,
    line: usize,
    col: usize,
    /// 缩进宽度栈，初始为 [0]
    indents: Vec<usize>,
    /// 括号嵌套深度：>0 时换行不产生 Newline
    paren_depth: usize,
    /// 是否处于逻辑行开头
    at_line_start: bool,
    tokens: Vec<Token>,
}

impl Lexer {
    pub fn new(src: &str) -> Self {
        Self {
            chars: src.chars().collect(),
            idx: 0,
            line: 1,
            col: 1,
            indents: vec![0],
            paren_depth: 0,
            at_line_start: true,
            tokens: Vec::new(),
        }
    }

    fn cur(&self) -> Option<char> {
        self.chars.get(self.idx).copied()
    }

    fn peek(&self, n: usize) -> Option<char> {
        self.chars.get(self.idx + n).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.cur()?;
        self.idx += 1;
        if c == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(c)
    }

    fn emit(&mut self, kind: TokenKind, line: usize, col: usize) {
        self.tokens.push(Token::new(kind, line, col));
    }

    /// 处理逻辑行开头的缩进（连续空行/注释行在内部循环跳过）
    fn handle_line_start(&mut self) -> HiResult<()> {
        loop {
            let mut width = 0usize;
            loop {
                match self.cur() {
                    Some(' ') => {
                        self.bump();
                        width += 1;
                    }
                    Some('\t') => {
                        self.bump();
                        width += 4; // tab 视作 4 个空格
                    }
                    _ => break,
                }
            }

            match self.cur() {
                None => {
                    self.at_line_start = false;
                    return Ok(());
                }
                Some('\n') | Some('\r') => {
                    // 空行：跳过换行，重新检查下一行
                    while matches!(self.cur(), Some('\r') | Some('\n')) {
                        self.bump();
                    }
                    continue;
                }
                Some('#') => {
                    // 注释行：跳到行尾，重新检查下一行
                    while let Some(c) = self.cur() {
                        if c == '\n' {
                            break;
                        }
                        self.bump();
                    }
                    if self.cur() == Some('\n') {
                        self.bump();
                    }
                    continue;
                }
                _ => {
                    // 正常逻辑行：计算缩进
                    let top = *self.indents.last().unwrap();
                    if width > top {
                        self.indents.push(width);
                        self.emit(TokenKind::Indent, self.line, 1);
                    } else if width < top {
                        while *self.indents.last().unwrap() > width {
                            self.indents.pop();
                            self.emit(TokenKind::Dedent, self.line, 1);
                        }
                        if *self.indents.last().unwrap() != width {
                            return Err(HiError::lex(
                                SourcePos::new(self.line, 1),
                                format!("缩进不一致：第 {} 行的缩进没有匹配的层级（当前 {} 空格）", self.line, width),
                            ));
                        }
                    }
                    self.at_line_start = false;
                    return Ok(());
                }
            }
        }
    }

    /// 词法分析主入口
    pub fn tokenize(mut self) -> HiResult<Vec<Token>> {
        loop {
            if self.at_line_start {
                if self.paren_depth == 0 {
                    self.handle_line_start()?;
                } else {
                    // 括号内续行：跳过行首空白，不视作新逻辑行
                    while matches!(self.cur(), Some(' ') | Some('\t') | Some('\r')) {
                        self.bump();
                    }
                    self.at_line_start = false;
                }
                if self.cur().is_none() {
                    break;
                }
            }

            let c = match self.cur() {
                Some(c) => c,
                None => break,
            };
            let line = self.line;
            let col = self.col;
            let pos = SourcePos::new(line, col);

            match c {
                ' ' | '\t' | '\r' => {
                    self.bump();
                }

                '\n' => {
                    self.bump();
                    if self.paren_depth == 0 {
                        self.emit(TokenKind::Newline, line, col);
                    }
                    self.at_line_start = true;
                }

                '#' => {
                    while let Some(ch) = self.cur() {
                        if ch == '\n' {
                            break;
                        }
                        self.bump();
                    }
                }

                '"' | '\'' => {
                    let s = self.lex_string(c, pos)?;
                    self.emit(TokenKind::Str(s), line, col);
                }

                '0'..='9' => {
                    let kind = self.lex_number(pos)?;
                    self.emit(kind, line, col);
                }

                '.' if self.peek(1).map_or(false, |x| x.is_ascii_digit()) => {
                    let kind = self.lex_number(pos)?;
                    self.emit(kind, line, col);
                }

                c if c.is_alphabetic() || c == '_' => {
                    let mut s = String::new();
                    while let Some(ch) = self.cur() {
                        if ch.is_alphanumeric() || ch == '_' {
                            s.push(ch);
                            self.bump();
                        } else {
                            break;
                        }
                    }
                    let kind = TokenKind::from_keyword(&s).unwrap_or(TokenKind::Ident(s));
                    self.emit(kind, line, col);
                }

                '+' => {
                    self.bump();
                    if self.cur() == Some('=') {
                        self.bump();
                        self.emit(TokenKind::PlusAssign, line, col);
                    } else {
                        self.emit(TokenKind::Plus, line, col);
                    }
                }
                '-' => {
                    self.bump();
                    if self.cur() == Some('=') {
                        self.bump();
                        self.emit(TokenKind::MinusAssign, line, col);
                    } else if self.cur() == Some('>') {
                        self.bump();
                        self.emit(TokenKind::Arrow, line, col);
                    } else {
                        self.emit(TokenKind::Minus, line, col);
                    }
                }
                '*' => {
                    self.bump();
                    if self.cur() == Some('=') {
                        self.bump();
                        self.emit(TokenKind::StarAssign, line, col);
                    } else if self.cur() == Some('*') {
                        self.bump();
                        self.emit(TokenKind::DoubleStar, line, col);
                    } else {
                        self.emit(TokenKind::Star, line, col);
                    }
                }
                '/' => {
                    self.bump();
                    if self.cur() == Some('=') {
                        self.bump();
                        self.emit(TokenKind::SlashAssign, line, col);
                    } else {
                        self.emit(TokenKind::Slash, line, col);
                    }
                }
                '%' => {
                    self.bump();
                    if self.cur() == Some('=') {
                        self.bump();
                        self.emit(TokenKind::PercentAssign, line, col);
                    } else {
                        self.emit(TokenKind::Percent, line, col);
                    }
                }
                '&' => {
                    self.bump();
                    if self.cur() == Some('=') {
                        self.bump();
                        self.emit(TokenKind::AmpAssign, line, col);
                    } else {
                        self.emit(TokenKind::Amp, line, col);
                    }
                }
                '|' => {
                    self.bump();
                    if self.cur() == Some('=') {
                        self.bump();
                        self.emit(TokenKind::PipeAssign, line, col);
                    } else {
                        self.emit(TokenKind::Pipe, line, col);
                    }
                }
                '^' => {
                    self.bump();
                    if self.cur() == Some('=') {
                        self.bump();
                        self.emit(TokenKind::CaretAssign, line, col);
                    } else {
                        self.emit(TokenKind::Caret, line, col);
                    }
                }
                '~' => {
                    self.bump();
                    self.emit(TokenKind::Tilde, line, col);
                }
                '=' => {
                    self.bump();
                    if self.cur() == Some('=') {
                        self.bump();
                        self.emit(TokenKind::Eq, line, col);
                    } else {
                        self.emit(TokenKind::Assign, line, col);
                    }
                }
                '!' => {
                    self.bump();
                    if self.cur() == Some('=') {
                        self.bump();
                        self.emit(TokenKind::Ne, line, col);
                    } else {
                        return Err(HiError::lex(pos, "未知运算符 '!'，是否想写 '!='？"));
                    }
                }
                '<' => {
                    self.bump();
                    if self.cur() == Some('=') {
                        self.bump();
                        self.emit(TokenKind::Le, line, col);
                    } else if self.cur() == Some('<') {
                        self.bump();
                        if self.cur() == Some('=') {
                            self.bump();
                            self.emit(TokenKind::ShlAssign, line, col);
                        } else {
                            self.emit(TokenKind::Shl, line, col);
                        }
                    } else {
                        self.emit(TokenKind::Lt, line, col);
                    }
                }
                '>' => {
                    self.bump();
                    if self.cur() == Some('=') {
                        self.bump();
                        self.emit(TokenKind::Ge, line, col);
                    } else if self.cur() == Some('>') {
                        self.bump();
                        if self.cur() == Some('=') {
                            self.bump();
                            self.emit(TokenKind::ShrAssign, line, col);
                        } else {
                            self.emit(TokenKind::Shr, line, col);
                        }
                    } else {
                        self.emit(TokenKind::Gt, line, col);
                    }
                }
                '(' => {
                    self.bump();
                    self.paren_depth += 1;
                    self.emit(TokenKind::LParen, line, col);
                }
                ')' => {
                    self.bump();
                    self.paren_depth = self.paren_depth.saturating_sub(1);
                    self.emit(TokenKind::RParen, line, col);
                }
                '[' => {
                    self.bump();
                    self.paren_depth += 1;
                    self.emit(TokenKind::LBracket, line, col);
                }
                ']' => {
                    self.bump();
                    self.paren_depth = self.paren_depth.saturating_sub(1);
                    self.emit(TokenKind::RBracket, line, col);
                }
                '{' => {
                    self.bump();
                    self.paren_depth += 1;
                    self.emit(TokenKind::LBrace, line, col);
                }
                '}' => {
                    self.bump();
                    self.paren_depth = self.paren_depth.saturating_sub(1);
                    self.emit(TokenKind::RBrace, line, col);
                }
                ',' => {
                    self.bump();
                    self.emit(TokenKind::Comma, line, col);
                }
                ':' => {
                    self.bump();
                    self.emit(TokenKind::Colon, line, col);
                }
                ';' => {
                    self.bump();
                    self.emit(TokenKind::Semicolon, line, col);
                }
                '.' => {
                    self.bump();
                    self.emit(TokenKind::Dot, line, col);
                }
                other => {
                    return Err(HiError::lex(
                        pos,
                        format!("无法识别的字符 '{}'", other),
                    ));
                }
            }
        }

        // EOF 收尾：补一个 Newline（若最后不是），再补齐 Dedent，最后 Eof
        if let Some(last) = self.tokens.last() {
            if !matches!(last.kind, TokenKind::Newline | TokenKind::Dedent | TokenKind::Indent) {
                self.emit(TokenKind::Newline, self.line, self.col);
            }
        }
        while self.indents.len() > 1 {
            self.indents.pop();
            self.emit(TokenKind::Dedent, self.line, 1);
        }
        self.emit(TokenKind::Eof, self.line, self.col);

        Ok(self.tokens)
    }

    /// 解析字符串字面量（支持转义）
    fn lex_string(&mut self, quote: char, pos: SourcePos) -> HiResult<String> {
        self.bump(); // 消费开引号
        let mut s = String::new();
        loop {
            match self.cur() {
                None => return Err(HiError::lex(pos, "字符串未闭合")),
                Some(c) if c == quote => {
                    self.bump();
                    break;
                }
                Some('\\') => {
                    self.bump();
                    match self.cur() {
                        Some('n') => { s.push('\n'); self.bump(); }
                        Some('t') => { s.push('\t'); self.bump(); }
                        Some('r') => { s.push('\r'); self.bump(); }
                        Some('\\') => { s.push('\\'); self.bump(); }
                        Some('"') => { s.push('"'); self.bump(); }
                        Some('\'') => { s.push('\''); self.bump(); }
                        Some('0') => { s.push('\0'); self.bump(); }
                        Some(other) => { s.push('\\'); s.push(other); self.bump(); }
                        None => return Err(HiError::lex(pos, "字符串未闭合")),
                    }
                }
                Some('\n') => return Err(HiError::lex(pos, "字符串字面量不能跨行")),
                Some(c) => {
                    s.push(c);
                    self.bump();
                }
            }
        }
        Ok(s)
    }

    /// 解析数字字面量（十进制、0x 十六进制、0b 二进制、0o 八进制，允许 _ 分隔）
    fn lex_number(&mut self, pos: SourcePos) -> HiResult<TokenKind> {
        let first = self.bump().unwrap();
        // 进制前缀：0x / 0b / 0o（大小写均可）
        if first == '0' {
            let radix = match self.cur() {
                Some('x') | Some('X') => Some(16u32),
                Some('b') | Some('B') => Some(2u32),
                Some('o') | Some('O') => Some(8u32),
                _ => None,
            };
            if let Some(r) = radix {
                self.bump(); // 消费前缀字母
                let mut digits = String::new();
                loop {
                    match self.cur() {
                        Some('_') => {
                            self.bump();
                        }
                        Some(c) if c.is_digit(r) => {
                            digits.push(c);
                            self.bump();
                        }
                        _ => break,
                    }
                }
                if digits.is_empty() {
                    return Err(HiError::lex(pos, "进制数字字面量缺少数字"));
                }
                return i64::from_str_radix(&digits, r)
                    .map(TokenKind::Int)
                    .map_err(|_| HiError::lex(pos, format!("无法解析整数 '0{}{}'", r, digits)));
            }
        }
        let mut s = String::new();
        s.push(first);
        let mut is_float = first == '.';
        loop {
            match self.cur() {
                Some(c) if c.is_ascii_digit() => {
                    s.push(c);
                    self.bump();
                }
                Some('_') => {
                    // 数字分隔符：仅在后面还有数字时跳过
                    if self.peek(1).map_or(false, |x| x.is_ascii_digit()) {
                        self.bump();
                    } else {
                        break;
                    }
                }
                Some('.') if !is_float && self.peek(1) != Some('.') => {
                    is_float = true;
                    s.push('.');
                    self.bump();
                }
                _ => break,
            }
        }
        // 科学计数法：1e3、1.5e-2、2.5E+2（规格 §2.3）
        if matches!(self.cur(), Some('e') | Some('E')) {
            let mut off = 1;
            if matches!(self.peek(1), Some('+') | Some('-')) {
                off = 2;
            }
            if self.peek(off).map_or(false, |x| x.is_ascii_digit()) {
                is_float = true;
                s.push(self.bump().unwrap()); // e/E
                if matches!(self.cur(), Some('+') | Some('-')) {
                    s.push(self.bump().unwrap());
                }
                while let Some(c) = self.cur() {
                    if c.is_ascii_digit() {
                        s.push(c);
                        self.bump();
                    } else if c == '_' && self.peek(1).map_or(false, |x| x.is_ascii_digit()) {
                        self.bump();
                    } else {
                        break;
                    }
                }
            }
        }
        if is_float {
            s.parse::<f64>()
                .map(TokenKind::Float)
                .map_err(|_| HiError::lex(pos, format!("无法解析浮点数 '{}'", s)))
        } else {
            s.parse::<i64>()
                .map(TokenKind::Int)
                .map_err(|_| HiError::lex(pos, format!("无法解析整数 '{}'", s)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(src: &str) -> Vec<TokenKind> {
        Lexer::new(src).tokenize().unwrap().into_iter().map(|t| t.kind).collect()
    }

    #[test]
    fn test_basic_tokens() {
        let ks = kinds("x = 42\ny: float = 3.14\n");
        assert!(ks.contains(&TokenKind::Ident("x".into())));
        assert!(ks.contains(&TokenKind::Int(42)));
        assert!(ks.contains(&TokenKind::Float(3.14)));
        assert!(ks.contains(&TokenKind::Colon));
    }

    #[test]
    fn test_indent_dedent() {
        let ks = kinds("def f():\n    if true:\n        return 1\n    return 2\n");
        let indents = ks.iter().filter(|k| **k == TokenKind::Indent).count();
        let dedents = ks.iter().filter(|k| **k == TokenKind::Dedent).count();
        assert_eq!(indents, 2);
        assert_eq!(dedents, 2);
    }

    #[test]
    fn test_blank_and_comment_lines() {
        let ks = kinds("def f():\n\n    # comment\n    return 1\n");
        let indents = ks.iter().filter(|k| **k == TokenKind::Indent).count();
        assert_eq!(indents, 1);
    }

    #[test]
    fn test_paren_continuation() {
        let ks = kinds("x = (1 +\n     2)\n");
        let newlines = ks.iter().filter(|k| **k == TokenKind::Newline).count();
        assert_eq!(newlines, 1); // 只有最后一行产生 Newline
    }

    #[test]
    fn test_keywords_and_operators() {
        let ks = kinds("if x != 5 and not y: x += 1\n");
        assert!(ks.contains(&TokenKind::If));
        assert!(ks.contains(&TokenKind::Ne));
        assert!(ks.contains(&TokenKind::And));
        assert!(ks.contains(&TokenKind::Not));
        assert!(ks.contains(&TokenKind::PlusAssign));
    }
}
