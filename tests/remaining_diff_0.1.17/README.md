# 0.1.17 剩余 15 项双端差分（交接清单 · 已于 0.1.18 全部收敛）

> **0.1.18 状态**：下列 15 例连同 `range` 2/3 参边界已全部双端一致，`python3 tests/remaining_diff_0.1.17/run_check.py` 输出 **15/15 一致**（退出码 0）。
> 本目录保留作历史最小复现档案；正式回归护栏已转正为 `tests/verify_regress_0.1.18.py`（20 项断言），作为 `run_all.py` 第 21 组（`regress018`）自动执行。
> 下文的 `0/15` 与根因描述均为 0.1.17 交接时点的历史记录。

本目录收录 0.1.17 收尾时 `probe2`（91 例）与 `probe3`（53 例）差分探针中**仍未收敛的 15 个用例**，
供后续继续修复。每个子目录下的 `main.hi` 都是**单文件、零标准库依赖**的最小复现。

## 一键检查

在仓库根目录执行：

```bash
python3 tests/remaining_diff_0.1.17/run_check.py
```

- 0.1.17 交接时输出 `0/15 一致`；0.1.18 起输出 **`15/15 一致`**，退出码为 `0`。

## 分类与定位建议（按修复收益排序）

### A. `hic` 二维嵌套数组 `[[T]]` 内层句柄与行初始化（9 例，核心缺陷）

| 用例目录 | 现象（`hi` 正确 / `hic` 异常） |
|---|---|
| `na_idx_direct` | `a[0][1]`：`2` / `0` |
| `na_get_inner_var` | `b = a[0]; len(b), b[1]`：`2, 2` / `0, 0`（`a[0]` 取出的行句柄无效） |
| `na_len_inner` | `len(a[0])`：首行 `0`、次行 `3`（首行句柄被覆盖或指向错误） |
| `na_set_elem` | `a[1][0] = 9`：写不进去（读回 `1`） |
| `na_set_row` | `a[0] = [7,8,9]`：整行替换后 `a[0][2]` 读到 `0` |
| `nested_list_int_ops` | `[[int]]` 长度/读写/整行替换综合异常 |
| `nested_list_str_ops` | `[["ab","cd"],["ef"]]`：`hic` 打印 `0\n1\n`（把内层句柄当字符串打印） |
| `na_func_return` | `def mk() -> [[int]]:`：`hic` 生成的 IR 报 `ret i64` 与函数返回类型 `void` 不匹配（`[[int]]` 函数返回类型被标成 void） |
| `na_list_new_rows` | `a: [[int]] = list_new(2)` 后 `a[0] = r`：`2 5` / `2 4`（行句柄或下标偏移错位） |

**定位入口**：`compiler/hic/hic_llvm_v1.9.30_修复版.hi` 中
`expand_nested_arrays`（约 13,065 行起，`__naN` 临时行变量生成）、`expand_arrays`（约 1,706 行起，列表字面量展开与变量槽位绑定）、
以及函数返回类型推导（`-> [[int]]` 被解析成 void）。注意 `expand_nested_arrays` 在 `expand_struct` 之后、`expand_arrays` 之前执行，
重点排查 `a[0]` 作为左值/右值/实参时的降级路径与二维句柄槽位冲突。

### B. 块级作用域规范不一致（3 例，需先定语言规范再改一端）

| 用例目录 | 现象 |
|---|---|
| `loop_assign_var_outer` | `for` / `if` 分支内首次赋值 `y`，块外 `print(y)`：`hi` 编译报错「未定义的变量或函数 'y'」，`hic` 输出 `1` |
| `empty_if_body_assign_noop` | `if false: x = 1 else: x = 2` 后 `print(x)`：`hi` 报错，`hic` 输出 `2` |
| `struct_direct_ctor_list_mut` | 构造函数实参引用了上方分支里才赋值的变量：`hi` 编译期拒绝，`hic` 编译通过 |

**建议**：语言规范层面明确「`if`/`for`/`while` 是否引入新作用域」写入 `docs/技术文档/语言规格说明.md`。
若采用 Python 式函数作用域，则放宽 `hi`（`compiler/hi-rust/src/typeck/` 与 `borrowck/` 的块级符号表合并）；
若采用块级作用域，则收紧 `hic` 的 `typecheck`。在规范明确前不建议盲目改任何一端。

### C. 结构体列表字段的拷贝语义（1 例，需定规范）

| 用例目录 | 现象 |
|---|---|
| `struct_K10_field_list` | `d = D(xs)` 后修改 `xs[0] = "z"`：`hi` 打印 `a b`（字段存的是深拷贝快照），`hic` 打印 `z b`（字段共享列表句柄） |

**定位入口**：`hi` 侧 struct 构造/字段拷贝在 `compiler/hi-rust/src/codegen/mod.rs`；`hic` 侧 `expand_struct` 把 `ks: [str]` 展平成标量/数组字段槽。
同样建议先在 `语言规格说明.md` 明确「列表赋值给结构体字段是深拷贝还是引用共享」。

### D. 字符串字面量可写性与 `byte_put`（1 例，`hi` 崩溃）

| 用例目录 | 现象 |
|---|---|
| `clo_mutate_str_capture` | 对 `"abc"` 字面量绑定变量执行 `byte_put(s, 0, 90)`：`hi` SIGSEGV（rc=-11，写入只读段），`hic` 输出 `3\nabc\n` |

**规避**：不要对字符串字面量直接 `byte_put`；先 `s = concat(s, "")`（或 `s = s + " "` 再截断，或用 `strbuf`）获得可写缓冲，且字符串字面量修改本身非语言承诺行为。

### E. 越界检查阶段差异（1 例，语义均拒绝，可降级为「允许差异」）

| 用例目录 | 现象 |
|---|---|
| `list_neg_index_read` | 同一程序含 `xs[-1]` 与 `xs[99]`：`hi` 运行期报 `[Hi 运行时错误] 列表下标越界`（rc=1）；`hic` 编译期 `E13` 拒绝常量 `xs[99]` |

两端都阻止了越界访问，只是检查时机不同。若要逐字对齐，需统一负下标语义（是否支持 `xs[-1]` 倒数索引）以及常量下标是否提前到编译期报错。
