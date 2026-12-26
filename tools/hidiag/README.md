# hidiag —— 结构化诊断（给生成器吃）

把 `hi` / `hic` 的一行行中文诊断转成 JSON，解决两个实际问题：

1. **机器可读**：`{code, severity, file, line, col, message, hint}`，可直接喂给代码生成模型做自修正。
2. **补全语义**：`hic` 的部分诊断（如 `E9`）不带行号，本工具会按关键字回源码定位；
   常见错误附「可机械执行的修复建议」，模型会照抄提示，写得越具体越好。

## 用法

```bash
python3 tools/hidiag/hidiag.py check  examples/test_easy.hi          # 文本
python3 tools/hidiag/hidiag.py check  examples/test_easy.hi --json   # JSON
python3 tools/hidiag/hidiag.py build  a.hi --json
python3 tools/hidiag/hidiag.py check  a.hi --compiler hic            # 用自举编译器
```

退出码：`0` 通过、`1` 有诊断、`2` 工具自身出错。

## JSON 结构

```json
{
  "ok": false,
  "compiler": "hi",
  "compiler_version": "hi 0.1.8",
  "exit_code": 1,
  "error_count": 1,
  "diagnostics": [
    {
      "severity": "error",
      "code": "E_TYPE",
      "compiler_kind": "类型错误",
      "line": 2,
      "col": 5,
      "message": "返回类型不匹配：期望 int，实际 str",
      "hint": "返回类型与签名不符：检查 return 的值类型，或修改 def 的 -> 标注",
      "raw": "[类型错误] 第2行第5列: 返回类型不匹配：期望 int，实际 str"
    }
  ]
}
```

错误码映射：`语法错误`→`E_SYNTAX`、`类型错误`→`E_TYPE`、`所有权错误`→`E_OWNERSHIP`、
`IO错误`→`E_IO`、`代码生成错误`→`E_CODEGEN`；`hic` 原生码（`E9` 等）原样保留；
后端（clang/LLVM）错误统一为 `E_BACKEND`；未识别行保留为 `E_UNPARSED`，不丢信息。

## 现状边界

- 编译器**只报第一个错误**，本工具无法变出更多——要一次报全需要改编译器的错误恢复。
- 定位精度取决于编译器：`hi` 给行列号，`hic` 多数只给行或什么都不给。
- 这是外部包装，不修改编译器，因此不影响自举固定点。
