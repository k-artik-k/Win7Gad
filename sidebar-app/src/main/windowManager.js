const { BrowserWindow, Menu, screen, shell } = require('electron');
const { getChromeAssetPath, getPreloadPath } = require('./paths');

const SIDEBAR_WIDTH = 152;
const HOVER_BAR_WIDTH = 28;
const SLOT_GAP = 10;
const RAIL_TOP_PADDING = 36;
const RAIL_BOTTOM_PADDING = 36;

class WindowManager {
  constructor(catalog, configStore, systemServices, wlServices) {
    this.catalog = catalog;
    this.config = configStore;
    this.system = systemServices;
    this.wl = wlServices;

    this.sidebarWin = null;
    this.galleryWin = null;
    this.mediaViewerWin = null;

    // instanceId -> { win, gadgetMeta, width, height, settingsUI, flyoutFile, flyoutWin, settingsWin }
    this.gadgetWindows = new Map();
    this.dragState = null;
    this.blurTimers = new Map();
  }

  getSidebarWorkArea() {
    return screen.getPrimaryDisplay().workArea;
  }

  getSidebarBounds() {
    const wa = this.getSidebarWorkArea();
    const x =
      this.config.state.dockSide === 'left'
        ? wa.x
        : wa.x + wa.width - SIDEBAR_WIDTH;
    return {
      x,
      y: wa.y,
      width: SIDEBAR_WIDTH,
      height: wa.height,
    };
  }

  createSidebarWindow() {
    if (this.sidebarWin && !this.sidebarWin.isDestroyed()) {
      this.updateSidebarWindowState();
      return this.sidebarWin;
    }

    const bounds = this.getSidebarBounds();
    this.sidebarWin = new BrowserWindow({
      ...bounds,
      frame: false,
      transparent: true,
      resizable: false,
      movable: false,
      minimizable: false,
      maximizable: false,
      skipTaskbar: true,
      hasShadow: false,
      alwaysOnTop: Boolean(this.config.state.sidebarAlwaysOnTop),
      show: false,
      icon: getChromeAssetPath('app_icon.png'),
      webPreferences: {
        preload: getPreloadPath('uiPreload.js'),
        contextIsolation: true,
        nodeIntegration: false,
        sandbox: false,
      },
    });

    this.sidebarWin.loadURL('gadget://app/ui/sidebar.html');
    this.sidebarWin.once('ready-to-show', () => {
      if (this.sidebarWin && !this.sidebarWin.isDestroyed() && this.config.state.sidebarVisible) {
        this.sidebarWin.showInactive();
      }
    });
    this.sidebarWin.on('closed', () => {
      this.sidebarWin = null;
    });

    return this.sidebarWin;
  }

  updateSidebarWindowState() {
    if (!this.sidebarWin || this.sidebarWin.isDestroyed()) return;
    const bounds = this.getSidebarBounds();
    this.sidebarWin.setBounds(bounds);
    this.sidebarWin.setAlwaysOnTop(Boolean(this.config.state.sidebarAlwaysOnTop), 'floating');
    if (this.config.state.sidebarVisible) {
      if (!this.sidebarWin.isVisible()) this.sidebarWin.showInactive();
    } else {
      if (this.sidebarWin.isVisible()) this.sidebarWin.hide();
    }
    this.broadcastUiState();
  }

  broadcastUiState() {
    const payload = this.getFullUiState();
    if (this.sidebarWin && !this.sidebarWin.isDestroyed()) {
      this.sidebarWin.webContents.send('ui:state-updated', payload);
    }
    if (this.galleryWin && !this.galleryWin.isDestroyed()) {
      this.galleryWin.webContents.send('ui:state-updated', payload);
    }
  }

  getFullUiState() {
    const gadgets = this.catalog.list(this.config.state.hiddenBuiltinGadgets);
    const activeByGadgetId = {};
    for (const inst of this.config.state.instances) {
      activeByGadgetId[inst.gadgetId] = (activeByGadgetId[inst.gadgetId] || 0) + 1;
    }
    return {
      dockSide: this.config.state.dockSide,
      sidebarVisible: this.config.state.sidebarVisible,
      sidebarAlwaysOnTop: this.config.state.sidebarAlwaysOnTop,
      sidebarPage: this.config.state.sidebarPage,
      activeByGadgetId,
      instances: this.config.state.instances,
      gadgets,
    };
  }

  launchAllConfiguredGadgets() {
    for (const inst of this.config.state.instances) {
      this.createGadgetWindow(inst);
    }
    this.relayoutDockedGadgets();
  }

  createGadgetWindow(inst) {
    if (!inst) return null;
    if (this.gadgetWindows.has(inst.instanceId)) {
      const existing = this.gadgetWindows.get(inst.instanceId);
      if (existing.win && !existing.win.isDestroyed()) {
        existing.win.show();
        return existing.win;
      }
    }

    const gadgetMeta = this.catalog.get(inst.gadgetId);
    if (!gadgetMeta) return null;

    const initW = (inst.docked ? 136 : 200) + HOVER_BAR_WIDTH;
    const initH = 148;
    const wa = this.getSidebarWorkArea();
    const posX =
      inst.x !== null && inst.x !== undefined
        ? inst.x
        : Math.max(wa.x + 40, wa.x + wa.width - SIDEBAR_WIDTH - initW - 30);
    const posY =
      inst.y !== null && inst.y !== undefined ? inst.y : wa.y + 40;

    const win = new BrowserWindow({
      x: posX,
      y: posY,
      width: initW,
      height: initH,
      frame: false,
      transparent: true,
      resizable: false,
      maximizable: false,
      minimizable: false,
      fullscreenable: false,
      skipTaskbar: true,
      hasShadow: false,
      alwaysOnTop: Boolean(inst.alwaysOnTop || (inst.docked && this.config.state.sidebarAlwaysOnTop)),
      opacity: Math.max(0.2, Math.min(1, (inst.opacity || 100) / 100)),
      show: false,
      icon: getChromeAssetPath('app_icon.png'),
      webPreferences: {
        preload: getPreloadPath('gadgetPreload.js'),
        contextIsolation: false,
        nodeIntegration: false,
        nodeIntegrationInSubFrames: true,
        sandbox: false,
        additionalArguments: [`--gadget-instance-id=${inst.instanceId}`],
      },
    });

    const entry = {
      instanceId: inst.instanceId,
      win,
      gadgetMeta,
      contentWidth: inst.docked ? 130 : 180,
      contentHeight: 140,
      settingsUI: '',
      flyoutFile: '',
      flyoutWin: null,
      settingsWin: null,
    };
    this.gadgetWindows.set(inst.instanceId, entry);

    win.webContents.setWindowOpenHandler(({ frameName }) => {
      if (frameName && frameName.startsWith('__gadget_flyout_')) {
        return {
          action: 'allow',
          overrideBrowserWindowOptions: {
            width: 300,
            height: 260,
            frame: false,
            transparent: true,
            resizable: false,
            maximizable: false,
            minimizable: false,
            skipTaskbar: true,
            hasShadow: false,
            alwaysOnTop: true,
            show: false,
            webPreferences: {
              preload: getPreloadPath('gadgetPreload.js'),
              contextIsolation: false,
              nodeIntegration: false,
              nodeIntegrationInSubFrames: true,
              sandbox: false,
              additionalArguments: [`--gadget-instance-id=${inst.instanceId}`],
            },
          },
        };
      }

      if (frameName && frameName.startsWith('__gadget_settings_')) {
        const parentBounds = win.getBounds();
        const modalW = 360;
        const modalH = 340;
        const cx = Math.round(parentBounds.x + parentBounds.width / 2 - modalW / 2);
        const cy = Math.round(parentBounds.y + parentBounds.height / 2 - modalH / 2);
        const clamped = this.clampBoundsToWorkArea({ x: cx, y: cy, width: modalW, height: modalH });
        return {
          action: 'allow',
          overrideBrowserWindowOptions: {
            ...clamped,
            frame: false,
            transparent: false,
            resizable: false,
            maximizable: false,
            minimizable: false,
            skipTaskbar: true,
            hasShadow: true,
            alwaysOnTop: true,
            backgroundColor: '#f0f0f0',
            show: true,
            icon: getChromeAssetPath('app_icon.png'),
            webPreferences: {
              preload: getPreloadPath('gadgetPreload.js'),
              contextIsolation: false,
              nodeIntegration: false,
              nodeIntegrationInSubFrames: true,
              sandbox: false,
              additionalArguments: [`--gadget-instance-id=${inst.instanceId}`],
            },
          },
        };
      }

      return { action: 'deny' };
    });

    win.webContents.on('will-navigate', (event, url) => {
      if (url && !/^gadget:\/\//i.test(url)) {
        event.preventDefault();
        if (/^https?:\/\//i.test(url)) shell.openExternal(url).catch(() => {});
      }
    });

    win.webContents.on('did-create-window', (childWin, details) => {
      childWin.webContents.on('will-navigate', (event, url) => {
        if (url && !/^gadget:\/\//i.test(url)) {
          event.preventDefault();
          if (/^https?:\/\//i.test(url)) shell.openExternal(url).catch(() => {});
        }
      });
      const fname = details.frameName || '';
      if (fname.startsWith('__gadget_flyout_')) {
        this.attachFlyoutWindow(entry, childWin);
      } else if (fname.startsWith('__gadget_settings_')) {
        this.attachSettingsWindow(entry, childWin);
      }
    });

    const hostUrl = `gadget://app/ui/gadgetHost.html?instanceId=${encodeURIComponent(inst.instanceId)}`;
    win.loadURL(hostUrl);

    win.once('ready-to-show', () => {
      if (!win.isDestroyed()) {
        if (inst.docked && this.config.state.sidebarVisible) {
          this.relayoutDockedGadgets();
        }
        win.showInactive();
      }
    });

    win.on('closed', () => {
      if (entry.flyoutWin && !entry.flyoutWin.isDestroyed()) entry.flyoutWin.close();
      if (entry.settingsWin && !entry.settingsWin.isDestroyed()) entry.settingsWin.close();
      this.gadgetWindows.delete(inst.instanceId);
    });

    return win;
  }

  attachFlyoutWindow(entry, flyoutWin) {
    if (entry.flyoutWin && !entry.flyoutWin.isDestroyed()) {
      entry.flyoutWin.close();
    }
    entry.flyoutWin = flyoutWin;
    this.positionFlyoutNextToGadget(entry, 300, 260);
    flyoutWin.show();

    flyoutWin.on('blur', () => {
      const t = setTimeout(() => {
        if (flyoutWin && !flyoutWin.isDestroyed() && !flyoutWin.isFocused()) {
          // Notify parent gadget onHide & hide/close
          if (entry.win && !entry.win.isDestroyed()) {
            entry.win.webContents.send('gadget:flyout-hidden');
          }
          flyoutWin.close();
        }
      }, 150);
      this.blurTimers.set(entry.instanceId, t);
    });

    flyoutWin.on('focus', () => {
      const existingTimer = this.blurTimers.get(entry.instanceId);
      if (existingTimer) {
        clearTimeout(existingTimer);
        this.blurTimers.delete(entry.instanceId);
      }
    });

    flyoutWin.on('closed', () => {
      if (entry.flyoutWin === flyoutWin) {
        entry.flyoutWin = null;
      }
      if (entry.win && !entry.win.isDestroyed()) {
        entry.win.webContents.send('gadget:flyout-hidden');
      }
    });
  }

  positionFlyoutNextToGadget(entry, width, height) {
    if (!entry.flyoutWin || entry.flyoutWin.isDestroyed() || !entry.win || entry.win.isDestroyed()) {
      return;
    }
    const gBounds = entry.win.getBounds();
    const display = screen.getDisplayMatching(gBounds);
    const wa = display.workArea;
    const isRightHalf = gBounds.x + gBounds.width / 2 > wa.x + wa.width / 2;
    const targetX = isRightHalf
      ? gBounds.x - width - 4
      : gBounds.x + entry.contentWidth + 4;
    const targetY = gBounds.y;
    const clamped = this.clampBoundsToWorkArea({ x: targetX, y: targetY, width, height }, display);
    entry.flyoutWin.setBounds(clamped);
  }

  resizeFlyoutWindow(instanceId, width, height) {
    const entry = this.gadgetWindows.get(instanceId);
    if (!entry || !entry.flyoutWin || entry.flyoutWin.isDestroyed()) return;
    const w = Math.max(120, Math.min(800, Math.ceil(width)));
    const h = Math.max(80, Math.min(720, Math.ceil(height)));
    this.positionFlyoutNextToGadget(entry, w, h);
  }

  closeFlyoutWindow(instanceId) {
    const entry = this.gadgetWindows.get(instanceId);
    if (entry && entry.flyoutWin && !entry.flyoutWin.isDestroyed()) {
      entry.flyoutWin.close();
    }
  }

  attachSettingsWindow(entry, settingsWin) {
    if (entry.settingsWin && !entry.settingsWin.isDestroyed()) {
      entry.settingsWin.focus();
      settingsWin.close();
      return;
    }
    entry.settingsWin = settingsWin;
    settingsWin.on('closed', () => {
      if (entry.settingsWin === settingsWin) {
        entry.settingsWin = null;
      }
    });
  }

  resizeSettingsWindow(instanceId, width, height) {
    const entry = this.gadgetWindows.get(instanceId);
    if (!entry || !entry.settingsWin || entry.settingsWin.isDestroyed()) return;
    const w = Math.max(290, Math.min(680, Math.ceil(width)));
    const h = Math.max(170, Math.min(640, Math.ceil(height)));
    const cur = entry.settingsWin.getBounds();
    const cx = Math.round(cur.x + cur.width / 2 - w / 2);
    const cy = Math.round(cur.y + cur.height / 2 - h / 2);
    const clamped = this.clampBoundsToWorkArea({ x: cx, y: cy, width: w, height: h });
    entry.settingsWin.setBounds(clamped);
  }

  clampBoundsToWorkArea(bounds, displayOverride = null) {
    const disp = displayOverride || screen.getDisplayMatching(bounds);
    const wa = disp.workArea;
    const w = Math.min(bounds.width, wa.width);
    const h = Math.min(bounds.height, wa.height);
    const x = Math.max(wa.x, Math.min(wa.x + wa.width - w, Math.round(bounds.x)));
    const y = Math.max(wa.y, Math.min(wa.y + wa.height - h, Math.round(bounds.y)));
    return { x, y, width: w, height: h };
  }

  resizeGadgetWindow(instanceId, contentW, contentH) {
    const entry = this.gadgetWindows.get(instanceId);
    if (!entry || !entry.win || entry.win.isDestroyed()) return;
    const cw = Math.max(40, Math.min(900, Math.ceil(contentW)));
    const ch = Math.max(40, Math.min(900, Math.ceil(contentH)));
    entry.contentWidth = cw;
    entry.contentHeight = ch;

    const totalW = cw + HOVER_BAR_WIDTH;
    const totalH = Math.max(ch, 96);
    const cur = entry.win.getBounds();
    entry.win.setSize(totalW, totalH);

    const inst = this.config.getInstance(instanceId);
    if (inst && inst.docked && this.config.state.sidebarVisible) {
      this.relayoutDockedGadgets();
    } else {
      const clamped = this.clampBoundsToWorkArea({ x: cur.x, y: cur.y, width: totalW, height: totalH });
      if (clamped.x !== cur.x || clamped.y !== cur.y) {
        entry.win.setPosition(clamped.x, clamped.y);
      }
    }
  }

  relayoutDockedGadgets() {
    if (!this.config.state.sidebarVisible) return;
    const rail = this.getSidebarBounds();
    const dockLeft = this.config.state.dockSide === 'left';

    const dockedInstances = this.config.state.instances
      .filter((i) => i.docked)
      .sort((a, b) => (a.dockOrder || 0) - (b.dockOrder || 0));

    let curY = rail.y + RAIL_TOP_PADDING;
    const maxY = rail.y + rail.height - RAIL_BOTTOM_PADDING;

    // Distribute pages if many docked gadgets exceed vertical workArea
    const pages = [[]];
    let pageY = curY;
    for (const inst of dockedInstances) {
      const entry = this.gadgetWindows.get(inst.instanceId);
      const h = entry ? Math.max(entry.contentHeight, 48) : 140;
      if (pages[pages.length - 1].length > 0 && pageY + h > maxY) {
        pages.push([]);
        pageY = curY;
      }
      pages[pages.length - 1].push(inst);
      pageY += h + SLOT_GAP;
    }

    const totalPages = pages.length;
    let activePage = Math.max(0, Math.min(totalPages - 1, this.config.state.sidebarPage || 0));
    if (activePage !== this.config.state.sidebarPage) {
      this.config.state.sidebarPage = activePage;
      this.config.save();
    }

    const visibleSet = new Set(pages[activePage].map((i) => i.instanceId));

    let slotY = rail.y + RAIL_TOP_PADDING;
    for (const inst of dockedInstances) {
      const entry = this.gadgetWindows.get(inst.instanceId);
      if (!entry || !entry.win || entry.win.isDestroyed()) continue;

      if (!visibleSet.has(inst.instanceId)) {
        if (entry.win.isVisible()) entry.win.hide();
        continue;
      }

      const contentW = entry.contentWidth || 130;
      const contentH = entry.contentHeight || 140;
      const winW = contentW + HOVER_BAR_WIDTH;
      const winH = Math.max(contentH, 96);

      // Center gadget inside 152px Sidebar rail, keeping hover bar on outer desktop edge
      const sideMargin = Math.max(6, Math.round((SIDEBAR_WIDTH - contentW) / 2));
      const x = dockLeft
        ? rail.x + sideMargin
        : rail.x + SIDEBAR_WIDTH - sideMargin - contentW - HOVER_BAR_WIDTH;

      entry.win.setBounds({ x, y: slotY, width: winW, height: winH });
      entry.win.setAlwaysOnTop(
        Boolean(inst.alwaysOnTop || this.config.state.sidebarAlwaysOnTop),
        'floating'
      );
      if (!entry.win.isVisible()) entry.win.showInactive();
      entry.win.moveTop();
      slotY += contentH + SLOT_GAP;
    }

    if (this.sidebarWin && !this.sidebarWin.isDestroyed()) {
      this.sidebarWin.webContents.send('ui:pagination-updated', {
        currentPage: activePage,
        totalPages,
      });
    }
  }

  toggleDockState(instanceId, forceDocked = null) {
    const inst = this.config.getInstance(instanceId);
    const entry = this.gadgetWindows.get(instanceId);
    if (!inst || !entry) return null;

    const nextDocked = forceDocked !== null ? Boolean(forceDocked) : !inst.docked;
    const patch = { docked: nextDocked };

    if (!nextDocked) {
      // Undocking onto desktop: offset slightly onto desktop from rail
      const b = entry.win.getBounds();
      const wa = this.getSidebarWorkArea();
      if (this.config.state.sidebarVisible) {
        const destX =
          this.config.state.dockSide === 'left'
            ? wa.x + SIDEBAR_WIDTH + 24
            : wa.x + wa.width - SIDEBAR_WIDTH - b.width - 24;
        patch.x = destX;
        patch.y = b.y;
        entry.win.setPosition(destX, b.y);
      }
    }

    this.config.updateInstance(instanceId, patch);
    if (entry.win && !entry.win.isDestroyed()) {
      entry.win.webContents.send('gadget:host-config-changed', {
        docked: nextDocked,
        dockSide: this.config.state.dockSide,
      });
    }
    this.relayoutDockedGadgets();
    this.broadcastUiState();
    return patch;
  }

  startDrag(instanceId, screenX, screenY) {
    const entry = this.gadgetWindows.get(instanceId);
    if (!entry || !entry.win || entry.win.isDestroyed()) return;
    const bounds = entry.win.getBounds();
    this.dragState = {
      instanceId,
      offsetX: screenX - bounds.x,
      offsetY: screenY - bounds.y,
      bounds,
    };
  }

  moveDrag(instanceId, screenX, screenY) {
    if (!this.dragState || this.dragState.instanceId !== instanceId) return;
    const entry = this.gadgetWindows.get(instanceId);
    if (!entry || !entry.win || entry.win.isDestroyed()) return;
    const nextX = Math.round(screenX - this.dragState.offsetX);
    const nextY = Math.round(screenY - this.dragState.offsetY);
    entry.win.setPosition(nextX, nextY);
    if (entry.flyoutWin && !entry.flyoutWin.isDestroyed()) {
      const fb = entry.flyoutWin.getBounds();
      this.positionFlyoutNextToGadget(entry, fb.width, fb.height);
    }
  }

  endDrag(instanceId) {
    if (!this.dragState || this.dragState.instanceId !== instanceId) return;
    const entry = this.gadgetWindows.get(instanceId);
    this.dragState = null;
    if (!entry || !entry.win || entry.win.isDestroyed()) return;

    const bounds = entry.win.getBounds();
    const clamped = this.clampBoundsToWorkArea(bounds);
    if (clamped.x !== bounds.x || clamped.y !== bounds.y) {
      entry.win.setPosition(clamped.x, clamped.y);
    }

    // Snap into Sidebar Rail if dropped inside it while Sidebar is visible
    let shouldDock = false;
    if (this.config.state.sidebarVisible) {
      const rail = this.getSidebarBounds();
      const centerX = clamped.x + entry.contentWidth / 2;
      if (centerX >= rail.x && centerX <= rail.x + rail.width) {
        shouldDock = true;
      }
    }

    const inst = this.config.getInstance(instanceId);
    if (inst) {
      this.config.updateInstance(instanceId, {
        x: clamped.x,
        y: clamped.y,
        docked: shouldDock,
      });
      if (shouldDock !== inst.docked || shouldDock) {
        entry.win.webContents.send('gadget:host-config-changed', {
          docked: shouldDock,
          dockSide: this.config.state.dockSide,
        });
        this.relayoutDockedGadgets();
      }
    }
  }

  closeGadget(instanceId) {
    const entry = this.gadgetWindows.get(instanceId);
    if (entry && entry.win && !entry.win.isDestroyed()) {
      entry.win.close();
    }
    this.config.removeInstance(instanceId);
    this.relayoutDockedGadgets();
    this.broadcastUiState();
  }

  addAndLaunchGadget(gadgetId, opts = {}) {
    const inst = this.config.addInstance(gadgetId, opts);
    if (!inst) return null;
    this.createGadgetWindow(inst);
    this.relayoutDockedGadgets();
    this.broadcastUiState();
    return inst;
  }

  openGalleryWindow() {
    if (this.galleryWin && !this.galleryWin.isDestroyed()) {
      this.galleryWin.show();
      this.galleryWin.focus();
      return this.galleryWin;
    }

    this.galleryWin = new BrowserWindow({
      width: 780,
      height: 500,
      minWidth: 660,
      minHeight: 420,
      frame: false,
      transparent: false,
      resizable: true,
      maximizable: true,
      minimizable: true,
      backgroundColor: '#ffffff',
      icon: getChromeAssetPath('app_icon.png'),
      title: 'Desktop Gadgets',
      webPreferences: {
        preload: getPreloadPath('uiPreload.js'),
        contextIsolation: true,
        nodeIntegration: false,
        sandbox: false,
      },
    });

    this.galleryWin.loadURL('gadget://app/ui/gallery.html');
    this.galleryWin.on('closed', () => {
      this.galleryWin = null;
    });
    return this.galleryWin;
  }

  openMediaViewer(launchTarget) {
    if (this.mediaViewerWin && !this.mediaViewerWin.isDestroyed()) {
      this.mediaViewerWin.loadURL(
        `gadget://app/ui/mediaViewer.html?target=${encodeURIComponent(launchTarget || '')}`
      );
      this.mediaViewerWin.show();
      this.mediaViewerWin.focus();
      return;
    }
    this.mediaViewerWin = new BrowserWindow({
      width: 560,
      height: 360,
      frame: true,
      autoHideMenuBar: true,
      backgroundColor: '#0c1c36',
      icon: getChromeAssetPath('app_icon.png'),
      title: 'Windows Media Center Showcase',
      webPreferences: {
        preload: getPreloadPath('uiPreload.js'),
        contextIsolation: true,
        nodeIntegration: false,
        sandbox: false,
      },
    });
    this.mediaViewerWin.loadURL(
      `gadget://app/ui/mediaViewer.html?target=${encodeURIComponent(launchTarget || '')}`
    );
    this.mediaViewerWin.on('closed', () => {
      this.mediaViewerWin = null;
    });
  }

  showGadgetContextMenu(instanceId) {
    const entry = this.gadgetWindows.get(instanceId);
    const inst = this.config.getInstance(instanceId);
    if (!entry || !inst || !entry.win || entry.win.isDestroyed()) return;

    const opacityLevels = [20, 40, 60, 80, 100];
    const hasOptions = Boolean(entry.settingsUI);

    const template = [
      {
        label: 'Add gadgets...',
        click: () => this.openGalleryWindow(),
      },
      { type: 'separator' },
      {
        label: 'Move',
        click: () => {
          entry.win.webContents.send('gadget:flash-move');
        },
      },
      {
        label: 'Size',
        submenu: [
          {
            label: 'Small size (Docked)',
            type: 'radio',
            checked: Boolean(inst.docked),
            click: () => this.toggleDockState(instanceId, true),
          },
          {
            label: 'Large size (Floating)',
            type: 'radio',
            checked: !inst.docked,
            click: () => this.toggleDockState(instanceId, false),
          },
        ],
      },
      {
        label: 'Always on top',
        type: 'checkbox',
        checked: Boolean(inst.alwaysOnTop),
        click: (menuItem) => {
          this.config.updateInstance(instanceId, { alwaysOnTop: menuItem.checked });
          entry.win.setAlwaysOnTop(
            Boolean(menuItem.checked || (inst.docked && this.config.state.sidebarAlwaysOnTop)),
            'floating'
          );
        },
      },
      {
        label: 'Opacity',
        submenu: opacityLevels.map((lvl) => ({
          label: `${lvl}%`,
          type: 'radio',
          checked: Math.round((inst.opacity || 100) / 20) * 20 === lvl,
          click: () => {
            this.config.updateInstance(instanceId, { opacity: lvl });
            entry.win.setOpacity(lvl / 100);
          },
        })),
      },
      { type: 'separator' },
      {
        label: 'Options...',
        enabled: hasOptions,
        click: () => {
          entry.win.webContents.send('gadget:open-options-trigger');
        },
      },
      {
        label: 'Close gadget',
        click: () => this.closeGadget(instanceId),
      },
    ];

    const menu = Menu.buildFromTemplate(template);
    menu.popup({ window: entry.win });
  }

  bringAllToFront() {
    if (this.sidebarWin && !this.sidebarWin.isDestroyed() && this.config.state.sidebarVisible) {
      this.sidebarWin.moveTop();
    }
    for (const entry of this.gadgetWindows.values()) {
      if (entry.win && !entry.win.isDestroyed() && entry.win.isVisible()) {
        entry.win.moveTop();
      }
    }
  }

  setSidebarVisible(visible) {
    this.config.state.sidebarVisible = Boolean(visible);
    this.config.save();
    this.updateSidebarWindowState();
    for (const entry of this.gadgetWindows.values()) {
      if (!entry.win || entry.win.isDestroyed()) continue;
      const inst = this.config.getInstance(entry.instanceId);
      if (inst && inst.docked) {
        if (!visible) {
          // When hiding Sidebar Dock rail, float docked gadgets onto desktop edge or hide?
          // Keep them visible on desktop if floating, OR toggle visibility cleanly via Tray.
          entry.win.webContents.send('gadget:host-config-changed', {
            docked: false,
            dockSide: this.config.state.dockSide,
          });
        } else {
          entry.win.webContents.send('gadget:host-config-changed', {
            docked: true,
            dockSide: this.config.state.dockSide,
          });
        }
      }
    }
    if (visible) this.relayoutDockedGadgets();
  }

  setDockSide(side) {
    this.config.state.dockSide = side === 'left' ? 'left' : 'right';
    this.config.save();
    this.updateSidebarWindowState();
    for (const entry of this.gadgetWindows.values()) {
      if (!entry.win || entry.win.isDestroyed()) continue;
      const inst = this.config.getInstance(entry.instanceId);
      entry.win.webContents.send('gadget:host-config-changed', {
        docked: Boolean(inst?.docked),
        dockSide: this.config.state.dockSide,
      });
    }
    this.relayoutDockedGadgets();
  }
}

module.exports = { WindowManager, SIDEBAR_WIDTH, HOVER_BAR_WIDTH };
