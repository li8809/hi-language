#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""hip 2.4.1 联网仓库（类 PyPI）双端回归。

模拟官网 /api/packages + downloads/packages/*.zip，覆盖：
  - 按包名安装最新版 / 精确版本 / semver 约束；
  - 下载 zip 的 SHA-256 校验；
  - 依赖自动联网递归安装；
  - --offline、HIP_INDEX、hip config index、--index 优先级；
  - hip search --remote、hip doctor、原有 URL 安装兼容；
  - hi 与 hic 双编译器产物行为一致。

用法：
    python3 tests/verify_hip_remote_2.4.1.py [-v]
"""
import argparse
import hashlib
import http.server
import json
import os
import re
import shutil
import socketserver
import subprocess
import sys
import tempfile
import threading
import zipfile
from pathlib import Path
from urllib.parse import urlparse, parse_qs

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "tools" / "hip" / "hip_v2.4.1.hi"
BIN = ROOT / "bin"
EXT = ".exe" if os.name == "nt" else ""
HI = BIN / ("hi_v0.1.19" + EXT)
HIC = BIN / ("hic_v0.1.19" + EXT)


class RepoState:
    def __init__(self, root: Path):
        self.root = root
        self.files = root / "files"
        (self.files / "downloads" / "packages").mkdir(parents=True)
        self.packages = []
        self.bad_sha = set()

    def add(self, name, ver, deps=None, summary=None, entry=None):
        entry = entry or (name + ".hi")
        d = self.root / "stage" / f"{name}-{ver}"
        d.mkdir(parents=True, exist_ok=True)
        (d / "hip.toml").write_text(
            '[package]\nname = "%s"\nversion = "%s"\ndescription = "%s"\n'
            'hi = ">=0.1.6"\nentry = "%s"\n\n[dependencies]\n%s'
            % (name, ver, summary or (name + " " + ver), entry,
               "".join('%s = "%s"\n' % (k, v) for k, v in (deps or {}).items())),
            encoding="utf-8")
        (d / entry).write_text('def main():\n    print("%s %s")\n' % (name, ver), encoding="utf-8")
        zrel = "downloads/packages/%s-%s.zip" % (name, ver)
        zpath = self.files / zrel
        with zipfile.ZipFile(zpath, "w", zipfile.ZIP_DEFLATED) as z:
            z.write(d / "hip.toml", f"{name}-{ver}/hip.toml")
            z.write(d / entry, f"{name}-{ver}/{entry}")
        item = {
            "id": f"{name}-{ver}",
            "kind": "package",
            "name": name,
            "version": ver,
            "summary": summary or (name + " " + ver),
            "entry": entry,
            "filename": f"{name}-{ver}.zip",
            "url": zrel,
            "size": zpath.stat().st_size,
            "sha256": hashlib.sha256(zpath.read_bytes()).hexdigest(),
            "latest": False,
            "publishedAt": "2026-12-26",
        }
        self.packages.append(item)
        return item

    def mark_latest(self):
        by_name = {}
        for p in self.packages:
            by_name.setdefault(p["name"], []).append(p)
        for items in by_name.values():
            items.sort(key=lambda x: [int(n) for n in re.findall(r"\d+", x["version"])])
            for p in items:
                p["latest"] = False
            items[-1]["latest"] = True

    def query(self, qs):
        name = (qs.get("name") or [""])[0].strip().lower()
        ver = (qs.get("version") or [""])[0].strip()
        q = (qs.get("q") or [""])[0].strip().lower()
        items = [dict(p) for p in self.packages]
        for p in items:
            if p["name"] in self.bad_sha:
                p["sha256"] = "0" * 64
        if name:
            hits = [p for p in items if p["name"].lower() == name and (not ver or p["version"] == ver)]
            if not hits:
                return 404, {"ok": False, "error": {"code": "PACKAGE_NOT_FOUND"}}
            hits.sort(key=lambda x: [int(n) for n in re.findall(r"\d+", x["version"])], reverse=True)
            latest = next((p for p in hits if p["latest"]), hits[0])
            if ver:
                latest = hits[0]
            return 200, {"ok": True, "name": latest["name"], "latest": latest,
                         "versions": hits, "versionCount": len(hits)}
        if q:
            items = [p for p in items if q in (p["name"] + " " + p["summary"]).lower()]
        by_name = {}
        for p in items:
            by_name.setdefault(p["name"], []).append(p)
        summary = [sorted(v, key=lambda x: [int(n) for n in re.findall(r"\d+", x["version"])], reverse=True)[0]
                   for v in by_name.values()]
        summary.sort(key=lambda x: x["name"])
        return 200, {"ok": True, "count": len(summary), "totalVersions": len(items),
                     "packages": summary, "all": items}


class RepoHandler(http.server.BaseHTTPRequestHandler):
    def log_message(self, fmt, *args):
        pass

    def do_GET(self):
        u = urlparse(self.path)
        qs = parse_qs(u.query)
        if u.path == "/api/packages":
            code, obj = self.server.state.query(qs)
            body = json.dumps(obj, ensure_ascii=False).encode("utf-8")
            self.send_response(code)
            self.send_header("Content-Type", "application/json; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return
        rel = u.path.lstrip("/")
        f = self.server.state.files / rel
        if f.is_file():
            body = f.read_bytes()
            self.send_response(200)
            self.send_header("Content-Type", "application/zip")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
        else:
            body = b"not found"
            self.send_response(404)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)


class RepoServer(socketserver.ThreadingTCPServer):
    allow_reuse_address = True
    daemon_threads = True


def cmp_version(a, b):
    pa = [int(n) for n in re.findall(r"\d+", a)]
    pb = [int(n) for n in re.findall(r"\d+", b)]
    return (pa > pb) - (pa < pb)


def build(binary, out, env):
    return subprocess.run([str(HI if binary == "hi" else HIC), "build", str(SRC), "-o", str(out)],
                          cwd=str(ROOT), env=env, capture_output=True, text=True, timeout=300)


def run(binary, args, cwd, home, env, extra=None):
    e = dict(env, HIP_HOME=str(home))
    e.pop("HIP_PATH", None)
    if extra:
        e.update(extra)
    return subprocess.run([str(binary)] + args, cwd=str(cwd), env=e,
                          capture_output=True, text=True, timeout=120)


def norm(s):
    s = re.sub(r"[0-9a-f]{64}", "<HASH>", s)
    s = re.sub(r"hip_repo_[A-Za-z0-9_]+", "<TMP>", s)
    s = re.sub(r"/tmp/hip_repo_[^\s]+", "<TMP>", s)
    s = re.sub(r"home_hic?", "<HOME>", s)
    return s.replace("\\", "/").strip()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("-v", "--verbose", action="store_true")
    args = ap.parse_args()
    env = dict(os.environ, HI_STDLIB=str(ROOT / "stdlib"))
    passed, failed = [], []

    def check(tag, cond, detail=""):
        (passed if cond else failed).append(tag)
        print(("  [OK] " if cond else "  [FAIL] ") + tag + ((" | " + detail[:260]) if (detail and (args.verbose or not cond)) else ""))

    with tempfile.TemporaryDirectory(prefix="hip_remote_") as td:
        td = Path(td)
        state = RepoState(td / "repo")
        state.add("greet", "0.1.0", summary="官方示例包：问候")
        state.add("greet", "0.2.0", summary="官方示例包：问候与文本工具")
        state.add("liba", "1.0.0", summary="底层库 a")
        state.add("libb", "1.1.0", deps={"liba": ">=1.0.0"}, summary="中间库 b")
        state.add("app", "0.2.0", deps={"libb": ">=1.0.0"}, summary="依赖联网演示应用")
        state.mark_latest()
        httpd = RepoServer(("127.0.0.1", 0), RepoHandler)
        httpd.state = state
        port = httpd.server_address[1]
        th = threading.Thread(target=httpd.serve_forever, daemon=True)
        th.start()
        index = f"http://127.0.0.1:{port}/api/packages"
        dl = f"http://127.0.0.1:{port}/downloads/packages/greet-0.1.0.zip"
        try:
            binaries = {}
            for tag, compiler in [("hi", HI), ("hic", HIC)]:
                out = td / f"hip230_{tag}"
                b = build(tag, out, env)
                check(f"{tag} 编译 hip_v2.4.1.hi", b.returncode == 0, (b.stdout + b.stderr))
                if b.returncode == 0:
                    binaries[tag] = out
            if len(binaries) < 2:
                print("编译失败，终止")
                return 1

            outputs = {}
            for tag, binary in binaries.items():
                print(f"\n=== {tag} 联网仓库场景 ===")
                work = td / f"work_{tag}"
                home = td / f"home_{tag}"
                work.mkdir(exist_ok=True)
                home.mkdir(exist_ok=True)

                r = run(binary, ["--version"], work, home, env)
                check(f"{tag} 版本横幅", r.returncode == 0 and "hip 2.4.1" in r.stdout and "Hi 0.1.19" in r.stdout, r.stdout + r.stderr)

                # 1. 按包名安装最新版
                r = run(binary, ["install", "greet", "--index", index], work, home, env)
                ok = r.returncode == 0 and (home / "packages" / "greet-0.2.0" / "hip.toml").exists() and "SHA-256 校验通过" in r.stdout
                check(f"{tag} 按包名安装最新版", ok, r.stdout + r.stderr)
                outputs[(tag, "install_latest")] = norm(r.stdout)
                lock = (work / "hip.lock").read_text(encoding="utf-8")
                check(f"{tag} hip.lock 记录 greet 0.2.0", "greet 0.2.0" in lock, lock)

                # 2. 精确版本
                r = run(binary, ["install", "greet@0.1.0", "--index", index], work, home, env)
                check(f"{tag} 精确版本 greet@0.1.0", r.returncode == 0 and (home / "packages" / "greet-0.1.0" / "hip.toml").exists(), r.stdout + r.stderr)

                # 3. semver 约束
                r = run(binary, ["install", "greet@^0.1.0", "--index", index], work, home, env)
                check(f"{tag} semver 约束 ^0.1.0", r.returncode == 0 and (home / "packages" / "greet-0.1.0" / "hip.toml").exists(), r.stdout + r.stderr)

                # 4. 依赖自动联网递归安装
                r = run(binary, ["install", "app", "--index", index], work, home, env)
                ok = (r.returncode == 0 and
                      (home / "packages" / "app-0.2.0" / "hip.toml").exists() and
                      (home / "packages" / "libb-1.1.0" / "hip.toml").exists() and
                      (home / "packages" / "liba-1.0.0" / "hip.toml").exists())
                check(f"{tag} 依赖自动联网递归安装", ok, r.stdout + r.stderr)

                # 5. SHA-256 校验失败拒绝安装
                state.bad_sha.add("liba")
                work2 = td / f"work2_{tag}"
                home2 = td / f"home2_{tag}"
                work2.mkdir(exist_ok=True)
                home2.mkdir(exist_ok=True)
                r = run(binary, ["install", "liba", "--index", index], work2, home2, env)
                ok = r.returncode != 0 and "SHA-256 校验失败" in r.stdout and not (home2 / "packages" / "liba-1.0.0").exists()
                check(f"{tag} SHA-256 不符拒绝安装", ok, r.stdout + r.stderr)
                state.bad_sha.discard("liba")

                # 6. --offline 阻止联网
                work3 = td / f"work3_{tag}"
                home3 = td / f"home3_{tag}"
                work3.mkdir(exist_ok=True)
                home3.mkdir(exist_ok=True)
                r = run(binary, ["install", "greet", "--offline", "--index", index], work3, home3, env)
                check(f"{tag} --offline 阻止联网安装", r.returncode != 0 and "--offline" in r.stdout, r.stdout + r.stderr)

                # 7. HIP_INDEX 环境变量
                work4 = td / f"work4_{tag}"
                home4 = td / f"home4_{tag}"
                work4.mkdir(exist_ok=True)
                home4.mkdir(exist_ok=True)
                r = run(binary, ["install", "greet"], work4, home4, env, {"HIP_INDEX": index})
                check(f"{tag} HIP_INDEX 生效", r.returncode == 0 and (home4 / "packages" / "greet-0.2.0").exists(), r.stdout + r.stderr)

                # 8. hip config index + doctor
                work5 = td / f"work5_{tag}"
                home5 = td / f"home5_{tag}"
                work5.mkdir(exist_ok=True)
                home5.mkdir(exist_ok=True)
                r = run(binary, ["config", "index", index], work5, home5, env)
                r2 = run(binary, ["doctor"], work5, home5, env)
                r3 = run(binary, ["install", "liba"], work5, home5, env)
                check(f"{tag} hip config index 生效",
                      r.returncode == 0 and index in r2.stdout and r3.returncode == 0 and (home5 / "packages" / "liba-1.0.0").exists(),
                      r.stdout + r2.stdout + r3.stdout)

                # 9. --index 优先于 HIP_INDEX
                work6 = td / f"work6_{tag}"
                home6 = td / f"home6_{tag}"
                work6.mkdir(exist_ok=True)
                home6.mkdir(exist_ok=True)
                r = run(binary, ["install", "libb", "--index", index], work6, home6, env,
                        {"HIP_INDEX": "http://127.0.0.1:1/api/packages"})
                check(f"{tag} --index 优先于 HIP_INDEX", r.returncode == 0 and (home6 / "packages" / "libb-1.1.0").exists(), r.stdout + r.stderr)

                # 10. search --remote
                r = run(binary, ["search", "greet", "--remote", "--index", index], work, home, env)
                check(f"{tag} hip search --remote", r.returncode == 0 and "hip install greet" in r.stdout, r.stdout + r.stderr)

                # 11. 原有 URL 安装兼容
                r = run(binary, ["install", dl], work2, home2, env)
                check(f"{tag} 原有 install <URL> 兼容", r.returncode == 0 and (home2 / "packages" / "greet-0.1.0").exists(), r.stdout + r.stderr)

                # 12. --frozen 与联网安装协同
                work7 = td / f"work7_{tag}"
                home7 = td / f"home7_{tag}"
                work7.mkdir(exist_ok=True)
                home7.mkdir(exist_ok=True)
                r1 = run(binary, ["install", "liba@1.0.0", "--index", index], work7, home7, env)
                r2 = run(binary, ["install", "liba@1.0.0", "--frozen", "--index", index], work7, home7, env)
                check(f"{tag} --frozen + 联网安装", r1.returncode == 0 and r2.returncode == 0 and "frozen 校验通过" in r2.stdout,
                      r1.stdout + r2.stdout + r1.stderr + r2.stderr)

            check("hi / hic 输出逐字一致", outputs[("hi", "install_latest")] == outputs[("hic", "install_latest")],
                  outputs[("hi", "install_latest")] + "\n---\n" + outputs[("hic", "install_latest")])

            print(f"\n结果: {len(passed)}/{len(passed) + len(failed)} 通过")
            if failed:
                print("失败项:", ", ".join(failed))
                return 1
            return 0
        finally:
            httpd.shutdown()
            httpd.server_close()


if __name__ == "__main__":
    sys.exit(main())
