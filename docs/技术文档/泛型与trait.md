# Hi 语言泛型与 trait

> 泛型（单态化）**已实现**，`hi` 与 `hic` 双端一致、不破坏自举固定点。
> trait 未引入语法糖，以「约定函数名 + 函数指针表」作为等价能力。

## 一、结论

| 能力 | 状态 | 说明 |
|---|---|---|
| 单态化泛型函数 | ✅ 已实现 | `def id<T>(x: T)` + `id::<int>(5)`；0.1.3 起支持 `id(5)` 实参推断 |
| 泛型 struct | ❌ 不支持 | 容器用内建 `[T]`（`int` / `str` / `float` 三种元素类型） |
| trait 语法糖（`trait` / `impl`） | ❌ 不引入 | 用手动 vtable（函数指针表）达到同等效果 |
| 回调多态 / 一等函数 | ✅ 已实现（0.2 #9） | `fn(A, B) -> R` 函数值与 lambda 闭包，见 [闭包与一等函数](闭包与一等函数.md) |

## 二、泛型语法与语义

```hi
def id<T>(x: T) -> T:
    return x

def pair<T, U>(a: T, b: U) -> T:
    return a

def main():
    print(id::<int>(42))             # -> id__int(42)
    print(id::<str>("hi"))           # -> id__str("hi")
    print(pair::<int, str>(7, "x"))  # -> pair__int__str(7, "x")
    print(id(3.5))                   # 实参推断 -> id__float(3.5)
```

规则：

- 类型参数只能紧跟函数名：`def name<T, U>(...)`，逗号分隔。
- 实例化用双冒号：`name::<int, str>(...)`——**不用** `name<int>(...)`，从语法上消除与比较 `<` 的歧义。
- 单态化命名：函数名 + `__` + 实参类型名（`pair__int__str`），同一实例只生成一份。
- 函数签名与函数体中的类型参数按**标识符边界**替换为实参类型。
- 支持递归实例化与多实例化；对不含泛型的源码，pass 逐字恒等返回。

### 实参类型推断（0.1.3）

```hi
print(id(42))        # id__int
print(id("hi"))      # id__str
print(id(3.5))       # id__float
```

推断按「形参 + 字面量赋值」建立变量类型环境，类型唯一确定时才改写；否则保留原样，
由显式 `::<T>` 补足。同名变量类型冲突时放弃推断（宁可不推，也不猜错）。

## 三、实现位置

| 编译器 | 文件 | 函数 | 调用点 |
|---|---|---|---|
| `hi`（Rust） | `compiler/hi-rust/src/generics.rs` | `expand_generics` | `loader.rs` 展开模块之后、parse 之前 |
| `hi`（Rust） | `compiler/hi-rust/src/infer.rs` | `infer_generics` | 同上，先推断再单态化 |
| `hic`（本体） | `hic_llvm_v1.9.30_修复版.hi` | `expand_generics` / `infer_generics_v016` | `main()` 读源码后的**第一个** pass |

> `hic` 端必须在最前面：否则 `expand_nested_calls` 会把 `<int, str>` 当成嵌套调用拆散。

## 四、等价能力对照

| 需求 | 当前写法 | 状态 |
|---|---|---|
| 泛型函数 | `def id<T>` + `id::<int>` / `id(x)` | ✅ 双端 |
| 通用容器 | 内建 `[int]` / `[str]` / `[float]` | ✅ |
| 回调多态 | `fn(A, B) -> R` 函数值 + lambda 闭包（可传参/返回/存字段） | ✅ 双端 |
| 代数类型 | `enum Color:` + `Color.RED`（编译为整数） | ✅ 双端 |
| 分支分派 | `match` / `if x == Color.RED:` | ✅ 双端 |
| trait 接口 | 约定函数名 + 编译期 `if` 分派；或经 C 侧 vtable | ✅ 可行 |

**Hi 自 0.2 第二步（#9）起有一等函数值**：`fn(int) -> int` 可作为变量、形参、返回与 `struct` 字段类型，
命名函数可直接转值，lambda 支持按值快照捕获（`f: fn(int) -> int = add`、`g = fn(x: int) -> int: x + 1`）。
它让「以函数作为策略/回调」可以直接在 Hi 里写，但**不做 trait 的静态分派语法糖**；
「trait 等价能力」仍主要落在两处：

1. **编译期分派**——按类型枚举分支调用不同函数（零开销，最常用）：

```hi
def area(shape: int, w: int, h: int) -> int:
    if shape == 0:          # 0 = 矩形
        return w * h
    if shape == 1:          # 1 = 三角形
        return w * h / 2
    return 0
```

2. **C 侧 vtable**——结构体里放函数指针，由 C 代码按字段分派，Hi 侧只声明 `extern` 调用。

## 五、为什么用源码级 pass

- 传统做法要改 parser（AST 加类型参数）、typeck（单态化）、codegen（按实例生成）三端，
  且 `name<T>` 与比较 `<` 存在语法歧义。
- Hi 把泛型做成**最先执行的独立源码 pass**：进入 parser 前就降解为普通函数，
  parser / typeck / codegen 完全不改。
- 该 pass 对本体自身源码（不含 `def name<T>` 与 `name::<...>`）逐字恒等，
  因此新增 pass 不改变自举产物的 IR，固定点 B == C == D 不受影响。

## 六、已知限制

| 限制 | 说明 |
|---|---|
| 注释也会被扫描 | 源码 pass 不做词法分析，注释里写出 `name::<int>` 形式的文本同样会被替换；示例文件里刻意避免这种写法 |
| 只支持函数泛型 | `struct` 不能带类型参数；需要「泛型容器」时用 `[int]` / `[str]` / `[float]` 或结构体数组 |
| 推断能力有限 | 只处理形参与简单字面量赋值；函数返回值、字段等场景需显式 `::<T>` |
| 无 trait 约束 | `T` 不约束能力，实例化只要求类型能通过类型检查 |

## 七、trait 若要做（设计草案，未实现）

- 语法：`trait Eq: def eq(a: Self, b: Self) -> bool`，`impl Eq for int: ...`。
- 编译为函数指针表：每个 `impl` 生成 `eq__int` 等，调用点按静态类型分派。
- 仍在预处理阶段展开为普通函数 + 函数指针，不引入新 IR 类型。

不做的原因：trait 分派依赖静态类型环境，而源码 pass 阶段没有类型信息；
引入 `Self` / `impl` 需要新的类型系统层，风险大于收益。手写函数指针表已能覆盖绝大多数场景。
