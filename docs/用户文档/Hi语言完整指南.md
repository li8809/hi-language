# Hi 语言完整使用指南

> 版本 **0.1.19**（2026-12-26；Linux 0.1.19 ELF 随包，Windows PE64 随包仍为 0.1.18，待 Windows 环境重建）· 静态编译 · Python 风格语法 · C 级原生速度 · 传参借用 + 作用域释放
> 双编译器（Rust `hi` + Hi 自写 `hic`）逐字一致 · **57 模块**标准库 · 纯 Hi 工具链（HiIDE 1.5.0 / hip 2.4.1 / HiStudio 0.1.6）
>
> 读完本文，你就能独立使用 Hi 编写、编译、调试程序。
> 内容涵盖：安装与编译、词法与语法规则、类型系统、所有权与内存、
> 内置函数、标准库函数、模块导入、命令行工具、常见错误与完整示例。
>
> **配套文档**：`docs/用户文档/`（[START_HERE](START_HERE.md)、[标准库函数清单](标准库函数清单.md)）、
> `docs/技术文档/`（[架构与自举链](../技术文档/架构与自举链.md)、[语言规格说明](../技术文档/语言规格说明.md)、
> [所有权与内存模型](../技术文档/所有权与内存模型.md)、[hip 包管理指南](../技术文档/hip包管理指南.md)）。
> 可运行示例在 `examples/`，编译器源码在 `compiler/hi-rust/` 与 `compiler/hic/`，二进制在 `bin/`。
>
> **0.1.17 新增**：标准库 51 → 57 模块（`base32` / `fnmatch` / `fractions` / `calendar` / `difflib` / `primes`）；
> 双端支持 `0b/0o/0x` 与 `_` 数字分隔、`.5` 与科学计数法、单引号字符串、复合位运算 `<<= >>= &= |= ^=`、`str += str`、
> 负数算术右移、`**` 返回 `float`、int→float 自动转换；修复下划线结构体字段、K11 副作用重复、`[str]` `list_new` 初始化等。
> **0.1.19 新增**：`range` 1/2/3 参（含负步长）双端一致；二维嵌套列表 `[[T]]` 常用读写与 `len(a[i])` 双端收敛；
> 块级词法作用域与未定义变量双端一致检查（E15）；结构体列表字段借用实参深拷贝快照（K10 修复）；字符串字面量绑定可写副本与常量下标越界编译期检查。
> 变更全文见仓库根 [`CHANGELOG.md`](../../CHANGELOG.md)。

---

## 目录

1. [快速开始](#1-快速开始)
2. [词法规则](#2-词法规则)
3. [类型系统](#3-类型系统)
4. [语法规则](#4-语法规则)
5. [所有权与内存模型](#5-所有权与内存模型)
6. [内置函数参考](#6-内置函数参考)
7. [标准库参考](#7-标准库参考)
8. [并发编程](#8-并发编程)
9. [模块导入](#9-模块导入)
10. [命令行工具](#10-命令行工具)
11. [常见错误与诊断](#11-常见错误与诊断)
12. [最佳实践](#12-最佳实践)
13. [完整示例程序](#13-完整示例程序)
14. [语言实现状态](#14-语言实现状态)

---

## 1. 快速开始

### 1.1 什么是 Hi

Hi 是一门静态编译语言，设计目标是三者兼顾：

| 目标 | 体现 |
| --- | --- |
| **好写** | Python 风格缩进语法、类型推断、无样板代码 |
| **快** | 通过 LLVM 直接生成原生机器码，无虚拟机、无解释开销 |
| **简化安全** | 单一所有权 + 作用域自动释放，无需 GC、无需手动 free、无需生命周期标注 |

源文件后缀为 `.hi`。编译器把 `.hi` 编译为原生可执行文件。

### 1.2 安装与构建编译器

Hi 编译器用 Rust 编写，依赖 LLVM 18。**`bin/` 无后缀文件为当前 0.1.19 Linux x86-64 ELF 预编译产物**（`hi_v0.1.19` / `hic_v0.1.19` / `hic_v0.1.19_body` 及当前 IDE/工具）；**Windows `.exe` 随包仍为 0.1.18 PE64**（`hi_v0.1.18.exe`、`hic_v0.1.18.exe`、`hic_v0.1.18_body.exe`、`hip_v2.2.0_hi/hic.exe`、`hiide_v1.5.0_hi/hic.exe`、`histudio_v0.1.6.exe`，待 Windows 环境重建为 0.1.19）。下方重建命令保留用于源码复现或自行构建。

**运行前提**：`hi` / `hic` 编译用户程序时调用 `clang.exe` 链接。Windows 下需：
- LLVM 18 完整包（含 `clang.exe` 与静态库），其 `bin` 目录加入 `PATH`；
- MSVC 链接器 `link.exe` 与 Windows SDK（Visual Studio Build Tools 即可，`clang.exe` 自动调用）；
- 指定标准库位置：在仓库根目录运行可直接用 `stdlib\`，其他目录设 `set HI_STDLIB=<仓库>\stdlib`。

**从源码重建（Windows，工程根目录）**：

```bat
:: 环境变量（按本机实际路径修改）
set PATH=D:\llvm18\bin;D:\rust\cargo\bin;%PATH%
set RUSTUP_HOME=D:\rust\rustup
set CARGO_HOME=D:\rust\cargo
set LLVM_SYS_180_PREFIX=D:\llvm18
set HI_STDLIB=%CD%\stdlib

:: 1) 生产编译器 hi 与 hic 启动器
cd compiler\hi-rust && cargo build --release && cd ..\..
cd compiler\hic-launcher && cargo build --release && cd ..\..
copy /Y compiler\hi-rust\target\release\hi.exe     bin\hi_v0.1.19.exe
copy /Y compiler\hic-launcher\target\release\hic.exe bin\hic_v0.1.19.exe
copy /Y runtime\win32_compat.c runtime\win32_curl.c runtime\hi_shim.c bin\

:: 2) hic 自举本体（Hi 编写）
bin\hi_v0.1.19.exe build compiler\hic\hic_llvm_v1.9.30_修复版.hi -o bin\hic_v0.1.19_body.exe
```

Linux/macOS 从源码重建：

```bash
# 依赖：Rust (rustup)、LLVM 18 + clang
sudo apt install llvm-18-dev libpolly-18-dev clang
export HI_STDLIB=$PWD/stdlib
cd compiler/hi-rust && cargo build --release && cd ../..
cd compiler/hic-launcher && cargo build --release && cd ../..
cp compiler/hi-rust/target/release/hi        bin/hi_v0.1.19
cp compiler/hic-launcher/target/release/hic  bin/hic_v0.1.19
HI_STDLIB=$PWD/stdlib bin/hi_v0.1.19 build compiler/hic/hic_llvm_v1.9.30_修复版.hi -o bin/hic_v0.1.19_body
# 仓库 bin/ 已随包提供 0.1.19 Linux 预编译 ELF；以上为从源码重建步骤
```

国内用户可配置 crates.io 镜像（如中科大源）加速依赖下载：
```toml
# ~/.cargo/config.toml
[source.crates-io]
replace-with = 'ustc'
[source.ustc]
registry = "sparse+https://mirrors.ustc.edu.cn/crates.io-index/"
```

> 完整 Windows 构建环境、产物清单、兼容层与已知限制见仓库根 [`Windows适配说明.md`](../../Windows适配说明.md)。

### 1.3 第一个程序

创建 `hello.hi`：

```
def main():
    print("Hello, Hi!")
```

编译并运行（Windows 下 `hi` 即 `bin\hi_v0.1.18.exe`，重建后为 `hi_v0.1.19.exe`；在仓库根目录运行，或用 `HI_STDLIB` 指定标准库）：

```bat
bin\hi_v0.1.18.exe build hello.hi -o hello.exe   :: 生成可执行文件 hello.exe
hello.exe                                        :: 输出：Hello, Hi!

bin\hi_v0.1.18.exe run hello.hi                  :: 一步：编译并运行
```

Linux/macOS 用法相同（`hi build hello.hi`、`./hello`、`hi run hello.hi`），产物无 `.exe` 后缀。

程序从 `main` 函数开始执行。编译器会把用户的 `main` 包装为 C 运行时可调用的入口。

### 1.4 标准工作流

日常写 Hi 代码就是下面五步，没有工程脚手架、没有 `init` 命令：

| 步骤 | 命令 | 说明 |
| --- | --- | --- |
| 1. 写 | 新建 `main.hi` | 后缀必须 `.hi`；入口是 `def main():` |
| 2. 查 | `hi check main.hi` | 只走前端（词法/语法/类型/所有权），不生成机器码，最快 |
| 3. 跑 | `hi run main.hi` | 编译到临时目录并立即执行，迭代期用这个 |
| 4. 编译 | `hi build main.hi -o app` | 产出原生可执行文件，之后**不需要编译器** |
| 5. 分发 | 拷贝 `app` | 单个 ELF/PE 文件，目标机无需 Hi 运行时 |

一次完整的真实过程：

```bash
$ hi check main.hi
[hi] 检查通过：main.hi

$ hi run main.hi
hi........1,234,567
electron..1,234,567

$ hi build main.hi -o app
[hi] 编译成功 → app

$ ./app                      # 26 KB 的独立可执行文件
hi........1,234,567
```

想看中间产物就换 `hi ir`：

```bash
hi ir main.hi > main.ll      # 打印 LLVM IR
clang main.ll -o app -lm      # Linux/macOS 自己接 clang
```

Windows 下手接 `clang` 需附带兼容层与系统库（编译器会自动附带，通常不必手接）：
`clang main.ll win32_compat.c win32_curl.c hi_shim.c -o app.exe -lws2_32 -lwinhttp -ladvapi32 -luser32`。

**用到标准库时**（`use "string"` 等），编译器按以下顺序找模块文件：

1. 源文件所在目录（放同目录的 `.hi` 就是本地模块）
2. 编译器可执行文件旁的 `stdlib/`
3. 当前工作目录的 `stdlib/`、当前工作目录本身
4. `HI_STDLIB` 环境变量（`:` 分隔多个目录，Windows 用 `;`）

所以从仓库根目录直接跑 `hi run x.hi` 时，第 3 条会命中 `./stdlib`，不用设环境变量；
换成已安装的编译器或桌面宿主时，注入 `HI_STDLIB=<stdlib 路径>` 即可。

**双后端对照**（排查编译器差异）：

```bat
bin\hic_v0.1.18.exe run main.hi    :: Hi 自举编译器，输出应与 hi 逐字一致
```

Linux/macOS：`./bin/hic_v0.1.19 run main.hi`。

### 1.5 一个更完整的例子

```
def fib(n: int) -> int:
    if n < 2:
        return n
    return fib(n - 1) + fib(n - 2)

def main():
    print(fib(30))             # 输出 832040，原生速度
```

### 1.6 Windows 平台说明（0.1.14 原生适配，0.1.19 MSVC 源码重建）

- **目标平台**：`x86_64-pc-windows-msvc`（MSVC ABI），产物为 PE64 可执行文件；链接需要 LLVM 18 的 `clang.exe` 与 MSVC 链接器 `link.exe`（VS Build Tools / Windows SDK，`clang.exe` 自动调用），系统库 `-lws2_32 -lwinhttp -ladvapi32 -luser32` 由编译器自动附带。
- **兼容层（编译器自动附带，无需用户操作）**：`runtime/win32_compat.c` 提供 pthread、`usleep`、POSIX socket（`accept` 超时用 `select` 实现）、`signal` → 控制台事件、`/tmp` → `C:\tmp`、`open` 标志翻译、宽字符文件 API（UTF-8 与 ANSI/GBK 双编码）；`runtime/win32_curl.c` 用 WinHTTP 实现 `net_get`/`net_post`；`runtime/hi_shim.c` 提供 `env` / `dir` / `io` / `toml` / `hip` / `HiIDE` 需要的目录、进程、zip、sha256 能力，标准库与工具不再依赖 `sh`。
- **中文路径**：源码字面量（UTF-8）与命令行 `argv` 传参（中文系统为 GBK）都能正确打开文件；`/tmp/...` 自动映射到 `C:\tmp\...`（`HI_WIN_TMP` 可覆盖）。
- **优雅退出**：`http_server_stop()` 或控制台 `Ctrl+C` / `CTRL_BREAK_EVENT` 触发（`TerminateProcess` 不会投递 `SIGTERM`）。
- **交叉编译**：在 Windows 宿主上 `build --target aarch64-linux-android --emit-obj` 可产出 ELF / Mach-O 目标文件；完整链接仍需 NDK / Xcode SDK。
- **预编译产物**（`bin/`，当前 0.1.19）：Linux 无后缀含 **0.1.19**（`hi_v0.1.19`、`hic_v0.1.19`、`hic_v0.1.19_body`）与当前独立工具/IDE（`hip_v2.4.1_hi/hic`、`hiide_v1.5.0_hi/hic`、`histudio_v0.1.6`）；Windows `.exe` 随包为 **0.1.18 PE64**（`hi_v0.1.18.exe`、`hic_v0.1.18.exe`、`hic_v0.1.18_body.exe`、`hip_v2.2.0_hi/hic.exe`、`hiide_v1.5.0_hi/hic.exe`、`histudio_v0.1.6.exe`，待 Windows 环境重建为 0.1.19）；如需自行重建见本节命令与 `Windows适配说明.md` §1。
- 完整构建环境、产物清单与限制见 [`Windows适配说明.md`](../../Windows适配说明.md)。

---

## 2. 词法规则

### 2.1 缩进与作用域

Hi 用**空格缩进**表示代码块（Tab 视作 4 个空格），不使用大括号。

```
def main():
    x = 1
    if x > 0:
        print(x)               # 缩进层级 = 作用域层级
```

规则：
- 同一块的语句必须缩进一致；缩进不一致会编译报错。
- 空行和注释行不产生缩进，可以任意缩进。
- 括号 `(...)`、`[...]`、`{...}` 内的换行是续行，不结束语句。

### 2.2 注释

`#` 到行尾为注释：

```
# 这是整行注释
x = 1    # 这是行尾注释
```

### 2.3 字面量

| 类别 | 示例 | 说明 |
| --- | --- | --- |
| 整数 | `42`、`-7`、`0`、`0x3C`/`0X3C`、`0b1010`/`0B1010`、`0o17`/`0O17`、`1_000_000` | 64 位有符号（i64）；0.1.17 起十六/二/八进制、大小写前缀与 `_` 分隔符双端一致支持 |
| 浮点 | `3.14`、`0.5`、`.5`、`-2.0`、`1.5e3` | 64 位双精度（f64）；0.1.17 起 `.5` 前导小数点与科学计数法双端一致支持 |
| 字符串 | `"hello"`、`'hi'` | 支持转义 `\n \t \r \\ \" \' \0`；0.1.17 起单引号字符串双端等价 |
| 布尔 | `true`、`false`（兼容 `True`/`False`） | 标准写法为小写，打印为 `True`/`False` |

### 2.4 关键字

```
def  if  else  while  for  in  return  struct
true  false  and  or  not  use
async  spawn  join  parallel
```

### 2.5 运算符（按优先级从低到高）

| 优先级 | 运算符 | 结合性 | 说明 |
| --- | --- | --- | --- |
| 1 | `or` | 左 | 逻辑或 |
| 2 | `and` | 左 | 逻辑与 |
| 3 | `\|` | 左 | 按位或 |
| 4 | `^` | 左 | 按位异或 |
| 5 | `&` | 左 | 按位与 |
| 6 | `== != < <= > >=` | 左 | 比较 |
| 7 | `<< >>` | 左 | 左移 / 算术右移 |
| 8 | `+ -` | 左 | 加减 |
| 9 | `* / %` | 左 | 乘除取模 |
| 10 | 一元 `-` `not` `~` | 右 | 负号 / 逻辑非 / 按位取反 |

> 注意：与 C 一致，比较运算优先级高于位运算。因此 `a & b == c` 解析为 `a & (b == c)`；
> 若要先做位与，需写 `(a & b) == c`。

赋值运算符：`= += -= *= /= %=`，以及 0.1.17 起双端支持的复合位运算/移位 `<<= >>= &= |= ^=`（限 `int` 操作数）和 `str += str` 字符串拼接。

> 逻辑运算 `and`/`or` 为**真短路**求值（左侧已决定结果时不再计算右侧），`x != 0 and 100 / x > 1` 不会除零。幂运算 `**` 双端返回 `float`（如 `2 ** 0.5` ≈ `1.41421`）。
> 0.1.17 起，切片 `a[1:3]`、Python 三元 `x if c else y`、字符串下标 `s[i]` 在双端均**编译报错**；字符串按字节读取请用 `byte(s, i)`。

---

## 3. 类型系统

### 3.1 基础类型

| 类型 | 关键字 | 底层表示 |
| --- | --- | --- |
| 整数 | `int` | i64 |
| 浮点 | `float` | f64 |
| 布尔 | `bool` | i1 |
| 字符串 | `str` | C 风格 NUL 结尾字节串 |

### 3.2 复合类型

| 类型 | 语法 | 示例 |
| --- | --- | --- |
| 固定数组 | `[T; N]` | `[int; 3]` |
| 动态列表 | `[T]` | `[int]`、`[Point]` |
| 结构体 | 自定义名 | `Point` |
| 函数类型 | `(A, B) -> R` | `(int, int) -> int` |

### 3.3 类型推断

变量初始化时可省略类型，编译器推断：

```
x = 42             # 推断为 int
y = 3.14           # 推断为 float
flag = true        # 推断为 bool
nums = [1, 2, 3]   # 推断为 [int]
```

也可显式标注（在变量名后加 `: 类型`）：

```
y: float = 3
xs: [int] = list_new(10)
p: Point = Point(1, 2)
```

**数值隐式提升**：`int` 可自动提升为 `float`（赋值、参数、算术混合运算、返回值处都会自动插入转换）：

```
x: float = 3       # int 字面量 3 提升为 3.0
print(1 + 2.5)     # 输出 3.5
```

### 3.4 类型兼容规则

- 相同类型可直接赋值。
- `int` → `float` 允许；`float` → `int` 不允许（需显式 `i32()`）。
- 其余不同类型不能直接赋值，编译期报错。
- 比较运算两侧需同类型或都是数值类型。
- 位运算要求两侧都是 `int`。

---

## 4. 语法规则

### 4.1 函数

```
def add(a: int, b: int) -> int:
    return a + b
```

- 参数用 `名字: 类型` 声明；返回类型写在 `->` 后。
- 参数类型省略时按 `int` 处理；返回类型省略时按函数体推断（递归函数建议显式标注）。
- 支持递归与同文件前向调用。
- 无返回值的函数可省略 `-> 类型`（等价于 `void`）。

```
def greet(name: str):
    print(name)
```

### 4.2 变量与赋值

```
x = 42             # 声明（首次出现）
x = 43             # 重新赋值（同一作用域内同名视为赋值）
x += 1             # 复合赋值 → 44
y: float = 1.5     # 带标注声明
y = 2              # 0.1.17 起 int 赋给 float 变量自动转换为 2.0
```

下标与字段也可赋值：

```
a[0] = 99
p.x = 5
```

### 4.3 控制流

**if / else**：

```
if score >= 60:
    print("pass")
else:
    print("fail")
```

**while**：

```
i = 0
while i < 10:
    print(i)
    i += 1
```

**for**（遍历数组或列表）：

```
nums = [1, 2, 3]
for n in nums:
    print(n)

for i in range(10):            # 0..9（双端支持 range(n)）
    print(i)
for i in range(2, 6):          # 2,3,4,5（0.1.19 起双端支持 2 参）
    print(i)
for i in range(10, 0, -2):     # 10,8,6,4,2（0.1.19 起双端支持 3 参与负步长）
    print(i)
# range 参数个数须为 1~3 个：range() 或 4 个参数会在双端编译报错
```

条件必须是 `bool`（`int` 会自动按非零为真转换）。

### 4.4 结构体

```
struct Point:
    x: int
    y: int

def main():
    p = Point(1, 2)        # 位置参数构造，顺序同字段定义
    print(p.x + p.y)       # 字段访问
    p.x = 10               # 字段赋值
```

- 结构体可按值作为函数参数与返回值。
- 构造也可写成 `Point(x=1, y=2)` 形式——当前版本仅支持位置参数。

### 4.5 数组与列表

```
a: [int; 3] = [10, 20, 30]  # 固定数组，长度编译期固定
print(a[0])

xs = [1, 2, 3, 4, 5]        # 动态列表，推断为 [int]
xs[0] = 100
print(len(xs))

# 动态构造列表（元素类型由标注决定）
buf: [int] = list_new(10)   # 长度 10，元素初始化为 0
buf[0] = 7
```

- 下标从 0 开始；`hi` 越界访问在运行期报 `[Hi 运行时错误] 列表下标越界` 并退出，`hic` 对常量越界在编译期报 E13、非常量越界由运行时守卫处理。
- `list_new(n)` 对 `[int]`/`[float]` 清零；0.1.17 起 `[str]` 初始化为空串（`""`），`[bool]` 列表打印元素为 `True`/`False`。
- **二维嵌套数组**：`[[T]]` 的行取值、`len(a[i])`、`a[i][j]` 读写与常见函数返回在 0.1.19 已双端对齐（原 9 个差分用例全部收敛）。建议直接使用单下标 `len(a[i])` 与标准 `a[i][j]` 读写写法；复杂多维场景也可用一维数组加行偏移 `r * cols + c` 表示矩阵。
- 固定数组 `[T; N]` 长度是类型的一部分；列表 `[T]` 长度运行时可变语义（通过 `list_new` 预分配）。
- 数组名可以数字结尾（`xs0` / `arr1` 均可正常下标读写；0.1.5 修复了此前末字符必须是字母的识别缺陷）。

**float 数组（0.1.5 新增，hi / hic 双端一致）**

```
fs: [float] = [1.5, 2.5, 3.5]   # float 数组字面量
print(fs[1])                     # 输出 2.5
s = 0.0
for i in range(len(fs)):         # 用 for-range + 下标聚合
    s = s + fs[i]
print(s)
```

- hic 本体内部用 `fbits`（double→i64 位模式）/ `fval`（i64 位→double）在整数槽里 bitcast 存取 float；对使用者透明。
- 已知边界：`for x in xs:` 直接迭代 float 数组、函数内新建 float 数组并写入"含数组元素的复合表达式"尚未覆盖，请用 `for i in range(len(fs))` + `fs[i]` 写法。
- 标准库 `floatlist.hi` 提供 `flt_sum` / `flt_mean` / `flt_max` / `flt_min` / `flt_dot` / `flt_index_of` / `flt_sum_squares`，详见 [`标准库函数清单.md`](标准库函数清单.md)。

### 4.6 模块导入

```
use "math"          # 导入 stdlib/math.hi
use "list"          # 导入 stdlib/list.hi
use "lib/util"      # 相对当前源文件目录的 lib/util.hi
```

详见[第 8 节](#8-模块导入)。

---

### 4.7 Result<T, E> 与 `?` 错误传播（0.2 #10）

```hi
def div(a: int, b: int) -> Result<int, str>:
    if b == 0:
        return err("divide by zero")
    return ok(a / b)

def compute(a: int, b: int) -> Result<int, str>:
    q: int = div(a, b)?          # 失败则立刻 return 错误句柄
    return ok(q + 1)

def main():
    r = div(10, 0)
    print(is_err(r), unwrap_err_str(r))    # True divide by zero
    print(unwrap_int(compute(20, 4)))      # 6
    print(unwrap_err_str(compute(20, 0)))  # divide by zero
```

- `Result<T, E>` 用于返回类型/变量标注：`T` 支持 `int`/`float`/`bool`/`str`，`E` 支持 `int`/`str`/`bool`；
- `ok(x)` / `err(x)` 自动推断载荷类型；查询用 `is_ok` / `is_err`；
- 解包用 `unwrap_int` / `unwrap_float` / `unwrap_bool` / `unwrap_str`，错误用 `unwrap_err_int` / `unwrap_err_str`；
- `?` 必须在行尾，支持 `x = f()?`、`x: T = f()?` 与单独语句 `f()?`；不支持 `a + f()?`；
- 句柄不自动释放，需要回收时调用 `free_result(r)`（之后不要再使用该句柄）；
- `is_ok` / `unwrap_*` / `free_result` 为保留名，不要用作自己的函数名。

详见 [Result与错误传播](../技术文档/Result与错误传播.md)。

## 5. 所有权与内存模型

Hi 的内存模型是**传参借用 + 作用域释放**，三条规则（0.1.8 起）：

1. **局部变量是所有者**：列表、含列表的 struct 由声明它的作用域拥有，离开作用域释放。
2. **传参是借用**：把列表传给函数不会转移所有权，函数返回后实参仍可用。
3. **返回形参时过继**：函数 `return xs`（`xs` 是形参）时，调用点把实参所有权交给返回值。

```
def sum_all(xs: [int]) -> int:
    t = 0
    for v in xs:
        t += v
    return t

def main():
    xs = [2, 4, 6, 8]
    print(sum_all(xs))   # 20
    print(len(xs))       # 4  ← 0.1.8 起不再被消耗（0.1.7 及以前是 0）
    print(xs[0])         # 2
```

### 5.1 Copy、借用与移动

| 类别 | 类型 | 行为 |
| --- | --- | --- |
| **Copy** | `int`、`float`、`bool` | 赋值/传参产生副本，原变量仍可用 |
| **借用（传参）** | `str`、数组、列表、结构体 | 传参不转移所有权，调用后实参仍可用 |
| **移动（仅 str 赋值）** | `str` | `t = s` 之后 `s` 失效（编译期提示笔误） |

```
x = 10
y = x             # int 是 Copy
print(x)          # OK：x 仍可用

s = "hello"
t = s             # str 是 Move：s 的所有权移动给 t
print(s)          # 编译错误：使用了已移动的值 's'（笔误提示）
```

> 列表**不再参与移动检查**：`y = xs` 合法，`y` 成为 `xs` 的借用别名。
> 但 `hic` 对数组别名赋值直接报 `[E14]`，跨端代码请用 `clone(xs)`。

### 5.2 逃逸出口 clone()

需要共享时，显式 `clone()` 深拷贝：

```
s = "hello"
t = clone(s)      # 深拷贝：重新分配内存并复制内容
print(s)          # OK
print(t)
```

对列表、结构体同样适用，`clone()` 会递归深拷贝嵌套内容。

### 5.3 自动释放的实现

编译器在作用域退出点（正常结束、`return`、隐式返回）插入释放逻辑，边界如下：

- **会释放**：局部变量（`list_new`/字面量/`range` 的结果）、嵌套列表与含列表 struct（递归释放）、
  `f(list_new(3))` 这类临时列表实参（调用返回后由调用点回收）。
- **不释放**：形参（所有权在调用方）、`y = xs` 生成的借用别名槽、
  被 `return` 过继的形参（调用点已清零实参，由返回值负责）。
- 值被消费后源槽清零，`free(null)` 无副作用，杜绝 double-free。
- `clone()` 为深拷贝，副本与原件各自独立释放。

一次分配对应一次释放：既不 double-free，也不会因为借用而泄漏。

### 5.4 动态字符串的手动释放

有一个重要例外：`concat()`、`read_file()`、`char()`、`i2s()`、`to_hex()`、`str_sub()` 等**返回新分配的字符串**。编译器把它们视为普通 `str`（静态字符串字面量无需释放，无法自动区分动态串），因此**动态字符串需要调用方手动 `free_str()`**：

```
s = concat("foo", "bar")
print(s)
free_str(s)        # 释放动态分配的字符串
```

> 这是一处刻意保留的低级机制（服务于自举与底层库）。标准库中凡返回新串的函数，
> 文档都会标注"调用方负责 free_str"。普通用户程序若不释放，进程退出时由 OS 回收，
> 不会造成安全问题，但严格无泄漏的程序应显式释放。

### 5.5 明确不支持的特性

- 生命周期标注（`'a`）
- 完整的借用检查器（可变/不可变借用）
- 借用与所有权共存的复杂规则

> 安全性与 Rust 不完全等价，但保住了「Python 般好写」。

> 延伸阅读：想深入理解 Hi 为什么没有裸指针、底层字节缓冲如何充当「受控指针」、
> 以及自举虚拟机 hvm 的内存布局与越界边界，见 [所有权与内存模型](../技术文档/所有权与内存模型.md)。

---

## 6. 内置函数参考

内置函数由编译器直接实现，无需 `use`。

| 函数 | 签名 | 说明 |
| --- | --- | --- |
| `print(a, b, ...)` | `(any...) -> void` | 打印，参数间空格分隔，末尾换行 |
| `println(a, ...)` | `(any...) -> void` | 同 `print` |
| `len(x)` | `(str\|[T]\|[T;N]) -> int` | 字符串/列表/数组长度 |
| `range` | `(stop)` / `(start, stop)` / `(start, stop, step)` | 生成整数范围列表，支持 1/2/3 参与正负步长（0.1.19 起双端一致） |
| `clone(x)` | `T -> T` | 深拷贝，所有权逃逸出口 |
| `i32(x)` | `float -> int` | 浮点转整数（截断） |
| `f64(x)` | `int -> float` | 整数转浮点 |
| `byte(s, i)` | `(str, int) -> int` | 取字符串第 i 个字节（0..255） |
| `read_file(path)` | `str -> str` | 读取整个文件为字符串（动态串，需 free_str） |
| `write_file(path, content)` | `(str, str) -> int` | 覆盖写文件，返回写入字节数 |
| `concat(a, b)` | `(str, str) -> str` | 拼接字符串（动态串，需 free_str） |
| `char(n)` | `int -> str` | 字节值 n → 单字符字符串（需 free_str） |
| `free_str(s)` | `str -> void` | 释放动态字符串 |
| `i2s(n)` | `int -> str` | 整数转十进制字符串（需 free_str） |
| `s2i(s)` | `str -> int` | 十进制字符串转整数（strtoll） |
| `alloc_bytes(n)` | `int -> str` | 分配 n 字节原始缓冲（未初始化，需 free_str） |
| `byte_put(buf, i, v)` | `(str, int, int) -> void` | 向字节缓冲第 i 位写字节 v(0..255) |
| `list_new(n)` | `int -> [T]` | 动态分配长度 n 的列表（元素类型由变量标注决定，清零） |
| `atomic_new(v)` | `int -> int` | 分配原子槽并初始化为 v，返回 **int 句柄** |
| `atomic_add(h, d)` | `(int,int) -> int` | 原子加 d，返回新值 |
| `atomic_load(h)` | `int -> int` | 原子读 |
| `atomic_store(h, v)` | `(int,int) -> void` | 原子写 |
| `sqrt(x)` | `float -> float` | 平方根（libm） |
| `sin(x)` / `cos(x)` / `tan(x)` | `float -> float` | 三角函数，参数弧度 |
| `log(x)` / `log2(x)` / `exp(x)` | `float -> float` | 对数/指数 |
| `floor(x)` / `ceil(x)` / `round(x)` | `float -> float` | 下取整/上取整/四舍五入 |
| `absf(x)` | `float -> float` | 浮点绝对值 |
| `powf(a, b)` | `(float,float) -> float` | 浮点幂 a^b |
| `argc()` | `() -> int` | 命令行参数个数（含程序名） |
| `argv(i)` | `int -> str` | 第 i 个命令行参数，越界返回 argv[0] |
| `system(cmd)` | `str -> int` | 执行 shell 命令，返回退出码 |

> 数学内置需要链接 libm，编译器已自动添加 `-lm`。int 实参会隐式提升为 float
> （如 `sqrt(f64(16))` 或 `sqrt(16)` 均可）。
> 这些内置在 `hi` 与 `hic` 上均可用、输出逐字一致（`f64()`/`i32()` 及上表全部数学内置）。
> 内置或单参数函数的实参若为连续二元运算（如 `sqrt(a*a+b*b)`、`g(x+1)*2` 中的 `g(x+1)`），
> `hic` 也能正确求值并与 `hi` 逐字一致：参数表达式交回主循环的表达式栈，按优先级求值。
> `argc/argv/system` 是命令行基础设施，主要服务于自举编译器 hic；普通程序一般不用。

**列表下标越界**：写越界（`a[n] = v` 且 `n >= len(a)` 或 `n < 0`）会打印
`[Hi 运行时错误] 列表下标越界` 并以退出码 1 终止；读越界（`x = a[n]`）收敛为 `0`。
这是 hic 有意强于 Rust hi 的安全增强（hi 的越界写会静默破坏内存）。
依赖「越界读为 0」的代码应显式判断 `len(a) > n`。

**逻辑运算**：`and` / `or` 是**真短路**，`if len(a) > 0 and a[0] > 0:` 不会越界，
`if x != 0 and 100 / x > 1:` 不会除零；`and`/`or` 只能用于 `bool`，位运算请用 `&` / `|`。

**示例**：

```
def main():
    print(10, 20, 30)          # 10 20 30
    xs = range(3)              # [0, 1, 2]
    print(len(xs))             # 3
    s = i2s(255)               # "255"
    print(s)
    free_str(s)
    buf = alloc_bytes(3)       # 原始缓冲
    byte_put(buf, 0, 65)       # 'A'
    byte_put(buf, 1, 66)       # 'B'
    byte_put(buf, 2, 0)        # NUL 结尾
    print(buf)                 # AB
    free_str(buf)
```

---

## 7. 标准库参考

### 7.0 标准库与内置函数的边界

Hi 的「能用但不用 `use`」和「要 `use` 才能用」是两层完全不同的机制：

| | 内置函数（bif） | 标准库 |
| --- | --- | --- |
| 例子 | `print` / `len` / `concat` / `list_new` / `clock` / `read_file` | `str_pad_left` / `base64_encode` / `sha256_hex` / `toml_get` |
| 写在哪 | 写在编译器里（Rust `codegen` 与 Hi 本体 `hic`） | `stdlib/*.hi`，纯 Hi 源码 |
| 要不要 `use` | 不要 | 必须 `use "模块名"` |
| 能否替换 | 不能 | **能**，改 `.hi` 立即生效，不用重编编译器 |
| 编译后 | 直接展开成 IR 指令 | 函数体被内联进同一个 LLVM 模块 |

内置函数在 IR 里是直接的 `printf` / 算术 / 分配调用，没有函数调用的开销：

```bash
$ hi ir t.hi | grep printf
  %printf = call i32 (ptr, ...) @printf(ptr @fmt, i64 %len6)
```

标准库则是**源码级展开**：`use "string"` 时编译器读入 `stdlib/string.hi` 的文本，
解析成 AST，与主程序合并（按函数名去重，主程序的同名定义优先），最后一起编译。
因此：

- 标准库不是编译器的内嵌资源，编译器二进制里没有这些函数体；
- 换一份 `stdlib/` 就能换掉整套标准库（这也是 `hip` 装包的原理）；
- 同名函数会被主程序覆盖，这是「用户代码优先」的保证。

验证方式（不改编译器）：

```bash
mkdir /tmp/mylib && echo 'def greet(n: str) -> str:
    return concat("你好, ", n)' > /tmp/mylib/greet.hi

HI_STDLIB=/tmp/mylib hi run prog.hi   # prog.hi 里 use "greet"
```

模块总数 40（0.1.10 新增 `dom`、`ui` 两个 Web 模块；0.1.11 新增 `app` 原生桥模块）。标准库用 Hi 语言编写，通过 `use` 导入。返回新字符串的函数均需调用方 `free_str()`（下文标注 ⚠️）。

### 7.1 math —— 数学工具

`use "math"`

| 函数 | 签名 | 说明 |
| --- | --- | --- |
| `abs(x)` | `int -> int` | 绝对值 |
| `min(a, b)` | `(int,int) -> int` | 较小值 |
| `max(a, b)` | `(int,int) -> int` | 较大值 |
| `square(x)` | `int -> int` | 平方 |
| `pow(base, exp)` | `(int,int) -> int` | 整数幂 |
| `factorial(n)` | `int -> int` | 阶乘 |
| `gcd(a, b)` | `(int,int) -> int` | 最大公约数 |
| `clamp(x, lo, hi)` | `(int,int,int) -> int` | 限制到 [lo, hi] |
| `lcm(a, b)` | `(int,int) -> int` | 最小公倍数 |
| `is_even(x)` | `int -> bool` | 是否偶数 |
| `is_odd(x)` | `int -> bool` | 是否奇数 |
| `max3(a,b,c)` | `(int,int,int) -> int` | 三数最大 |
| `min3(a,b,c)` | `(int,int,int) -> int` | 三数最小 |
| `sum_to(n)` | `int -> int` | 1+2+...+n |
| `fabs(x)` | `float -> float` | 浮点绝对值 |
| `fmin(a,b)` | `(float,float) -> float` | 浮点较小值 |
| `fmax(a,b)` | `(float,float) -> float` | 浮点较大值 |
| `fclamp(x,lo,hi)` | `(float,float,float) -> float` | 浮点限幅 |
| `fsquare(x)` | `float -> float` | 浮点平方 |
| `fpow(base, exp)` | `(float,int) -> float` | 浮点幂 |
| `ffactorial(n)` | `int -> float` | 阶乘（浮点返回） |

### 7.2 list —— 列表工具

`use "list"`

| 函数 | 签名 | 说明 |
| --- | --- | --- |
| `sum(xs)` | `[int] -> int` | 求和 |
| `max_list(xs)` | `[int] -> int` | 最大值 |
| `min_list(xs)` | `[int] -> int` | 最小值 |
| `contains(xs, target)` | `([int],int) -> bool` | 是否包含 |
| `count(xs, target)` | `([int],int) -> int` | 出现次数 |
| `product(xs)` | `[int] -> int` | 连乘 |
| `average(xs)` | `[int] -> float` | 平均值（内部 clone） |
| `index_of(xs, target)` | `([int],int) -> int` | 首次下标，未找到 -1 |
| `reverse(xs)` | `[int] -> [int]` | 反转，返回新列表 |
| `slice(xs, start, count)` | `([int],int,int) -> [int]` | 子列表，返回新列表 |
| `concat_list(a, b)` | `([int],[int]) -> [int]` | 连接，返回新列表 |
| `list_str(xs)` | `[int] -> str` ⚠️ | 转字符串如 "[1, 2, 3]" |

> 0.1.8 起传参是借用，`sum(xs)` 之后 `xs` 仍然可用，无需再写 `sum(clone(xs))`。
> 只有 `hic` 下需要避免 `y = xs` 这种数组别名（用 `clone` 代替）。

### 7.3 string —— 字符串工具

`use "string"`

| 函数 | 签名 | 说明 |
| --- | --- | --- |
| `str_eq(a, b)` | `(str,str) -> bool` | 相等判断 |
| `str_find(hay, needle)` | `(str,str) -> int` | 子串首次位置，未找到 -1 |
| `str_contains(hay, needle)` | `(str,str) -> bool` | 是否包含子串 |
| `str_starts_with(s, prefix)` | `(str,str) -> bool` | 前缀判断 |
| `str_ends_with(s, suffix)` | `(str,str) -> bool` | 后缀判断 |
| `str_sub(s, start, count)` | `(str,int,int) -> str` ⚠️ | 取子串 |
| `str_upper(s)` | `str -> str` ⚠️ | 转大写（ASCII） |
| `str_lower(s)` | `str -> str` ⚠️ | 转小写（ASCII） |
| `str_count_byte(s, c)` | `(str,int) -> int` | 某字节出现次数 |
| `str_empty(s)` | `str -> bool` | 是否空串 |
| `str_repeat(s, n)` | `(str,int) -> str` ⚠️ | 重复 n 次 |

> 这些函数消费传入的 str 参数；需保留原串时用 `clone(s)` 传参。

### 7.4 convert —— 转换工具

`use "convert"`

| 函数 | 签名 | 说明 |
| --- | --- | --- |
| `to_str(n)` | `int -> str` ⚠️ | 整数转字符串（i2s 封装） |
| `to_int(s)` | `str -> int` | 字符串转整数（s2i 封装） |
| `bool_str(b)` | `bool -> str` ⚠️ | "true"/"false" |
| `int_abs(x)` | `int -> int` | 绝对值 |
| `hex_digit(n)` | `int -> int` | 0..15 → 十六进制字符字节值 |
| `to_hex(n)` | `int -> str` ⚠️ | 转十六进制串如 "0xff"（s2i 不支持解析此格式） |
| `pair_str(a, b)` | `(int,int) -> str` ⚠️ | "a:b" 形式 |

### 7.5 io —— 文件工具

`use "io"`

| 函数 | 签名 | 说明 |
| --- | --- | --- |
| `read_all(path)` | `str -> str` ⚠️ | 读整个文件 |
| `write_all(path, content)` | `(str,str) -> int` | 覆盖写文件 |
| `file_size(path)` | `str -> int` | 文件字节数 |
| `file_empty(path)` | `str -> bool` | 是否空文件 |
| `write_int(path, value)` | `(str,int) -> int` | 写整数（十进制文本） |
| `write_int_lines(path, values)` | `(str,[int]) -> int` | 每行写一个整数 |

### 7.6 stats —— 统计工具

`use "stats"`　基于 `[int]` 列表；列表是 Move 类型，需保留原列表时用 `clone(xs)` 传参。

| 函数 | 签名 | 说明 |
| --- | --- | --- |
| `stats_sum(xs)` | `[int] -> int` | 求和 |
| `stats_mean(xs)` | `[int] -> float` | 平均值（空列表返回 0.0） |
| `stats_max(xs)` / `stats_min(xs)` | `[int] -> int` | 最大值 / 最小值（空列表返回 0） |
| `stats_range(xs)` | `[int] -> int` | 极差 max-min |
| `stats_variance(xs)` | `[int] -> float` | 总体方差 |
| `stats_count(xs, target)` | `([int],int) -> int` | 某值出现次数 |
| `stats_gcd_all(xs)` | `[int] -> int` | 全部元素的最大公约数 |

### 7.7 sort —— 排序与查找

`use "sort"`　排序函数返回新列表（稳定插入排序）。

| 函数 | 签名 | 说明 |
| --- | --- | --- |
| `sort_asc(xs)` / `sort_desc(xs)` | `[int] -> [int]` | 升序 / 降序排序，返回新列表 |
| `sort_is_asc(xs)` | `[int] -> bool` | 是否已升序排列 |
| `sort_binary_search(xs, target)` | `([int],int) -> int` | 升序列表二分查找，返回下标或 -1 |
| `sort_nth(xs, k)` | `([int],int) -> int` | 第 k 小元素（越界返回 0） |

> 所有权提示：`print(f(xs))` 这类「print 实参中的用户函数调用」会 **move** `xs`（与直接调用一致）。
> 若需继续使用 `xs`，请显式 `clone(xs)`，例如 `print(stats_sum(clone(xs)))`。

---

### 7.8 string —— 0.1.6 新增函数

`use "string"`

| 函数 | 说明 |
| --- | --- |
| `str_index_of(s, sub, start)` | 从 `start` 起查找，未找到 -1 |
| `str_last_index_of(s, sub)` | 最后一次出现位置 |
| `str_count_substr(s, sub)` | 不重叠出现次数 |
| `str_replace(s, from, to)` | 全部替换，返回新串 ⚠️ |
| `str_replace_first(s, from, to)` | 只替换第一处 ⚠️ |
| `str_trim_left(s)` / `str_trim_right(s)` | 去左/右空白 ⚠️ |
| `str_pad_left(s, width, pad)` / `str_pad_right(...)` | 补 `pad` 字节到宽度 ⚠️ |
| `str_char_at(s, i)` | 第 i 个字节组成的单字节串 ⚠️ |
| `str_split_count(s, sep)` | 分隔后的段数 |
| `str_hex_encode(s)` / `str_hex_decode(s)` | 十六进制编解码 ⚠️ |

```hi
use "string"
def main():
    s = "a-b-c"
    r = str_replace(clone(s), "-", "+")
    print(r)                      # a+b+c
    print(str_pad_left("42", 5, 48))   # 00042
    print(str_index_of("abcabc", "bc", 2))  # 4
```

### 7.9 base64 —— Base64 编解码（0.1.6）

`use "base64"`

| 函数 | 说明 |
| --- | --- |
| `base64_encode(s)` | 标准 Base64（带 `=` 填充），返回新串 ⚠️ |
| `base64_decode(s)` | 解码；忽略空白/非法字符，遇 `=` 结束 ⚠️ |
| `base64_encoded_len(n)` | 编码后长度 |

```hi
use "base64"
def main():
    print(base64_encode("foo"))    # Zm9v
    print(base64_decode("Zm9v"))   # foo
```

### 7.10 sha256 —— SHA-256 摘要（0.1.6）

`use "sha256"`

| 函数 | 说明 |
| --- | --- |
| `sha256_hex(s)` | 64 位小写十六进制摘要 ⚠️ |
| `sha256_hex_upper(s)` | 大写 ⚠️ |

```hi
use "sha256"
def main():
    print(sha256_hex("abc"))
    # ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad
```
> 纯整数实现（32 位环绕用 `& 4294967295` 截断），适合文件校验/去重，不作密钥派生。

### 7.11 utf8 —— UTF-8 编解码（0.1.6）

`use "utf8"`

| 函数 | 说明 |
| --- | --- |
| `utf8_len(s)` | 码点个数（`len()` 是字节数） |
| `utf8_at(s, k)` | 第 k 个码点，越界 -1 |
| `utf8_byte_len(cp)` | 码点所需字节数 |
| `utf8_encode(cp)` | 码点 → UTF-8 串 ⚠️ |
| `utf8_decode_at(s, i)` | 从字节下标 i 解码，非法 -1 |
| `utf8_next(s, i)` | 下一个码点的起始下标 |
| `utf8_valid(s)` | 是否合法 UTF-8 |
| `utf8_prefix(s, k)` | 前 k 个码点 ⚠️ |

```hi
use "utf8"
def main():
    print(utf8_len("你好hi"))     # 4
    print(utf8_at("你好hi", 0))   # 20320
    print(utf8_prefix("你好hi", 2))  # 你好
```

### 7.12 format —— 数值格式化（0.1.6）

`use "format"`

| 函数 | 示例 |
| --- | --- |
| `fmt_thousands(1234567)` | `"1,234,567"` |
| `fmt_zeropad(42, 6)` | `"000042"` |
| `fmt_spacepad(7, 4)` | `"   7"` |
| `fmt_percent(1, 8)` | `"12.5%"` |
| `fmt_bytes(1536)` | `"1.5 KB"` |
| `fmt_bool(true)` | `"true"` |
| `fmt_rightpad("ab", 5)` | `"ab   "` |

> 纯整数实现；Hi 暂不支持 `float → int` 转换，因此没有小数位格式化函数。

### 7.13 toml —— 最小 TOML 读取（0.1.6）

`use "toml"`

| 函数 | 说明 |
| --- | --- |
| `toml_get(path, section, key)` | 读文件中的 `[section] key` ⚠️ |
| `toml_get_text(text, section, key)` | 从文本读取 ⚠️ |
| `toml_has(path, section, key)` | 键是否存在 |
| `toml_keys(path, section)` / `toml_keys_text(text, section)` | 键列表（换行分隔）⚠️ |
| `toml_valid(path)` | 是否含至少一个 `key = value` |

```hi
use "toml"
def main():
    print(toml_get("hip.toml", "package", "name"))
```
> 支持节头、`key = "value"`、行注释；不支持数组、多行字符串、内联表。

### 7.14 hash —— 校验扩展（0.1.6）

| 函数 | 说明 |
| --- | --- |
| `crc32(s)` | CRC-32/IEEE，返回无符号 32 位整数 |
| `crc32_hex(s)` | 8 位小写十六进制 |

```hi
use "hash"
def main():
    print(crc32_hex("123456789"))   # cbf43926
```

### 7.15 color —— 颜色（0.1.6）

颜色是 int（`0xRRGGBB`），全部纯整数运算。

| 函数 | 说明 |
| --- | --- |
| `rgb(r, g, b)` | 打包三个通道 |
| `color_r/g/b(c)` | 拆通道 |
| `rgb_hex(c)` / `rgb_hex_upper(c)` | 转 `"#0b6bcb"` / `"#0B6BCB"` |
| `hex_rgb(s)` | 解析 `"#0b6bcb"`、`"0b6bcb"`、`"#abc"`，非法返回 `-1` |
| `color_gray(c)` | BT.601 亮度 |
| `color_blend(a, b, t)` | 线性混合，`t=0` 得 a、`t=100` 得 b |
| `color_lighten/darken/saturate` | 提亮 / 压暗 / 调饱和 |
| `hsv_rgb(h, s, v)` | HSV 转 RGB（h 0-359，s/v 0-100） |
| `color_hue/sat/val(c)` | 反向取 HSV 分量 |
| `color_distance(a, b)` | 欧氏距离 0-441 |
| `rainbow_list(n)` | n 个等距色相的 `[int]` |
| `color_css(c)` | `"rgb(11, 107, 203)"` |
| `ansi_fg(c)` / `ansi_bg(c)` | 终端真彩色转义串 |

```hi
use "color"
def main():
    c = rgb(11, 107, 203)
    print(rgb_hex(c), rgb_hex(color_lighten(c, 30)))
    print(color_hue(c), color_sat(c), color_val(c))
```

### 7.16 canvas —— 纯 Hi 光栅画布（0.1.7）

不依赖任何图像库：像素存在 `[int]` 里，槽 0 是宽、槽 1 是高、槽 2 起按行主序存 `0xRRGGBB`。
可以导出 **P3 PPM**（通用图像）和 **单文件 HTML**（内嵌 `<canvas>`，浏览器直接打开）。

```hi
use "canvas"
use "color"

def main():
    cv = canvas_new(320, 200)
    cv = canvas_fill(cv, rgb(250, 250, 252))
    cv = canvas_rect(cv, 20, 20, 80, 50, rgb(11, 107, 203))
    cv = canvas_circle(cv, 200, 90, 40, rgb(242, 36, 36))
    cv = canvas_ring(cv, 200, 90, 52, rgb(30, 160, 60))
    cv = canvas_line(cv, 0, 180, 319, 180, rgb(120, 120, 120))
    # 0.1.7：内置 5x7 点阵文字，不需要任何字体文件
    cv = canvas_text(cv, 20, 150, "HI 0.1.7", rgb(30, 36, 46), 2)
    # 0.1.7：alpha 混合（0-255），做高亮/水印
    cv = canvas_rect_blend(cv, 0, 190, 320, 10, rgb(11, 107, 203), 60)
    cv = canvas_to_ppm(cv, "/tmp/out.ppm")
    cv = canvas_to_html(cv, "/tmp/out.html", "demo")
    print(canvas_text_width("HI 0.1.7", 2), canvas_text_height(2))
```

> **写法约束**：绘制函数「接收画布、返回画布」，必须写成 `cv = canvas_rect(cv, ...)`。
> 同一画布在同一行用两次、或在 `while` 循环里反复传参会触发所有权错误
> （`hi` 的数组按值传参会转移所有权）。重复绘制用 `canvas_rects(cv, coords, c)`、
> `canvas_rects_c(cv, coords, colors)`、`canvas_dots(cv, coords, c)` 一次画完。

| 函数 | 说明 |
| --- | --- |
| `canvas_new(w, h)` | 新建白底画布 |
| `canvas_fill(cv, c)` | 整幅填充 |
| `canvas_set/get(cv, x, y[, c])` | 单像素读写（越界忽略 / 返回 -1） |
| `canvas_hline/vline(cv, x, y, len, c)` | 横竖线 |
| `canvas_line(cv, x0, y0, x1, y1, c)` | Bresenham 直线 |
| `canvas_rect(cv, x, y, w, h, c)` / `canvas_frame(...)` | 实心矩形 / 边框 |
| `canvas_circle(cv, cx, cy, r, c)` / `canvas_ring(...)` | 实心圆 / 1px 圆环 |
| `canvas_rects / canvas_rects_c / canvas_dots` | 批量矩形（同色/逐色）/ 批量点 |
| `canvas_to_ppm(cv, path)` | 导出 P3 PPM，返回画布 |
| `canvas_to_html(cv, path, title)` | 导出单文件 HTML，返回画布 |
| `canvas_text(cv, x, y, s, c, scale)` | 5x7 点阵文字（0-9 / A-Z / `.` `-` `:` / 空格），小写自动转大写 |
| `canvas_text_width(s, scale)` / `canvas_text_height(scale)` | 文字占用的像素宽高 |
| `canvas_blend(cv, x, y, c, a)` | 单像素 alpha 混合，`a` 取 0-255 |
| `canvas_rect_blend(cv, x, y, w, h, c, a)` | 半透明矩形 |

读像素直接写 `cv[2 + y * cv[0] + x]` 更直接；`canvas_width/height` 是借用调用，不会再消耗画布。

### 7.17 svg —— SVG 矢量构建（0.1.6）

每个图元返回一小段 SVG 字符串，用 `concat` 串起来，`svg_doc` 包成文档，`svg_save` 落盘。
矢量图体积极小、任意缩放不失真，适合图表、图标、示意图。

```hi
use "svg"

def main():
    body = svg_rect(24, 24, 120, 64, "#0b6bcb")
    body = concat(body, svg_circle(240, 56, 28, "#f22424"))
    body = concat(body, svg_text(24, 104, 13, "Hi <svg> & shapes", "#333333"))
    body = concat(body, svg_group(svg_bars([18, 42, 27, 60], 300, 120, "#0b6bcb", 6), "translate(24,120)"))
    doc = svg_doc(360, 250, body)
    print(svg_save("/tmp/out.svg", doc))
```

| 函数 | 说明 |
| --- | --- |
| `svg_doc(w, h, body)` | 包成完整 `<svg>` 文档 |
| `svg_rect / svg_rect_stroke` | 矩形（可带描边） |
| `svg_circle / svg_ring` | 圆 / 圆环 |
| `svg_line / svg_path / svg_polyline / svg_polygon` | 线 / 路径 / 折线 / 多边形 |
| `svg_text(x, y, size, text, fill)` | 文本（自动 XML 转义） |
| `svg_group(body, transform)` | 分组变换 |
| `svg_bars(values, w, h, fill, gap)` | 柱状图 |
| `svg_escape(s)` / `svg_save(path, content)` | 转义 / 写文件 |

### 7.18 图形输出的三条路

| 要什么 | 用什么 | 产物 |
| --- | --- | --- |
| 位图（像素级控制） | `canvas` | `.ppm`（GIMP/ImageMagick/PIL 可读）+ `.html`（浏览器） |
| 矢量（图表/图标/缩放） | `svg` | `.svg`（浏览器、Inkscape、Figma 均可打开） |
| 真·浏览器 Canvas API | 桌面宿主（`adapters/`）里由 WebView 渲染，Hi 只提供数据 | 由 Tauri/Electron 承载 |

Hi 本身没有 DOM，`canvas` 是**软件渲染**：Hi 直接算像素，不经过浏览器。
这样生成的图在任何机器上都能出，不需要 WebView，也不需要图像库。

### 7.19 json —— 读写双向（0.1.7）

0.1.6 的 `json` 只能「按 key 取值」。0.1.7 补齐写出与嵌套路径读取：

```hi
use "json"

def main():
    # 写出：值需先格式化（字符串用 json_quote，数字用 json_num）
    kvs = ["name", json_quote("hi"), "version", json_quote("0.1.7"), "stars", json_num(42)]
    print(json_object(kvs))          # {"name":"hi","version":"0.1.7","stars":42}

    print(json_array([json_quote("a"), json_quote("b")]))   # ["a","b"]

    # 嵌套读取：点分 key + 方括号下标
    doc = "{\"project\": {\"meta\": {\"tags\": [\"a\", \"b\"], \"id\": 7}}}"
    print(json_path_str(doc, "project.meta.tags[1]"))       # b
    print(json_path(doc, "project.meta.id"))                # 7
```

| 函数 | 用途 |
| --- | --- |
| `json_quote(s)` / `json_escape(s)` | 带引号的字符串字面量 / 仅转义内容 |
| `json_num(n)` / `json_true_false(b)` / `json_null()` | 数字 / 布尔 / null 文本 |
| `json_array(items)` / `json_object(kvs)` | 拼数组 / 拼对象（`kvs` 为 `["k",v,...]` 扁平交替） |
| `json_path(s, path)` | 按 `a.b[0].c` 取原始文本（字符串含引号） |
| `json_path_str(s, path)` | 同上，但去掉引号并还原转义 |

> 它不是完整 JSON 解析器：不做语法校验，不支持科学计数法与 `\uXXXX` 反转义。
> 配置文件、包清单、API 返回值这类结构够用；要严格解析请先自行校验。

### 7.20 http —— HTTP/1.1 服务端协议栈（0.2 #12）

`use "http"`

纯 Hi 实现的 HTTP 服务端标准库（57 模块之一）：请求解析、响应构造、路由、中间件链、
线程池、超时踢出与优雅退出，`hi` / `hic` 双端一致。完整说明见
[`../技术文档/HTTP服务栈.md`](../技术文档/HTTP服务栈.md)。

```hi
use "http"

def handler(hid: str, req: str) -> str:
    if http_eq(hid, "hello"):
        return http_resp_text(http_resp_new(200, ""), "hello")
    if http_eq(hid, "user"):
        uid = http_req_param(req, "id")
        return http_resp_json(http_resp_new(200, ""), concat("{\"id\":\"", concat(uid, "\"}")))
    return http_error(404, "Not Found")

def main():
    routes = ""
    routes = http_router_add(routes, "GET", "/hello", "hello")
    routes = http_router_add(routes, "GET", "/users/:id", "user")
    app = http_app(fn(req: str) -> str: http_dispatch(routes, handler, req))
    t = spawn http_server_run_at(8080, 4, 5000, 1048576, 16384, app)  # 4 worker
    http_wait_stop()          # SIGTERM / SIGINT 或 http_server_stop() 后返回
    join(t)
```

| 类别 | 代表函数 |
| --- | --- |
| 解析 | `http_parse_request` / `http_read_request` / `http_parse_header_block` / `http_chunk_decode` |
| 请求访问 | `http_req_method` / `http_req_path` / `http_req_query` / `http_req_body` / `http_req_header` / `http_req_param` |
| query / form / multipart | `http_query_get` / `http_query_has` / `http_form_get` / `http_multipart_get` / `http_multipart_filename` |
| 响应 | `http_resp_new` / `http_resp_json` / `http_resp_html` / `http_resp_text` / `http_resp_header` / `http_resp_file` / `http_send_response` / `http_stream_*` |
| 路由 | `http_router_add` / `http_route_match` / `http_path_match` / `http_dispatch` |
| 中间件与服务器 | `http_app` / `http_mw_continue` / `http_server_run_at` / `http_server_stop` / `http_wait_stop` |

> 中间件是 `fn(str) -> str` 闭包，按「包装 next」组合：`mw_auth(mw_log(base_handler))`。
> 请求/响应对象是原生 `dict` 句柄，handler/中间件签名统一用 `str`。
> 服务器限制：头部超 `max_header` → 431，正文超 `max_body` → 413，畸形请求 → 400，
> 慢连接按 `timeout_ms` 踢出。

### 7.21 dom / ui —— 浏览器绑定与响应式组件（0.2 #14 / 0.1.10）

`use "dom"`（DOM/事件/存储/fetch/JS 互操作/路由）与 `use "ui"`（信号/组件/模板），
仅在 WASM 目标（`web build` / `web run`）可用，`hi` / `hic` 双端同构。

```hi
use "dom"
use "ui"

def main():
    cnt = ui_signal("0")
    view = fn(_x: int) -> str: "<button class='b'>+1</button><p id='out'>" + ui_get(cnt) + "</p>"
    ui_mount("#app", view)                     # 渲染期自动收集依赖
    ui_on("#app", "button.b", "click", fn(_el: int) -> void: ui_set(cnt, i2s(s2i(ui_get(cnt)) + 1)))
```

```bash
HI_STDLIB=stdlib ./bin/hi_v0.1.19 web build examples/web_todo.hi -o dist_todo
./bin/hic_v0.1.19                  web build examples/web_todo.hi -o dist_todo_hic
python3 -m http.server -d dist_todo 8080     # 浏览器打开，页面模板取自 web_todo.html
```

| 类别 | 代表函数 |
| --- | --- |
| 查询/创建 | `dom_query` / `dom_count` / `dom_nth` / `dom_by_id` / `dom_body` / `dom_create` |
| 内容/属性/样式 | `dom_text` / `dom_set_text` / `dom_html` / `dom_set_html` / `dom_attr` / `dom_set_attr` / `dom_style` / `dom_add_class` / `dom_toggle_class` / `dom_value` / `dom_checked` |
| 节点 | `dom_append` / `dom_prepend` / `dom_remove` / `dom_clear` / `dom_parent` / `dom_focus` |
| 事件 | `dom_on(el, ev, cb)` / `dom_off` / `dom_on_delegate(root, sel, ev, cb)`（回调参数为命中元素句柄） |
| 存储 / fetch | `dom_storage_*` / `dom_session_*` / `dom_fetch_get(url, cb)` / `dom_fetch_status` / `dom_fetch_text` |
| JS 互操作 | `dom_js_call(name, arg)` / `dom_js_call0` / `dom_js_eval` / `dom_log`；页面通过 `HiWeb.run(...).then(r => r.exports.fn(...))` 调用导出 Hi 函数 |
| 信号/组件 | `ui_signal` / `ui_get` / `ui_set` / `ui_watch` / `ui_mount` / `ui_refresh` / `ui_unmount` |
| 路由/模板 | `ui_route` / `ui_navigate` / `ui_on_route` / `ui_esc` / `ui_attr` / `ui_h` / `ui_hc` / `ui_text` |

> 完整 API、闭包 dispatch 机制与 `hic` 使用约束见 [`../技术文档/Web绑定与组件框架.md`](../技术文档/Web绑定与组件框架.md)。

### 7.22 app —— APP 壳与原生桥（0.2 #15 / 0.1.11）

`use "app"` 让 Web 应用在 APP 壳（WebView 宿主）里调用原生能力：持久键值存储、剪贴板、
沙箱文件、通知与日志。仅 WASM 目标可用；纯浏览器打开 `web build` 产物时
`app_has_shell()` 返回 0、`app_platform()` 返回 `"web"`，其余调用安全降级为空串 / 0。

```hi
use "dom"
use "app"

def main():
    if app_has_shell() == 1:
        app_store_set("note", "hello")              # 落盘 store.json（需 store 权限）
        app_file_write("notes/a.txt", "内容")        # 落盘 <data>/files/notes/a.txt（需 fs 权限）
        app_clipboard_set("copied")
        app_notify("Hi Notes", "已保存")
        print(app_info())                            # name=... / id=... / version=...
```

```bash
# 构建 APP 包（manifest.json + Web 产物）并运行（双端均可）
HI_STDLIB=stdlib ./bin/hi_v0.1.19 app build examples/app_notes.hi -o dist_notes --name "Hi Notes"
./bin/hi_v0.1.19 app run dist_notes --no-open       # 打印 HI_APP_URL=http://127.0.0.1:<port>/
./bin/hic_v0.1.19   app run examples/app_notes.hi --no-open
```

| 类别 | 函数 |
| --- | --- |
| 通用 | `app_has_shell()` / `app_call(name, arg)` / `app_last_error()` / `app_ok(name, arg)` |
| 信息 | `app_platform()` / `app_shell()` / `app_info()` / `app_has_permission(perm)` |
| 存储（store） | `app_store_get(key)` / `app_store_set(key, val)` / `app_store_remove(key)` / `app_store_clear()` |
| 剪贴板 | `app_clipboard_get()` / `app_clipboard_set(s)` |
| 沙箱文件（fs） | `app_file_read(path)` / `app_file_write(path, content)` / `app_file_exists(path)` / `app_file_list(dir)` / `app_file_remove(path)` |
| 通知/日志 | `app_notify(title, body)` / `app_log(msg)` |

> `manifest.json` 的 `permissions` 决定可用能力（`app` / `store` / `clipboard` / `fs` / `notify`），
> `app build --permissions app` 可做最小权限包。壳协议、数据目录与移动端 WebView 对接见
> [`../技术文档/APP壳与原生桥.md`](../技术文档/APP壳与原生桥.md)。

### 7.23 交叉编译与移动端宿主工程（0.2 #16 / 0.1.12）

原生程序可直接交叉编译到 Android / iOS 目标三元组；APP（WASM + WebView）可一键生成移动端宿主工程：

```bash
# 只生成目标文件（无需 ndk/ios sdk，可在 Linux 上完成）
HI_STDLIB=stdlib ./bin/hi_v0.1.19 build hello.hi --target aarch64-linux-android --emit-obj -o hello_android.o
HI_STDLIB=stdlib ./bin/hi_v0.1.19 build hello.hi --target arm64-apple-ios --emit-obj -o hello_ios.o

# 有 NDK / Xcode SDK 时直接链接可执行文件（ANDROID_NDK_HOME 自动探测 sysroot）
ANDROID_NDK_HOME=/opt/android-ndk ./bin/hi_v0.1.19 build server.hi --target aarch64-linux-android -o server_android

# 生成 Android / iOS 宿主工程（Web 应用包不变，自动追加宿主目录）
HI_STDLIB=stdlib ./bin/hi_v0.1.19 app build examples/app_notes.hi --target android -o dist_notes
HI_STDLIB=stdlib ./bin/hic_v0.1.19   app build examples/app_notes.hi --target ios -o dist_ios
cd dist_notes/android && gradle assembleDebug      # 需 JDK 17+ / Android SDK
cd dist_ios/ios && xcodebuild -project HiApp.xcodeproj -scheme HiApp -sdk iphoneos build
```

- 目标三元组：`aarch64-linux-android`、`armv7a-linux-androideabi`、`x86_64-linux-android`、`arm64-apple-ios`、模拟器等；
- 链接选项/环境：`--sysroot <dir>`、`HI_TARGET`、`HI_SYSROOT`、`HI_NDK_SYSROOT`、`HI_IOS_SDK`、`HI_ANDROID_API`（缺省 24）；
- 找不到 NDK / iOS SDK 时 `build` 会给出中文提示并建议使用 `--emit-obj`；
- `app build --target android|ios` 生成的宿主通过 `hi_app_bridge.js` 注入同步 `window.__HI_APP__`：
  Android 用 `@JavascriptInterface` 的 `hiNative.call`，iOS 用 `WKUIDelegate` 拦截 `prompt("__HI_NATIVE__"+JSON)`；
  `app_*` 原生 API 与权限语义不变（platform=android/ios、shell=android-webview/ios-wkwebview），详见
  [`../技术文档/交叉编译与移动端打包.md`](../技术文档/交叉编译与移动端打包.md)。

### 7.24 0.1.14 新增标准库（set / heap / date / log / args）与编译器修复

0.1.14 把标准库扩到 **45 模块**（后经 0.1.16 扩至 51、0.1.17 扩至当前 **57 模块**），并修复 `hic` 本体与基础函数的一批问题（详见
[标准库函数清单](标准库函数清单.md) 与 [已知缺陷与规避](../技术文档/已知缺陷与规避-v1.4.md) §5）：

```hi
use "set"     # set_new/set_add/set_has/set_del/set_len/set_keys + union/inter/diff/subset/equal/show
use "heap"    # heap_push/heap_peek/heap_pop/heap_from/heap_sort（[int] 二叉堆）
use "date"    # date_is_leap/days_in_month/is_valid/to_days/year/month/day/weekday/iso/datetime
use "log"     # log_new/log_set_level/log_init + log_debug/info/warn/error/kv（TTY 着色 + 分级过滤）
use "args"    # args_count/args_flag/args_opt/args_opt_int/args_pos/args_pos_all/args_usage
```

- 扩充：`math`（三角/对数/取整/组合/数位）、`string`（join/insert/strip/校验/title/truncate/center/Levenshtein）、
  `list`（insert_at/remove_at/take/drop/rotate_left/zip_add/unique/min_index/max_index）、
  `stats`（percentile/mode/covariance/correlation）、`json`（get_float/type_of/valid/pretty）、`csv`（parse/escape/row）。
- 编译器修复：K12 返回 `[str]`、K13 一元正负号、K14 数组重赋值后 `len`、K15/K15b `while` 条件短路展开
  （3+ 操作数判定变量与 `expand_shortcircuit` 前移）、K17 `clone([T])` 深拷贝、`exit`/main 返回码、
  `io.file_exists` 双端一致。
- 工具链：`hip` 2.2.0（依赖递归安装 + `hip.lock` + `--frozen` + `pack`/`verify` + `versions`/`pin`/`active`/`outdated`）、HiIDE 1.5.0（优先探测 0.1.19 编译器）、HiStudio 0.1.6（优先探测 0.1.19 编译器）。

### 7.25 0.1.15 修复（结构体列表 / 枚举 match / 嵌套列表 / 尾随逗号）

0.1.15 将 `hic` 的结构体列表、嵌套列表与 `hi` 的枚举 `match` 一等化，并补齐字面量排版规则（详见
[已知缺陷与规避](../技术文档/已知缺陷与规避-v1.4.md) §7）：

```hi
struct P:
    x: int
    y: int

enum Color:
    RED
    GREEN

def make() -> [P]:
    return [P(1, 2), P(3, 4)]

def is_red(c: Color) -> bool:
    match c:
        case Color.RED:
            return true
        case _:
            return false

def main():
    ps: [P] = make()          # 返回 [S] 为一等句柄
    print(len(ps), ps[1].y)
    ps[1].y = 9               # 字段赋值
    print(ps[1].y)
    for p in ps:              # 逐元素绑定字段
        print(p.x, p.y)

    grid: [[int]] = [[1, 2], [3, 4]]   # 嵌套列表 [[T]]
    grid[0][1] = 7
    print(grid[0][1], grid[1][0])

    xs = [
        1,
        2,
        3,
    ]                          # 跨行 + 尾随逗号
    print(len(xs), 0x3C)
    print(is_red(Color.RED), is_red(Color.GREEN))
```

- 结构体列表 `[S]`：字面量、`list_new` + 构造器、整元素赋值、`return [S(...)]`、重赋值、嵌套结构体字段、
  `bool` 字段、`for p in ps` 支持；无类型标注的 `ps = [S(...)]` 按首元素推断。注意 `qs = ps` 目前共享字段数组，
  需要独立结构体列表请重新构造（`make()`）。
- 枚举 `match`：`case Color.RED` 与 `Color` 类型形参比较不再报「类型不匹配」（`hi` 端 `expand_enum` 将枚举类型名改写为 `int`）。
- 字面量与排版：`0x` / `0X` 十六进制（双端一致）；跨行列表/调用；调用、数组与结构体字面量的尾随逗号。
  `0b` / `0o` 前缀与 `_` 分隔符仅 Rust `hi` 支持，`hic` 仍按 0 处理（已知限制）。
- 嵌套列表 `[[T]]`：二维字面量与 `a[i][j]` 读写（`hic` 由 `expand_nested_arrays` 降级，`hi` 原生支持）。

### 7.25 0.1.16 / 0.1.17 新增标准库（45 → 51 → 57 模块）

**0.1.16 新增 6 模块（45 → 51）**：`url`（URL 解析/编码）、`ini`（INI 配置）、`deque`（双端队列）、`bisect`（二分插入/查找）、`text`（文本折行/缩进）、`hmac`（HMAC-SHA256 认证码）。

**0.1.17 新增 6 模块（51 → 57，全部纯 Hi 自包含、双端逐字一致 + Python 标准库差分一致）**：

```hi
use "base32"      # RFC 4648 Base32：b32_encode(s) / b32_decode(s) / b32_encoded_len(n)
use "fnmatch"     # 通配符匹配：fnm_match(pat, s)（对齐 fnmatch.fnmatchcase，支持 * ? [seq] [!seq]）、fnm_count、fnm_join
use "fractions"   # 精确有理数（"n/d" 字符串表示、自动约分）：frac_make / frac_parse / frac_add / frac_sub / frac_mul / frac_div / frac_cmp / frac_str / frac_float
use "calendar"    # 公历与月历：cal_is_leap / cal_days_in_month / cal_weekday / cal_month_day / cal_format_month(y, m)（对齐 calendar.month 排版）
use "difflib"     # 文本差异：diff_lcs_len / diff_lcs / diff_ratio / diff_matching_blocks
use "primes"      # 素数与数论：prm_is_prime / prm_next_prime / prm_nth_prime / prm_divisors / prm_factor / prm_totient
```

完整签名见 [`标准库函数清单.md`](标准库函数清单.md) 末尾「0.1.17 新增模块」一节。

---

## 8. 并发编程

Hi 原生支持基于 pthread 的真并发（多核并行）。核心是两个原语：

```python
def square(x: int) -> int:
    return x * x

def main():
    t = spawn square(7)    # 启动 OS 线程，返回任务句柄
    print(join(t))         # 等待并取回结果：49
```

- `spawn f(args...)`：在新线程执行 `f`，立即返回 `task<T>` 句柄。
- `join(task)`：阻塞等待并取回返回值。
- 模式：先 `spawn` 全部任务，再 `join` 全部，才能真并行。
- 跨线程传对象：参数可以是标量、`str`、`[T]` 列表与 `struct`，在 `spawn` 处以**按值拷贝**方式送入新线程
  （`str` 复制新堆串、列表克隆元素缓冲、struct 逐字段复制，含嵌套 struct/str/列表字段），调用方与 worker 互不影响；
  返回值支持标量 / `void` / `str`（`str` 回传时再复制一份），聚合返回（`[T]`/struct）第一版暂不支持，编译期报错。

4 任务并行实测加速 4.2×（5 核）。

另有两类高级并发能力：

- **原子计数**：`atomic_new/add/load/store` 提供无数据竞争的共享计数（底层 LLVM `atomicrmw`）。
- **并行 for**：`parallel for i in n:` 将 `[0,n)` 自动分 8 片并行执行，调用方 int 局部变量按值捕获进各 worker。

```python
def main():
    h = atomic_new(0)
    parallel for i in 100000:
        atomic_add(h, 1)
    print(atomic_load(h))       # 精确 100000
```

完整说明见 **[并发编程指南](../技术文档/并发编程指南.md)**；可运行示例 `examples/concurrent.hi`、`examples/parallel.hi`。

---

## 9. 模块导入

### 9.1 语法

```
use "module_name"       # 导入 stdlib/module_name.hi，或相对路径
```

- 含 `/` 的路径：相对**当前源文件所在目录**解析。
- 不含 `/` 的模块名：先查 `HI_STDLIB` 环境变量指向的目录（`:` 分隔多个），再查编译器同级的 `stdlib/`，再查当前目录的 `stdlib/`。`hic` 启动器在 0.1.6 起同样支持 `HI_STDLIB`。
- 可写 `.hi` 后缀，也可省略。

### 9.2 语义

- 导入即把目标文件的函数/结构体**合并进当前编译单元**（AST 级合并）。
- 主程序的同名定义**优先**于被导入模块。
- 递归导入：模块可以再 `use` 其他模块；循环导入会在编译期报错。
- 符号按名字去重，避免重复定义。

### 9.3 编写自己的模块

`lib/mymod.hi`：

```
def double(x: int) -> int:
    return x * 2
```

主程序：

```
use "lib/mymod"

def main():
    print(double(21))        # 42
```

---

## 10. 命令行工具

```
hi build <file.hi> [-o <out>]   编译为原生可执行文件（默认同名无后缀）
hi run <file.hi>                编译并立即运行
hi ir <file.hi>                 打印生成的 LLVM IR（调试用）
hi check <file.hi>              只做前端检查（词法/语法/类型/所有权），不生成代码
hi web build <file.hi> [-o <outdir>]  编译为 WebAssembly（默认输出 dist/，含 app.wasm + JS 胶水）
hi web run <file.hi>            编译为 WASM 并用 Node.js 立即运行
hi --version  /  hi -V          显示版本
hi --help  /  hi -h             显示帮助
```

退出码：成功为 0，任何编译/运行错误为非 0，错误信息打印到标准错误。

**环境变量**：
- `HI_OPT`：LLVM 目标码优化级别，`none|less|default|aggressive`（兼容 `0/1/2/3`、`O0-O3`）。
  - `hi run` 默认 `none`（编译快，开发迭代）；`hi build` 默认 `aggressive`（发布产物运行最优）。
  - 实测大程序编译：`none` 比 `aggressive` 快约 2.7–3.7×，生成代码运行性能差异在噪声内。
- `HI_STDLIB`：标准库目录（见第 9 节）。
- `HI_TMPDIR`：`hi run` 临时可执行文件目录；`HI_LINKER` / `HI_LINK_FLAGS`：链接器定制。
- `CLANG`：`web build` 调用的 clang（默认 `clang`，需支持 `wasm32-unknown-unknown`）；`NODE`：`web run` 调用的 Node.js（默认 `node`）。

> **Windows 说明**：随包附带的 `bin\` PE 产物（0.1.18，需在 Windows 环境重建为 0.1.19）：`hi_v0.1.18.exe`（`hi`）、`hic_v0.1.18.exe`（`hic` 启动器，子命令 `build/run/ir/check/web/app` 与 `hi` 对齐）、`hic_v0.1.18_body.exe`（适用于直接链接 IR 的 hic 本体）、`hip_v2.2.0_hi.exe` / `hip_v2.2.0_hic.exe`（hip 2.2.0）、`hiide_v1.5.0_hi.exe` / `hiide_v1.5.0_hic.exe`（HiIDE 1.5.0）、`histudio_v0.1.6.exe`（HiStudio 0.1.6）。`build` 未显式给 `-o` 时 Windows 自动补 `.exe`；`HI_STDLIB` 多目录在 Windows 用 `;` 分隔；`/tmp/...` 路径自动映射到 `C:\tmp\...`。

> 模块解析基于**源文件所在目录**。因此从任意目录运行 `hi build /path/foo.hi` 都能正确找到
> 与 `foo.hi` 同目录的 `use` 模块。

### 10.1 用 hip 从官网安装软件包（hip 2.4.1）

官网域名 **hi.hitools.org**，默认仓库索引 `https://hi.hitools.org/api/packages`：

```bash
bin/hip_v2.4.1_hi install greet            # 按包名（或 greet@0.1.0 / greet@^0.1.0）联网安装
bin/hip_v2.4.1_hi search greet --remote    # 搜索仓库包
export HI_STDLIB="$(bin/hip_v2.4.1_hi paths):./stdlib"
bin/hi_v0.1.19 run app.hi
```

站点上的包分两种形态，索引以 `installMode` 明确区分：

- **站点有源码**（`site-code`，`hasCodeOnSite=true`）：标准库与部分第三方库的完整代码就在本站，
  hip 直接按站内 `url`（zip / tar.gz / 单 `.hi`）或 `siteFiles` 多文件清单取回完整代码，并校验 SHA-256；
- **站点仅有记录**（`source-link`，`hasCodeOnSite=false`，代码不在本站）：本站只收录元数据与外部 `source` 源码链接，
  hip 先从 `/api/packages` 取包数据，再按 `source`（源码归档 / git 仓库 / 单 `.hi`）取得完整代码。

两类安装都会自动包装为合法 hip 包、递归安装依赖并写 `hip.lock`；`--offline` 禁用联网，
`--index` / `HIP_INDEX` / `hip config index <url>` 可切换仓库。网站也支持公众申请添加包数据与管理后台审核，
详见 [`../技术文档/hip包管理指南.md`](../技术文档/hip包管理指南.md) §3。

---

## 11. 常见错误与诊断

### 11.1 使用了已移动的值

```
s = "hello"
t = s
print(s)      # 错误：使用了已移动的值 's'
```

**原因**：`str`/列表/struct 是 Move 类型，赋值 `t = s` 后 `s` 失效。
**修复**：用 `clone(s)` 保留原值，或调整顺序不再使用 `s`。

### 11.2 类型不匹配

```
x: int = 3.14     # 错误：float 不能赋给 int
```

**修复**：改标注为 `float`，或用 `i32(3.14)` 显式转换。

### 11.3 位运算类型错误

```
x = 1.5 & 3       # 错误：位运算要求 int 操作数
```

**修复**：确保两侧都是 int。

### 11.4 缩进错误

```
def main():
  print(1)        # 2 空格
    print(2)      # 4 空格：缩进不一致
```

**原因**：同一块缩进必须一致。**修复**：统一缩进（建议 4 空格）。

### 11.5 重复声明 vs 重新赋值

当前版本同一作用域内 `x = ...` 重复出现视为**重新赋值**（类型需兼容），不会报重复声明。若类型不兼容会报"重新赋值类型不匹配"。

### 11.6 无限循环 / 除零

Hi 不做运行时检查。除零、数组越界是未定义行为，需程序员自行保证。

### 11.7 动态字符串泄漏

若程序大量使用 `concat`/`read_file` 等而不 `free_str`，valgrind 会报泄漏。虽然进程退出会由 OS 回收，严格无泄漏程序应显式释放。

### 11.8 查看中间结果

- `hi ir file.hi`：看生成的 LLVM IR，确认类型与控制流。
- `hi check file.hi`：仅前端检查，快速定位类型/所有权错误。

---

## 12. 最佳实践

1. **显式标注复杂类型**：递归函数、返回列表/struct 的函数、空列表初始化都加类型标注。
   ```
   def make() -> [int]:
       xs: [int] = list_new(3)
       return xs
   ```
2. **需要独立副本用 clone**：传参本身是借用，不用 clone；只有想要一份互不影响的副本时才
   `y = clone(xs)`（`hic` 下数组别名赋值会被拒绝）。
3. **动态字符串及时释放**：返回新串的库函数调用后，用完 `free_str()`。
4. **循环内避免过度分配**：用 `list_new` 预分配列表后按下标填充，比反复 `concat` 高效。
5. **优先级用括号明确**：位运算与比较混合时写 `(a & b) == c`，避免踩 C 优先级坑。
6. **模块职责单一**：每个 `.hi` 模块聚焦一类功能，用 `use` 组合。
7. **先 check 再 build**：开发时用 `hi check` 快速迭代，通过后再 `hi build`。

---

## 13. 完整示例程序

### 12.1 结构体 + 列表 + 排序（冒泡）

```
struct Student:
    name: str
    score: int

def main():
    xs: [int] = list_new(5)
    xs[0] = 42
    xs[1] = 17
    xs[2] = 93
    xs[3] = 8
    xs[4] = 56

    # 冒泡排序
    i = 0
    while i < 5:
        j = 0
        while j < 4 - i:
            if xs[j] > xs[j + 1]:
                t = xs[j]
                xs[j] = xs[j + 1]
                xs[j + 1] = t
            j += 1
        i += 1

    for v in xs:
        print(v)               # 8 17 42 56 93
```

### 12.2 文件处理 + 字符串

```
use "string"
use "io"

def main():
    text = read_file("/tmp/input.txt")
    print(len(text))
    # 统计字母 'a'
    print(str_count_byte(clone(text), 97))
    free_str(text)
    write_all("/tmp/output.txt", "done")
```

### 12.3 标准库综合

见 `examples/stdlib_full.hi`，演示 string/convert/math/list/io 全部模块的用法。

### 12.4 Hi 自己写的编译器

编译器 `hic` 的本体就是 Hi 源码（`compiler/hic/hic_llvm_v1.9.30_修复版.hi`，约 1.2 万行），
它把 Hi 源码编译成 LLVM IR，并已通过 A→B→C→D 自举固定点验证（B==C==D）。

---

## 14. 语言实现状态

| 特性 | 状态 |
| --- | --- |
| Lexer（缩进/字面量/位运算/全部运算符） | ✅ v0.2 / v0.10 |
| Parser（函数/控制流/struct/表达式优先级） | ✅ v0.3 |
| TypeCheck（双向推断/数值提升/struct/重新赋值） | ✅ v0.4 / v0.10 |
| BorrowCheck（传参借用/str 移动提示/clone 逃逸） | ✅ v0.5 |
| CodeGen（函数/循环/struct/数组/列表/位运算） | ✅ v0.6 / v0.10 |
| 原生可执行文件（LLVM 目标码 + 链接） | ✅ v0.6 |
| 作用域自动释放（valgrind 0 泄漏） | ✅ v0.7 |
| 模块导入 `use` + 标准库 | ✅ v0.8 / v0.10 |
| 文本处理原语 + Hi 词法器 | ✅ v0.9 |
| 底层原语（位运算/文件写/字节缓冲/转换） | ✅ v0.10 |
| 完整自举（Hi 生成机器码） | ✅ A→B→C→D，B == C == D（见 [架构与自举链](../技术文档/架构与自举链.md)） |
| Web 绑定与组件（0.2 #14 / 0.1.10） | ✅ `dom` / `ui`：DOM/事件/存储/fetch/JS 互操作/信号组件/路由/模板，WASM + 浏览器双端一致 |
| APP 壳与原生桥（0.2 #15 / 0.1.11） | ✅ `app` + `hi/hic app build/run`：manifest 权限、store/clipboard/fs 沙箱/notify、无壳降级 |
| 交叉编译与移动端宿主（0.2 #16 / 0.1.12） | ✅ `build --target`（Android ELF / iOS Mach-O）+ `app build --target android\|ios` 宿主工程与同步桥 |

## 15. 版本与能力摘要（0.1.17）

| 能力 | 说明 |
| --- | --- |
| FFI | `extern "sym" name(args) -> T` 声明外部函数；`fn(...)->...` 回调；hic 本体原生支持 |
| enum | `enum Color:` + `Color.red`，双端一致 |
| 并发 | `spawn` / `join` / `atomic_*` / `parallel for`；`spawn` 参数支持标量 / `str` / `[T]` / `struct` 按值拷贝（0.2 #11） |
| 标准库 | **57 模块**，`stdlib/` 单一副本（0.1.16 增 url/ini/deque/bisect/text/hmac，0.1.17 增 base32/fnmatch/fractions/calendar/difflib/primes）；0.1.6 新增 base64/sha256/utf8/format/toml，0.1.7 扩充 json 序列化与 canvas 点阵文字，0.2 #12 新增 http，0.1.10 新增 dom/ui，0.1.11 新增 app，0.1.14 新增 set/heap/date/log/args 并扩充 math/string/list/stats/json/csv |
| 工具链 | HiIDE 1.5.0（纯 Hi）、hip 2.4.1（纯 Hi 包管理）、HiStudio 0.1.6（Rust GUI IDE）（独立编号，不随编译器联动） |
| Result | `Result<T, E>` / `?` 错误传播 / `ok` / `err` / `unwrap_*`（0.2 #10） |
| 闭包 | `fn(T) -> R` 函数值 / lambda / 按值捕获 / 间接调用（0.2 #9） |
| HTTP | `stdlib/http.hi`：HTTP/1.1 解析 / 路由 / 中间件 / 响应 / 线程池 / 优雅退出（0.2 #12） |
| WASM | `hi` / `hic` 的 `web build` / `web run`：`wasm32-unknown-unknown` 目标 + C PAL（内存/格式化/数学）+ JS 胶水；纯计算/字符串/列表/dict/strbuf（0.2 #13） |
| Web 绑定/组件 | `stdlib/dom.hi` + `stdlib/ui.hi`：DOM/事件委托/存储/fetch/JS 互操作/信号组件/hash 路由/模板，自定义页面模板（0.2 #14 / 0.1.10） |
| APP 壳/原生桥 | `stdlib/app.hi` + `hi/hic app build/run` + `runtime/app/hi_app_shell.js`：manifest 权限、store/clipboard/fs 沙箱/notify、无壳降级（0.2 #15 / 0.1.11） |
| 交叉编译/移动端 | `hi/hic build --target`（Android ELF / iOS Mach-O）+ NDK/iOS sysroot + `app build --target android\|ios` 宿主工程与同步桥（0.2 #16 / 0.1.12） |
| 标准库扩充（0.1.14） | `set` 集合、`heap` 二叉堆/堆排序、`date` 日期换算、`log` 分级日志、`args` 参数解析；math/string/list/stats/json/csv 扩充 |
| 工具链（0.1.14） | `hip` 2.2.0（递归依赖 / hip.lock / `--frozen` / pack+verify / `versions`/`pin`/`active`/`outdated`）、HiIDE 1.4.0、HiStudio 0.1.4 |
| Windows 适配（0.1.14） | ✅ 原生 Windows x64（MSVC ABI）：`win32_compat.c` / `win32_curl.c` / `hi_shim.c` 兼容层与垫片，`hi` / `hic` 双端构建，17/17 回归通过 |
| 0.1.15 修复 | 结构体列表 `[S]` 一等化、`hi` 枚举 `match` 类型误报、`hic` 尾随逗号、`[[T]]` 嵌套列表；`0x` 十六进制字面量、跨行列表 |
| 0.1.15 配套 | HiStudio 0.1.5（默认编译器 0.1.15）、HiIDE 1.4.1（随包探测 0.1.15）、字节码链 0.1.15 复验 A == B（md5 `75c23f0a…`，206,972 B）；0.1.15 Windows PE64 当轮补建，当前包仅随带 0.1.19 `.exe` |
| 0.1.16 修复 | `match` 多分支/嵌套/多模式/自适应缩进重写；闭包 `fn (` 空格归一化修复 E10；`True`/`False` 别名；`print` 拒绝直接打印列表/结构体防乱码 |
| 0.1.17 修复 | 词法 `0b/0o/_`/`.5`/科学计数/单引号双端统一；复合位运算与 `str += str`；`ashr` 负数右移；`**` 返回 float；int→float 提升；`[str]` list_new 空串、`[bool]` True/False；下划线字段、K11 副作用、函数尾循环；切片/三元/字符串下标双端拒绝 |
| 0.1.19 修复与收敛 | 0.1.17 剩余 15 项双端差分（`tests/remaining_diff_0.1.17/`）与 `range` 2/3 参差异全部收敛（15/15 一致）；K10 转为 fixed（K1~K10 全 fixed）；E15 块级作用域双端对齐；常量下标越界双端编译期拒绝。当前无已知未收敛的常规双端差分 |
| 自举 | A→B→C→D，B==C==D，IR md5 `37d51f91db677b905029b24b63cc5ff8`（0.1.19 固定点，6,214,812 B）；字节码链 0.1.19 实测 A==B md5 `75c23f0a735a4edc79290a40f48fa175` |

**0.1.7 修复要点**：未定义函数改为编译期报错（E10）、注释行不再触发参数校验、
`print(f(x)[0])` 下标读取正确、字符串内 `.` 不再误判 float 数组、数组字面量的字符串元素生成合法 IR。

**0.1.6 修复要点**：`for x in [..]` 内联字面量、缺失模块明确报错、`read_file` 缺失文件不崩溃、
`main` 返回函数调用时的 i32 截断、启动器与本体重复注入 `extern`。

历史变更见 [`CHANGELOG.md`](../../CHANGELOG.md)。

## 16. 验证

```bash
python3 run_all.py                            # 全部回归（25 组）
python3 tests/verify_examples.py              # 34 个示例双端逐字
python3 tests/verify_stdlib_dual_v0.1.8.py    # 标准库 46 组
python3 tests/verify_hip_v2.4.1.py            # hip 2.4.1 全流程（34 场景 + 13 断言）
python3 tests/verify_hip_two_forms_2.4.1.py   # 站点两类包形态 42/42（双端逐字一致）
python3 tests/verify_package_requests_1.3.10.py # 包申请与审核 API 21/21
python3 tests/verify_spawn_objects_0.1.8.py   # spawn 传对象 8/8
python3 tests/verify_http_0.1.8.py            # HTTP 服务栈 40/40
python3 tests/verify_wasm_0.1.9.py            # WASM 目标 22/22
python3 tests/verify_web_0.1.10.py            # Web 绑定与组件 15/15（需 Node + Playwright Chromium）
python3 tests/verify_app_0.1.11.py            # APP 壳与原生桥 16/16（需 Node + Playwright Chromium）
python3 tests/verify_cross_0.1.12.py          # 交叉编译与移动端宿主 25/25（需 clang、javac、node）
python3 tests/verify_regress_0.1.14.py        # 0.1.14/0.1.15 编译器修复 13/13
python3 tests/verify_ide_0.1.14.py            # HiIDE 1.5.0 / HiStudio 0.1.6
python3 compiler/bytecode-chain/verify_bootstrap.py  # 字节码链 A == B（0.1.19 实测通过）
python3 tests/stdlib/verify_stdlib_0.1.17.py         # 0.1.17 新增 6 模块双端 + Python 差分
python3 tests/remaining_diff_0.1.17/run_check.py     # 验证原 15 项遗留差分已全部收敛（15/15 一致）
python3 tests/verify_regress_0.1.19.py               # 0.1.19 回归护栏（20/20）
python3 tests/verify_bootstrap_hic.py         # A→B→C→D 固定点
```

---

相关文档：

- [架构与自举链](../技术文档/架构与自举链.md)
- [语言规格说明](../技术文档/语言规格说明.md)
- [所有权与内存模型](../技术文档/所有权与内存模型.md)
- [并发编程指南](../技术文档/并发编程指南.md)
- [网络支持说明](../技术文档/网络支持说明.md)
- [HTTP 服务栈](../技术文档/HTTP服务栈.md)
- [WASM 目标与 Web 构建](../技术文档/WASM目标与Web构建.md)
- [Web 绑定与组件框架](../技术文档/Web绑定与组件框架.md)
- [APP 壳与原生桥](../技术文档/APP壳与原生桥.md)
- [泛型与 trait](../技术文档/泛型与trait.md)
- [hip 包管理指南](../技术文档/hip包管理指南.md)
- [标准库函数清单](标准库函数清单.md)
- [CHANGELOG](../../CHANGELOG.md)
