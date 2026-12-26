/* Electron 主进程 —— 注册宿主契约并开窗 */
const { app, BrowserWindow } = require('electron');
const path = require('path');
const { registerHiHost } = require('./host');

// 单实例：避免多次启动重复注册 ipcMain.handle
if (!app.requestSingleInstanceLock()) {
  app.quit();
} else {
  app.whenReady().then(() => {
    registerHiHost();
    const win = new BrowserWindow({
      width: 1100,
      height: 760,
      title: 'Hi Studio (Electron)',
      webPreferences: {
        preload: path.join(__dirname, 'preload.js'),
        contextIsolation: true,
        nodeIntegration: false
      }
    });
    win.loadFile(path.join(__dirname, 'index.html'));
  });

  app.on('window-all-closed', () => {
    if (process.platform !== 'darwin') app.quit();
  });
}
