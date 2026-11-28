const { app, Tray, Menu, nativeImage, screen } = require('electron');
const { getChromeAssetPath } = require('./paths');
const { GadgetCatalog } = require('./gadgetCatalog');
const { ConfigStore } = require('./config');
const { SystemServices } = require('./systemServices');
const { WebAndMediaServices } = require('./wlServices');
const { registerPrivilegedSchemes, registerProtocolHandlers } = require('./protocol');
const { WindowManager } = require('./windowManager');
const { registerIpcHandlers } = require('./ipc');

if (process.platform === 'linux') {
  app.commandLine.appendSwitch('enable-transparent-visuals');
}

registerPrivilegedSchemes();

let tray = null;
let catalog = null;
let configStore = null;
let systemServices = null;
let wlServices = null;
let winManager = null;

function createTray() {
  const iconPath =
    process.platform === 'win32'
      ? getChromeAssetPath('sidebar_tray.ico')
      : getChromeAssetPath('app_icon.png');

  let trayImg = nativeImage.createFromPath(iconPath);
  if (process.platform === 'darwin') {
    trayImg = trayImg.resize({ width: 18, height: 18 });
  } else if (process.platform === 'linux') {
    trayImg = trayImg.resize({ width: 22, height: 22 });
  }

  tray = new Tray(trayImg);
  tray.setToolTip('Windows Desktop Gadgets & Sidebar');

  const rebuildTrayMenu = () => {
    const s = configStore.state;
    const menu = Menu.buildFromTemplate([
      { label: 'Desktop Gadgets...', click: () => winManager.openGalleryWindow() },
      { label: 'Bring gadgets to front', click: () => winManager.bringAllToFront() },
      { type: 'separator' },
      {
        label: 'Show Sidebar Dock',
        type: 'checkbox',
        checked: Boolean(s.sidebarVisible),
        click: (item) => winManager.setSidebarVisible(item.checked),
      },
      {
        label: 'Sidebar Position',
        submenu: [
          {
            label: 'Right Side of Screen',
            type: 'radio',
            checked: s.dockSide === 'right',
            click: () => winManager.setDockSide('right'),
          },
          {
            label: 'Left Side of Screen',
            type: 'radio',
            checked: s.dockSide === 'left',
            click: () => winManager.setDockSide('left'),
          },
        ],
      },
      {
        label: 'Sidebar Always on Top',
        type: 'checkbox',
        checked: Boolean(s.sidebarAlwaysOnTop),
        click: (item) => {
          configStore.state.sidebarAlwaysOnTop = item.checked;
          configStore.save();
          winManager.updateSidebarWindowState();
          winManager.relayoutDockedGadgets();
        },
      },
      { type: 'separator' },
      {
        label: 'Restore default gadgets',
        click: () => {
          configStore.restoreDefaultGadgets();
          winManager.broadcastUiState();
        },
      },
      {
        label: 'Exit Windows Sidebar',
        click: () => {
          app.isQuiting = true;
          app.quit();
        },
      },
    ]);
    tray.setContextMenu(menu);
  };

  rebuildTrayMenu();
  tray.on('click', () => {
    winManager.bringAllToFront();
    rebuildTrayMenu();
  });
  tray.on('right-click', rebuildTrayMenu);
}

const gotLock = app.requestSingleInstanceLock();
if (!gotLock) {
  app.quit();
} else {
  app.on('second-instance', () => {
    if (winManager) {
      winManager.bringAllToFront();
      winManager.openGalleryWindow();
    }
  });

  app.whenReady().then(async () => {
    catalog = new GadgetCatalog();
    configStore = new ConfigStore(catalog);
    systemServices = new SystemServices();
    wlServices = new WebAndMediaServices();
    winManager = new WindowManager(catalog, configStore, systemServices, wlServices);

    registerProtocolHandlers(catalog);
    registerIpcHandlers({ catalog, configStore, systemServices, wlServices, winManager });
    createTray();

    // Warm feeds, FX rates, and auto-location up to 1.8s so RSS & Currency render populated immediately
    await Promise.race([
      Promise.allSettled([
        wlServices.syncAllFeeds(),
        wlServices.getCurrencies(),
        wlServices.resolveAutoLocation(),
      ]),
      new Promise((r) => setTimeout(r, 1800)),
    ]);

    winManager.createSidebarWindow();
    winManager.launchAllConfiguredGadgets();

    screen.on('display-metrics-changed', () => {
      if (winManager) {
        winManager.updateSidebarWindowState();
        winManager.relayoutDockedGadgets();
      }
    });

    if (process.argv.includes('--open-gallery')) {
      setTimeout(() => winManager.openGalleryWindow(), 400);
    }
  });

  app.on('activate', () => {
    if (winManager) winManager.bringAllToFront();
  });

  app.on('window-all-closed', () => {
    if (app.isQuiting) app.quit();
  });

  app.on('before-quit', () => {
    app.isQuiting = true;
    if (systemServices) systemServices.stop();
  });
}
