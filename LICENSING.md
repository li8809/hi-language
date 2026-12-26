# 许可证说明（LICENSING）

本项目采用 **GPL + MPL 双许可 + 商业授权**：开源部分彻底开源（含开源商用免费），闭源分发需单独取得商业授权，社区贡献通过 CLA 打通双许可。

## 一、各组件许可证

| 组件 | 许可证 | SPDX 标识符 |
| --- | --- | --- |
| Hi 编译器（`compiler/`、`bin/hi_*`、`bin/hic_*`） | GNU GPL v3 或更高版本 | `GPL-3.0-or-later` |
| Hi IDE（`ide/`、`tools/`、`adapters/`） | GNU GPL v3 或更高版本 | `GPL-3.0-or-later` |
| Hi 标准库（`stdlib/`） | Mozilla Public License 2.0 | `MPL-2.0` |
| Hi 语言规范与文档（`docs/`） | Creative Commons BY 4.0 | `CC-BY-4.0` |
| 闭源商业授权 | 单独签署的商业许可协议 | `LicenseRef-Commercial` |

- 许可证全文：[`LICENSE`](LICENSE)（GPL-3.0）、[`LICENSE-MPL-2.0`](LICENSE-MPL-2.0)、[`LICENSE-CC-BY-4.0`](LICENSE-CC-BY-4.0)。
- 标准库使用 MPL-2.0 而非 GPL-3.0：MPL-2.0 为文件级 copyleft，修改标准库文件须开源该文件，但用 Hi 编写的商业程序链接它不被传染。

## 二、核心条款边界

| 场景 | 结论 |
| --- | --- |
| 免费使用、修改、以开源方式商用 | 允许，无需授权 |
| 基于 Hi 代码的分支 / 第三方版本 | 允许，须同证开源（编译器/IDE 按 GPL、标准库按 MPL），不得自行闭源 |
| **闭源**分发或闭源改版 | 须取得商业授权：`hi@hitools.org` |
| 用 Hi 编译器编译出的程序 | 不受 GPL 传染，许可证由作者自定 |
| 自己改 / 公司内部用、不分发 | 无需公开源码（copyleft 仅在分发时触发） |
| 第三方从零实现 Hi 的库或工具 | 不受约束，可自定许可甚至闭源商用；不并入主仓库 |
| 第三方库收编为官方标准库 | 才需并入 `hi-stdlib`、签 CLA、统一 MPL-2.0 |

## 三、对外口径

> Hi compiler and IDE are licensed under GPL-3.0-or-later; the Hi standard library is licensed under MPL-2.0; the language specification is licensed under CC-BY-4.0. All components are free to use, including for commercial purposes, provided modifications and derivative works are released under the same open-source terms. A separate commercial license is required for closed-source distribution; contact hi@hitools.org. Programs compiled with the Hi compiler are not covered by the GPL.

## 四、配套规则

1. **CLA**：见 [`CLA.md`](CLA.md)。贡献者保留版权，授予维护者全球、永久、非独占、免版税的再许可权。
2. **商标保留**：见 [`TRADEMARKS.md`](TRADEMARKS.md)。「Hi」名称与 Logo 不受开源许可授权。
3. **依赖审查**：见 [`NOTICE`](NOTICE)。只使用允许闭源商业再分发的依赖，并逐项列清。
4. **官网口径**：站点仅放文档、下载与一句 `Commercial licensing: hi@hitools.org`；报价与交易页放站外。

## 五、网站（`web/`）说明

`web/` 为 Hi 语言官方网站与文档站源码（Vercel 与 VPS 共用同一份代码），随编译器项目按 GPL-3.0-or-later 发布；其站点内容（文档、下载清单）以 `docs/` 与 `web/content/` 为准。
