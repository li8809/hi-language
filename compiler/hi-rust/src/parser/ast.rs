//! Hi 语言 AST 与类型系统定义。

use crate::error::SourcePos;
use std::fmt;

// ==================== 类型 ====================

/// Hi 语言的类型
#[derive(Debug, Clone, PartialEq)]
pub enum Type {
    Int,
    Float,
    Bool,
    Str,
    /// 固定长度数组：[T; N]
    Array(Box<Type>, usize),
    /// 动态列表：[T]
    List(Box<Type>),
    /// 用户定义的结构体 / 函数名（命名类型）
    Named(String),
    /// 函数类型：(A, B) -> R
    Func(Vec<Type>, Box<Type>),
    /// 未知/待推断
    Unknown,
    /// 空类型（无返回值）
    Void,
    /// 线程任务句柄（spawn 的返回值，join 的参数）——底层是 pthread_t (i64)
    Task(Box<Type>),
    /// 不透明指针（FFI）：底层 i8*，用于 C/Win32/GTK 的句柄与地址（HWND、void*、回调上下文）
    Ptr,
    /// C 函数指针（FFI 回调）：(参数类型) -> 返回类型，底层为 LLVM 函数指针
    Callback(Vec<Type>, Box<Type>),
    /// 0.1.9 ABI：带位宽的 C 整数类型（仅 extern 声明可用）。
    /// `close`/`read`/`fcntl` 这类 POSIX 接口的形参是 `int`（i32），
    /// 而 Hi 的 `int` 是 i64 —— 直接把 i64 传给 i32 形参，LLVM 校验会拒绝。
    /// 这里显式标出位宽与符号，由 ABI 包装层做 trunc / sext / zext。
    FfiInt { bits: u8, signed: bool },
}

impl Type {
    pub fn is_numeric(&self) -> bool {
        matches!(self, Type::Int | Type::Float)
    }

    /// 两个类型是否兼容（含数值隐式提升）
    pub fn assignable_from(&self, other: &Type) -> bool {
        if self == other {
            return true;
        }
        // int 可赋给 float
        if matches!((self, other), (Type::Float, Type::Int)) {
            return true;
        }
        // v7.1 FFI ABI 对齐：int 可赋给 bool（C 侧 bool 以整数传递）。
        // hic 后端宽松接受 int 字面量作 bool 实参；hi 端此前 typeck 拒绝，
        // 导致 extern bool 形参加 int 时两端不一致。此处放行，与 hic 对齐。
        if matches!((self, other), (Type::Bool, Type::Int)) {
            return true;
        }
        // C 回调形参可接受签名匹配的 Hi 函数（函数名表达式推断为 Func）
        if let (Type::Callback(ca, cr), Type::Func(fa, fr)) = (self, other) {
            return ca == fa && cr == fr;
        }
        // 0.2 #9：函数值双向兼容（变量持有闭包时类型可能是 Callback，也可能是由函数名推断的 Func）
        if let (Type::Func(fa, fr), Type::Callback(ca, cr)) = (self, other) {
            return fa == ca && fr == cr;
        }
        // ptr 形参可接受 int（0 表示 NULL 句柄）或 str（二者底层均为 i8*）
        if matches!((self, other), (Type::Ptr, Type::Int) | (Type::Ptr, Type::Str)) {
            return true;
        }
        // 0.1.9 ABI：带位宽的 C 整数接受 Hi 的 int（调用点由包装层截断）
        if matches!(self, Type::FfiInt { .. }) && matches!(other, Type::Int) {
            return true;
        }
        false
    }

    /// C/LLVM 风格的类型拼写（便于错误信息）
    pub fn display(&self) -> String {
        format!("{}", self)
    }
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Type::Int => write!(f, "int"),
            Type::Float => write!(f, "float"),
            Type::Bool => write!(f, "bool"),
            Type::Str => write!(f, "str"),
            Type::Array(t, n) => write!(f, "[{}; {}]", t, n),
            Type::List(t) => write!(f, "[{}]", t),
            Type::Named(n) => write!(f, "{}", n),
            Type::Func(args, ret) => {
                let a: Vec<String> = args.iter().map(|x| x.to_string()).collect();
                write!(f, "({}) -> {}", a.join(", "), ret)
            }
            Type::Unknown => write!(f, "?"),
            Type::Void => write!(f, "void"),
            Type::Task(t) => write!(f, "task<{}>", t),
            Type::Ptr => write!(f, "ptr"),
            Type::Callback(args, ret) => {
                let a: Vec<String> = args.iter().map(|x| x.to_string()).collect();
                write!(f, "fn({}) -> {}", a.join(", "), ret)
            }
            Type::FfiInt { bits, signed } => {
                let s = match (bits, signed) {
                    (8, true) => "i8",
                    (8, false) => "u8",
                    (16, true) => "i16",
                    (16, false) => "u16",
                    (32, true) => "i32",
                    (32, false) => "u32",
                    (_, true) => "i64",
                    (_, false) => "u64",
                };
                write!(f, "{}", s)
            }
        }
    }
}

// ==================== AST 节点 ====================

/// 源程序 = 若干顶层条目
#[derive(Debug, Clone)]
pub struct Program {
    pub items: Vec<Item>,
}

/// 顶层条目
#[derive(Debug, Clone)]
pub enum Item {
    Function(Function),
    Struct(StructDef),
    /// 模块导入：use "path"（路径相对当前源文件或 stdlib 目录）
    Use { path: String, pos: SourcePos },
    /// 外部 C 函数声明（FFI）：extern name(params) -> ret，或 extern "link_name" name(...)
    Extern(ExternFunc),
}

/// 外部函数声明（FFI）
#[derive(Debug, Clone)]
pub struct ExternFunc {
    /// Hi 侧调用名
    pub name: String,
    /// 链接到 C 符号的名字（缺省等于 name）
    pub link_name: String,
    pub params: Vec<Param>,
    pub ret_type: Option<Type>, // None 表示 void
    pub pos: SourcePos,
}

/// 函数定义
#[derive(Debug, Clone)]
pub struct Function {
    pub name: String,
    pub params: Vec<Param>,
    pub ret_type: Option<Type>, // None 表示推断或 void
    pub body: Block,
    pub pos: SourcePos,
    /// 类型检查后确定的返回类型
    pub inferred_ret: Option<Type>,
    /// 是否为并发函数（async def）——可由 spawn 在独立线程中执行
    pub is_async: bool,
    /// 0.2 #9：闭包提升出的隐藏函数（名以 `__hi_lam_` 开头）的按值捕获列表（名, 类型）。
    /// 由 typeck 填充，codegen 据此在 thunk 开头从 env 读回捕获值。
    pub captures: Vec<(String, Type)>,
}

#[derive(Debug, Clone)]
pub struct Param {
    pub name: String,
    pub ty: Option<Type>,
    pub pos: SourcePos,
}

/// 结构体定义
#[derive(Debug, Clone)]
pub struct StructDef {
    pub name: String,
    pub fields: Vec<Field>,
    pub pos: SourcePos,
}

#[derive(Debug, Clone)]
pub struct Field {
    pub name: String,
    pub ty: Type,
    pub pos: SourcePos,
}

/// 语句块
#[derive(Debug, Clone)]
pub struct Block {
    pub stmts: Vec<Stmt>,
}

/// 语句
#[derive(Debug, Clone)]
pub enum Stmt {
    Let {
        name: String,
        ty: Option<Type>,
        init: Expr,
        pos: SourcePos,
    },
    Expr(Expr),
    Return {
        value: Option<Expr>,
        pos: SourcePos,
    },
    If {
        cond: Expr,
        then_block: Block,
        else_block: Option<Block>,
        pos: SourcePos,
    },
    While {
        cond: Expr,
        body: Block,
        pos: SourcePos,
    },
    For {
        var: String,
        iter: Expr,
        body: Block,
        pos: SourcePos,
    },
    /// 并行区间循环：parallel for i in n: body
    /// i 从 0 到 n-1，循环体按区间分片到多线程并行执行。
    /// body 只能访问循环变量、原子句柄与全局状态（不捕获局部变量）。
    ParallelFor {
        var: String,
        end: Expr,
        body: Block,
        pos: SourcePos,
    },
    Assign {
        target: AssignTarget,
        op: AssignOp,
        value: Expr,
        pos: SourcePos,
    },
    /// 跳出最近一层循环
    Break { pos: SourcePos },
    /// 进入最近一层循环的下一次迭代
    Continue { pos: SourcePos },
}

#[derive(Debug, Clone)]
pub enum AssignTarget {
    Var(String),
    Field(Box<Expr>, String), // 结构体字段 p.x
    Index(Box<Expr>, Box<Expr>), // 下标 a[i]
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AssignOp {
    Assign,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Shl,
    Shr,
    BitAnd,
    BitOr,
    BitXor,
}

/// 表达式
#[derive(Debug, Clone)]
pub struct Expr {
    pub kind: ExprKind,
    pub pos: SourcePos,
    /// 类型检查阶段填充的推断类型
    pub ty: Option<Type>,
}

impl Expr {
    pub fn new(kind: ExprKind, pos: SourcePos) -> Self {
        Self { kind, pos, ty: None }
    }
}

#[derive(Debug, Clone)]
pub enum ExprKind {
    /// 整数字面量
    IntLit(i64),
    /// 浮点字面量
    FloatLit(f64),
    /// 字符串字面量
    StrLit(String),
    /// 布尔字面量
    BoolLit(bool),
    /// 变量引用
    Var(String),
    /// 二元运算
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    /// 一元运算
    Unary {
        op: UnaryOp,
        operand: Box<Expr>,
    },
    /// 函数调用
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
    /// 字段访问 p.x
    FieldAccess {
        object: Box<Expr>,
        field: String,
    },
    /// 下标访问 a[i]
    Index {
        object: Box<Expr>,
        index: Box<Expr>,
    },
    /// 结构体字面量 Point(1, 2)
    StructLit {
        name: String,
        args: Vec<Expr>,
    },
    /// 数组字面量 [1, 2, 3]（固定长度）
    ArrayLit(Vec<Expr>),
    /// 列表字面量 [1, 2, 3]（动态，语义上同 ArrayLit，由类型标注区分）
    ListLit(Vec<Expr>),
    /// 显式克隆（所有权逃逸出口）
    Clone(Box<Expr>),
    /// 启动线程执行并发函数：spawn f(args...) -> Task 句柄
    Spawn {
        name: String,
        args: Vec<Expr>,
    },
    /// 等待线程结束并取回返回值：join(task) -> T
    Join(Box<Expr>),
    /// 0.2 #9：匿名函数/闭包字面量；函数体已提升为隐藏顶层函数 `name`
    Lambda {
        name: String,
        params: Vec<Param>,
        ret: Type,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BinaryOp {
    Add, Sub, Mul, Div, Mod, Pow,
    Eq, Ne, Lt, Le, Gt, Ge,
    And, Or,
    // 位运算
    BitAnd, BitOr, BitXor, Shl, Shr,
}

impl BinaryOp {
    pub fn is_comparison(self) -> bool {
        matches!(self, BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge)
    }
    pub fn is_logic(self) -> bool {
        matches!(self, BinaryOp::And | BinaryOp::Or)
    }
    pub fn is_bitwise(self) -> bool {
        matches!(self, BinaryOp::BitAnd | BinaryOp::BitOr | BinaryOp::BitXor | BinaryOp::Shl | BinaryOp::Shr)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UnaryOp {
    Neg,    // -x
    Not,    // not x
    BitNot, // ~x （按位取反）
}
