const { app, BrowserWindow, ipcMain } = require("electron");
const path = require("path");

const t0 = process.hrtime.bigint();

function createWindow() {
  const win = new BrowserWindow({
    width: 1280,
    height: 720,
    webPreferences: {
      preload: path.join(__dirname, "preload.js"),
      contextIsolation: true,
      nodeIntegration: false,
    },
  });
  win.loadFile("index.html");
}

ipcMain.on("first-frame", () => {
  if (process.env.BENCH_STARTUP) {
    const ms = Number(process.hrtime.bigint() - t0) / 1e6;
    process.stderr.write(`NOTES_VISIBLE startup_ms=${ms.toFixed(2)}\n`);
  }
});

app.whenReady().then(createWindow);
app.on("window-all-closed", () => app.quit());
