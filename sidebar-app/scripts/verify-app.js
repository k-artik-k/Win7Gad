const fs = require('fs');
const path = require('path');
const os = require('os');
const { app } = require('electron');

const testUserData = fs.mkdtempSync(path.join(os.tmpdir(), 'win-sidebar-verify-'));
app.setPath('userData', testUserData);

const shotsDir = path.resolve(
  'C:/Users/pkart/.gemini/antigravity/brain/34b50f70-daea-48c5-8786-b1fdd3528ebd/scratch/verify_shots'
);
fs.mkdirSync(shotsDir, { recursive: true });

const { GadgetCatalog } = require('../src/main/gadgetCatalog');
const { ConfigStore } = require('../src/main/config');
const { SystemServices } = require('../src/main/systemServices');
const { WebAndMediaServices } = require('../src/main/wlServices');
const { registerPrivilegedSchemes, registerProtocolHandlers } = require('../src/main/protocol');
const { WindowManager } = require('../src/main/windowManager');
const { registerIpcHandlers } = require('../src/main/ipc');

registerPrivilegedSchemes();

function delay(ms) {
  return new Promise((r) => setTimeout(r, ms));
}

async function saveShot(win, filename) {
  if (!win || win.isDestroyed()) return;
  const img = await win.webContents.capturePage();
  fs.writeFileSync(path.join(shotsDir, filename), img.toPNG());
}

async function inspectGadgetWindow(win) {
  return win.webContents.executeJavaScript(`(async () => {
    const f = document.getElementById('gadgetFrame');
    if (!f || !f.contentDocument) return { error: 'No gadgetFrame document' };
    const doc = f.contentDocument;
    const gWin = f.contentWindow;
    const imgs = Array.from(doc.querySelectorAll('img')).concat(
      Array.from(doc.querySelectorAll('g\\\\:image, g\\\\:background')).map(el => el.shadowRoot && el.shadowRoot.querySelector('img')).filter(Boolean)
    );
    const brokenImgs = imgs
      .filter((im) => im.getAttribute('src') && (!im.complete || im.naturalWidth === 0))
      .map((im) => im.getAttribute('src') || im.src);
    const cs = doc.body ? gWin.getComputedStyle(doc.body) : null;
    const errs = gWin.__verifyErrors || [];
    return {
      title: doc.title,
      url: gWin.location.href,
      hasSystem: Boolean(gWin.System && gWin.System.Gadget),
      settingsUI: gWin.System?.Gadget?.settingsUI || '',
      flyoutFile: gWin.System?.Gadget?.Flyout?.file || '',
      bodyStyleW: doc.body?.style?.width || '',
      bodyStyleH: doc.body?.style?.height || '',
      computedW: cs?.width || '',
      computedH: cs?.height || '',
      brokenImgs,
      text: (doc.body?.innerText || '').replace(/\\s+/g, ' ').trim().slice(0, 160),
      jsErrors: errs,
    };
  })()`);
}

async function installErrorTap(win) {
  try {
    await win.webContents.executeJavaScript(`(() => {
      const f = document.getElementById('gadgetFrame');
      const tap = (w) => {
        if (!w || w.__verifyErrors) return;
        w.__verifyErrors = [];
        w.addEventListener('error', (e) => {
          w.__verifyErrors.push(String(e.message || e.error || 'Error') + ' @ ' + (e.filename || '') + ':' + (e.lineno || 0));
        });
        w.addEventListener('unhandledrejection', (e) => {
          w.__verifyErrors.push('PromiseRejection: ' + String(e.reason));
        });
      };
      tap(window);
      if (f) {
        if (f.contentWindow) tap(f.contentWindow);
        f.addEventListener('load', () => tap(f.contentWindow));
      }
    })()`);
  } catch {
    // ignore
  }
}

app.whenReady().then(async () => {
  const catalog = new GadgetCatalog();
  const configStore = new ConfigStore(catalog);
  const systemServices = new SystemServices();
  const wlServices = new WebAndMediaServices();
  await Promise.race([
    Promise.allSettled([
      wlServices.syncAllFeeds(),
      wlServices.getCurrencies(),
      wlServices.resolveAutoLocation(),
    ]),
    new Promise((r) => setTimeout(r, 4000)),
  ]);
  const winManager = new WindowManager(catalog, configStore, systemServices, wlServices);

  registerProtocolHandlers(catalog);
  registerIpcHandlers({ catalog, configStore, systemServices, wlServices, winManager });

  const report = {
    catalogCount: catalog.list().length,
    catalogIds: catalog.list().map((g) => g.id),
    sidebar: null,
    gallery: null,
    gadgets: [],
    iniWritten: false,
  };

  // 1. Sidebar rail
  const sidebarWin = winManager.createSidebarWindow();
  await delay(600);
  await saveShot(sidebarWin, '00_sidebar_rail.png');
  report.sidebar = await sidebarWin.webContents.executeJavaScript(`({
    w: window.innerWidth, h: window.innerHeight,
    text: document.body.innerText.replace(/\\s+/g, ' ').trim()
  })`);

  // 2. Gallery
  const galleryWin = winManager.openGalleryWindow();
  await delay(800);
  await saveShot(galleryWin, '00_gallery.png');
  report.gallery = await galleryWin.webContents.executeJavaScript(`({
    cards: document.querySelectorAll('.gadgetCard').length,
    cardTitles: Array.from(document.querySelectorAll('.cardTitle')).map(e => e.textContent),
    brokenIcons: Array.from(document.querySelectorAll('img')).filter(i => !i.complete || i.naturalWidth === 0).map(i => i.src),
  })`);
  galleryWin.close();

  // 3. Test EVERY single gadget individually (Docked & Undocked + Options + Flyouts + Interactions)
  const allGadgets = catalog.list();
  for (const gMeta of allGadgets) {
    console.log('[VERIFY] testing', gMeta.id);
    // Close previous gadget instances
    for (const id of Array.from(winManager.gadgetWindows.keys())) {
      winManager.closeGadget(id);
    }
    await delay(150);

    const consoleErrors = [];
    const inst = winManager.addAndLaunchGadget(gMeta.id, { docked: true });
    const entry = winManager.gadgetWindows.get(inst.instanceId);
    const win = entry.win;
    win.webContents.on('console-message', (_e, level, msg, line, src) => {
      if (level >= 3) consoleErrors.push(`[console.error] ${msg} (${src}:${line})`);
    });

    await installErrorTap(win);
    const waitMs = ['Weather.Gadget', 'Currency.Gadget', 'RSSFeeds.Gadget'].includes(gMeta.id) ? 3200 : 1000;
    await delay(waitMs);

    const safeName = gMeta.id.replace(/[^a-z0-9]/gi, '_');
    const dockedInfo = await inspectGadgetWindow(win);
    await saveShot(win, `${safeName}_1_docked.png`);

    // Interactive tests inside docked/undocked states
    let interactionNotes = [];
    let flyoutInfo = null;
    let settingsInfo = null;

    // Undock (Large / Floating mode)
    winManager.toggleDockState(inst.instanceId, false);
    await delay(900);
    const undockedInfo = await inspectGadgetWindow(win);
    await saveShot(win, `${safeName}_2_undocked.png`);

    if (gMeta.id === 'Calendar.Gadget') {
      interactionNotes.push(await win.webContents.executeJavaScript(`(() => {
        const w = document.getElementById('gadgetFrame').contentWindow;
        const d = w.document;
        const prevBtn = d.getElementById('bPrev');
        if (prevBtn) prevBtn.click();
        return 'Calendar clicked bPrev -> ' + (d.body.innerText || '').replace(/\\s+/g, ' ').trim().slice(0, 60);
      })()`));
      await delay(300);
      await saveShot(win, `${safeName}_3_interacted.png`);
    }

    if (gMeta.id === 'Currency.Gadget') {
      interactionNotes.push(await win.webContents.executeJavaScript(`(() => {
        const w = document.getElementById('gadgetFrame').contentWindow;
        const inp = w.document.querySelector('input[type="text"], input');
        if (inp) {
          inp.value = '100';
          inp.dispatchEvent(new w.Event('keyup', { bubbles: true }));
        }
        return 'Currency value="100" -> ' + (w.document.body.innerText || '').replace(/\\s+/g, ' ').trim().slice(0, 120);
      })()`));
      await delay(300);
      await saveShot(win, `${safeName}_3_interacted.png`);
    }

    if (gMeta.id === 'PicturePuzzle.Gadget') {
      interactionNotes.push(await win.webContents.executeJavaScript(`(() => {
        const w = document.getElementById('gadgetFrame').contentWindow;
        const hintBtn = w.document.getElementById('hintButton') || w.document.getElementById('hint');
        const shufBtn = w.document.getElementById('shuffleButton') || w.document.getElementById('shuffle');
        if (shufBtn) shufBtn.click();
        return 'PicturePuzzle shuffled; imgs=' + w.document.querySelectorAll('img').length;
      })()`));
      await delay(300);
      await saveShot(win, `${safeName}_3_interacted.png`);
    }

    if (gMeta.id === 'RSSFeeds.Gadget' || gMeta.id === 'MediaCenter.Gadget') {
      // Trigger flyout test if items exist
      const hasFly = await win.webContents.executeJavaScript(`(() => {
        const w = document.getElementById('gadgetFrame').contentWindow;
        const d = w.document;
        const clickable = d.querySelector('.headlineLink, .feedItemTitle, [onclick], a');
        if (clickable) { clickable.click(); return clickable.textContent || clickable.id || 'clicked'; }
        if (w.System?.Gadget?.Flyout?.file) { w.System.Gadget.Flyout.show = true; return 'forced-flyout'; }
        return null;
      })()`);
      await delay(900);
      if (entry.flyoutWin && !entry.flyoutWin.isDestroyed()) {
        await saveShot(entry.flyoutWin, `${safeName}_flyout.png`);
        flyoutInfo = await entry.flyoutWin.webContents.executeJavaScript(`({
          w: window.innerWidth, h: window.innerHeight,
          text: (document.body?.innerText || '').replace(/\\s+/g, ' ').trim().slice(0, 140)
        })`);
        entry.flyoutWin.close();
      }
      interactionNotes.push('Flyout attempt=' + hasFly);
    }

    // Test Settings / Options dialog if settingsUI is registered
    if (entry.settingsUI) {
      await win.webContents.executeJavaScript(`document.getElementById('gadgetFrame').contentWindow.__openSettingsDialog()`);
      await delay(800);
      if (entry.settingsWin && !entry.settingsWin.isDestroyed()) {
        await saveShot(entry.settingsWin, `${safeName}_options.png`);
        settingsInfo = await entry.settingsWin.webContents.executeJavaScript(`(() => {
          const sf = document.getElementById('settingsContentFrame');
          const sd = sf && sf.contentDocument;
          return {
            dialogW: window.innerWidth, dialogH: window.innerHeight,
            settingsSrc: sf?.src || '',
            contentW: sd?.body?.style?.width || sd?.body?.scrollWidth || 0,
            contentH: sd?.body?.style?.height || sd?.body?.scrollHeight || 0,
            selectsCount: sd ? sd.querySelectorAll('select').length : 0,
            optionCounts: sd ? Array.from(sd.querySelectorAll('select')).map(s => s.options.length) : [],
            text: sd ? (sd.body?.innerText || '').replace(/\\s+/g, ' ').trim().slice(0, 140) : '',
          };
        })()`);
        await entry.settingsWin.webContents.executeJavaScript(`setTimeout(() => document.getElementById('btnOk').click(), 10); true`);
        await delay(350);
        if (entry.settingsWin && !entry.settingsWin.isDestroyed()) {
          await entry.settingsWin.webContents.executeJavaScript(`setTimeout(() => document.getElementById('btnCancel').click(), 10); true`);
          await delay(250);
        }
      }
    }

    report.gadgets.push({
      id: gMeta.id,
      docked: dockedInfo,
      undocked: undockedInfo,
      flyout: flyoutInfo,
      settings: settingsInfo,
      interactionNotes,
      consoleErrors,
    });
  }

  report.iniWritten = fs.existsSync(path.join(testUserData, 'settings.ini'));
  const reportPath = path.join(shotsDir, 'verify_report.json');
  fs.writeFileSync(reportPath, JSON.stringify(report, null, 2), 'utf8');
  console.log('VERIFY_DONE:' + reportPath);

  systemServices.stop();
  app.isQuiting = true;
  app.quit();
});
