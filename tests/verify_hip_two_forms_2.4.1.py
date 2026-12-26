#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""hip 2.4.1 站点两种包形态双端回归。

站点包形态二分：
  - site-code（站点有源码）：完整代码就在本站，索引给出 installMode=site-code、
    hasCodeOnSite=true 与 url（zip/tar.gz/单 .hi）或 siteFiles（经 /api/file?path= 取回），
    hip 只从站点服务器下载，不访问任何外部源码站；
  - source-link（站点仅有记录，代码不在本站）：索引给出 installMode=source-link、
    hasCodeOnSite=false 与外部 source 链接，hip 从站点取元数据后按 source 从外部源码站
    （归档 / git 仓库 / 单文件 .hi）获取完整代码。

覆盖：两类各自的安装、SHA-256 校验与篡改拒绝、站内多文件清单、自动 hip.toml 包装、
跨类依赖递归、--offline、search --remote 分类标记、HIP_INDEX、默认域名 hi.hitools.org，
以及 hi / hic 双编译器产物行为逐字一致。

用法：
    python3 tests/verify_hip_two_forms_2.4.1.py [-v]
"""
import argparse
import hashlib
import http.server
import json
import os
import re
import shutil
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


def make_zip(out: Path, folder: str, files: dict):
    out.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
        for name, content in files.items():
            z.writestr(f"{folder}/{name}", content)
    return out


def hip_toml(name, ver, deps=None, entry=None):
    entry = entry or (name + ".hi")
    return (
        '[package]\nname = "%s"\nversion = "%s"\ndescription = "%s %s"\n'
        'hi = ">=0.1.6"\nentry = "%s"\n\n[dependencies]\n%s'
        % (name, ver, name, ver, entry, "".join('%s = "%s"\n' % (k, v) for k, v in (deps or {}).items()))
    )


class RepoState:
    def __init__(self, root: Path, ext_origin_getter):
        self.root = root
        self.files = root / "site"       # 站点自身文件（/downloads/... 与 /api/file?path=...）
        self.ext = root / "external"     # 外部源码站文件
        self.packages = []
        self.ext_origin = ext_origin_getter
        self.site_hits = []
        self.ext_hits = []

    def _path(self, base: Path, rel: str) -> Path:
        p = base / rel.lstrip("/")
        p.parent.mkdir(parents=True, exist_ok=True)
        return p

    def _item(self, name, ver, mode, rel, sha="", deps=None, site_files=None, entry=None):
        site_code = mode.startswith("site-")
        item = {
            "id": f"{name}-{ver}",
            "kind": "package",
            "name": name,
            "version": ver,
            "summary": f"{name} {ver} ({mode})",
            "category": "community",
            "url": rel if site_code else "",
            "source": "" if site_code else rel,
            "sourceType": "hosted" if site_code else "source",
            "installMode": "site-code" if site_code else "source-link",
            "hasCodeOnSite": site_code,
            "siteFiles": site_files or [],
            "entry": entry or "",
            "sha256": sha,
            "latest": True,
            "publishedAt": "2026-12-26",
            "dependencies": deps or None,
        }
        self.packages.append(item)
        return item

    # ---- 站点有源码（site-code） ----
    def add_site_zip(self, name, ver, bad_sha=False, deps=None):
        src = 'def main():\n    print("SITE-ZIP %s %s")\n' % (name, ver)
        rel = "downloads/packages/%s-%s.zip" % (name, ver)
        z = make_zip(self._path(self.files, rel), f"{name}-{ver}",
                     {"hip.toml": hip_toml(name, ver, deps), f"{name}.hi": src})
        sha = "0" * 64 if bad_sha else hashlib.sha256(z.read_bytes()).hexdigest()
        return self._item(name, ver, "site-zip", rel, sha, deps)

    def add_site_raw(self, name, ver):
        src = 'def main():\n    print("SITE-RAW %s %s")\n' % (name, ver)
        rel = "downloads/src/%s-%s.hi" % (name, ver)
        p = self._path(self.files, rel)
        p.write_text(src, encoding="utf-8")
        return self._item(name, ver, "site-raw", rel, hashlib.sha256(p.read_bytes()).hexdigest())

    def add_site_files(self, name, ver, with_manifest=True):
        paths = ["stdlib/%s/%s.hi" % (name, name), "stdlib/%s/util.hi" % (name,)]
        body = 'def main():\n    print("SITE-FILES %s %s")\n' % (name, ver)
        self._path(self.files, paths[0]).write_text(body, encoding="utf-8")
        self._path(self.files, paths[1]).write_text("def tag() -> str:\n    return \"ok\"\n", encoding="utf-8")
        if with_manifest:
            mf = "stdlib/%s/hip.toml" % name
            self._path(self.files, mf).write_text(hip_toml(name, ver, entry=name + ".hi"), encoding="utf-8")
            paths.append(mf)
        return self._item(name, ver, "site-files", "", deps=None, site_files=paths,
                          entry="" if with_manifest else name + ".hi")

    # ---- 站点仅有记录（source-link，代码在外部） ----
    def add_ext_zip(self, name, ver, bad_sha=False, deps=None):
        src = 'def main():\n    print("EXT-ZIP %s %s")\n' % (name, ver)
        rel = "sources/%s-%s.zip" % (name, ver)
        z = make_zip(self._path(self.ext, rel), f"{name}-{ver}",
                     {"hip.toml": hip_toml(name, ver, deps), f"{name}.hi": src})
        sha = "0" * 64 if bad_sha else hashlib.sha256(z.read_bytes()).hexdigest()
        return self._item(name, ver, "ext-zip", self.ext_origin() + "/" + rel, sha, deps)

    def add_ext_raw(self, name, ver):
        src = 'def main():\n    print("EXT-RAW %s %s")\n' % (name, ver)
        rel = "sources/%s-%s.hi" % (name, ver)
        p = self._path(self.ext, rel)
        p.write_text(src, encoding="utf-8")
        return self._item(name, ver, "ext-raw", self.ext_origin() + "/" + rel,
                          hashlib.sha256(p.read_bytes()).hexdigest())

    def add_ext_git(self, name, ver, body):
        repo = self.root / "git" / name
        repo.mkdir(parents=True, exist_ok=True)
        (repo / "hip.toml").write_text(hip_toml(name, ver), encoding="utf-8")
        (repo / f"{name}.hi").write_text(body, encoding="utf-8")
        env = dict(os.environ, GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@t",
                   GIT_COMMITTER_NAME="t", GIT_COMMITTER_EMAIL="t@t")
        for cmd in (["git", "init", "-q"], ["git", "add", "."], ["git", "commit", "-q", "-m", "init"],
                    ["git", "tag", "v" + ver]):
            r = subprocess.run(cmd, cwd=str(repo), env=env, capture_output=True, text=True)
            if r.returncode != 0:
                raise RuntimeError(f"git {cmd} failed: {r.stderr}")
        return self._item(name, ver, "ext-git", "file://" + str(repo), "")


class BaseHandler(http.server.BaseHTTPRequestHandler):
    def log_message(self, fmt, *args):
        pass

    def _send(self, code, data, ctype="application/json; charset=utf-8"):
        body = data if isinstance(data, bytes) else json.dumps(data, ensure_ascii=False).encode("utf-8")
        self.send_response(code)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


class SiteHandler(BaseHandler):
    def do_GET(self):
        u = urlparse(self.path)
        q = parse_qs(u.query)
        state = self.server.state
        if u.path == "/api/packages":
            origin = f"http://{self.headers.get('Host')}"
            items = []
            for it in state.packages:
                x = dict(it)
                for key in ("source", "url"):
                    if x.get(key) and not x[key].startswith(("http://", "https://", "file://")):
                        x[key] = origin + "/" + x[key].lstrip("/")
                items.append(x)
            name = (q.get("name") or [""])[0].lower()
            keyword = (q.get("q") or [""])[0].lower()
            if name:
                vs = [x for x in items if x["name"].lower() == name]
                if not vs:
                    return self._send(404, {"ok": False, "error": {"code": "PACKAGE_NOT_FOUND"}})
                return self._send(200, {"ok": True, "name": vs[0]["name"], "latest": vs[0], "versions": vs, "versionCount": len(vs)})
            if keyword:
                items = [x for x in items if keyword in (x["name"] + " " + x["summary"]).lower()]
            by = {}
            for x in items:
                by.setdefault(x["name"], x)
            return self._send(200, {"ok": True, "packages": list(by.values()), "count": len(by), "all": items})
        # 站点有源码：站内多文件清单入口
        if u.path == "/api/file":
            rel = (q.get("path") or [""])[0]
            p = state.files / rel.lstrip("/")
            if p.is_file():
                state.site_hits.append(self.path)
                ctype = "text/plain; charset=utf-8" if p.suffix == ".hi" else "application/octet-stream"
                return self._send(200, p.read_bytes(), ctype)
            return self._send(404, {"ok": False})
        rel = u.path.lstrip("/")
        p = state.files / rel
        if p.is_file():
            state.site_hits.append(rel)
            ctype = "application/zip" if p.suffix == ".zip" else "text/plain; charset=utf-8"
            return self._send(200, p.read_bytes(), ctype)
        return self._send(404, {"ok": False})


class ExtHandler(BaseHandler):
    def do_GET(self):
        state = self.server.state
        p = state.ext / self.path.lstrip("/")
        if p.is_file():
            state.ext_hits.append(self.path)
            ctype = "application/zip" if p.suffix == ".zip" else "text/plain; charset=utf-8"
            return self._send(200, p.read_bytes(), ctype)
        return self._send(404, {"ok": False})


class LocalServer(http.server.ThreadingHTTPServer):
    allow_reuse_address = True
    daemon_threads = True


def build(binary, out, env):
    return subprocess.run([str(HI if binary == "hi" else HIC), "build", str(SRC), "-o", str(out)],
                          cwd=str(ROOT), env=env, capture_output=True, text=True, timeout=300)


def run(binary, args, cwd, home, env, extra=None):
    e = dict(env, HIP_HOME=str(home))
    e.pop("HIP_PATH", None)
    e.pop("HIP_INDEX", None)
    if extra:
        e.update(extra)
    return subprocess.run([str(binary)] + args, cwd=str(cwd), env=e,
                          capture_output=True, text=True, timeout=120)


def norm(s):
    s = re.sub(r"[0-9a-f]{64}", "<HASH>", s)
    s = re.sub(r"hip_(?:src|repo|sitecode|unzip)_[A-Za-z0-9_]+", "<TMP>", s)
    s = re.sub(r"/tmp/hip_[^\s]+", "<TMP>", s)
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
        print(("  [OK] " if cond else "  [FAIL] ") + tag + ((" | " + detail[:300]) if (detail and (args.verbose or not cond)) else ""))

    with tempfile.TemporaryDirectory(prefix="hip_two_forms_") as td:
        td = Path(td)
        ext_httpd = LocalServer(("127.0.0.1", 0), ExtHandler)
        ext_port = ext_httpd.server_address[1]
        state = RepoState(td / "repo", lambda: f"http://127.0.0.1:{ext_port}")
        ext_httpd.state = state
        site_httpd = LocalServer(("127.0.0.1", 0), SiteHandler)
        site_httpd.state = state
        port = site_httpd.server_address[1]
        threading.Thread(target=ext_httpd.serve_forever, daemon=True).start()
        threading.Thread(target=site_httpd.serve_forever, daemon=True).start()
        index = f"http://127.0.0.1:{port}/api/packages"

        # 站点有源码：zip / 单 .hi / 站内多文件清单（含与不含 hip.toml）/ 篡改 sha / 跨类依赖宿主
        state.add_site_zip("site-zip-lib", "1.0.0")
        state.add_site_raw("site-raw-lib", "1.1.0")
        state.add_site_files("site-files-lib", "1.2.0", with_manifest=True)
        state.add_site_files("site-files-auto", "1.3.0", with_manifest=False)
        state.add_site_zip("site-badsha", "0.1.0", bad_sha=True)
        state.add_ext_zip("ext-dep", "0.4.0")
        state.add_site_zip("site-dep-host", "2.0.0", deps={"ext-dep": ">=0.4.0"})
        # 站点仅有记录：外部源码归档 / 单 .hi / git / 篡改 sha
        state.add_ext_zip("ext-zip-lib", "0.3.0")
        state.add_ext_raw("ext-raw-lib", "1.0.0")
        state.add_ext_zip("ext-badsha", "0.1.0", bad_sha=True)
        git_ok = shutil.which("git") is not None
        if git_ok:
            state.add_ext_git("ext-git-lib", "1.2.0", 'def main():\n    print("EXT-GIT-LIB 1.2.0")\n')

        try:
            binaries = {}
            for tag in ("hi", "hic"):
                out = td / f"hip241_{tag}"
                b = build(tag, out, env)
                check(f"{tag} 编译 hip_v2.4.1.hi", b.returncode == 0, b.stdout + b.stderr)
                if b.returncode == 0:
                    binaries[tag] = out
            if len(binaries) < 2:
                print("编译失败，终止")
                return 1

            outputs = {}
            for tag, binary in binaries.items():
                print(f"\n=== {tag} 两类站点包形态 ===")
                work = td / f"work_{tag}"
                home = td / f"home_{tag}"
                work.mkdir(exist_ok=True)
                home.mkdir(exist_ok=True)

                r = run(binary, ["--version"], work, home, env)
                check(f"{tag} 版本横幅", r.returncode == 0 and "hip 2.4.1" in r.stdout and "两类站点包" in r.stdout, r.stdout + r.stderr)

                r = run(binary, ["doctor"], work, home, env)
                check(f"{tag} 默认域名 hi.hitools.org", r.returncode == 0 and "https://hi.hitools.org/api/packages" in r.stdout, r.stdout + r.stderr)
                outputs[(tag, "doctor")] = norm(r.stdout)

                # --- 站点有源码 ---
                state.site_hits.clear(); state.ext_hits.clear()
                r = run(binary, ["install", "site-zip-lib", "--index", index], work, home, env)
                pkg = home / "packages" / "site-zip-lib-1.0.0"
                ok = r.returncode == 0 and (pkg / "hip.toml").exists() and (pkg / "site-zip-lib.hi").exists() \
                    and "站点有源码" in r.stdout and "SHA-256 校验通过" in r.stdout and not state.ext_hits \
                    and any("downloads/packages/site-zip-lib-1.0.0.zip" in h for h in state.site_hits)
                check(f"{tag} 站点有源码·zip 归档", ok, r.stdout + r.stderr)
                outputs[(tag, "site_zip")] = norm(r.stdout)

                state.site_hits.clear(); state.ext_hits.clear()
                r = run(binary, ["install", "site-raw-lib", "--index", index], work, home, env)
                pkg = home / "packages" / "site-raw-lib-1.1.0"
                ok = r.returncode == 0 and (pkg / "hip.toml").exists() and (pkg / "site-raw-lib.hi").exists() \
                    and "SITE-RAW site-raw-lib 1.1.0" in (pkg / "site-raw-lib.hi").read_text(encoding="utf-8") \
                    and not state.ext_hits and "站点有源码" in r.stdout
                check(f"{tag} 站点有源码·单 .hi 自动包装", ok, r.stdout + r.stderr)
                outputs[(tag, "site_raw")] = norm(r.stdout)

                state.site_hits.clear(); state.ext_hits.clear()
                r = run(binary, ["install", "site-files-lib", "--index", index], work, home, env)
                pkg = home / "packages" / "site-files-lib-1.2.0"
                ok = r.returncode == 0 and (pkg / "hip.toml").exists() and (pkg / "site-files-lib.hi").exists() \
                    and (pkg / "util.hi").exists() and "已获取站点源码" in r.stdout and not state.ext_hits \
                    and sum(1 for h in state.site_hits if h.startswith("/api/file?path=")) == 3
                check(f"{tag} 站点有源码·siteFiles 多文件清单", ok, r.stdout + r.stderr)
                outputs[(tag, "site_files")] = norm(r.stdout)

                state.site_hits.clear(); state.ext_hits.clear()
                r = run(binary, ["install", "site-files-auto", "--index", index], work, home, env)
                pkg = home / "packages" / "site-files-auto-1.3.0"
                ok = r.returncode == 0 and (pkg / "hip.toml").exists() and (pkg / "site-files-auto.hi").exists() \
                    and (pkg / "util.hi").exists() and not state.ext_hits
                check(f"{tag} 站点有源码·siteFiles 自动生成清单", ok, r.stdout + r.stderr)
                outputs[(tag, "site_files_auto")] = norm(r.stdout)

                r = run(binary, ["install", "site-badsha", "--index", index], work, home, env)
                check(f"{tag} 站点有源码·SHA-256 篡改拒绝", r.returncode != 0 and "SHA-256 校验失败" in r.stdout, r.stdout + r.stderr)

                # --- 站点仅有记录（代码不在本站） ---
                state.site_hits.clear(); state.ext_hits.clear()
                r = run(binary, ["install", "ext-zip-lib", "--index", index], work, home, env)
                pkg = home / "packages" / "ext-zip-lib-0.3.0"
                ok = r.returncode == 0 and (pkg / "hip.toml").exists() and (pkg / "ext-zip-lib.hi").exists() \
                    and "站点仅有记录" in r.stdout and "已通过源码链接获取完整代码" in r.stdout \
                    and "SHA-256 校验通过" in r.stdout and state.ext_hits and not [h for h in state.site_hits if h.startswith("downloads/")]
                check(f"{tag} 站点仅有记录·外部源码归档", ok, r.stdout + r.stderr)
                outputs[(tag, "ext_zip")] = norm(r.stdout)

                state.site_hits.clear(); state.ext_hits.clear()
                r = run(binary, ["install", "ext-raw-lib", "--index", index], work, home, env)
                pkg = home / "packages" / "ext-raw-lib-1.0.0"
                ok = r.returncode == 0 and (pkg / "hip.toml").exists() and (pkg / "ext-raw-lib.hi").exists() \
                    and "EXT-RAW ext-raw-lib 1.0.0" in (pkg / "ext-raw-lib.hi").read_text(encoding="utf-8") \
                    and state.ext_hits and not [h for h in state.site_hits if h.startswith("downloads/")]
                check(f"{tag} 站点仅有记录·外部单 .hi 源码", ok, r.stdout + r.stderr)
                outputs[(tag, "ext_raw")] = norm(r.stdout)

                if git_ok:
                    state.site_hits.clear(); state.ext_hits.clear()
                    r = run(binary, ["install", "ext-git-lib", "--index", index], work, home, env)
                    pkg = home / "packages" / "ext-git-lib-1.2.0"
                    ok = r.returncode == 0 and (pkg / "hip.toml").exists() and (pkg / "ext-git-lib.hi").exists() \
                        and "站点仅有记录" in r.stdout
                    check(f"{tag} 站点仅有记录·git 仓库", ok, r.stdout + r.stderr)
                    outputs[(tag, "ext_git")] = norm(r.stdout)

                r = run(binary, ["install", "ext-badsha", "--index", index], work, home, env)
                check(f"{tag} 站点仅有记录·SHA-256 篡改拒绝", r.returncode != 0 and "SHA-256 校验失败" in r.stdout, r.stdout + r.stderr)

                # --- 跨类依赖 + 离线 + 搜索 + HIP_INDEX ---
                r = run(binary, ["install", "site-dep-host", "--index", index], work, home, env)
                ok = r.returncode == 0 and (home / "packages" / "site-dep-host-2.0.0" / "hip.toml").exists() \
                    and (home / "packages" / "ext-dep-0.4.0" / "hip.toml").exists() \
                    and "站点有源码" in r.stdout and "站点仅有记录" in r.stdout
                check(f"{tag} 站点有源码包依赖外部源码链接包递归安装", ok, r.stdout + r.stderr)
                outputs[(tag, "cross_dep")] = norm(r.stdout)

                off_work = td / f"off_{tag}"
                off_home = td / f"offhome_{tag}"
                off_work.mkdir(exist_ok=True); off_home.mkdir(exist_ok=True)
                r = run(binary, ["install", "ext-zip-lib", "--offline", "--index", index], off_work, off_home, env)
                check(f"{tag} --offline 阻止联网安装", r.returncode != 0 and "--offline 已禁止联网安装" in r.stdout, r.stdout + r.stderr)

                r = run(binary, ["search", "lib", "--remote", "--index", index], work, home, env)
                ok = r.returncode == 0 and "站点有源码" in r.stdout and "站点仅有记录·源码链接" in r.stdout
                check(f"{tag} search --remote 区分两类形态", ok, r.stdout + r.stderr)
                outputs[(tag, "search")] = norm(r.stdout)

                r = run(binary, ["search", "site-zip-lib", "--remote"], work, home, env, extra={"HIP_INDEX": index})
                check(f"{tag} HIP_INDEX 生效", r.returncode == 0 and "站点有源码" in r.stdout, r.stdout + r.stderr)

            for key in sorted(set(k[1] for k in outputs if k[0] == "hi")):
                check(f"hi / hic 输出逐字一致: {key}", outputs.get(("hi", key)) == outputs.get(("hic", key)),
                      f"hi={outputs.get(('hi', key))}\nhic={outputs.get(('hic', key))}")
        finally:
            site_httpd.shutdown()
            ext_httpd.shutdown()

    print(f"\n结果: {len(passed)}/{len(passed) + len(failed)} 通过")
    return 0 if not failed else 1


if __name__ == "__main__":
    sys.exit(main())
