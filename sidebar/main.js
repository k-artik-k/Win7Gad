const { app, BrowserWindow, ipcMain, screen } = require("electron");
const path = require("path");

let sidebarWin;

function createSidebar() {
  sidebarWin = new BrowserWindow({
    width: 800,
    height: 450,
    minWidth: 800,
    minHeight: 450,
    frame: false,
    resizable: false,
    backgroundColor: "#000000",
    webPreferences: {
      nodeIntegration: true,
      contextIsolation: false
    }
  });
  sidebarWin.setMenu(null);
  sidebarWin.loadFile("index.html");
}

function spawnGadget(name) {

  const { width } = screen.getPrimaryDisplay().workAreaSize;

  const positions = {
    clock: 20,
    calendar: 170,
    puzzle: 330
  };

  const win = new BrowserWindow({
    width: 130,
    height: 160,
    x: width - 150,
    y: positions[name] || 20,
    frame: false,
    transparent: true,
    resizable: false,
    skipTaskbar: true,
    backgroundColor: "#00000000",
    webPreferences: {
      nodeIntegration: true,
      contextIsolation: false
    }
  });

  let filePath;

  if (name === "clock")
    filePath = path.join(__dirname, "..", "clock", "clock.html");

  if (name === "calendar")
    filePath = path.join(__dirname, "..", "calendar", "calendar.html");

  if (name === "puzzle")
    filePath = path.join(__dirname, "..", "puzzle", "picturePuzzle.html");

  win.loadFile(filePath);
}

app.whenReady().then(() => {

  createSidebar();

  /* ===== Launch Gadgets ===== */
  ipcMain.on("launch-gadget", (event, name) => {
    spawnGadget(name);
  });

  /* ===== Window Controls (Fake Aero Bar) ===== */
  ipcMain.on("window-control", (event, action) => {
    const win = BrowserWindow.fromWebContents(event.sender);
    if (!win) return;

    if (action === "minimize") {
      win.minimize();
    }

    if (action === "maximize") {
      if (win.isMaximized()) {
        win.unmaximize();
      } else {
        win.maximize();
      }
    }

    if (action === "close") {
      win.close();
    }
  });

});


app.on("window-all-closed", () => {
  app.quit();
});
