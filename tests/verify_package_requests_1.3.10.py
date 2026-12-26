#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""网站 1.3.10 包数据后台管理、公众申请与管理员审核 API 回归。

用内存 Blob stub 加载真实 web/api/*.js 处理器，覆盖：
  - 公众提交 source-only 包申请（pending）与字段校验；
  - 匿名仅见已通过申请且过滤联系方式；
  - 未授权审核拒绝 401；管理员审核通过写入正式 catalog；
  - /api/packages 输出 source / sourceType / installMode，绝对 URL 归一；
  - 管理员拒绝不写入 catalog；后台直接修改 catalog.packages 即时生效；
  - 审核乐观锁冲突 409；
  - /api/packages 默认 hip 索引域名与 hi.hitools.org 一致。

用法：
    python3 tests/verify_package_requests_1.3.10.py
"""
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WEB = ROOT / "web"

BLOB_MJS = r"""
export async function put(pathname, body) {
  const url = 'https://mock.blob.local/' + pathname;
  const text = typeof body === 'string' ? body : JSON.stringify(body);
  globalThis.__HI_BLOB_STORE__.set(pathname, { url, pathname, body: text, contentType: 'application/json' });
  return { url, pathname };
}
export async function get(str) {
  const key = String(str).replace(/^https:\/\/mock\.blob\.local\//, '');
  const hit = globalThis.__HI_BLOB_STORE__.get(key) || [...globalThis.__HI_BLOB_STORE__.values()].find(v => v.url === str);
  if (!hit) return { statusCode: 404 };
  return {
    statusCode: 200,
    blob: { url: hit.url, pathname: hit.pathname, contentType: hit.contentType, etag: 'mock' },
    headers: new Headers({ 'content-type': hit.contentType }),
    stream: new ReadableStream({ start(c) { c.enqueue(Buffer.from(hit.body, 'utf8')); c.close(); } }),
  };
}
export async function list() {
  return { blobs: [...globalThis.__HI_BLOB_STORE__.values()].map(v => ({ pathname: v.pathname, url: v.url })) };
}
export async function del() { return {}; }
"""

LOADER_MJS = r"""
export async function resolve(specifier, context, next) {
  if (specifier === '@vercel/blob') {
    return { url: new URL('./blob.mjs', import.meta.url).href, shortCircuit: true };
  }
  return next(specifier, context);
}
"""

TEST_MJS = r"""
import { register } from 'node:module';
register(new URL('./loader.mjs', import.meta.url).href, import.meta.url);

const WEB = process.env.HI_WEB_DIR;
process.env.BLOB_READ_WRITE_TOKEN = 'vercel_blob_rw_mocktoken';
process.env.ADMIN_TOKEN = 'admin-secret-token-123';
globalThis.__HI_BLOB_STORE__ = new Map();

const baseCatalog = JSON.parse((await import('node:fs')).readFileSync(WEB + '/content/catalog.json', 'utf8'));
const baseDocs = { docs: [] };
const origFetch = globalThis.fetch;
globalThis.fetch = async (u, opts) => {
  const s = String(u);
  if (s.endsWith('/data/catalog.json')) return new Response(JSON.stringify(baseCatalog), { status: 200 });
  if (s.endsWith('/data/docs.json')) return new Response(JSON.stringify(baseDocs), { status: 200 });
  return origFetch(u, opts);
};

const reqHandler = (await import(WEB + '/api/package-requests.js')).default;
const pkgHandler = (await import(WEB + '/api/packages.js')).default;
const catHandler = (await import(WEB + '/api/catalog.js')).default;

let passed = 0, failed = 0;
function check(tag, cond, detail) {
  if (cond) { passed++; console.log('  [OK] ' + tag); }
  else { failed++; console.log('  [FAIL] ' + tag + (detail ? ' | ' + String(detail).slice(0, 300) : '')); }
}
function req(path, method = 'GET', body = null, admin = false) {
  const headers = { 'x-forwarded-host': 'hi.hitools.org', 'x-forwarded-proto': 'https' };
  if (admin) headers['x-admin-token'] = 'admin-secret-token-123';
  return { url: 'https://hi.hitools.org' + path, method, headers, body };
}
async function call(handler, request) {
  const res = { statusCode: 200, body: null, headers: {}, setHeader(k, v) { this.headers[k] = v; },
    status(s) { this.statusCode = s; return this; }, json(o) { this.body = o; return this; } };
  await handler(request, res);
  return res;
}

// 1. 公开提交 source-only 申请
let r = await call(reqHandler, req('/api/package-requests', 'POST', {
  action: 'submit', name: 'src-demo', version: '0.1.0', summary: '仅登记记录，代码在外部仓库',
  source: 'https://github.com/example/src-demo', tags: '示例,源码链接', applicant: 'alice',
  contact: 'alice@example.com', note: '请审核',
}));
check('公众提交 source-only 申请返回 201 pending', r.statusCode === 201 && r.body.status === 'pending' && r.body.ok === true, r.body);
const id = r.body.id;
check('申请写入 Blob hi-site/package-requests.json', globalThis.__HI_BLOB_STORE__.has('hi-site/package-requests.json'));

// 2. 非法申请校验
r = await call(reqHandler, req('/api/package-requests', 'POST', { action: 'submit', name: 'bad name!' }));
check('非法包名被拒绝 400', r.statusCode === 400 && r.body.error.code === 'INVALID_PACKAGE_REQUEST', r.body);

// 3. 匿名 GET 不含 pending 与联系方式
r = await call(reqHandler, req('/api/package-requests'));
check('匿名不可见待审核申请', r.statusCode === 200 && r.body.admin === false && r.body.requests.length === 0, r.body);
check('返回默认索引 hi.hitools.org', r.body.defaultIndex === 'https://hi.hitools.org/api/packages', r.body.defaultIndex);

// 4. 管理员 GET 可见 pending 与联系方式
r = await call(reqHandler, req('/api/package-requests', 'GET', null, true));
check('管理员可见待审核与联系方式', r.body.admin === true && r.body.counts.pending === 1 && r.body.requests[0].contact === 'alice@example.com', r.body);

// 5. 未授权审核 401
r = await call(reqHandler, req('/api/package-requests', 'POST', { action: 'approve', id }, false));
check('未授权审核被拒绝 401', r.statusCode === 401, r.body);

// 6. 管理员审核通过 -> 写入正式 catalog
r = await call(reqHandler, req('/api/package-requests', 'POST', { action: 'approve', id, reviewNote: '链接可用' }, true));
check('管理员审核通过并发布', r.statusCode === 200 && r.body.status === 'approved' && r.body.command === 'hip install src-demo', r.body);
check('正式 catalog 已写入 src-demo', globalThis.__HI_BLOB_STORE__.has('hi-site/catalog.json'));

// 7. /api/packages 输出 source 元数据
r = await call(pkgHandler, req('/api/packages?name=src-demo'));
const p = r.body && r.body.versions && r.body.versions[0];
check('/api/packages 返回站点仅有记录模式', r.statusCode === 200 && p && p.url === ''
  && p.installMode === 'source-link' && p.hasCodeOnSite === false && Array.isArray(p.siteFiles)
  && p.sourceType === 'source' && p.source === 'https://github.com/example/src-demo', p);

// 8. 匿名已通过申请可见且过滤 contact/applicant
r = await call(reqHandler, req('/api/package-requests'));
check('匿名可见已通过记录且过滤隐私字段', r.body.requests.length === 1 && r.body.requests[0].status === 'approved'
  && r.body.requests[0].contact === undefined && r.body.requests[0].applicant === undefined, r.body.requests[0]);

// 9. 拒绝申请不写 catalog
r = await call(reqHandler, req('/api/package-requests', 'POST', {
  action: 'submit', name: 'rejected-lib', version: '0.1.0', source: 'https://github.com/example/rejected',
}));
const rid = r.body.id;
r = await call(reqHandler, req('/api/package-requests', 'POST', { action: 'reject', id: rid, reviewNote: '重复' }, true));
check('管理员拒绝申请', r.statusCode === 200 && r.body.status === 'rejected', r.body);
r = await call(pkgHandler, req('/api/packages?name=rejected-lib'));
check('被拒绝申请未进入正式索引', r.statusCode === 404, r.body);

// 10. 后台直接修改包数据并热更新
r = await call(catHandler, req('/api/catalog'));
const cat = r.body.catalog;
const idx = cat.packages.findIndex(x => x.name === 'src-demo');
check('后台读取到线上目录', idx >= 0);
cat.packages[idx].summary = '后台修改后的简介';
cat.packages[idx].source = 'https://github.com/example/src-demo-v2';
r = await call(catHandler, req('/api/catalog', 'POST', { catalog: cat, expectedUpdatedAt: r.body.catalog.updatedAt }, true));
check('后台 POST /api/catalog 保存成功', r.statusCode === 200 && r.body.ok === true, r.body);
r = await call(pkgHandler, req('/api/packages?name=src-demo'));
check('后台修改即时反映到 /api/packages', r.body.latest.summary === '后台修改后的简介'
  && r.body.latest.source === 'https://github.com/example/src-demo-v2', r.body.latest);

// 11. 审核乐观锁冲突
r = await call(reqHandler, req('/api/package-requests', 'POST', {
  action: 'submit', name: 'conflict-lib', version: '0.1.0', source: 'https://github.com/example/conflict',
}));
const cid = r.body.id;
r = await call(reqHandler, req('/api/package-requests', 'POST', { action: 'approve', id: cid, expectedUpdatedAt: '2000-01-01T00:00:00.000Z' }, true));
check('过期 expectedUpdatedAt 审核返回 409', r.statusCode === 409 && r.body.error.code === 'VERSION_CONFLICT', r.body);

// 12. 两类模式校验：站点有源码需 url 或 siteFiles
r = await call(reqHandler, req('/api/package-requests', 'POST', {
  action: 'submit', name: 'bad-site', version: '0.1.0', installMode: 'site-code',
}));
check('站点有源码模式缺少 url/siteFiles 被拒绝', r.statusCode === 400, r.body);

// 13. 站点有源码：siteFiles 清单提交 + 审核 + 索引模式
r = await call(reqHandler, req('/api/package-requests', 'POST', {
  action: 'submit', name: 'site-lib', version: '1.0.0', installMode: 'site-code',
  siteFiles: ['stdlib/site-lib/site-lib.hi', 'stdlib/site-lib/hip.toml'], sha256: 'a'.repeat(64),
}));
check('站点有源码 siteFiles 申请返回 201', r.statusCode === 201 && r.body.status === 'pending' && r.body.ok === true, r.body);
r = await call(reqHandler, req('/api/package-requests', 'POST', { action: 'approve', id: r.body.id }, true));
check('站点有源码申请审核通过', r.statusCode === 200, r.body);
r = await call(pkgHandler, req('/api/packages?name=site-lib'));
const sp = r.body && r.body.versions && r.body.versions[0];
check('/api/packages 返回站点有源码模式', r.statusCode === 200 && sp && sp.installMode === 'site-code'
  && sp.hasCodeOnSite === true && sp.url === '' && sp.siteFiles.length === 2 && sp.sha256 === 'a'.repeat(64), sp);

console.log('\n结果: ' + passed + '/' + (passed + failed) + ' 通过');
process.exit(failed ? 1 : 0);
"""


def main():
    with tempfile.TemporaryDirectory(prefix="hi_pkg_req_") as td:
        d = Path(td)
        (d / "blob.mjs").write_text(BLOB_MJS, encoding="utf-8")
        (d / "loader.mjs").write_text(LOADER_MJS, encoding="utf-8")
        (d / "test.mjs").write_text(TEST_MJS, encoding="utf-8")
        env = dict(os.environ, HI_WEB_DIR=str(WEB))
        r = subprocess.run(["node", str(d / "test.mjs")], cwd=str(ROOT), env=env,
                           capture_output=True, text=True, timeout=120)
        print(r.stdout.strip())
        if r.stderr.strip():
            print("[stderr]", r.stderr.strip()[:1000])
        return r.returncode


if __name__ == "__main__":
    sys.exit(main())
