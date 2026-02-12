const { ipcRenderer } = require("electron");

function launch(name) {
  ipcRenderer.send("launch-gadget", name);
}

function windowControl(action) {
  ipcRenderer.send("window-control", action);
}

window.launch = launch;
window.windowControl = windowControl;
