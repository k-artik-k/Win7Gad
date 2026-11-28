const { ipcMain, shell, BrowserWindow } = require('electron');

function registerIpcHandlers({ catalog, configStore, systemServices, wlServices, winManager }) {
  let cachedAutoGeo = { lat: 47.6062, lon: -122.3321, name: 'Seattle, WA' };
  wlServices.resolveAutoLocation().then((loc) => { if (loc) cachedAutoGeo = loc; }).catch(() => {});

  ipcMain.on('sync:init-context', (event, instanceId) => {
    const inst = configStore.getInstance(instanceId);
    const gadget = inst ? catalog.get(inst.gadgetId) : null;
    event.returnValue = {
      instanceId,
      instance: inst,
      gadget,
      dockSide: configStore.state.dockSide,
      sidebarVisible: configStore.state.sidebarVisible,
      machine: systemServices.getMachineInfo(),
      timeZonesData: systemServices.getTimeZonesData(),
      feedsData: wlServices.feedsStore,
      mediaData: wlServices.getMediaCenterData(inst?.gadgetId),
      platform: process.platform,
    };
  });

  ipcMain.on('sync:settings-read', (event, { instanceId, key }) => {
    event.returnValue = configStore.readSetting(instanceId, key);
  });

  ipcMain.on('sync:settings-read-string', (event, { instanceId, key }) => {
    event.returnValue = configStore.readStringSetting(instanceId, key);
  });

  ipcMain.on('sync:settings-write', (event, { instanceId, key, value }) => {
    configStore.writeSetting(instanceId, key, value);
    event.returnValue = true;
  });

  ipcMain.on('sync:settings-write-string', (event, { instanceId, key, value }) => {
    configStore.writeStringSetting(instanceId, key, value);
    event.returnValue = true;
  });

  ipcMain.on('sync:machine-info', (event) => {
    event.returnValue = systemServices.getMachineInfo();
  });

  ipcMain.on('sync:local-time', (event, tz) => {
    event.returnValue = systemServices.getLocalTimeString(tz);
  });

  ipcMain.on('sync:auto-location', (event) => {
    event.returnValue = cachedAutoGeo;
  });

  ipcMain.on('sync:env-var', (event, name) => {
    event.returnValue = systemServices.getEnvironmentVar(name);
  });

  ipcMain.on('sync:known-folder', (event, nameOrGuid) => {
    const p = systemServices.resolveKnownFolder(nameOrGuid);
    event.returnValue = systemServices.inspectShellItem(p);
  });

  ipcMain.on('sync:shell-item', (event, targetPath) => {
    event.returnValue = systemServices.inspectShellItem(targetPath);
  });

  ipcMain.on('sync:shell-list', (event, dirPath) => {
    event.returnValue = systemServices.listDirectoryItems(dirPath);
  });

  ipcMain.on('sync:choose-folder', (event, { instanceId, title }) => {
    const entry = winManager.gadgetWindows.get(instanceId);
    const parent = (entry && entry.settingsWin && !entry.settingsWin.isDestroyed())
      ? entry.settingsWin
      : (entry && entry.win && !entry.win.isDestroyed() ? entry.win : null);
    event.returnValue = systemServices.chooseFolder(parent, title);
  });

  ipcMain.on('sync:choose-file', (event, { instanceId, forOpen, filter, initDir, title }) => {
    const entry = winManager.gadgetWindows.get(instanceId);
    const parent = (entry && entry.settingsWin && !entry.settingsWin.isDestroyed())
      ? entry.settingsWin
      : (entry && entry.win && !entry.win.isDestroyed() ? entry.win : null);
    event.returnValue = systemServices.chooseFile(parent, forOpen, filter, initDir, title);
  });

  ipcMain.on('sync:recycle-info', (event) => {
    event.returnValue = { size: 0, itemCount: 0 };
  });

  ipcMain.on('sync:media-data', (event) => {
    event.returnValue = wlServices.getMediaCenterData();
  });

  ipcMain.on('shell:execute', (_event, { file, args, dir }) => {
    systemServices.executeTarget(file, args, dir);
  });

  ipcMain.on('sound:beep', () => {
    shell.beep();
  });

  ipcMain.on('gadget:set-settings-ui', (_event, { instanceId, file }) => {
    const entry = winManager.gadgetWindows.get(instanceId);
    if (entry) {
      entry.settingsUI = file || '';
      if (entry.win && !entry.win.isDestroyed()) {
        entry.win.webContents.send('gadget:has-options', Boolean(entry.settingsUI));
      }
    }
  });

  ipcMain.on('gadget:set-flyout-file', (_event, { instanceId, file }) => {
    const entry = winManager.gadgetWindows.get(instanceId);
    if (entry) entry.flyoutFile = file || '';
  });

  ipcMain.on('gadget:resize', (_event, { instanceId, width, height }) => {
    winManager.resizeGadgetWindow(instanceId, width, height);
  });

  ipcMain.on('gadget:toggle-dock', (_event, instanceId) => {
    winManager.toggleDockState(instanceId);
  });

  ipcMain.on('gadget:close', (_event, instanceId) => {
    winManager.closeGadget(instanceId);
  });

  ipcMain.on('gadget:context-menu', (_event, instanceId) => {
    winManager.showGadgetContextMenu(instanceId);
  });

  ipcMain.on('gadget:drag-start', (_event, { instanceId, screenX, screenY }) => {
    winManager.startDrag(instanceId, screenX, screenY);
  });

  ipcMain.on('gadget:drag-move', (_event, { instanceId, screenX, screenY }) => {
    winManager.moveDrag(instanceId, screenX, screenY);
  });

  ipcMain.on('gadget:drag-end', (_event, instanceId) => {
    winManager.endDrag(instanceId);
  });

  ipcMain.on('flyout:resize', (_event, { instanceId, width, height }) => {
    winManager.resizeFlyoutWindow(instanceId, width, height);
  });

  ipcMain.on('flyout:close', (_event, instanceId) => {
    winManager.closeFlyoutWindow(instanceId);
  });

  ipcMain.on('settings-dialog:resize', (_event, { instanceId, width, height }) => {
    winManager.resizeSettingsWindow(instanceId, width, height);
  });

  ipcMain.handle('wl:weather-search-code', async (_e, { code, celsius }) => {
    return wlServices.weatherSearchByCode(code, celsius);
  });

  ipcMain.handle('wl:weather-search-location', async (_e, { query, celsius }) => {
    return wlServices.weatherSearchByLocation(query, celsius);
  });

  ipcMain.handle('wl:get-currencies', async () => {
    return wlServices.getCurrencies();
  });

  ipcMain.handle('rss:sync', async (_e, { url }) => {
    return wlServices.syncAllFeeds(url || null);
  });

  ipcMain.handle('rss:mark-read', async (_e, { feedName, guid, isRead, all }) => {
    return wlServices.markFeedReadState(feedName, guid, isRead, all);
  });

  ipcMain.handle('rss:add-feed', async (_e, { name, url }) => {
    return wlServices.addCustomFeed(name, url);
  });

  ipcMain.handle('rss:remove-feed', async (_e, { urlOrName }) => {
    return wlServices.removeCustomFeed(urlOrName);
  });

  ipcMain.on('mce:launch', (_event, param) => {
    if (param && !String(param).startsWith('builtin://')) {
      const opened = systemServices.executeTarget(param);
      if (opened) return;
    }
    winManager.openMediaViewer(param || '');
  });

  ipcMain.handle('ui:get-state', () => winManager.getFullUiState());
  ipcMain.handle('ui:add-gadget', (_e, { gadgetId, docked }) => {
    return winManager.addAndLaunchGadget(gadgetId, { docked });
  });
  ipcMain.handle('ui:open-gallery', () => {
    winManager.openGalleryWindow();
    return true;
  });
  ipcMain.handle('ui:set-dock-side', (_e, side) => {
    winManager.setDockSide(side);
    return winManager.getFullUiState();
  });
  ipcMain.handle('ui:set-sidebar-visible', (_e, visible) => {
    winManager.setSidebarVisible(visible);
    return winManager.getFullUiState();
  });
  ipcMain.handle('ui:set-sidebar-top', (_e, top) => {
    configStore.state.sidebarAlwaysOnTop = Boolean(top);
    configStore.save();
    winManager.updateSidebarWindowState();
    winManager.relayoutDockedGadgets();
    return winManager.getFullUiState();
  });
  ipcMain.handle('ui:set-page', (_e, page) => {
    configStore.state.sidebarPage = Number(page) || 0;
    configStore.save();
    winManager.relayoutDockedGadgets();
    return winManager.getFullUiState();
  });
  ipcMain.handle('ui:hide-builtin', (_e, gadgetId) => {
    configStore.hideBuiltinGadget(gadgetId);
    winManager.broadcastUiState();
    return winManager.getFullUiState();
  });
  ipcMain.handle('ui:restore-defaults', () => {
    configStore.restoreDefaultGadgets();
    winManager.broadcastUiState();
    return winManager.getFullUiState();
  });
  ipcMain.handle('ui:window-action', (e, action) => {
    const win = BrowserWindow.fromWebContents(e.sender);
    if (!win) return;
    if (action === 'close') win.close();
    else if (action === 'minimize') win.minimize();
    else if (action === 'maximize') {
      if (win.isMaximized()) win.unmaximize();
      else win.maximize();
    }
  });
}

module.exports = { registerIpcHandlers };
