# hip —— Hi 包管理器 2.4.1

> `hip` 是 Hi 的**包管理器**，纯 Hi 编写（`tools/hip/hip_v2.4.1.hi`，1,983 行），
> 用 `hi` 或 `hic` 都能编译，两个编译器产出的行为逐字一致。
> 包就是目录，装进 `HIP_HOME/packages/<name>-<semver>/`；既支持离线目录/zip，也支持从官网类 PyPI 软件仓库联网安装。
>
> 2.4.1 在 2.3.0（按包名联网下载、SHA-256 校验、依赖联网解析、可配置仓库）基础上，
> 按官网实际存在的**两种包形态**精确分流安装（默认索引 `https://hi.hitools.org/api/packages`）：
> - **站点有源码**（`installMode = "site-code"`）：标准库及部分第三方库的完整代码就在本站，hip 直接从本站取完整代码；
> - **站点仅有记录**（`installMode = "source-link"`，代码不在本站）：本站只存元数据与 `source` 源码链接，hip 取索引数据后再从外部源码链接获取完整代码。
> 配套提供**后台包数据管理、公众申请添加与管理员审核**流程。

## 1. 设计原则

- **不侵入编译器**：只通过 `HI_STDLIB` 搜索路径对接，编译器不需要知道 `hip` 的存在。
- **纯 Hi 实现**：只用标准库（`string` / `path` / `env` / `dir` / `semver` / `toml`），自身就是 Hi 程序。
- **可脚本化**：`paths` / `resolve` / `active` 只输出一行结果，便于 `$(hip paths)` 这类 shell 组合。
- **双端一致**：`hi` 与 `hic` 编出的 `hip` 对同一命令输出相同文本、相同退出码。

## 2. 安装与编译

0.1.19 包中 Linux 无后缀为 **x86-64 ELF（hip 2.4.1）**；Windows `.exe` 随包仍为 **0.1.18 PE（hip 2.2.0）**，需按 `Windows适配说明.md` §1 在 Windows 环境重建为 2.4.1：

```bat
bin\hip_v2.4.1_hi.exe --version
bin\hip_v2.4.1_hic.exe --version
```

从源码构建（两行产物行为逐字一致）：

```bat
:: Windows（工程根目录）
set HI_STDLIB=%CD%\stdlib
bin\hi_v0.1.19.exe build tools\hip\hip_v2.4.1.hi -o bin\hip_v2.4.1_hi.exe
bin\hic_v0.1.19.exe   build tools\hip\hip_v2.4.1.hi -o bin\hip_v2.4.1_hic.exe
```

```bash
# Linux / macOS
HI_STDLIB=stdlib ./bin/hi_v0.1.19 build tools/hip/hip_v2.4.1.hi -o bin/hip_v2.4.1_hi
./bin/hic_v0.1.19            build tools/hip/hip_v2.4.1.hi -o bin/hip_v2.4.1_hic
```

`HIP_HOME` 决定包根目录，缺省 `$HOME/.hip`（Windows 为 `%USERPROFILE%\.hip`）：

```bat
set HIP_HOME=%USERPROFILE%\.hip     :: 默认值，可省
```

```bash
export HIP_HOME=$HOME/.hip        # 默认值，可省
```

## 3. 命令一览

| 命令 | 作用 |
|---|---|
| `hip new <name> [dir]` | 新建包：建目录 + `hip.toml` + 入口 `<name>.hi`（默认在当前目录生成 `./<name>/`） |
| `hip init [name] [dir]` | 只生成 `hip.toml`（目录已有清单则跳过） |
| `hip install <dir\|zip\|URL\|name[@ver]> [--frozen] [--path <dir>] [--index <url>] [--offline]` | 安装：支持本地目录、`.zip`、HTTP(S) URL 或仓库包名；**递归安装 `[dependencies]`（本机缺失时自动联网拉取）**；成功后写入当前目录 `hip.lock` |
| `hip remove <name> [version]` | 卸载指定版本；省略 `version` 删该包全部版本 |
| `hip list [--all]` | 列出已安装的「包名 版本」；`--all` 按包名分组显示全部版本与激活版本 |
| `hip info <name>` | 最高版本的信息：描述、入口、清单路径、激活版本、内容哈希、依赖列表 |
| `hip search <keyword>` | 在已安装包的名称与描述里做子串匹配 |
| `hip check [manifest]` | 校验清单：`name`/`version`/`entry` 齐全、入口文件存在、依赖是否已装 |
| `hip paths` | 输出每个包**激活版本**目录，**单行、冒号分隔**，直接喂 `HI_STDLIB` |
| `hip resolve <name> [constraint]` | 在已装版本里选出满足约束的最高版本，打印其入口 `.hi` 绝对路径 |
| `hip config [key] [value]` | 读写 `$HIP_HOME/config.txt`（`key=value` 行） |
| `hip doctor` | 环境自检：`HIP_HOME`、包目录、编译器版本、`./stdlib`、`HIP_PATH`、当前目录 `hip.lock` |
| `hip pack <dir> [-o out.zip]` | 把包目录打成 zip（包内顶层目录 `<name>-<version>/`），打印 sha256；缺省输出 `./<name>-<version>.zip` |
| `hip verify` | 按当前目录 `hip.lock` 校验已安装包的内容哈希（`OK` / `MISMATCH` / `MISSING`）；失败退出码 1 |
| `hip versions <name>` | 列出该包已安装的全部版本（按版本号升序） |
| `hip pin <name> <version>` | 指定激活版本，写入 `$HIP_HOME/pins.txt` |
| `hip active <name>` | 显示激活版本（pin 指定且存在则用它，否则最高版本）；无则 `NOTFOUND` |
| `hip outdated` | 对比当前目录 `hip.lock` 与各包激活版本，列出不一致项 |
| `hip --version` / `-V` / `-h` / `--help` | 版本与帮助 |

退出码：成功 `0`；`check` 校验失败 `1`；`install` 缺清单/缺依赖/`--frozen` 校验失败 `1`；
`verify` 哈希不一致或缺失 `1`；`pack` 缺目录/缺清单/缺 zip 命令 `1`；`pin` 版本未装 `1`；未知命令 `1`。

## 3.1 联网软件仓库（类 PyPI）

官网提供 `GET /api/packages`（与 `packages.html` 共用 `web/data/catalog.json`），`hip 2.4.1` 直接对接该索引：

```bash
# 安装最新版 / 精确版本 / semver 约束
hip install greet
hip install greet@0.1.0
hip install greet@^0.1.0

# 搜索仓库、查看当前仓库地址
hip search greet --remote
hip doctor

# 指定仓库或禁用联网
hip install greet --index http://127.0.0.1:18080/api/packages
hip install greet --offline
hip config index https://hi.hitools.org/api/packages
```

仓库地址优先级：`--index <url>` > 环境变量 `HIP_INDEX` > `$HIP_HOME/config.txt` 的 `index=` > 默认 `https://hi.hitools.org/api/packages`（官网域名 **hi.hitools.org**）。
索引对每个版本显式返回 `installMode`（`site-code` / `source-link`）、`hasCodeOnSite`、`url`、`siteFiles`、
`source`、`sourceType` 与 `sha256`；下载后先比对索引中的 `sha256` 再安装，不符即拒绝。
`repo` / `homepage` 仅作参考链接，不参与模式判定；未提供 `installMode` 的旧索引按 `url` / `siteFiles` / `source` 兼容推断。
`[dependencies]` 中的未装依赖先在本机 `--path` / `HIP_PATH` 查找，找不到时自动从同一仓库联网下载（含跨形态依赖）；`--frozen` 按 `hip.lock` 锁定版本校验，可复现安装。

## 3.2 站点两种包形态与安装分流

网站收录**标准库**（`stdlib.html` / `stdlib.json`，57 模块）与**第三方库**（`packages.html` / `/api/packages`），
包在站点上存在两种形态：

### 3.2.1 站点有源码（`installMode = "site-code"`，`hasCodeOnSite = true`）

完整代码就在本站（标准库与部分第三方库）。索引给出 `siteFiles` 或站内 `url`，hip **只从站点服务器**取完整代码：

| 站内提供形式 | 索引字段 | hip 处理 |
|---|---|---|
| zip / tar.gz 源码包 | `url`（相对路径或绝对 URL）+ `sha256` | 下载、校验 SHA-256、解压定位含 `hip.toml` 的包根 |
| 单个 `.hi` 源码文件 | `url` 指向 `.hi` + `sha256` | 下载校验后自动生成 `hip.toml` 包装成合法包目录 |
| 站内多文件清单 | `siteFiles: ["stdlib/foo/foo.hi", "stdlib/foo/hip.toml", ...]` | 逐个经 `GET /api/file?path=<相对路径>` 取回；清单不含 `hip.toml` 时按 `entry` 自动生成 |

### 3.2.2 站点仅有记录（`installMode = "source-link"`，`hasCodeOnSite = false`）

另有部分第三方库只在网站登记元数据（名称、版本、摘要、依赖）与**外部源码链接**，代码并不在网站上。
此时 `url` 为空、`source` 指向源码位置，hip 先从 `/api/packages?name=<name>` 取索引数据，再按 `source` 链接类型取得**完整代码**：

- **源码归档**（`.zip` / `.tar.gz` / `.tgz` / GitHub `archive` / `codeload`）：下载（若提供 `sha256` 则校验）并解压，自动定位含 `hip.toml` 的包根；
- **代码托管仓库**（GitHub / GitLab / Gitee / `git@` / `file://`）：`git clone --depth 1`，按版本尝试 `checkout <ver>` / `v<ver>`，GitHub 无 git 时回退 `codeload` zip；
- **单文件 Hi 源码**（`.hi` raw 链接）：下载源码并自动生成 `hip.toml` 包装为合法 hip 包目录。

两种形态安装成功后都会递归安装依赖、写入 `hip.lock`；`--offline` 同样生效，双编译器（`hi` / `hic`）输出逐字一致。
`hip search <kw> --remote` 会在结果中标注「站点有源码」或「站点仅有记录·源码链接」。

## 3.3 后台包数据管理、申请添加与管理员审核

- **后台直接维护**：管理员登录 `admin.html`，在「包数据管理」中新增、编辑或删除包记录，选择**站点形态**（`site-code` 站点有源码 / `source-link` 站点仅有记录），填写 `url` / `siteFiles` / `source` / `sha256` / `installMode`，通过 `/api/catalog` 热更新到线上快照；「上传与发布」仍可上传 zip 自动填写站点源码元数据。
- **公众申请**：任何人在 `packages.html`「申请添加软件包数据」选择站点形态，提交包名、版本、简介及对应数据（站点有源码填 `url` 或 `siteFiles`；站点仅有记录填外部 **源码链接 source**）与申请人信息，调用 `POST /api/package-requests`，进入 `pending` 待审核队列；联系方式仅管理员可见。
- **管理员审核**：在管理后台「包申请审核」中通过或拒绝。审核通过时由服务端将申请规整为标准 catalog 条目、写入正式目录快照（带乐观锁防覆盖），`/api/packages`、`packages.html` 与 `hip install <包名>` 立即生效；拒绝时可附审核意见。

## 4. 清单 `hip.toml` 与 `hip.lock`

`hip new` / `hip init` 生成的清单模板：

```toml
[package]
name = "greet"
version = "0.1.0"
description = ""
hi = ">=0.1.6"
entry = "greet.hi"

[dependencies]
```

| 键 | 必需 | 说明 |
|---|---|---|
| `package.name` | 是 | 包名，同时决定安装目录与 `use` 的模块名 |
| `package.version` | 是 | 语义化版本 `major.minor.patch` |
| `package.description` | 否 | `info` / `search` 显示 |
| `package.hi` | 否 | 编译器版本要求（当前仅记录，不强制校验） |
| `package.entry` | 是 | 相对清单的入口文件，通常 `<name>.hi` |
| `dependencies.<name>` | 否 | 依赖名 → 版本约束（由 `install` 递归解析安装） |

**锁文件 `hip.lock`**：`hip install` 成功后写入**当前工作目录**的 `hip.lock`。
每行一条记录，按包名排序：

```
<name> <version> <sha256>
```

- `<sha256>` 是包目录的**内容哈希**：`(cd <包目录> && find . -type f | LC_ALL=C sort | xargs -r sha256sum | sha256sum)`，
  即先按路径排序对每个文件求 sha256，再对「路径+哈希」整体求一次 sha256。
- 再次安装同名的其他版本/内容会覆盖对应行；安装依赖时依赖项也会各自写入一行（后写覆盖）。
- `hip.lock` 是**项目级**文件（跟当前目录走），建议把安装命令固定在项目根目录执行并提交到版本库。

## 5. 依赖递归安装

`hip install` 读取清单里的 `[dependencies]`，对每个依赖：

1. 若 `HIP_HOME/packages` 中已有满足约束的版本 → 跳过；
2. 否则在**依赖源码根**里找 `<root>/<name>/hip.toml`，读取其版本并检查满足约束：
   - 源码根优先取环境变量 `HIP_PATH`（冒号分隔多个根）；
   - 若未设置 `HIP_PATH`，回退读 `$HIP_HOME/.last_path`——由 `hip install ... --path <dir>` 写入
     （Hi 没有 `setenv`，所以用文件持久化上一次的 `--path`）；
3. 找到则**先递归安装其依赖、再安装自身**（后序，深度上限 16，超出报「依赖层级过深（可能存在循环依赖）」）；
4. 找不到源码则报错 `依赖未安装: <name> <约束>`，并提示用 `--path <dir>` 或先手工 `hip install`，整体失败（退出码 1）。

```bash
# 依赖放在 /tmp/mono 下（/tmp/mono/base、/tmp/mono/util ...）
HIP_PATH=/tmp/mono hip install /tmp/pk/greet
# 或写进 .last_path，之后同 home 下的 install 都能找到依赖源
hip install /tmp/pk/greet --path /tmp/mono
```

## 6. 打包分发与完整性校验（pack / install zip / verify）

**打包**（把包目录打成可分发 zip，并打印 sha256 供记录/比对）：

```bash
hip pack /tmp/pk/greet -o /tmp/out/greet-0.1.0.zip
# [hip] 已打包 greet 0.1.0 -> /tmp/out/greet-0.1.0.zip
# [hip] sha256 = <64位十六进制>
# [hip] 安装: hip install /tmp/out/greet-0.1.0.zip
```

zip 内顶层目录为 `<name>-<version>/`，`install` 对 zip 会先解压到临时目录，
自动定位含 `hip.toml` 的包根（先顶层，再一级子目录），再走与目录安装相同的递归流程。

**校验已安装包**（在含 `hip.lock` 的项目目录执行）：

```bash
hip verify
# OK greet 0.1.0
# OK base 1.0.0
# [hip] 校验完成: OK 2 | 失败 0
```

每个包输出 `OK <name> <version>`、`MISMATCH <name> <version>`（内容被改动）或
`MISSING <name> <version>`（已卸载）；有失败项退出码 `1`。

## 7. 可复现安装（`--frozen`）

`hip install <dir|zip> --frozen` 是**只校验不写锁**的模式，适合 CI 复现：

- 不修改 `hip.lock`；
- 对当前包（及其依赖）逐项检查：`hip.lock` 必须有该包记录、版本一致、**源码内容哈希与锁一致**；
  任一不满足立即失败退出码 `1`（不会复制安装）；
- 全部通过才复制安装，并打印 `[hip] frozen 校验通过: <name> <version> -> <dest>`。

```bash
# 首次：正常安装并生成 hip.lock
hip install ./pk/greet --path ./pk
# 之后任意机器/CI：按锁校验并安装
hip install ./pk/greet --path ./pk --frozen
# 若源码被改动（哈希不符）或版本号变化：失败退出码 1，提示期望/实际哈希
```

## 8. 版本管理

一个包可以并存多个版本：`$HIP_HOME/packages/<name>-<ver>/`。

```bash
hip versions greet            # 0.1.0 / 1.0.0 / 1.2.0
hip list                      # 列出所有「包名 版本」
hip list --all                # greet 激活= 1.2.0 已装=[ 0.1.0, 1.0.0, 1.2.0 ]
hip active greet              # 1.2.0
hip pin greet 1.0.0           # 写 pins.txt，激活版本切到 1.0.0
hip active greet              # 1.0.0
hip outdated                  # 对比当前目录 hip.lock：greet lock= 1.2.0 active= 1.0.0
hip paths                     # 每个包输出其「激活版本」目录（pin 生效）
hip remove greet 0.1.0        # 删单个版本
hip remove greet              # 删该包全部版本
```

- **激活版本规则**：`pins.txt` 中指定且该版本目录存在 → 用它；否则用最高已安装版本（`sort -V`）。
- `paths` / `list --all` / `info` 的 `active` / `outdated` 都遵循激活版本。
- `resolve <name> [constraint]` 不遵循 pin，始终在已装版本里挑满足约束的最高版本；
  无匹配输出 `NOTFOUND`；版本约束语法由 `stdlib/semver.hi` 提供：`^1.2.0`、`~1.2.0`、`>=1.0.0`、`*`、精确 `1.2.0`。

## 9. 与编译器对接

`use "name"` 的解析顺序（Rust `hi` 与 `hic` 一致）：

1. 源文件所在目录
2. `HI_STDLIB` 里列出的每个目录（`:` 分隔，按顺序）
3. 当前工作目录的 `stdlib/`
4. 当前工作目录

所以把 `hip paths` 拼在 `stdlib` 前面，宿主程序就能 `use` 已安装的包：

```bash
HI_STDLIB="$(hip paths):stdlib" ./bin/hi_v0.1.19 run app.hi
HI_STDLIB="$(hip paths):stdlib" ./bin/hic_v0.1.19  run app.hi

# 也可以直接用 resolve 拿到入口文件路径
HI_STDLIB="stdlib" ./bin/hi_v0.1.19 run "$(hip resolve greet '^1.0.0')"
```

## 10. 端到端示例

```bash
export HIP_HOME=/tmp/hipdemo

# 1) 造一个依赖包 base 和主包 greet
hip new base /tmp/pk
hip new greet /tmp/pk
# /tmp/pk/greet/hip.toml 的 [dependencies] 写一行： base = "^1.0.0"

# 2) 写实现
cat > /tmp/pk/base/base.hi <<'EOF'
def base_ver() -> str:
    return "base 0.1.0"
EOF
cat > /tmp/pk/greet/greet.hi <<'EOF'
use "base"

def hello_of(who: str) -> str:
    return concat("hi ", concat(who, concat(" (", concat(base_ver(), ")"))))
EOF

# 3) 递归安装（自动先装 base 再装 greet）并生成 hip.lock
cd /tmp/project && hip install /tmp/pk/greet --path /tmp/pk
# [hip] 已安装 base 0.1.0 -> /tmp/hipdemo/packages/base-0.1.0
# [hip] 已更新 hip.lock: base 0.1.0 <hash>
# [hip] 已安装 greet 0.1.0 -> /tmp/hipdemo/packages/greet-0.1.0
# [hip] 已更新 hip.lock: greet 0.1.0 <hash>

# 4) 使用
cat > app.hi <<'EOF'
use "greet"

def main():
    print(hello_of("hip"))
EOF
HI_STDLIB="$(hip paths):stdlib" ../../bin/hi_v0.1.19 run app.hi   # hi hip (base 0.1.0)

# 5) 校验与打包
hip verify
hip pack /tmp/pk/greet -o greet-0.1.0.zip
```

`info` / `resolve` 实测输出：

```
$ hip info greet
name        = greet
version     = 1.2.0
description = greeting helper
entry       = greet.hi
manifest    = /tmp/hipdemo/packages/greet-1.2.0/hip.toml
entry_file  = OK
active      = 1.2.0
hash        = <sha256>
dependencies:
  - base = ^1.0.0

$ hip resolve greet "^1.0.0"
/tmp/hipdemo/packages/greet-1.2.0/greet.hi
```

## 11. 实现要点（读源码前先看这里）

| 机制 | 说明 |
|---|---|
| 包目录命名 | `<name>-<semver>`，`list` / `paths` / `resolve` / `versions` 都靠拆 `-` 得到版本 |
| 版本排序 | `ver_list` 经垫片 `hi_shim_dir_list` 列目录后在 Hi 内按 semver 排序（不再依赖 `ls \| grep \| sort -V`） |
| 清单解析 | `toml_get(file, section, key)`，只读不写，保留注释与顺序 |
| 目录复制 | 垫片 `hi_shim_copy_tree`（Windows 宽字符递归复制，含隐藏文件；POSIX 亦走同一垫片） |
| 内容哈希 | 垫片 `hi_shim_walk_files` 递归列文件 + `hi_shim_sha256_file` 逐文件摘要 + 纯 Hi `sha256_hex` 合成总哈希（不依赖 `find`/`sha256sum`） |
| 锁文件写入 | 读旧 `hip.lock` → 覆盖同名行 → 插入排序按 name → 整文件重写 |
| 锁文件校验 | `--frozen` 校验版本 + 哈希且不写锁；`verify` 校验已安装目录哈希；`outdated` 只比版本 |
| `--path` 持久化 | 写 `$HIP_HOME/.last_path`；`_dep_roots` 先读 `HIP_PATH` 再回退它 |
| 卸载 | 单版本 / 全版本均用垫片 `hi_shim_remove_all` 递归删除（`rm -rf` 等价） |
| 所有权 | 多用 `clone` 传参；释放只针对自己 `concat` 产生的临时串 |

## 12. 已知限制

- **仓库可用性依赖 `/api/packages`**：联网安装默认对接官网 `https://hi.hitools.org/api/packages`，
  可用 `--index` / `HIP_INDEX` / `hip config index` 指向自有或本地镜像；`--offline` 可完全禁用联网。
  本地分发仍可用 `pack` 产出的 zip。
- **依赖约束只校验版本**：`--path`/`HIP_PATH` 下同名的多个版本目录只取 `<root>/<name>`；
  依赖源不含多版本子目录布局。
- **哈希是完整性校验，不是来源签名**：索引的 `sha256` 与 `verify`/`--frozen` 的内容指纹能发现篡改/漂移，但不提供第三方签名认证。
- **`pack` 输出 zip 非确定性**：zip 内含文件 mtime，内容相同但两次打包字节/外层 zip 的 sha256 可能不同；
  锁里记录的是包目录内容哈希（确定性），不是 zip 的哈希。
- **Windows**：已原生适配，不再依赖 `sh`——`dir` / `env` / 目录复制 / 递归删除 / 文件遍历 / sha256 / zip / unzip 全部走编译器自动附带的 `hi_shim.c` 垫片（`unzip` / `zip` 调系统 `C:\Windows\System32\tar.exe`）；`/tmp` 路径映射为 `C:\tmp`；中文路径可用（宽字符 API）；随包预编译产物为 `bin\hip_v2.2.0_hi.exe` 与 `bin\hip_v2.2.0_hic.exe`（Windows 重建后为 `hip_v2.4.1_*_hi/hic.exe`），`tests/verify_hip_v2.4.1.py` 34 场景双端一致 + 13 项断言通过（路径断言按 `/` 归一）。
- 包名与版本号不做严格字符校验，建议只用小写字母、数字、`-`、`_`。
