# Result<T, E> 与 `?` 错误传播（0.2 #10）

> 版本 **0.1.15**（复核；特性引入 0.1.12） · 0.2 第三步（#10 / compiler1.5） · 双端实现：Rust `hi`（`resultpass.rs`）与 `hic` 本体（`rp_*`）
> 自动校验：`python3 tests/verify_result_0.1.8.py`（7/7）、`python3 run_all.py`（17/17）。

## 1. 语法与语义

### 1.1 类型

`Result<T, E>` 是内建泛型结果类型，可用于函数返回类型、局部变量标注（`r: Result<int, str> = ...`）。
当前第一版支持载荷与错误类型：

| 位置 | 支持类型 | 解包接口 |
|---|---|---|
| `T`（成功载荷） | `int` / `float` / `bool` / `str` | `unwrap_int` / `unwrap_float` / `unwrap_bool` / `unwrap_str` |
| `E`（错误载荷） | `int` / `bool` / `str` | `unwrap_err_int` / `unwrap_err_str` |

- 运行时用堆上 `HiResult` 句柄表示（源码层类型整体降级为 `int`），句柄按值可复制，不会自动释放；
  需要回收时调用 `free_result(r)`（返回 `0`）。**不要解包后再访问已释放句柄**。
- `ok(x)` / `err(x)` 按实参类型自动选择对应构造器（`int` / `float` / `bool` / `str`），无需显式泛型标注。
  `float` 载荷经 `fbits`/`fval` 位模式传递，错误载荷的 `float` 退化为 `int` 路径（第一版限制）。
- 查询与解包：

| 函数 | 返回 | 说明 |
|---|---|---|
| `is_ok(r)` / `is_err(r)` | `bool` | 判断成功 / 失败 |
| `unwrap_int(r)` / `unwrap_float(r)` / `unwrap_bool(r)` / `unwrap_str(r)` | 对应类型 | 取成功载荷；失败时返回 0 / 0.0 / false / `""` |
| `unwrap_err_int(r)` / `unwrap_err_str(r)` | `int` / `str` | 取错误载荷；成功时返回 0 / `""` |
| `free_result(r)` | `int` | 释放句柄（含内部字符串副本），返回 `0` |

### 1.2 `?` 错误传播

`?` 必须出现在语句或赋值行的末尾：

```hi
def div(a: int, b: int) -> Result<int, str>:
    if b == 0:
        return err("divide by zero")
    return ok(a / b)

def compute(a: int, b: int) -> Result<int, str>:
    q: int = div(a, b)?          # 赋值 + 类型标注
    return ok(q + 1)

def notify(a: int, b: int) -> Result<int, str>:
    div(a, b)?                   # 语句形式
    return ok(a)
```

降级语义与 Rust 一致：

1. 求出 `f(...)` 的句柄存入临时变量；
2. 若 `is_err(tmp)`，立刻 `return tmp`（错误句柄原样上抛，保留错误载荷）；
3. 否则按左侧标注（或调用返回类型推断出的载荷类型）调用 `unwrap_<T>(tmp)` 并赋给左侧变量。

**限制**：`?` 只能在行尾，不支持表达式中间的 `a + f()?`；`?` 所在函数必须返回 `Result<...>` 的同一句柄类型。

### 1.3 最小示例

```hi
def half(x: int) -> Result<float, str>:
    if x < 0:
        return err("neg")
    return ok(x / 2.0)

def use_float(x: int) -> Result<float, str>:
    v: float = half(x)?
    return ok(v + 0.5)

def main():
    r = half(9)
    print(is_ok(r), unwrap_float(r))   # True 4.5
    print(unwrap_err_str(half(-3)))    # neg
    print(unwrap_float(use_float(5)))  # 3
```

## 2. 运行时（两端共用）

`runtime/hi_rt.c` 定义：

```c
typedef struct HiResult {
    int64_t is_ok;
    int64_t ok_kind;    /* 0=int 1=float bits 2=str */
    int64_t ok_ival;
    char   *ok_sval;
    int64_t err_kind;   /* 0=int 1=str */
    int64_t err_ival;
    char   *err_sval;
} HiResult;
```

新增 16 个 `hi_res_*` 函数：`ok_int/ok_fb/ok_bool/ok_str`、`err_int/err_bool/err_str`、
`is_ok/is_err`、`val_int/val_fb/val_bool/val_str`、`get_err_int/get_err_str`、`free`。
字符串载荷在构造时复制（`strdup` 语义），`free_result` 同时释放句柄与内部副本。
经 `python3 runtime/gen_rt.py` 生成 `stdlib/native_rt.ll`（16 个 `define @hi_res_*`），
`hi`（`native_rt.rs`）与 `hic`（`rt_append_ir`）均按需追加并剥离主模块重复 `declare`。

## 3. 双端实现

### 3.1 Rust `hi`

- 新增 `compiler/hi-rust/src/resultpass.rs`，在 `loader` 中位于 `expand_match` 之后、`expand_enum` 之前；
  `needs_pass` 仅在实际出现 `Result<`、行尾 `?`、或调用形态的 `ok(`/`err(`/`is_ok(`/`is_err(`/`unwrap_*(`/`free_result(` 时触发
  （扫描跳过字符串与 `#` 注释，自举本体不触发）。
- 先整体重写 `Result<…>` 类型为 `int`（支持嵌套尖括号），再按行收集函数签名、`def` 行重置局部变量表与载荷推断；
  对 `?` 行拆分赋值并生成临时变量 + `if is_err(tmp): return tmp` + `unwrap_<T>`；
  对构造器按表达式推断改写为 `__hi_rt_res_*`；文件首注入 prelude（`extern` + 包装 `def`）。
- typeck/codegen 新增 `fbits(float) -> int`、`fval(int) -> float`（`build_bit_cast` 位转换）供 float 载荷打包。
- **顺带修复**：`codegen` 的 steals 分析原先以函数为粒度，只要任一形参被返回就清零调用点全部实参槽，
  导致列表实参在含早返回/分支/循环的函数调用后被清空；现改为按形参下标记录（`HashMap<String, Vec<usize>>`），
  且仅对需要 drop 的形参生效，调用点只过继被返回的那个实参。

### 3.2 `hic` 源码级 pass

- 本体新增约 1,300 行 `rp_*` 函数，入口 `rp_run` 位于 `use` 展开之后、`rt_need_rt` 之前，与 `resultpass.rs` 同构：
  `rp_needs` 门控 → `rp_collect` 收集函数签名/载荷 → `rp_seed_params` 初始化变量表 →
  逐行处理 `def`/`?`/构造器与类型重写 → 顶部拼 `rp_prelude`（上述 16 个 `extern` 与 `is_ok`/`unwra*` 等包装 `def`）。
- `?` 展开使用 `if is_err(tmp): return tmp`（避免 `hic` 现有 `if not <call>(...)` 条件求值缺陷）。
- `hic` 的 `typecheck` E4 放行 `return __hi_rt_res_*("…")` 这类携带字符串参数但返回 `int` 句柄的运行时调用。
- `hic` 本体行数增至 16,712 行，超过 `expand_generics` 等行表固定容量 16384，已统一扩到 32768。
- 启动器 `staticcheck.rs` 放行 `ok/err/is_ok/is_err/unwrap_*/free_result`（`BUILTINS`）与 `Result`（`KEYWORDS`）。

## 4. 自举与验证

| 项 | 结果 |
|---|---|
| 本体规模 | 16,712 行 / 244 `def`（825,114 B，md5 `1bbb19886494d4c5efbd2584c661e3aa`） |
| 固定点 | A→B→C→D，**B == C == D**，IR 4,723,993 B，md5 `0e5ca91dcf3a2cdc0caf0fa259803fd6` |
| A / B,C 产物 | 807,824 B / 812,072 B；部署本体 md5 `736a0f66d5ef8b436d74c55f3f44d598` |
| Result 专项 | `python3 tests/verify_result_0.1.8.py` **7/7** 双端逐字一致 |
| 示例 | `examples/result_demo.hi`；**31/31** 双端逐字一致 |
| 全量回归 | `python3 run_all.py` **17/17** |

## 5. 限制（第一版）

1. 仅支持 `Result<T, E>` 作为**返回类型/变量标注**，不支持把 `Result` 嵌套进 `Result`、列表、struct 字段。
2. `?` 必须在行尾；不支持表达式中间传播、不支持 `?` 自动做类型转换。
3. 错误载荷仅 `int`/`str`/`bool`；`float` 错误值退化为 `int` 路径。
4. 句柄不参与作用域自动释放，需要手动 `free_result`；未解包的失败 `unwrap_*` 返回零值而非中止程序。
5. 用户自定义的 `is_ok`/`unwrap_*` 等名称会与自动注入的 prelude 冲突（保留名）。
