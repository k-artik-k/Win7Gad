# Windows Sidebar (Cross-Platform Preservation Edition)

Authentic Windows 7 Desktop Gadgets & Sidebar rebuilt cleanly inside Electron for **Windows 11, macOS, and Linux**, powered directly by the original Windows 7 gadget assets (`Clock`, `Calendar`, `CPU Meter`, `Currency`, `Feed Headlines`, `Picture Puzzle`, `Slide Show`, `Weather`, and `Windows Media Center`) and extracted `sidebar.exe` UI chrome without modifying any original source files.

## Running in Development

```bash
npm install
npm start
```

## Automated 9-Gadget Verification

```bash
npm run test:smoke
```

Wait: clear `ELECTRON_RUN_AS_NODE` automatically (handled by `scripts/launch.js`).

## Packaging for Windows 11, macOS, and Linux

- **Windows 11** (run on Windows):
  ```bash
  npm run build:win
  ```
  Produces unpacked app, NSIS installer (`.exe`), and standalone Portable executable inside `dist/`.

- **macOS** (run on macOS for universal/arm64/x64 DMG & ZIP):
  ```bash
  npm run build:mac
  ```

- **Linux** (builds AppImage & `.zip` on Linux, or `.zip` + `linux-unpacked` cross-built cleanly from Windows):
  ```bash
  npm run build:linux
  ```
