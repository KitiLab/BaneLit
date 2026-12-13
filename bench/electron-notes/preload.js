const { contextBridge, ipcRenderer } = require("electron");

contextBridge.exposeInMainWorld("benchHost", {
  firstFrame: () => ipcRenderer.send("first-frame"),
});
