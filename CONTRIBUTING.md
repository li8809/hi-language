# 贡献指南（CONTRIBUTING）

欢迎为 Hi 语言提交问题报告与代码贡献。提交前请阅读 [`LICENSING.md`](LICENSING.md) 与 [`CLA.md`](CLA.md)。

## 许可证与 CLA

- 编译器、IDE、工具链与运行时：**GPL-3.0-or-later**
- 标准库（`stdlib/`）：**MPL-2.0**（文件级 copyleft；修改标准库文件须开源该文件）
- 语言规范与文档（`docs/`）：**CC-BY-4.0**
- 闭源商业再分发需单独取得商业授权（`hi@hitools.org`）
- 提交贡献即视为同意 [`CLA.md`](CLA.md)：保留您的版权，同时授予维护者在 GPL-3.0-or-later / MPL-2.0 与闭源商业许可下的再许可权

## 新增依赖

仅接受 MIT / BSD / Apache-2.0 / MPL-2.0 / LGPL 等允许闭源商业再分发的依赖；新增依赖须同步更新 [`NOTICE`](NOTICE)。

## 开发约定

- 编译器与标准库改动须通过 `python3 run_all.py` 全量回归；提交前后在 PR 中附结果摘要。
- 网站改动：修改 `web/src/sitegen.hi` 或 `docs/` 后，用 `hi_v0.1.18` 与 `hic_v0.1.18` 双端重建并确认 `web/` 输出逐字节一致，再执行 `node web/scripts/build-manifest.mjs`。
- 不要提交 `target/`、`__pycache__` 等构建产物；大型二进制通过发布包分发。

## 报告问题

请尽量附最小复现 `.hi` 文件、`hi --version` / `hic --version`、操作系统与期望/实际输出。
