//! 简化所有权检查器（BorrowChecker）
//!
//! 三条规则：
//!   1. 单一所有者：每个值有且仅有一个变量拥有它。
//!   2. 移动语义：赋值/传参默认移动所有权，原变量失效（编译期报错）。
//!   3. 自动释放：所有者离开作用域，值自动释放（由 CodeGen 的 alloca + drop 实现）。
//!
//! 砍掉：生命周期标注、完整借用检查器、借用与所有权共存规则。
//! 逃逸出口：显式的 clone() 手动处理共享场景。
//!
//! 0.1.8-r2（K5）：move 分析改为**分支敏感**。`if` 的两个分支各自从分支前状态
//! 出发推理，出口状态按「may-move」合并——只有两条路径都离开了某值，才判定它
//! 之后失效。某条分支以 `return` / `break` / `continue` 结束时，它不再汇合到
//! 后续代码，其状态直接丢弃。循环体同理按「可能 0 次迭代」与入口状态合并。

use crate::error::{HiError, HiResult, SourcePos};
use crate::parser::ast::*;
use std::collections::HashMap;

/// 变量所有权状态
#[derive(Debug, Clone, Copy, PartialEq)]
enum OwnState {
    Owned,
    Moved,
}

/// 简化所有权检查器
pub struct BorrowChecker {
    /// 作用域栈：变量名 → 所有权状态
    scopes: Vec<HashMap<String, OwnState>>,
    /// v4.0 FFI：外部 C 函数名（借用实参，不转移所有权）
    extern_names: std::collections::HashSet<String>,
}

impl BorrowChecker {
    pub fn new() -> Self {
        Self { scopes: Vec::new(), extern_names: std::collections::HashSet::new() }
    }

    pub fn check(&mut self, program: &mut Program) -> HiResult<()> {
        // 收集 extern 函数名
        for item in &program.items {
            if let Item::Extern(e) = item {
                self.extern_names.insert(e.name.clone());
            }
        }
        for item in &mut program.items {
            if let Item::Function(f) = item {
                self.check_function(f)?;
            }
        }
        Ok(())
    }

    /// 判断类型是否需要「移动后失效」的编译期检查（0.1.8 调整）。
    ///
    /// 列表/数组/struct 不再参与移动检查：codegen 对形参采用借用语义，
    /// `y = p` / `return p` 会深拷贝，调用方槽位保持有效；传参本身也不消耗
    /// 实参（与 hic 的共享语义对齐，见差分用例 c14_stats）。
    /// 只剩 str 保留检查——它指向全局常量，移动后再用虽不至于崩溃，但语义
    /// 上属笔误，仍给出提示。
    fn is_move_type(ty: &Type) -> bool {
        matches!(ty, Type::Str)
    }

    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    fn declare(&mut self, name: &str, ty: &Type) {
        if let Some(scope) = self.scopes.last_mut() {
            let state = if Self::is_move_type(ty) { OwnState::Owned } else { OwnState::Owned };
            scope.insert(name.to_string(), state);
        }
    }

    /// 重新声明已存在的变量（形如 `x = f(x)` 的重新赋值）：
    /// consume_expr 已经把变量原所在作用域的槽标记为 Moved，
    /// 必须在**同一个作用域**恢复为 Owned，否则内层作用域 pop 后
    /// 外层槽仍是 Moved，下一轮循环/后续语句会误报"使用已移动的值"。
    /// 若变量不存在（真正的新声明），则退化为当前作用域 declare。
    fn redeclare(&mut self, name: &str, ty: &Type) {
        let state = if Self::is_move_type(ty) { OwnState::Owned } else { OwnState::Owned };
        for scope in self.scopes.iter_mut().rev() {
            if scope.contains_key(name) {
                scope.insert(name.to_string(), state);
                return;
            }
        }
        self.declare(name, ty);
    }

    /// 查找变量状态（返回 None 表示非局部变量，如函数/结构体名）
    fn find(&self, name: &str) -> Option<OwnState> {
        for scope in self.scopes.iter().rev() {
            if let Some(s) = scope.get(name) {
                return Some(*s);
            }
        }
        None
    }

    fn mark_moved(&mut self, name: &str, pos: SourcePos) -> HiResult<()> {
        for scope in self.scopes.iter_mut().rev() {
            if let Some(state) = scope.get_mut(name) {
                if *state == OwnState::Moved {
                    return Err(HiError::borrow(pos, format!(
                        "使用了已移动的值 '{}'：该值的所有权已转移，不能再次使用。修复：① 若这是最后一次使用，把它移到最后；② 否则用 clone({}) 显式共享；③ 仅读取用 len()/print() 等内置（它们借用实参，不移动）。详见 docs/技术文档/所有权与内存模型.md",
                        name, name
                    )));
                }
                *state = OwnState::Moved;
                return Ok(());
            }
        }
        Ok(())
    }

    /// 读取变量：若已移动则报错
    fn read_var(&self, name: &str, pos: SourcePos) -> HiResult<()> {
        if let Some(OwnState::Moved) = self.find(name) {
            return Err(HiError::borrow(pos, format!(
                "使用了已移动的值 '{}'：该值的所有权已转移。修复：① 把这次使用放到最后（最后一次 move 无需 clone）；② 否则用 clone({}) 显式共享；③ 仅读取可用 len()/print() 等内置（借用实参）。详见 docs/技术文档/所有权与内存模型.md",
                name, name
            )));
        }
        Ok(())
    }

    fn check_function(&mut self, f: &mut Function) -> HiResult<()> {
        self.push_scope();
        for p in &f.params {
            let ty = p.ty.clone().unwrap_or(Type::Unknown);
            self.declare(&p.name, &ty);
        }
        self.check_block(&mut f.body)?;
        self.pop_scope();
        Ok(())
    }

    /// 检查一个语句块。返回 `true` 表示该块「必然终止」（末尾或所有分支都
    /// return / break / continue），调用方之后的代码不可达。
    fn check_block(&mut self, block: &mut Block) -> HiResult<bool> {
        self.push_scope();
        let mut terminated = false;
        for stmt in &mut block.stmts {
            if terminated {
                // 不可达代码：不做检查，避免「return 之后再用」这类死代码干扰
                continue;
            }
            terminated = self.check_stmt(stmt)?;
        }
        self.pop_scope();
        Ok(terminated)
    }

    /// 把两条控制流路径的出口状态合并回 `self.scopes`。
    ///
    /// `base` 是分支前的状态（同时决定作用域层数与变量集合）；`a` / `b` 为两条
    /// 路径的出口状态，`None` 表示该路径终止（不汇合，忽略）。合并规则是
    /// may-move 的对偶：**所有仍在的路径都 Moved 才 Moved**，只要有一条路径上
    /// 该值仍有效，后续就允许使用。
    fn merge_branches(
        &mut self,
        base: &Vec<HashMap<String, OwnState>>,
        a: Option<&Vec<HashMap<String, OwnState>>>,
        b: Option<&Vec<HashMap<String, OwnState>>>,
    ) {
        let pa = a.filter(|s| s.len() == base.len());
        let pb = b.filter(|s| s.len() == base.len());
        if pa.is_none() && pb.is_none() {
            return; // 两条都终止：后续不可达，状态无意义
        }
        for (i, base_scope) in base.iter().enumerate() {
            let mut merged: HashMap<String, OwnState> = HashMap::with_capacity(base_scope.len());
            for (name, st0) in base_scope.iter() {
                let mut seen_moved = 0usize;
                let mut seen_total = 0usize;
                for p in [pa, pb].into_iter().flatten() {
                    if let Some(s) = p[i].get(name) {
                        seen_total += 1;
                        if *s == OwnState::Moved {
                            seen_moved += 1;
                        }
                    }
                }
                let st = if seen_total == 0 {
                    *st0
                } else if seen_moved == seen_total {
                    OwnState::Moved
                } else {
                    OwnState::Owned
                };
                merged.insert(name.clone(), st);
            }
            if i < self.scopes.len() {
                self.scopes[i] = merged;
            }
        }
    }

    /// 检查单条语句。返回 `true` 表示该语句必然终止控制流。
    fn check_stmt(&mut self, stmt: &mut Stmt) -> HiResult<bool> {
        match stmt {
            Stmt::Let { name, ty, init, pos } => {
                // 右侧若直接是变量或产生移动，先处理消费
                self.consume_expr(init, *pos)?;
                let var_ty = ty.clone().or_else(|| init.ty.clone()).unwrap_or(Type::Unknown);
                // 同名变量视为重新赋值：在原作用域恢复 Owned，
                // 支持循环体内 `s = f(s)` 这类累积式重写模式。
                self.redeclare(name, &var_ty);
                Ok(false)
            }
            Stmt::Expr(e) => {
                let pos = e.pos;
                self.consume_expr(e, pos)?;
                Ok(false)
            }
            Stmt::Return { value, .. } => {
                if let Some(e) = value {
                    let pos = e.pos;
                    self.consume_expr(e, pos)?;
                }
                Ok(true)
            }
            Stmt::If { cond, then_block, else_block, .. } => {
                self.check_expr(cond)?;
                let base = self.scopes.clone();
                let then_term = self.check_block(then_block)?;
                let after_then = self.scopes.clone();

                // 回到分支前状态再走 else，两条路径互不污染
                self.scopes = base.clone();
                let (else_term, after_else) = match else_block {
                    Some(eb) => {
                        let t = self.check_block(eb)?;
                        (t, self.scopes.clone())
                    }
                    None => (false, base.clone()),
                };

                self.scopes = base.clone();
                self.merge_branches(
                    &base,
                    if then_term { None } else { Some(&after_then) },
                    if else_term { None } else { Some(&after_else) },
                );
                Ok(then_term && else_term)
            }
            Stmt::While { cond, body, .. } => {
                self.check_expr(cond)?;
                let base = self.scopes.clone();
                let _ = self.check_block(body)?;
                let after = self.scopes.clone();
                // 循环可能一次都不执行：入口状态也是一条合法路径
                self.scopes = base.clone();
                self.merge_branches(&base, Some(&base), Some(&after));
                Ok(false)
            }
            Stmt::For { var, iter, body, pos } => {
                self.check_expr(iter)?;
                let base = self.scopes.clone();
                self.push_scope();
                let elem_ty = match iter.ty.clone() {
                    Some(Type::List(t)) | Some(Type::Array(t, _)) => *t,
                    _ => Type::Unknown,
                };
                self.declare(var, &elem_ty);
                let _ = pos;
                let _ = self.check_block(body)?;
                self.pop_scope();
                let after = self.scopes.clone();
                self.scopes = base.clone();
                self.merge_branches(&base, Some(&base), Some(&after));
                Ok(false)
            }
            Stmt::ParallelFor { var, end, body, .. } => {
                self.check_expr(end)?;
                let base = self.scopes.clone();
                self.push_scope();
                self.declare(var, &Type::Int);
                let _ = self.check_block(body)?;
                self.pop_scope();
                let after = self.scopes.clone();
                self.scopes = base.clone();
                self.merge_branches(&base, Some(&base), Some(&after));
                Ok(false)
            }
            Stmt::Assign { target, value, pos, .. } => {
                self.check_target(target)?;
                self.consume_expr(value, *pos)?;
                Ok(false)
            }
            // 跳出当前块，后续语句在本块内不可达
            Stmt::Break { .. } | Stmt::Continue { .. } => Ok(true),
        }
    }

    fn check_target(&mut self, target: &mut AssignTarget) -> HiResult<()> {
        match target {
            AssignTarget::Var(name) => {
                let pos = SourcePos::default();
                self.read_var(name, pos)?;
                Ok(())
            }
            AssignTarget::Field(obj, _) | AssignTarget::Index(obj, _) => self.check_expr(obj),
        }
    }

    /// 消费表达式：处于"被移动"位置（赋值右侧、函数实参、返回）
    fn consume_expr(&mut self, expr: &mut Expr, pos: SourcePos) -> HiResult<()> {
        match &mut expr.kind {
            // 直接变量：触发移动
            ExprKind::Var(name) => {
                self.read_var(name, expr.pos)?;
                if let Some(ty) = &expr.ty {
                    if Self::is_move_type(ty) {
                        self.mark_moved(name, expr.pos)?;
                    }
                }
                Ok(())
            }
            // clone(s) 是逃逸出口：检查 s 但不移动它
            ExprKind::Clone(inner) => self.check_expr(inner),
            // 0.1.8 BORROW-ARG：所有调用都按借用处理——内置（print/len/…）与
            // 用户函数一致，实参不被消耗。codegen 侧形参 owned=false、返回形参
            // 走深拷贝，因此借用不会造成悬空或双释放。
            ExprKind::Call { callee, args } => {
                let _ = pos;
                self.check_expr(callee)?;
                for arg in args.iter_mut() {
                    self.check_expr(arg)?;
                }
                Ok(())
            }
            // 结构体构造：字段值逐个消费
            ExprKind::StructLit { args, .. } | ExprKind::ArrayLit(args) | ExprKind::ListLit(args) => {
                for arg in args.iter_mut() {
                    self.consume_expr(arg, pos)?;
                }
                Ok(())
            }
            // 其余表达式按读取处理（二元/一元/字段/下标等内部变量是借用，不移动）
            _ => self.check_expr(expr),
        }
    }

    /// 判断一个调用是否为「只读内置函数」（借用实参，不转移所有权）。
    /// 与 consume_expr / codegen 使用同一份名单，避免语义漂移：
    /// 若某函数在此名单外却被 codegen 按值传参并 drop，check_expr 必须同样视为移动。
    fn is_readonly_builtin(name: Option<&str>) -> bool {
        matches!(
            name,
            Some("print" | "println" | "len" | "range" | "i32" | "f64" | "clone"
                 | "byte" | "read_file" | "concat" | "write_file" | "alloc_bytes"
                 | "byte_put" | "i2s" | "s2i" | "list_new" | "free_str"
                 // v1.9.0 数学内置与命令行/系统内置（均借用实参，不转移所有权）
                 | "sqrt" | "sin" | "cos" | "tan" | "log" | "log2" | "exp" | "floor"
                 | "ceil" | "round" | "absf" | "powf" | "argc" | "argv" | "system" | "exit")
        )
    }

    /// 只读检查表达式（不触发移动，内部变量视作借用）
    fn check_expr(&mut self, expr: &mut Expr) -> HiResult<()> {
        match &mut expr.kind {
            ExprKind::Var(name) => self.read_var(name, expr.pos),
            ExprKind::Binary { left, right, .. } => {
                self.check_expr(left)?;
                self.check_expr(right)
            }
            ExprKind::Unary { operand, .. } => self.check_expr(operand),
            ExprKind::Call { callee, args } => {
                // 注意：此处保持宽松的只读检查（不消费实参）。
                // 历史背景：早期版本曾在此对用户函数实参做 consume（语义更严格），
                // 但那会破坏既有生态——hic_llvm 等大量 Hi 源码依赖"同一 move 值
                // 多次作为用户函数实参"的写法（如 is_kw 中 seq(x,...) 反复调用）。
                // 因此这里维持宽松检查；代价是 print(f(x)) 后 codegen 已 drop 的
                // x 仍可继续使用，可能静默出错——见 HI_GUIDE「所有权提示」与
                // 交付报告中的已知限制，用户应以 clone(x) 显式共享。
                self.check_expr(callee)?;
                for arg in args.iter_mut() {
                    self.check_expr(arg)?;
                }
                Ok(())
            }
            ExprKind::FieldAccess { object, .. } => self.check_expr(object),
            ExprKind::Index { object, index } => {
                self.check_expr(object)?;
                self.check_expr(index)
            }
            ExprKind::StructLit { args, .. } | ExprKind::ArrayLit(args) | ExprKind::ListLit(args) => {
                for arg in args.iter_mut() {
                    self.check_expr(arg)?;
                }
                Ok(())
            }
            ExprKind::Clone(inner) => self.check_expr(inner),
            // spawn/join 只传标量，按只读处理（所有权对象已被 typeck 拒绝）
            ExprKind::Spawn { args, .. } => {
                for arg in args.iter_mut() {
                    self.check_expr(arg)?;
                }
                Ok(())
            }
            ExprKind::Join(inner) => self.check_expr(inner),
            // 0.2 #9：闭包表达式按值捕获外层变量（借用），体内由隐藏函数单独检查；这里不消耗捕获源
            ExprKind::Lambda { .. } => Ok(()),
            ExprKind::IntLit(_) | ExprKind::FloatLit(_) | ExprKind::StrLit(_) | ExprKind::BoolLit(_) => Ok(()),
        }
    }
}

pub fn borrow_check(program: &mut Program) -> HiResult<()> {
    BorrowChecker::new().check(program)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::Lexer;
    use crate::parser::parse;
    use crate::typeck::typecheck;

    fn full_check(src: &str) -> HiResult<()> {
        let toks = Lexer::new(src).tokenize()?;
        let mut p = parse(toks)?;
        typecheck(&mut p)?;
        borrow_check(&mut p)
    }

    #[test]
    fn test_move_error() {
        // 字符串是 Move 类型：s 移动给 t 后不能再使用 s
        let r = full_check("def main():\n    s = \"hello\"\n    t = s\n    print(s)\n");
        assert!(r.is_err(), "应当报出使用已移动值的错误");
    }

    #[test]
    fn test_clone_escape() {
        // clone() 后原值仍可用
        let r = full_check("def main():\n    s = \"hello\"\n    t = clone(s)\n    print(t)\n    print(s)\n");
        assert!(r.is_ok());
    }

    #[test]
    fn test_scalar_is_copy() {
        // int 是标量，可反复使用
        let r = full_check("def main():\n    x = 42\n    y = x\n    print(x)\n    print(y)\n");
        assert!(r.is_ok());
    }

    #[test]
    fn test_struct_copy_after_reassign() {
        // 0.1.8：struct 不再参与移动检查（形参借用 + 赋值深拷贝/浅拷贝安全）
        let r = full_check("struct Point:\n    x: int\n    y: int\n\ndef main():\n    p = Point(1, 2)\n    q = p\n    print(q.x)\n");
        assert!(r.is_ok());
        let r2 = full_check("struct Point:\n    x: int\n\n\ndef main():\n    p = Point(1)\n    q = p\n    print(p.x)\n");
        assert!(r2.is_ok(), "struct 赋值后再用不应报错");
    }

    #[test]
    fn test_builtin_borrows_dont_move() {
        // print/len 是只读内置函数：多次使用同一 move 值不应报错
        let r = full_check(
            "def main():\n    s = \"hello\"\n    print(s)\n    print(s)\n    print(len(s))\n",
        );
        assert!(r.is_ok(), "只读内置函数不应移动实参");
        // 列表同理
        let r2 = full_check(
            "def main():\n    xs = [1, 2, 3]\n    print(len(xs))\n    print(len(xs))\n",
        );
        assert!(r2.is_ok(), "len 不应移动列表");
    }

    #[test]
    fn test_user_call_borrows() {
        // 0.1.8：用户函数实参借用，调用后仍可继续使用（与 hic 一致）
        let r = full_check(
            "def take(x: [int]):\n    print(len(x))\n\ndef main():\n    xs = [1, 2, 3]\n    take(xs)\n    print(len(xs))\n",
        );
        assert!(r.is_ok(), "用户函数借用实参，调用后不应报移动错误");
    }

    #[test]
    fn test_k5_return_param_in_branch() {
        // K5：then 分支 return 形参后，后续代码不汇合该路径，b 仍然有效
        let r = full_check(
            "def f(b: str, flag: bool) -> str:\n    if flag == true:\n        return b\n    byte_put(b, 0, 66)\n    return b\n\ndef main():\n    s = alloc_bytes(4)\n    print(f(s, false))\n",
        );
        assert!(r.is_ok(), "分支内 return 形参不应让另一分支之后的代码误报已移动");
    }

    #[test]
    fn test_k5_both_branches_return() {
        // 两条分支都 return：后续不可达，不应报错，且 if 本身终止
        let r = full_check(
            "def f(b: str, flag: bool) -> str:\n    if flag == true:\n        return b\n    else:\n        return b\n\ndef main():\n    s = alloc_bytes(4)\n    print(f(s, false))\n",
        );
        assert!(r.is_ok(), "两分支都 return 时不应报重复使用");
    }

    #[test]
    fn test_k5_must_move_still_reported() {
        // 两条分支都 move（非 return），汇合后仍判定失效——不能放过真错误
        let r = full_check(
            "def main():\n    s = \"hello\"\n    if true:\n        t = s\n    else:\n        u = s\n    print(s)\n",
        );
        assert!(r.is_err(), "所有路径都 move 后使用应当报错");
    }

    #[test]
    fn test_k5_one_branch_moves_is_ok() {
        // 只有一条分支 move，另一条未 move：之后使用合法
        let r = full_check(
            "def main():\n    s = \"hello\"\n    if true:\n        t = s\n        print(t)\n    print(s)\n",
        );
        assert!(r.is_ok(), "仅一条路径 move 不应判定失效");
    }

    #[test]
    fn test_k5_loop_body_move_does_not_leak() {
        // 循环可能 0 次执行，体内 move 不外泄到循环之后
        let r = full_check(
            "def main():\n    s = \"hello\"\n    n = 0\n    while n < 3:\n        t = s\n        print(t)\n        n = n + 1\n    print(s)\n",
        );
        assert!(r.is_ok(), "循环体内的 move 不应污染循环之后的状态");
    }

    #[test]
    fn test_k5_unreachable_after_return() {
        // return 之后的死代码不再检查
        let r = full_check("def main() -> int:\n    return 1\n    s = \"x\"\n    print(s)\n");
        assert!(r.is_ok(), "return 之后的语句不可达，不应参与检查");
    }
}
