const { contextBridge, ipcRenderer } = require('electron');

contextBridge.exposeInMainWorld('sidebarUI', {
  getState: () => ipcRenderer.invoke('ui:get-state'),
  addGadget: (gadgetId, docked) => ipcRenderer.invoke('ui:add-gadget', { gadgetId, docked }),
  openGallery: () => ipcRenderer.invoke('ui:open-gallery'),
  setDockSide: (side) => ipcRenderer.invoke('ui:set-dock-side', side),
  setSidebarVisible: (visible) => ipcRenderer.invoke('ui:set-sidebar-visible', visible),
  setSidebarTop: (top) => ipcRenderer.invoke('ui:set-sidebar-top', top),
  setPage: (page) => ipcRenderer.invoke('ui:set-page', page),
  hideBuiltinGadget: (gadgetId) => ipcRenderer.invoke('ui:hide-builtin', gadgetId),
  restoreDefaults: () => ipcRenderer.invoke('ui:restore-defaults'),
  launchMedia: (target) => ipcRenderer.send('mce:launch', target),
  windowAction: (action) => ipcRenderer.invoke('ui:window-action', action),
  onStateUpdated: (cb) => {
    const handler = (_e, data) => cb(data);
    ipcRenderer.on('ui:state-updated', handler);
    return () => ipcRenderer.removeListener('ui:state-updated', handler);
  },
  onPaginationUpdated: (cb) => {
    const handler = (_e, data) => cb(data);
    ipcRenderer.on('ui:pagination-updated', handler);
    return () => ipcRenderer.removeListener('ui:pagination-updated', handler);
  },
});
