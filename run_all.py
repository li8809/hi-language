#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Hi 一键全量回归。

二十一组：
  1. 示例        examples/*.hi 双端输出逐字一致
  2. 标准库      tests/verify_stdlib_dual_v0.1.8.py（51 模块基础用例，含 set/heap/date/log/args）
  3. 差分        tests/verify_diff_cases.py（20 个边界小程序）
  4. hip         tests/verify_hip_v2.4.1.py（依赖递归/锁/打包/冻结/版本管理，双端一致）
  5. 自举        tests/verify_bootstrap_hic.py（A→B→C→D 固定点）
  6. 已知缺陷    tests/verify_known_issues_0.1.8.py（K1~K10 状态追踪）
  7. 原生类型    tests/verify_native_types_0.1.8.py（0.2 dict/strbuf 功能 + 隔离 + 10 万键基准）
  8. 闭包        tests/verify_closures_0.1.8.py（0.2 #9 闭包 / 一等函数 / 间接调用，6 组用例）
  9. Result      tests/verify_result_0.1.8.py（0.2 #10 Result<T,E> / ? 错误传播，7 组用例）
 10. Spawn对象   tests/verify_spawn_objects_0.1.8.py（0.2 #11 spawn 传 str/[T]/struct，8 组用例）
 11. HTTP        tests/verify_http_0.1.8.py（0.2 #12 HTTP 服务栈 + 路由/中间件/线程池/优雅退出，离线+实时共 40 项）
 12. WASM        tests/verify_wasm_0.1.9.py（0.1.9 / #13 WASM 目标 + web build，双端 wasm 运行与 native 逐字一致）
 13. Web         tests/verify_web_0.1.10.py（0.1.10 / #14 Web 绑定层 + 组件框架：Node 导出 + Chromium DOM/事件/信号/路由/fetch/存储 + Todo 示例，双端一致）
 14. App         tests/verify_app_0.1.11.py（0.1.11 / #15 APP 壳 + 原生桥：manifest 权限、原生调用全量、fs 沙箱、无壳降级、notes 示例、app run，双端一致）
 15. Cross       tests/verify_cross_0.1.12.py（0.1.12 / #16 交叉编译 + 移动端宿主：双端 --target 出 ELF/Mach-O 对象、NDK/iOS sysroot、app --target android/ios 工程与桥）
 16. Regress     tests/verify_regress_0.1.14.py（0.1.13 K12~K17 / 标准库修复 / 退出码双端一致）
 17. IDE         tests/verify_ide_0.1.14.py（HiIDE 1.5.0 撤销/重命名/格式化双端会话一致 + HiStudio 0.1.6）
 18. Regress016  tests/verify_regress_0.1.16.py（0.1.16 match/闭包 fn ( 空格/True 别名/print 类型安全）
 19. CGoPyStd     tests/stdlib/verify_cgo_py_diff.py（新增 url/ini/deque/bisect/text/hmac 双端一致 + Python 标准库差分）
 20. Stdlib0117   tests/stdlib/verify_stdlib_0.1.17.py（0.1.17 新增 base32/fnmatch/fractions/calendar/difflib/primes 双端+Python 差分）
 21. Regress018   tests/verify_regress_0.1.18.py（0.1.18 剩余 15 项差分收敛 + range 1~3 参 + 后端 continue 目标修复）

注意：第 6 组断言的是「缺陷当前形态」。某条被修复后本组会失败，
      这是有意的提醒——请人工确认后更新该脚本的期望。

用法：
    python3 run_all.py                # 全跑
    python3 run_all.py --skip-boot    # 跳过自举（约 3~5 分钟）
    python3 run_all.py --only hip     # 只跑某一组
"""
import argparse
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent
PY = sys.executable

GROUPS = [
    ("examples", "示例", [PY, "tests/verify_examples.py"]),
    ("stdlib", "标准库", [PY, "tests/verify_stdlib_dual_v0.1.8.py"]),
    ("diff", "差分", [PY, "tests/verify_diff_cases.py"]),
    ("hip", "hip 2.4.1", [PY, "tests/verify_hip_v2.4.1.py"]),
    ("bootstrap", "自举", [PY, "tests/verify_bootstrap_hic.py"]),
    ("known", "已知缺陷", [PY, "tests/verify_known_issues_0.1.8.py"]),
    ("native", "原生类型", [PY, "tests/verify_native_types_0.1.8.py"]),
    ("closure", "闭包", [PY, "tests/verify_closures_0.1.8.py"]),
    ("result", "Result", [PY, "tests/verify_result_0.1.8.py"]),
    ("spawn", "Spawn对象", [PY, "tests/verify_spawn_objects_0.1.8.py"]),
    ("http", "HTTP", [PY, "tests/verify_http_0.1.8.py"]),
    ("wasm", "WASM", [PY, "tests/verify_wasm_0.1.9.py"]),
    ("web", "Web", [PY, "tests/verify_web_0.1.10.py"]),
    ("app", "App", [PY, "tests/verify_app_0.1.11.py"]),
    ("cross", "Cross", [PY, "tests/verify_cross_0.1.12.py"]),
    ("regress", "Regress", [PY, "tests/verify_regress_0.1.14.py"]),
    ("regress016", "Regress016", [PY, "tests/verify_regress_0.1.16.py"]),
    ("ide", "IDE", [PY, "tests/verify_ide_0.1.14.py"]),
    ("stdlib-cgo-py", "CGoPyStd", [PY, "tests/stdlib/verify_cgo_py_diff.py"]),
    ("stdlib-0117", "Stdlib0117", [PY, "tests/stdlib/verify_stdlib_0.1.17.py"]),
    ("regress018", "Regress018", [PY, "tests/verify_regress_0.1.18.py"]),
    ("regress019", "Regress019(15项缺陷)", [PY, "tests/verify_regress_0.1.19.py"]),
    ("hipremote", "hip2.4.1联网仓库", [PY, "tests/verify_hip_remote_2.4.1.py"]),
    ("hiptwoforms", "hip2.4.1两类站点包形态", [PY, "tests/verify_hip_two_forms_2.4.1.py"]),
    ("pkgrequests", "网站1.3.10包申请审核", [PY, "tests/verify_package_requests_1.3.10.py"]),
]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--skip-boot", action="store_true", help="跳过自举组（耗时最长）")
    ap.add_argument("--only", default="", help="只跑指定组：examples/stdlib/diff/hip/bootstrap/known/native/closure/result/spawn/http/wasm/web/app/cross/regress/regress016/ide/stdlib-cgo-py")
    ap.add_argument("-v", "--verbose", action="store_true")
    a = ap.parse_args()

    groups = [g for g in GROUPS if not (a.skip_boot and g[0] == "bootstrap")]
    if a.only:
        groups = [g for g in groups if g[0] == a.only]
        if not groups:
            print(f"[错误] 未知组: {a.only}")
            return 2

    print(f"== Hi 回归（{len(groups)} 组）根目录: {ROOT}")
    results = []
    for key, label, cmd in groups:
        print(f"\n---- [{label}] {' '.join(cmd)}")
        if a.verbose:
            cmd = cmd + ["-v"]
        r = subprocess.run([str(c) for c in cmd], cwd=str(ROOT))
        results.append((label, r.returncode))

    print("\n== 汇总")
    width = max(len(l) for l, _ in results)
    failed = 0
    for label, rc in results:
        mark = "通过" if rc == 0 else f"失败(rc={rc})"
        if rc != 0:
            failed += 1
        print(f"  {label.ljust(width)}  {mark}")
    print(f"== {'全部通过' if failed == 0 else f'{failed} 组失败'}（{len(results) - failed}/{len(results)}）")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
