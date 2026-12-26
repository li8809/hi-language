/*
 * Electron 适配器 —— 主进程 host 契约实现（preload 经 contextBridge 暴露给渲染进程）
 * 通过 child_process 调真实 hi/hic 二进制（L2 原生桥接）。
 *
 * 二进制解析顺序：显式环境变量 → 包内候选名 → PATH。
 * 候选名优先 hi_v0.1.18 / hic_v0.1.18 并回退通用 hi / hic，Windows 自动补 .exe；
 * 打包时可改名为 hi / hic，两种命名都能被 findBin 命中。
 */
// 纯 Node 下（跑 test_host.js 时）require('electron') 不可用，这里容错
let app = null;
try {
  const e = require('electron');
  app = e && e.app ? e.app : null;
} catch (_) {
  app = null;
}
const { execFile } = require('child_process');
const fs = require('fs');
const path = require('path');

const HI_CANDIDATES = ['hi_v0.1.18', 'hi'];
const HIC_CANDIDATES = ['hic_v0.1.18', 'hic'];

function ext() {
  return process.platform === 'win32' ? '.exe' : '';
}

/** 资源根：打包后是 resources/；开发时回退到仓库根（bin/ 与 stdlib/ 的父目录） */
function resRoot() {
  if (process.resourcesPath) return process.resourcesPath;
  return path.resolve(__dirname, '..', '..');
}

/** 在若干目录里按候选名找可执行文件；都找不到就交给 PATH */
function findBin(candidates, envKey) {
  const explicit = process.env[envKey];
  if (explicit && fs.existsSync(explicit)) return explicit;

  const dirs = [path.join(resRoot(), 'bin'), path.resolve(__dirname, '..', '..', 'bin')];
  for (const dir of dirs) {
    for (const name of candidates) {
      const p = path.join(dir, name + ext());
      if (fs.existsSync(p)) return p;
    }
  }
  return candidates[0];
}

function stdlibDir() {
  const cands = [
    process.env.HI_STDLIB,
    path.join(resRoot(), 'stdlib'),
    path.resolve(__dirname, '..', '..', 'stdlib')
  ].filter(Boolean);
  for (const d of cands) {
    if (fs.existsSync(path.join(d, 'string.hi'))) return d;
  }
  return cands[cands.length - 1];
}

/** 每次用唯一文件名，避免并发 run 互相覆盖 */
let seq = 0;
function writeSource(code) {
  const dir = app && app.getPath ? app.getPath('temp') : require('os').tmpdir();
  const p = path.join(dir, 'hi_run_' + process.pid + '_' + (seq++) + '.hi');
  fs.writeFileSync(p, code, 'utf8');
  return p;
}

function run(exe, args) {
  return new Promise((resolve) => {
    execFile(exe, args, {
      env: Object.assign({}, process.env, { HI_STDLIB: stdlibDir() }),
      maxBuffer: 32 * 1024 * 1024,
      timeout: 120000
    }, (err, stdout, stderr) => {
      resolve({
        stdout: stdout || '',
        stderr: stderr || '',
        exitCode: err ? (typeof err.code === 'number' ? err.code : -1) : 0
      });
    });
  });
}

const HI = () => findBin(HI_CANDIDATES, 'HI_BIN');
const HIC = () => findBin(HIC_CANDIDATES, 'HIC_BIN');

async function hostRun(code) {
  const src = writeSource(code);
  try {
    return await run(HI(), ['run', src]);
  } finally {
    fs.unlink(src, () => {});
  }
}

async function hostCompile(code) {
  const src = writeSource(code);
  try {
    const r = await run(HI(), ['check', src]);
    return {
      ok: r.exitCode === 0,
      // check 只做前端校验、不落产物；需要产物走 host.build
      artifact: '',
      diagnostics: (r.stdout + r.stderr).trim()
    };
  } finally {
    fs.unlink(src, () => {});
  }
}

async function hostBuild(code) {
  const src = writeSource(code);
  const exe = src.replace(/\.hi$/, ext());
  try {
    const r = await run(HI(), ['build', src, '-o', exe]);
    const ok = r.exitCode === 0 && fs.existsSync(exe);
    return { ok: ok, artifact: ok ? exe : '', diagnostics: (r.stdout + r.stderr).trim() };
  } finally {
    fs.unlink(src, () => {});
  }
}

async function hostRunFile(file) {
  if (!file || !fs.existsSync(file)) {
    return { stdout: '', stderr: '文件不存在: ' + file, exitCode: 1 };
  }
  return run(HI(), ['run', file]);
}

async function hostVersion() {
  const hi = await run(HI(), ['--version']);
  const hic = await run(HIC(), ['--version']);
  return {
    hi: hi.stdout.trim() || hi.stderr.trim(),
    hic: hic.stdout.trim() || hic.stderr.trim(),
    stdlib: stdlibDir()
  };
}

function registerHiHost() {
  const { ipcMain } = require('electron');
  ipcMain.handle('hi:run', (_e, code) => hostRun(code));
  ipcMain.handle('hi:compile', (_e, code) => hostCompile(code));
  ipcMain.handle('hi:build', (_e, code) => hostBuild(code));
  ipcMain.handle('hi:runFile', (_e, file) => hostRunFile(file));
  ipcMain.handle('hi:version', () => hostVersion());
}

module.exports = {
  registerHiHost: registerHiHost,
  // 供 test_host.js 在无 Electron 环境直接验证通路的内部入口
  __internal: {
    findBin: findBin, stdlibDir: stdlibDir,
    run: hostRun, compile: hostCompile, build: hostBuild,
    runFile: hostRunFile, version: hostVersion
  }
};
