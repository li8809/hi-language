/* Electron preload —— 经 contextBridge 暴露统一宿主契约给渲染进程 */
const { contextBridge, ipcRenderer } = require('electron');

contextBridge.exposeInMainWorld('host', {
  compile: (source) => ipcRenderer.invoke('hi:compile', source),
  run: (source) => ipcRenderer.invoke('hi:run', source),
  runFile: (path) => ipcRenderer.invoke('hi:runFile', path),
  version: () => ipcRenderer.invoke('hi:version')
});
