//! 统一的错误类型：词法/语法/类型/所有权/代码生成/IO 共用一个 HiError。

use std::fmt;

/// 源码位置（行、列，均从 1 开始）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SourcePos {
    pub line: usize,
    pub col: usize,
}

impl SourcePos {
    pub fn new(line: usize, col: usize) -> Self {
        Self { line, col }
    }
}

impl fmt::Display for SourcePos {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.line, self.col)
    }
}

/// 错误类别
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    Lex,
    Parse,
    Type,
    Borrow,
    Codegen,
    Io,
}

impl fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            ErrorKind::Lex => "词法",
            ErrorKind::Parse => "语法",
            ErrorKind::Type => "类型",
            ErrorKind::Borrow => "所有权",
            ErrorKind::Codegen => "代码生成",
            ErrorKind::Io => "IO",
        };
        write!(f, "{}", s)
    }
}

/// Hi 编译器错误
#[derive(Debug, Clone)]
pub struct HiError {
    pub kind: ErrorKind,
    pub pos: SourcePos,
    pub message: String,
}

impl HiError {
    pub fn new(kind: ErrorKind, pos: SourcePos, message: impl Into<String>) -> Self {
        Self {
            kind,
            pos,
            message: message.into(),
        }
    }

    pub fn lex(pos: SourcePos, message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Lex, pos, message)
    }

    pub fn parse(pos: SourcePos, message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Parse, pos, message)
    }

    pub fn type_err(pos: SourcePos, message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Type, pos, message)
    }

    pub fn borrow(pos: SourcePos, message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Borrow, pos, message)
    }

    pub fn codegen(pos: SourcePos, message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Codegen, pos, message)
    }

    pub fn io(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Io, SourcePos::default(), message)
    }
}

impl fmt::Display for HiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[{}错误] 第{}行第{}列: {}",
            self.kind, self.pos.line, self.pos.col, self.message
        )
    }
}

impl std::error::Error for HiError {}

pub type HiResult<T> = Result<T, HiError>;
