//! Token 定义：Hi 语言的全部词法单元。

use crate::error::SourcePos;
use std::fmt;

/// Token 种类
#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // —— 字面量 ——
    Int(i64),
    Float(f64),
    Str(String),
    Ident(String),

    // —— 关键字 ——
    Def,
    If,
    Elif,
    Else,
    While,
    For,
    In,
    Return,
    Struct,
    True,
    False,
    And,
    Or,
    Not,
    Use,       // use "module.hi" —— 导入模块
    Extern,    // extern —— 声明外部 C 函数（FFI）
    Async,     // async def —— 声明可并发执行的函数
    Spawn,     // spawn f(args) —— 启动线程，返回任务句柄
    Join,      // join(task) —— 等待线程结束并取回返回值
    Parallel,  // parallel for i in lo..hi: —— 并行区间循环
    Break,     // break —— 跳出最近一层循环
    Continue,  // continue —— 进入最近一层循环的下一次迭代

    // —— 运算符 ——
    Plus,      // +
    Minus,     // -
    Star,      // *
    DoubleStar,// ** （幂运算，右结合，优先级高于 *）
    Slash,     // /
    Percent,   // %
    Assign,    // =
    PlusAssign,  // +=
    MinusAssign, // -=
    StarAssign,  // *=
    SlashAssign, // /=
    PercentAssign, // %=
    ShlAssign,   // <<=
    ShrAssign,   // >>=
    AmpAssign,   // &=
    PipeAssign,  // |=
    CaretAssign, // ^=
    Eq,        // ==
    Ne,        // !=
    Lt,        // <
    Le,        // <=
    Gt,        // >
    Ge,        // >=
    Amp,       // & （按位与）
    Pipe,      // | （按位或）
    Caret,     // ^ （按位异或）
    Tilde,     // ~ （按位取反，一元）
    Shl,       // <<（左移）
    Shr,       // >>（算术右移）

    // —— 分隔符 ——
    LParen,    // (
    RParen,    // )
    LBracket,  // [
    RBracket,  // ]
    LBrace,    // {
    RBrace,    // }
    Comma,     // ,
    Colon,     // :
    Semicolon, // ;
    Dot,       // .
    Arrow,     // ->

    // —— 结构 token ——
    Newline,
    Indent,
    Dedent,
    Eof,
}

impl TokenKind {
    /// 关键字表
    pub fn from_keyword(s: &str) -> Option<Self> {
        Some(match s {
            "def" => TokenKind::Def,
            "if" => TokenKind::If,
            "elif" => TokenKind::Elif,
            "else" => TokenKind::Else,
            "while" => TokenKind::While,
            "for" => TokenKind::For,
            "in" => TokenKind::In,
            "return" => TokenKind::Return,
            "struct" => TokenKind::Struct,
            "true" | "True" => TokenKind::True,
            "false" | "False" => TokenKind::False,
            "and" => TokenKind::And,
            "or" => TokenKind::Or,
            "not" => TokenKind::Not,
            "use" => TokenKind::Use,
            "extern" => TokenKind::Extern,
            "async" => TokenKind::Async,
            "spawn" => TokenKind::Spawn,
            "join" => TokenKind::Join,
            "parallel" => TokenKind::Parallel,
            "break" => TokenKind::Break,
            "continue" => TokenKind::Continue,
            _ => return None,
        })
    }
}

impl fmt::Display for TokenKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use TokenKind::*;
        let s = match self {
            Int(v) => return write!(f, "INT({})", v),
            Float(v) => return write!(f, "FLOAT({})", v),
            Str(v) => return write!(f, "STR({:?})", v),
            Ident(v) => return write!(f, "IDENT({})", v),
            Def => "def", If => "if", Elif => "elif", Else => "else", While => "while", For => "for",
            In => "in", Return => "return", Struct => "struct", True => "true",
            False => "false", And => "and", Or => "or", Not => "not", Use => "use",
            Extern => "extern", Async => "async", Spawn => "spawn", Join => "join", Parallel => "parallel",
            Break => "break", Continue => "continue",
            Plus => "+", Minus => "-", Star => "*", DoubleStar => "**", Slash => "/", Percent => "%",
            Assign => "=", PlusAssign => "+=", MinusAssign => "-=", StarAssign => "*=",
            SlashAssign => "/=", PercentAssign => "%=",
            ShlAssign => "<<=", ShrAssign => ">>=", AmpAssign => "&=", PipeAssign => "|=", CaretAssign => "^=",
            Eq => "==", Ne => "!=",
            Lt => "<", Le => "<=", Gt => ">", Ge => ">=",
            Amp => "&", Pipe => "|", Caret => "^", Tilde => "~", Shl => "<<", Shr => ">>",
            LParen => "(", RParen => ")",
            LBracket => "[", RBracket => "]", LBrace => "{", RBrace => "}",
            Comma => ",", Colon => ":", Semicolon => ";", Dot => ".", Arrow => "->",
            Newline => "NEWLINE", Indent => "INDENT", Dedent => "DEDENT", Eof => "EOF",
        };
        write!(f, "{}", s)
    }
}

/// 一个词法单元
#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub pos: SourcePos,
}

impl Token {
    pub fn new(kind: TokenKind, line: usize, col: usize) -> Self {
        Self {
            kind,
            pos: SourcePos::new(line, col),
        }
    }
}
