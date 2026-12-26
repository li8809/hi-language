//! 语法分析器：Token 流 → AST。递归下降 + 缩进块。

pub mod ast;

use crate::error::{HiError, HiResult, SourcePos};
use crate::lexer::token::{Token, TokenKind};
use ast::*;

static LAMBDA_COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

pub struct Parser {
    tokens: Vec<Token>,
    idx: usize,
    /// 0.2 #9：解析期间提升出的隐藏 lambda 函数，parse_program 结束时追加到 items
    lambdas: Vec<Function>,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, idx: 0, lambdas: Vec::new() }
    }

    fn peek_kind(&self) -> Option<&TokenKind> {
        self.tokens.get(self.idx + 1).map(|t| &t.kind)
    }

    fn cur(&self) -> &Token {
        &self.tokens[self.idx]
    }

    fn kind(&self) -> &TokenKind {
        &self.cur().kind
    }

    fn pos(&self) -> SourcePos {
        self.cur().pos
    }

    fn bump(&mut self) -> Token {
        let t = self.tokens[self.idx].clone();
        if self.idx + 1 < self.tokens.len() {
            self.idx += 1;
        }
        t
    }

    fn check(&self, k: &TokenKind) -> bool {
        self.kind() == k
    }

    fn expect(&mut self, k: TokenKind) -> HiResult<Token> {
        if self.check(&k) {
            Ok(self.bump())
        } else {
            Err(HiError::parse(
                self.pos(),
                format!("期望 '{}'，但遇到 '{}'", k, self.kind()),
            ))
        }
    }

    fn expect_ident(&mut self) -> HiResult<(String, SourcePos)> {
        match self.kind().clone() {
            TokenKind::Ident(s) => {
                let p = self.pos();
                self.bump();
                Ok((s, p))
            }
            _ => Err(HiError::parse(
                self.pos(),
                format!("期望标识符，但遇到 '{}'", self.kind()),
            )),
        }
    }

    fn skip_newlines(&mut self) {
        while self.check(&TokenKind::Newline) {
            self.bump();
        }
    }

    // ============ 程序入口 ============

    pub fn parse_program(&mut self) -> HiResult<Program> {
        let mut items = Vec::new();
        loop {
            self.skip_newlines();
            if self.check(&TokenKind::Eof) {
                break;
            }
            match self.kind().clone() {
                TokenKind::Def => items.push(Item::Function(self.parse_function(false)?)),
                TokenKind::Async => {
                    self.bump();
                    if !self.check(&TokenKind::Def) {
                        return Err(HiError::parse(self.pos(), "async 后必须跟 def（async def）"));
                    }
                    items.push(Item::Function(self.parse_function(true)?));
                }
                TokenKind::Struct => items.push(Item::Struct(self.parse_struct()?)),
                TokenKind::Use => items.push(self.parse_use()?),
                TokenKind::Extern => items.push(self.parse_extern()?),
                _ => {
                    return Err(HiError::parse(
                        self.pos(),
                        format!("顶层只允许函数定义(def)、并发函数(async def)、结构体定义(struct)、导入(use)或外部声明(extern)，但遇到 '{}'", self.kind()),
                    ));
                }
            }
        }
        // 把解析期间提升的 lambda 隐藏函数追加到顶层（codegen 先声明全部函数，顺序无关）
        for f in self.lambdas.drain(..) {
            items.push(Item::Function(f));
        }
        Ok(Program { items })
    }

    /// 解析 use "path" 导入语句
    fn parse_use(&mut self) -> HiResult<Item> {
        let pos = self.pos();
        self.expect(TokenKind::Use)?;
        let path = match self.kind().clone() {
            TokenKind::Str(s) => { self.bump(); s }
            _ => {
                return Err(HiError::parse(
                    self.pos(),
                    format!("use 后期望字符串路径，但遇到 '{}'", self.kind()),
                ));
            }
        };
        Ok(Item::Use { path, pos })
    }

    /// 解析外部 C 函数声明（FFI）：
    ///   extern puts(s: str) -> int
    ///   extern "MessageBoxA" msgbox(h: ptr, text: str, cap: str, flags: int) -> int
    /// 可选的字符串字面量为链接符号名；缺省用 Hi 侧函数名。
    fn parse_extern(&mut self) -> HiResult<Item> {
        let pos = self.pos();
        self.expect(TokenKind::Extern)?;
        // 可选链接名：extern "CName" hi_name(...)
        let link_name = if let TokenKind::Str(ref s) = self.kind() {
            let s = s.clone();
            self.bump();
            s
        } else {
            String::new()
        };
        let (name, _) = self.expect_ident()?;
        let link_name = if link_name.is_empty() { name.clone() } else { link_name };
        self.expect(TokenKind::LParen)?;
        let mut params = Vec::new();
        while !self.check(&TokenKind::RParen) {
            let (pname, ppos) = self.expect_ident()?;
            let ty = if self.check(&TokenKind::Colon) {
                self.bump();
                Some(self.parse_type()?)
            } else {
                None
            };
            params.push(Param { name: pname, ty, pos: ppos });
            if self.check(&TokenKind::Comma) { self.bump(); } else { break; }
        }
        self.expect(TokenKind::RParen)?;
        let ret_type = if self.check(&TokenKind::Arrow) {
            self.bump();
            Some(self.parse_type()?)
        } else {
            None
        };
        // extern 声明无函数体：以换行结束
        if self.check(&TokenKind::Newline) { self.bump(); }
        Ok(Item::Extern(crate::parser::ast::ExternFunc {
            name, link_name, params, ret_type, pos,
        }))
    }

    // ============ 顶层定义 ============

    fn parse_function(&mut self, is_async: bool) -> HiResult<Function> {
        let pos = self.pos();
        self.expect(TokenKind::Def)?;
        let (name, _) = self.expect_ident()?;
        self.expect(TokenKind::LParen)?;
        let mut params = Vec::new();
        while !self.check(&TokenKind::RParen) {
            let (pname, ppos) = self.expect_ident()?;
            let ty = if self.check(&TokenKind::Colon) {
                self.bump();
                Some(self.parse_type()?)
            } else {
                None
            };
            params.push(Param {
                name: pname,
                ty,
                pos: ppos,
            });
            if self.check(&TokenKind::Comma) {
                self.bump();
            } else {
                break;
            }
        }
        self.expect(TokenKind::RParen)?;
        let ret_type = if self.check(&TokenKind::Arrow) {
            self.bump();
            Some(self.parse_type()?)
        } else {
            None
        };
        self.expect(TokenKind::Colon)?;
        self.expect(TokenKind::Newline)?;
        let body = self.parse_block()?;
        Ok(Function {
            name,
            params,
            ret_type,
            body,
            pos,
            inferred_ret: None,
            is_async,
            captures: Vec::new(),
        })
    }

    fn parse_struct(&mut self) -> HiResult<StructDef> {
        let pos = self.pos();
        self.expect(TokenKind::Struct)?;
        let (name, _) = self.expect_ident()?;
        self.expect(TokenKind::Colon)?;
        self.expect(TokenKind::Newline)?;
        self.expect(TokenKind::Indent)?;
        let mut fields = Vec::new();
        loop {
            self.skip_newlines();
            if self.check(&TokenKind::Dedent) || self.check(&TokenKind::Eof) {
                break;
            }
            let (fname, fpos) = self.expect_ident()?;
            self.expect(TokenKind::Colon)?;
            let ty = self.parse_type()?;
            fields.push(Field {
                name: fname,
                ty,
                pos: fpos,
            });
            if self.check(&TokenKind::Newline) {
                self.bump();
            } else if !self.check(&TokenKind::Dedent) {
                return Err(HiError::parse(self.pos(), "结构体字段定义后需要换行"));
            }
        }
        if self.check(&TokenKind::Dedent) {
            self.bump();
        }
        Ok(StructDef { name, fields, pos })
    }

    // ============ 类型解析 ============

    fn parse_type(&mut self) -> HiResult<Type> {
        match self.kind().clone() {
            TokenKind::Ident(name) => {
                self.bump();
                // fn(int, str) -> int ：C 回调/函数指针类型
                if name == "fn" && self.check(&TokenKind::LParen) {
                    self.bump();
                    let mut args = Vec::new();
                    while !self.check(&TokenKind::RParen) {
                        args.push(self.parse_type()?);
                        if self.check(&TokenKind::Comma) { self.bump(); } else { break; }
                    }
                    self.expect(TokenKind::RParen)?;
                    self.expect(TokenKind::Arrow)?;
                    let ret = self.parse_type()?;
                    return Ok(Type::Callback(args, Box::new(ret)));
                }
                Ok(match name.as_str() {
                    "int" => Type::Int,
                    "float" => Type::Float,
                    "bool" => Type::Bool,
                    "str" => Type::Str,
                    "ptr" => Type::Ptr,
                    // v7.1 FIX: void 类型（extern 无返回值 / fn 回调返回 void）
                    // 之前缺失此分支导致 `-> void` 被解析为 Type::Named("void")，
                    // codegen 报"未知 struct 类型 void"，而 hic 后端支持 void。
                    // 两端对齐：hi 补齐 void 解析。
                    "void" => Type::Void,
                    // 0.1.9 ABI：C 侧带位宽的整数（只在 extern 声明里有意义）。
                    // 写成显式位宽而不是"从上下文推断"，是因为同一个 Hi 名可能
                    // 对应不同宽度的 C 符号，推断一定会错。
                    "i8" => Type::FfiInt { bits: 8, signed: true },
                    "u8" => Type::FfiInt { bits: 8, signed: false },
                    "i16" => Type::FfiInt { bits: 16, signed: true },
                    "u16" => Type::FfiInt { bits: 16, signed: false },
                    "i32" | "cint" => Type::FfiInt { bits: 32, signed: true },
                    "u32" | "cuint" => Type::FfiInt { bits: 32, signed: false },
                    "i64" => Type::FfiInt { bits: 64, signed: true },
                    "u64" => Type::FfiInt { bits: 64, signed: false },
                    "size_t" | "usize" => Type::FfiInt { bits: 64, signed: false },
                    "ssize_t" | "isize" => Type::FfiInt { bits: 64, signed: true },
                    _ => Type::Named(name),
                })
            }
            TokenKind::LBracket => {
                self.bump();
                let elem = self.parse_type()?;
                if self.check(&TokenKind::Semicolon) {
                    self.bump();
                    let len = match self.bump().kind {
                        TokenKind::Int(n) => n as usize,
                        _ => return Err(HiError::parse(self.pos(), "数组长度必须是整数字面量")),
                    };
                    self.expect(TokenKind::RBracket)?;
                    Ok(Type::Array(Box::new(elem), len))
                } else {
                    self.expect(TokenKind::RBracket)?;
                    Ok(Type::List(Box::new(elem)))
                }
            }
            TokenKind::LParen => {
                self.bump();
                let mut args = Vec::new();
                while !self.check(&TokenKind::RParen) {
                    args.push(self.parse_type()?);
                    if self.check(&TokenKind::Comma) {
                        self.bump();
                    } else {
                        break;
                    }
                }
                self.expect(TokenKind::RParen)?;
                self.expect(TokenKind::Arrow)?;
                let ret = self.parse_type()?;
                Ok(Type::Func(args, Box::new(ret)))
            }
            _ => Err(HiError::parse(
                self.pos(),
                format!("期望类型，但遇到 '{}'", self.kind()),
            )),
        }
    }

    // ============ 语句块 ============

    fn parse_block(&mut self) -> HiResult<Block> {
        self.expect(TokenKind::Indent)?;
        let mut stmts = Vec::new();
        loop {
            self.skip_newlines();
            if self.check(&TokenKind::Dedent) || self.check(&TokenKind::Eof) {
                break;
            }
            let stmt = self.parse_stmt()?;
            // 复合语句(if/while/for)的内层 block 已消耗末尾换行，外层不再强制要求
            let is_compound = matches!(stmt, Stmt::If { .. } | Stmt::While { .. } | Stmt::For { .. } | Stmt::ParallelFor { .. });
            stmts.push(stmt);
            // 语句结束后：换行、块结束、或复合语句（内层已消耗换行）
            if self.check(&TokenKind::Newline) {
                self.bump();
            } else if !self.check(&TokenKind::Dedent) && !self.check(&TokenKind::Eof) && !is_compound {
                // 0.2 #9：多行匿名函数的缩进块以 Dedent 收尾，Dedent 前的换行已被内层块吞掉，
                // 此时下一条语句已在新的行上，按合法换行处理。
                let prev_dedent = self.idx > 0 && matches!(self.tokens[self.idx - 1].kind, TokenKind::Dedent);
                if !prev_dedent {
                    return Err(HiError::parse(
                        self.pos(),
                        format!("语句后期望换行，但遇到 '{}'", self.kind()),
                    ));
                }
            }
        }
        if self.check(&TokenKind::Dedent) {
            self.bump();
        }
        Ok(Block { stmts })
    }

    // ============ 语句 ============

    fn parse_stmt(&mut self) -> HiResult<Stmt> {
        match self.kind().clone() {
            TokenKind::Return => {
                let pos = self.pos();
                self.bump();
                if self.check(&TokenKind::Newline) || self.check(&TokenKind::Dedent) {
                    Ok(Stmt::Return { value: None, pos })
                } else {
                    let value = self.parse_expr()?;
                    Ok(Stmt::Return { value: Some(value), pos })
                }
            }
            TokenKind::If => self.parse_if(),
            TokenKind::While => self.parse_while(),
            TokenKind::For => self.parse_for(),
            TokenKind::Parallel => self.parse_parallel_for(),
            TokenKind::Break => {
                let pos = self.pos();
                self.bump();
                Ok(Stmt::Break { pos })
            }
            TokenKind::Continue => {
                let pos = self.pos();
                self.bump();
                Ok(Stmt::Continue { pos })
            }
            _ => self.parse_simple_stmt(),
        }
    }

    fn parse_if(&mut self) -> HiResult<Stmt> {
        let pos = self.pos();
        self.expect(TokenKind::If)?;
        let cond = self.parse_expr()?;
        self.expect(TokenKind::Colon)?;
        self.expect(TokenKind::Newline)?;
        let then_block = self.parse_block()?;
        let else_block = self.parse_else_tail()?;
        Ok(Stmt::If { cond, then_block, else_block, pos })
    }

    /// else / elif 尾巴。elif 解析为「else 块里套一个 if」，语义等价，
    /// 后续 pass（match 降级、类型检查、借用检查）都不必新增分支。
    fn parse_else_tail(&mut self) -> HiResult<Option<Block>> {
        if self.check(&TokenKind::Else) {
            self.bump();
            self.expect(TokenKind::Colon)?;
            self.expect(TokenKind::Newline)?;
            Ok(Some(self.parse_block()?))
        } else if self.check(&TokenKind::Elif) {
            let inner = self.parse_elif()?;
            Ok(Some(Block { stmts: vec![inner] }))
        } else {
            Ok(None)
        }
    }

    fn parse_elif(&mut self) -> HiResult<Stmt> {
        let pos = self.pos();
        self.expect(TokenKind::Elif)?;
        let cond = self.parse_expr()?;
        self.expect(TokenKind::Colon)?;
        self.expect(TokenKind::Newline)?;
        let then_block = self.parse_block()?;
        let else_block = self.parse_else_tail()?;
        Ok(Stmt::If { cond, then_block, else_block, pos })
    }

    fn parse_while(&mut self) -> HiResult<Stmt> {
        let pos = self.pos();
        self.expect(TokenKind::While)?;
        let cond = self.parse_expr()?;
        self.expect(TokenKind::Colon)?;
        self.expect(TokenKind::Newline)?;
        let body = self.parse_block()?;
        Ok(Stmt::While { cond, body, pos })
    }

    fn parse_for(&mut self) -> HiResult<Stmt> {
        let pos = self.pos();
        self.expect(TokenKind::For)?;
        let (var, _) = self.expect_ident()?;
        self.expect(TokenKind::In)?;
        let iter = self.parse_expr()?;
        self.expect(TokenKind::Colon)?;
        self.expect(TokenKind::Newline)?;
        let body = self.parse_block()?;
        Ok(Stmt::For { var, iter, body, pos })
    }

    /// parallel for i in n: body  → i = 0..n-1 并行分片
    fn parse_parallel_for(&mut self) -> HiResult<Stmt> {
        let pos = self.pos();
        self.expect(TokenKind::Parallel)?;
        self.expect(TokenKind::For)?;
        let (var, _) = self.expect_ident()?;
        self.expect(TokenKind::In)?;
        let end = self.parse_expr()?;
        self.expect(TokenKind::Colon)?;
        self.expect(TokenKind::Newline)?;
        let body = self.parse_block()?;
        Ok(Stmt::ParallelFor { var, end, body, pos })
    }

    fn parse_simple_stmt(&mut self) -> HiResult<Stmt> {
        // 显式类型声明: name: Type = expr
        if let TokenKind::Ident(_) = self.kind() {
            if let TokenKind::Colon = self.tokens[self.idx + 1].kind {
                let (name, pos) = self.expect_ident()?;
                self.bump(); // colon
                let ty = self.parse_type()?;
                self.expect(TokenKind::Assign)?;
                let init = self.parse_expr()?;
                return Ok(Stmt::Let { name, ty: Some(ty), init, pos });
            }
        }

        let expr = self.parse_expr()?;
        let op = match self.kind().clone() {
            TokenKind::Assign => AssignOp::Assign,
            TokenKind::PlusAssign => AssignOp::Add,
            TokenKind::MinusAssign => AssignOp::Sub,
            TokenKind::StarAssign => AssignOp::Mul,
            TokenKind::SlashAssign => AssignOp::Div,
            TokenKind::PercentAssign => AssignOp::Mod,
            TokenKind::ShlAssign => AssignOp::Shl,
            TokenKind::ShrAssign => AssignOp::Shr,
            TokenKind::AmpAssign => AssignOp::BitAnd,
            TokenKind::PipeAssign => AssignOp::BitOr,
            TokenKind::CaretAssign => AssignOp::BitXor,
            _ => return Ok(Stmt::Expr(expr)),
        };
        let pos = self.pos();
        self.bump();
        let value = self.parse_expr()?;

        // 构造赋值目标
        let target = match expr.kind {
            ExprKind::Var(name) if op == AssignOp::Assign => {
                // 普通 name = expr 视作变量绑定（let）
                return Ok(Stmt::Let { name, ty: None, init: value, pos });
            }
            ExprKind::Var(name) => AssignTarget::Var(name),
            ExprKind::FieldAccess { object, field } => AssignTarget::Field(object, field),
            ExprKind::Index { object, index } => AssignTarget::Index(object, index),
            _ => {
                return Err(HiError::parse(pos, "无效的赋值目标"));
            }
        };
        Ok(Stmt::Assign { target, op, value, pos })
    }

    // ============ 表达式（优先级从低到高） ============

    fn parse_expr(&mut self) -> HiResult<Expr> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> HiResult<Expr> {
        let mut left = self.parse_and()?;
        while self.check(&TokenKind::Or) {
            let p = self.pos();
            self.bump();
            let right = self.parse_and()?;
            left = Expr::new(ExprKind::Binary { op: BinaryOp::Or, left: Box::new(left), right: Box::new(right) }, p);
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> HiResult<Expr> {
        let mut left = self.parse_bit_or()?;
        while self.check(&TokenKind::And) {
            let p = self.pos();
            self.bump();
            let right = self.parse_bit_or()?;
            left = Expr::new(ExprKind::Binary { op: BinaryOp::And, left: Box::new(left), right: Box::new(right) }, p);
        }
        Ok(left)
    }

    // 位或 |（优先级低于异或）
    fn parse_bit_or(&mut self) -> HiResult<Expr> {
        let mut left = self.parse_bit_xor()?;
        while self.check(&TokenKind::Pipe) {
            let p = self.pos();
            self.bump();
            let right = self.parse_bit_xor()?;
            left = Expr::new(ExprKind::Binary { op: BinaryOp::BitOr, left: Box::new(left), right: Box::new(right) }, p);
        }
        Ok(left)
    }

    // 位异或 ^
    fn parse_bit_xor(&mut self) -> HiResult<Expr> {
        let mut left = self.parse_bit_and()?;
        while self.check(&TokenKind::Caret) {
            let p = self.pos();
            self.bump();
            let right = self.parse_bit_and()?;
            left = Expr::new(ExprKind::Binary { op: BinaryOp::BitXor, left: Box::new(left), right: Box::new(right) }, p);
        }
        Ok(left)
    }

    // 位与 &
    fn parse_bit_and(&mut self) -> HiResult<Expr> {
        let mut left = self.parse_comparison()?;
        while self.check(&TokenKind::Amp) {
            let p = self.pos();
            self.bump();
            let right = self.parse_comparison()?;
            left = Expr::new(ExprKind::Binary { op: BinaryOp::BitAnd, left: Box::new(left), right: Box::new(right) }, p);
        }
        Ok(left)
    }

    fn parse_comparison(&mut self) -> HiResult<Expr> {
        let mut left = self.parse_shift()?;
        loop {
            let op = match self.kind().clone() {
                TokenKind::Eq => BinaryOp::Eq,
                TokenKind::Ne => BinaryOp::Ne,
                TokenKind::Lt => BinaryOp::Lt,
                TokenKind::Le => BinaryOp::Le,
                TokenKind::Gt => BinaryOp::Gt,
                TokenKind::Ge => BinaryOp::Ge,
                _ => break,
            };
            let p = self.pos();
            self.bump();
            let right = self.parse_shift()?;
            left = Expr::new(ExprKind::Binary { op, left: Box::new(left), right: Box::new(right) }, p);
        }
        Ok(left)
    }

    // 移位 << >>
    fn parse_shift(&mut self) -> HiResult<Expr> {
        let mut left = self.parse_add()?;
        loop {
            let op = match self.kind().clone() {
                TokenKind::Shl => BinaryOp::Shl,
                TokenKind::Shr => BinaryOp::Shr,
                _ => break,
            };
            let p = self.pos();
            self.bump();
            let right = self.parse_add()?;
            left = Expr::new(ExprKind::Binary { op, left: Box::new(left), right: Box::new(right) }, p);
        }
        Ok(left)
    }

    fn parse_add(&mut self) -> HiResult<Expr> {
        let mut left = self.parse_mul()?;
        loop {
            let op = match self.kind().clone() {
                TokenKind::Plus => BinaryOp::Add,
                TokenKind::Minus => BinaryOp::Sub,
                _ => break,
            };
            let p = self.pos();
            self.bump();
            let right = self.parse_mul()?;
            left = Expr::new(ExprKind::Binary { op, left: Box::new(left), right: Box::new(right) }, p);
        }
        Ok(left)
    }

    fn parse_mul(&mut self) -> HiResult<Expr> {
        let mut left = self.parse_unary()?;
        loop {
            let op = match self.kind().clone() {
                TokenKind::Star => BinaryOp::Mul,
                TokenKind::Slash => BinaryOp::Div,
                TokenKind::Percent => BinaryOp::Mod,
                _ => break,
            };
            let p = self.pos();
            self.bump();
            let right = self.parse_unary()?;
            left = Expr::new(ExprKind::Binary { op, left: Box::new(left), right: Box::new(right) }, p);
        }
        Ok(left)
    }

    // 幂运算 **：右结合，优先级高于一元负号与 *（与 Python 一致：-2**2 == -(2**2) == -4）
    // 层级：parse_mul -> parse_unary -> parse_pow -> parse_postfix
    //   parse_pow 的左操作数用 parse_postfix（不含一元负号），右操作数用 parse_unary（可含负号，故 2**-3 合法）。
    fn parse_pow(&mut self) -> HiResult<Expr> {
        let left = self.parse_postfix()?;
        if self.check(&TokenKind::DoubleStar) {
            let p = self.pos();
            self.bump();
            let right = self.parse_unary()?; // 右结合，且允许 2**-1 这类负指数
            return Ok(Expr::new(ExprKind::Binary { op: BinaryOp::Pow, left: Box::new(left), right: Box::new(right) }, p));
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> HiResult<Expr> {
        match self.kind().clone() {
            TokenKind::Minus => {
                let p = self.pos();
                self.bump();
                let operand = self.parse_unary()?;
                Ok(Expr::new(ExprKind::Unary { op: UnaryOp::Neg, operand: Box::new(operand) }, p))
            }
            TokenKind::Not => {
                let p = self.pos();
                self.bump();
                let operand = self.parse_unary()?;
                Ok(Expr::new(ExprKind::Unary { op: UnaryOp::Not, operand: Box::new(operand) }, p))
            }
            TokenKind::Tilde => {
                let p = self.pos();
                self.bump();
                let operand = self.parse_unary()?;
                Ok(Expr::new(ExprKind::Unary { op: UnaryOp::BitNot, operand: Box::new(operand) }, p))
            }
            TokenKind::Spawn => {
                // spawn f(args...) —— 启动并发函数，返回任务句柄
                let p = self.pos();
                self.bump();
                let call = self.parse_postfix()?;
                match call.kind {
                    ExprKind::Call { callee, args } => {
                        let name = match callee.kind {
                            ExprKind::Var(n) => n,
                            _ => return Err(HiError::parse(p, "spawn 只能作用于命名的并发函数")),
                        };
                        Ok(Expr::new(ExprKind::Spawn { name, args }, p))
                    }
                    _ => Err(HiError::parse(p, "spawn 后必须是函数调用，如 spawn f(1)")),
                }
            }
            TokenKind::Join => {
                // join(task) —— 等待任务并取回返回值
                let p = self.pos();
                self.bump();
                let operand = self.parse_postfix()?;
                Ok(Expr::new(ExprKind::Join(Box::new(operand)), p))
            }
            _ => self.parse_pow(),
        }
    }

    fn parse_postfix(&mut self) -> HiResult<Expr> {
        let mut expr = self.parse_atom()?;
        loop {
            match self.kind().clone() {
                TokenKind::LParen => {
                    let p = self.pos();
                    self.bump();
                    let mut args = Vec::new();
                    while !self.check(&TokenKind::RParen) {
                        args.push(self.parse_expr()?);
                        if self.check(&TokenKind::Comma) {
                            self.bump();
                        } else {
                            break;
                        }
                    }
                    self.expect(TokenKind::RParen)?;
                    expr = Expr::new(ExprKind::Call { callee: Box::new(expr), args }, p);
                }
                TokenKind::Dot => {
                    let p = self.pos();
                    self.bump();
                    let (field, _) = self.expect_ident()?;
                    expr = Expr::new(ExprKind::FieldAccess { object: Box::new(expr), field }, p);
                }
                TokenKind::LBracket => {
                    let p = self.pos();
                    self.bump();
                    let index = self.parse_expr()?;
                    self.expect(TokenKind::RBracket)?;
                    expr = Expr::new(ExprKind::Index { object: Box::new(expr), index: Box::new(index) }, p);
                }
                _ => break,
            }
        }
        Ok(expr)
    }

    /// 0.2 #9：解析匿名函数表达式 `fn(x: int) -> int: expr` 或缩进块。
    /// 函数体被提升为隐藏顶层函数 `__hi_lam_<n>`，表达式节点只保留引用。
    fn parse_lambda(&mut self, pos: SourcePos) -> HiResult<Expr> {
        self.expect(TokenKind::LParen)?;
        let mut params = Vec::new();
        while !self.check(&TokenKind::RParen) {
            let (pname, ppos) = self.expect_ident()?;
            if !self.check(&TokenKind::Colon) {
                return Err(HiError::parse(self.pos(), format!(
                    "匿名函数参数 '{}' 需要类型标注（如 {}(x: int) -> int）", pname, pname)));
            }
            self.bump();
            let ty = self.parse_type()?;
            params.push(Param { name: pname, ty: Some(ty), pos: ppos });
            if self.check(&TokenKind::Comma) {
                self.bump();
            } else {
                break;
            }
        }
        self.expect(TokenKind::RParen)?;
        if !self.check(&TokenKind::Arrow) {
            return Err(HiError::parse(self.pos(), "匿名函数需要返回类型标注（如 fn(x: int) -> int: x + 1）"));
        }
        self.bump();
        let ret = self.parse_type()?;
        self.expect(TokenKind::Colon)?;
        let body = if self.check(&TokenKind::Newline) {
            self.bump();
            self.parse_block()?
        } else {
            // 单表达式形式：表达式值即返回值
            let e = self.parse_expr()?;
            Block { stmts: vec![Stmt::Return { value: Some(e), pos }] }
        };
        let id = LAMBDA_COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let name = format!("__hi_lam_{}", id);
        self.lambdas.push(Function {
            name: name.clone(),
            params: params.clone(),
            ret_type: Some(ret.clone()),
            body,
            pos,
            inferred_ret: Some(ret.clone()),
            is_async: false,
            captures: Vec::new(),
        });
        Ok(Expr::new(ExprKind::Lambda { name, params, ret }, pos))
    }

    fn parse_atom(&mut self) -> HiResult<Expr> {
        let pos = self.pos();
        match self.kind().clone() {
            TokenKind::Int(v) => {
                self.bump();
                Ok(Expr::new(ExprKind::IntLit(v), pos))
            }
            TokenKind::Float(v) => {
                self.bump();
                Ok(Expr::new(ExprKind::FloatLit(v), pos))
            }
            TokenKind::Str(s) => {
                self.bump();
                Ok(Expr::new(ExprKind::StrLit(s), pos))
            }
            TokenKind::True => {
                self.bump();
                Ok(Expr::new(ExprKind::BoolLit(true), pos))
            }
            TokenKind::False => {
                self.bump();
                Ok(Expr::new(ExprKind::BoolLit(false), pos))
            }
            TokenKind::Ident(name) => {
                // 0.2 #9：`fn(...) -> T: body` 匿名函数表达式
                if name == "fn" && matches!(self.peek_kind(), Some(TokenKind::LParen)) {
                    self.bump(); // fn
                    return self.parse_lambda(pos);
                }
                self.bump();
                Ok(Expr::new(ExprKind::Var(name), pos))
            }
            TokenKind::LParen => {
                self.bump();
                let expr = self.parse_expr()?;
                self.expect(TokenKind::RParen)?;
                Ok(expr)
            }
            TokenKind::LBracket => {
                self.bump();
                let mut elems = Vec::new();
                while !self.check(&TokenKind::RBracket) {
                    elems.push(self.parse_expr()?);
                    if self.check(&TokenKind::Comma) {
                        self.bump();
                    } else {
                        break;
                    }
                }
                self.expect(TokenKind::RBracket)?;
                Ok(Expr::new(ExprKind::ArrayLit(elems), pos))
            }
            _ => Err(HiError::parse(
                pos,
                format!("期望表达式，但遇到 '{}'", self.kind()),
            )),
        }
    }
}

// ============ 便捷入口 ============

pub fn parse(tokens: Vec<Token>) -> HiResult<Program> {
    Parser::new(tokens).parse_program()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::Lexer;

    fn parse_src(src: &str) -> Program {
        let toks = Lexer::new(src).tokenize().unwrap();
        parse(toks).unwrap()
    }

    #[test]
    fn test_parse_function() {
        let p = parse_src("def fib(n: int) -> int:\n    if n < 2:\n        return n\n    return fib(n - 1) + fib(n - 2)\n");
        assert_eq!(p.items.len(), 1);
        match &p.items[0] {
            Item::Function(f) => {
                assert_eq!(f.name, "fib");
                assert_eq!(f.params.len(), 1);
                assert_eq!(f.ret_type, Some(Type::Int));
                assert_eq!(f.body.stmts.len(), 2);
            }
            _ => panic!("期望函数"),
        }
    }

    #[test]
    fn test_parse_struct_and_let() {
        let p = parse_src("struct Point:\n    x: int\n    y: int\n\ndef main():\n    p = Point(1, 2)\n    print(p.x + p.y)\n");
        assert_eq!(p.items.len(), 2);
        match &p.items[0] {
            Item::Struct(s) => assert_eq!(s.fields.len(), 2),
            _ => panic!("期望结构体"),
        }
    }

    #[test]
    fn test_parse_loops() {
        let p = parse_src("def main():\n    for i in range(10):\n        print(i)\n    while i > 0:\n        i -= 1\n");
        match &p.items[0] {
            Item::Function(f) => assert_eq!(f.body.stmts.len(), 2),
            _ => panic!("期望函数"),
        }
    }

    #[test]
    fn test_parse_array_type() {
        let p = parse_src("def main():\n    a: [int; 3] = [1, 2, 3]\n    b: [int] = [1, 2, 3]\n");
        match &p.items[0] {
            Item::Function(f) => assert_eq!(f.body.stmts.len(), 2),
            _ => panic!("期望函数"),
        }
    }
}
