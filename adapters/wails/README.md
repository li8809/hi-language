# Wails 适配器（3.x）

本目录只提供**服务层**（`hi_service.go`），不包含 Wails 生成的前端骨架——
`wails.json`、`frontend/`、`main.go` 的 `wails.Run(...)` 参数都随 Wails 版本变化，
伪造一份反而会绑死版本。正确接法是让 Wails CLI 生成骨架，再把服务挂上去。

## 接入步骤

```sh
# 1. 生成骨架（在 adapters/wails 下）
wails3 init -n "Hi Studio" -t vanilla

# 2. 把 hi_service.go 放进生成的 main 包目录（通常就是本目录）

# 3. 在生成的 main.go 里注册服务
#    app := application.New(application.Options{
#        Services: []application.Service{
#            application.NewService(NewHiService()),
#        },
#    })

# 4. 放二进制与标准库（与 Electron 相同的布局）
mkdir -p bin stdlib
cp ../../bin/hi_v0.1.7  bin/hi
cp ../../bin/hic_v7.2   bin/hic
cp -r ../../stdlib/*    stdlib/

# 5. 编译
wails3 build
```

## 运行时约定

- `NewHiService()` 从**可执行文件所在目录**推导 `bin/` 与 `stdlib/`，所以打包时保持
  `可执行文件`、`bin/`、`stdlib/` 三者同级。
- `hi` / `hic` 两种命名都能命中（`hiBin()` 会依次试 `hi`、`hi_v0.1.7`）。
- `stdlib` 通过 `HI_STDLIB` 传给子进程，不改目标机环境。

## 状态

| 项 | 状态 |
| --- | --- |
| 服务层编译 | ✅ `go build` 通过（Go 1.21） |
| 命名兼容（hi / hi_v0.1.7） | ✅ |
| 端到端窗口 | ⬜ 需 `wails3` CLI 生成骨架后自测 |

`hic` 是 Rust 写的静态单文件（`hic_v7.2`，零运行时依赖），它自己会去找同目录的 `hic_v7.2_body`。
直接复制进 `bin/` 即可，无需任何运行时。桌面宿主默认不需要 hic，只保留 `hi` 也行。
