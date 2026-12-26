/*
 * test_host.js —— 不起 GUI，直接验证 Electron 适配器的宿主契约通路
 *
 * 这测的是「主进程里真正干活的那些函数」，与 ipcMain.handle 注册的是同一批。
 * 任何一条失败都说明打包后的桌面应用会挂。
 *
 *   node test_host.js
 */
const assert = require('assert');
const fs = require('fs');
const path = require('path');
const H = require('./host').__internal;

const cases = [];
function t(name, fn) { cases.push([name, fn]); }

t('findBin(hi) 命中当前 0.1.18 二进制', () => {
  const p = H.findBin(['hi_v0.1.19', 'hi'], 'HI_BIN');
  assert.ok(fs.existsSync(p), '未找到二进制: ' + p);
  assert.ok(/hi(_v0\.1\.\d+)?(\.exe)?$/.test(p), '命中路径异常: ' + p);
});

t('stdlibDir 含 string.hi', () => {
  const d = H.stdlibDir();
  assert.ok(fs.existsSync(path.join(d, 'string.hi')), 'stdlib 目录无效: ' + d);
});

t('version() 报 0.1.18', async () => {
  const v = await H.version();
  assert.ok(v.hi.indexOf('0.1.18') >= 0, 'hi 版本: ' + v.hi);
  assert.ok(v.hic.indexOf('0.1.18') >= 0, 'hic 版本: ' + v.hic);
});

t('run() 输出 42', async () => {
  const r = await H.run('def main():\n    print(42)\n');
  assert.strictEqual(r.exitCode, 0, 'stderr: ' + r.stderr);
  assert.strictEqual(r.stdout.trim(), '42');
});

t('run() 用 stdlib 模块', async () => {
  const r = await H.run('use "base64"\n\ndef main():\n    print(base64_encode("hi"))\n');
  assert.strictEqual(r.exitCode, 0, 'stderr: ' + r.stderr);
  assert.strictEqual(r.stdout.trim(), 'aGk=');
});

t('compile() 语法错返回 ok=false + 诊断', async () => {
  const r = await H.compile('def main(:\n');
  assert.strictEqual(r.ok, false);
  assert.ok(r.diagnostics.length > 0, '诊断为空');
});

t('build() 落出可执行文件', async () => {
  const r = await H.build('def main():\n    print(7)\n');
  assert.ok(r.ok, '诊断: ' + r.diagnostics);
  assert.ok(fs.existsSync(r.artifact), '产物不存在: ' + r.artifact);
  fs.unlinkSync(r.artifact);
});

t('runFile() 缺文件不崩', async () => {
  const r = await H.runFile('/nonexistent/x.hi');
  assert.strictEqual(r.exitCode, 1);
  assert.ok(r.stderr.indexOf('文件不存在') >= 0);
});

(async () => {
  let pass = 0;
  for (const [name, fn] of cases) {
    try { await fn(); console.log('  ✓ ' + name); pass++; }
    catch (e) { console.log('  ✗ ' + name + '\n      ' + e.message); }
  }
  console.log('\n' + pass + '/' + cases.length + ' 通过');
  process.exit(pass === cases.length ? 0 : 1);
})();
