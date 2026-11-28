const fs = require('fs');
const path = require('path');
const crypto = require('crypto');
const {
  getUserDataDir,
  getDefaultSettingsIniPath,
  decodeTextBuffer,
} = require('./paths');

function parseSettingsIni(iniText) {
  const result = {
    dockSide: 'right',
    alwaysOnTop: false,
    sections: [],
  };

  let currentSection = null;
  const lines = String(iniText || '').split(/\r?\n/);
  const sectionMap = {};

  for (const rawLine of lines) {
    const line = rawLine.trim();
    if (!line || line.startsWith(';') || line.startsWith('#')) continue;
    const secMatch = line.match(/^\[([^\]]+)\]$/);
    if (secMatch) {
      currentSection = secMatch[1];
      if (!sectionMap[currentSection]) sectionMap[currentSection] = {};
      continue;
    }
    const eq = line.indexOf('=');
    if (eq > 0 && currentSection) {
      const k = line.slice(0, eq).trim();
      const v = line.slice(eq + 1).trim();
      sectionMap[currentSection][k] = v;
    }
  }

  const root = sectionMap.Root || {};
  if (root.SidebarDockSide && root.SidebarDockSide.toLowerCase() === 'left') {
    result.dockSide = 'left';
  }
  if (root.SidebarAlwaysOnTop === 'true' || root.SidebarAlwaysOnTop === '1') {
    result.alwaysOnTop = true;
  }

  const pickerKeys = Object.keys(root)
    .filter((k) => /^Section\d+$/i.test(k))
    .sort((a, b) => Number(a.slice(7)) - Number(b.slice(7)));

  const seenIndices = new Set();
  for (const key of pickerKeys) {
    const idx = root[key];
    seenIndices.add(idx);
    const sec = sectionMap[idx] || {};
    const rawPath = sec.PrivateSetting_GadgetName || '';
    let decodedPath = rawPath;
    try {
      decodedPath = decodeURIComponent(rawPath);
    } catch {
      // keep raw
    }
    const folderMatch = decodedPath.match(/([^\\/]+\.gadget)\s*$/i);
    if (!folderMatch) continue;

    const gadgetId = folderMatch[1];
    const dropType = (sec.PrivateSetting_GadgetDropLocation || '').toLowerCase();
    const docked = dropType !== 'floating';

    const settings = {};
    for (const [k, v] of Object.entries(sec)) {
      if (!k.startsWith('PrivateSetting_')) {
        settings[k] = v;
      }
    }

    result.sections.push({
      gadgetId,
      docked,
      x: sec.PrivateSetting_GadgetPosX != null ? Number(sec.PrivateSetting_GadgetPosX) : null,
      y: sec.PrivateSetting_GadgetPosY != null ? Number(sec.PrivateSetting_GadgetPosY) : null,
      opacity: sec.PrivateSetting_GadgetOpacity != null ? Number(sec.PrivateSetting_GadgetOpacity) : 100,
      alwaysOnTop: sec.PrivateSetting_GadgetTopmost === 'true',
      settings,
    });
  }

  return result;
}

class ConfigStore {
  constructor(catalog) {
    this.catalog = catalog;
    this.statePath = path.join(getUserDataDir(), 'sidebar-state.json');
    this.iniPath = path.join(getUserDataDir(), 'settings.ini');
    this.state = this.loadOrInit();
  }

  loadOrInit() {
    if (fs.existsSync(this.statePath)) {
      try {
        const parsed = JSON.parse(fs.readFileSync(this.statePath, 'utf8'));
        if (parsed && Array.isArray(parsed.instances)) {
          return this.normalizeState(parsed);
        }
      } catch {
        // fall through to re-init from settings.ini
      }
    }

    const defaultIniPath = getDefaultSettingsIniPath();
    let parsedIni = { dockSide: 'right', alwaysOnTop: false, sections: [] };
    if (fs.existsSync(defaultIniPath)) {
      const text = decodeTextBuffer(fs.readFileSync(defaultIniPath));
      parsedIni = parseSettingsIni(text);
    }

    const initialInstances = [];
    let order = 0;
    for (const sec of parsedIni.sections) {
      const g = this.catalog.get(sec.gadgetId);
      if (!g) continue;
      initialInstances.push({
        instanceId: crypto.randomUUID(),
        gadgetId: g.id,
        docked: sec.docked,
        opacity: Number.isFinite(sec.opacity) ? sec.opacity : 100,
        alwaysOnTop: Boolean(sec.alwaysOnTop),
        x: Number.isFinite(sec.x) ? sec.x : null,
        y: Number.isFinite(sec.y) ? sec.y : null,
        dockOrder: order++,
        settings: sec.settings || {},
      });
    }

    if (initialInstances.length === 0) {
      for (const fallbackId of ['Clock.Gadget', 'Calendar.Gadget', 'Weather.Gadget']) {
        const g = this.catalog.get(fallbackId);
        if (g) {
          initialInstances.push({
            instanceId: crypto.randomUUID(),
            gadgetId: g.id,
            docked: true,
            opacity: 100,
            alwaysOnTop: false,
            x: null,
            y: null,
            dockOrder: order++,
            settings: {},
          });
        }
      }
    }

    const state = {
      version: 2,
      sidebarVisible: true,
      dockSide: parsedIni.dockSide || 'right',
      sidebarAlwaysOnTop: Boolean(parsedIni.alwaysOnTop),
      sidebarPage: 0,
      hiddenBuiltinGadgets: [],
      instances: initialInstances,
    };

    this.state = state;
    this.save();
    return state;
  }

  normalizeState(s) {
    return {
      version: 2,
      sidebarVisible: s.sidebarVisible !== undefined ? Boolean(s.sidebarVisible) : true,
      dockSide: s.dockSide === 'left' ? 'left' : 'right',
      sidebarAlwaysOnTop: Boolean(s.sidebarAlwaysOnTop),
      sidebarPage: Number.isFinite(s.sidebarPage) ? s.sidebarPage : 0,
      hiddenBuiltinGadgets: Array.isArray(s.hiddenBuiltinGadgets) ? s.hiddenBuiltinGadgets : [],
      instances: (s.instances || []).map((inst, idx) => ({
        instanceId: inst.instanceId || crypto.randomUUID(),
        gadgetId: inst.gadgetId,
        docked: inst.docked !== undefined ? Boolean(inst.docked) : true,
        opacity: Number.isFinite(inst.opacity) ? Math.max(20, Math.min(100, inst.opacity)) : 100,
        alwaysOnTop: Boolean(inst.alwaysOnTop),
        x: Number.isFinite(inst.x) ? Math.round(inst.x) : null,
        y: Number.isFinite(inst.y) ? Math.round(inst.y) : null,
        dockOrder: Number.isFinite(inst.dockOrder) ? inst.dockOrder : idx,
        settings: inst.settings && typeof inst.settings === 'object' ? inst.settings : {},
      })),
    };
  }

  save() {
    fs.mkdirSync(path.dirname(this.statePath), { recursive: true });
    fs.writeFileSync(this.statePath, JSON.stringify(this.state, null, 2), 'utf8');
    this.writeCompatIni();
  }

  writeCompatIni() {
    try {
      const lines = [
        '[Root]',
        'SettingsVersion=00.00.00.02',
        'LayoutPosition=Default',
        `SidebarDockSide=${this.state.dockSide}`,
        `SidebarAlwaysOnTop=${this.state.sidebarAlwaysOnTop ? 'true' : 'false'}`,
      ];
      this.state.instances.forEach((inst, i) => {
        lines.push(`Section${i}=${i + 1}`);
      });
      this.state.instances.forEach((inst, i) => {
        lines.push(`[${i + 1}]`);
        const encodedName = encodeURIComponent(
          `%PROGRAMFILES%\\Windows Sidebar\\Gadgets\\${inst.gadgetId}`
        );
        lines.push(`PrivateSetting_GadgetName=${encodedName}`);
        lines.push(
          `PrivateSetting_GadgetDropLocation=${inst.docked ? 'Sidebar' : 'Floating'}`
        );
        if (inst.x !== null) lines.push(`PrivateSetting_GadgetPosX=${inst.x}`);
        if (inst.y !== null) lines.push(`PrivateSetting_GadgetPosY=${inst.y}`);
        lines.push(`PrivateSetting_GadgetOpacity=${inst.opacity}`);
        lines.push(`PrivateSetting_GadgetTopmost=${inst.alwaysOnTop ? 'true' : 'false'}`);
        for (const [k, v] of Object.entries(inst.settings || {})) {
          lines.push(`${k}=${typeof v === 'string' ? v : JSON.stringify(v)}`);
        }
      });
      fs.writeFileSync(this.iniPath, lines.join('\r\n') + '\r\n', 'utf8');
    } catch {
      // non-fatal
    }
  }

  getInstance(instanceId) {
    return this.state.instances.find((i) => i.instanceId === instanceId) || null;
  }

  addInstance(gadgetId, opts = {}) {
    const g = this.catalog.get(gadgetId);
    if (!g) return null;
    const maxOrder = this.state.instances.reduce((m, i) => Math.max(m, i.dockOrder || 0), -1);
    const inst = {
      instanceId: crypto.randomUUID(),
      gadgetId: g.id,
      docked: opts.docked !== undefined ? Boolean(opts.docked) : Boolean(this.state.sidebarVisible),
      opacity: opts.opacity || 100,
      alwaysOnTop: Boolean(opts.alwaysOnTop),
      x: Number.isFinite(opts.x) ? Math.round(opts.x) : null,
      y: Number.isFinite(opts.y) ? Math.round(opts.y) : null,
      dockOrder: maxOrder + 1,
      settings: opts.settings || {},
    };
    this.state.instances.push(inst);
    this.save();
    return inst;
  }

  updateInstance(instanceId, patch) {
    const inst = this.getInstance(instanceId);
    if (!inst) return null;
    Object.assign(inst, patch);
    this.save();
    return inst;
  }

  removeInstance(instanceId) {
    const idx = this.state.instances.findIndex((i) => i.instanceId === instanceId);
    if (idx === -1) return false;
    this.state.instances.splice(idx, 1);
    this.save();
    return true;
  }

  readSetting(instanceId, key) {
    const inst = this.getInstance(instanceId);
    if (!inst || !inst.settings) return '';
    if (!Object.prototype.hasOwnProperty.call(inst.settings, key)) return '';
    const v = inst.settings[key];
    return v === undefined || v === null ? '' : v;
  }

  readStringSetting(instanceId, key) {
    const v = this.readSetting(instanceId, key);
    return v === '' ? '' : String(v);
  }

  writeSetting(instanceId, key, value) {
    const inst = this.getInstance(instanceId);
    if (!inst) return;
    if (!inst.settings) inst.settings = {};
    inst.settings[String(key)] = value;
    this.save();
  }

  writeStringSetting(instanceId, key, value) {
    this.writeSetting(instanceId, key, value === undefined || value === null ? '' : String(value));
  }

  hideBuiltinGadget(gadgetId) {
    const g = this.catalog.get(gadgetId);
    if (!g) return;
    if (!this.state.hiddenBuiltinGadgets.some((id) => id.toLowerCase() === g.id.toLowerCase())) {
      this.state.hiddenBuiltinGadgets.push(g.id);
    }
    this.save();
  }

  restoreDefaultGadgets() {
    this.state.hiddenBuiltinGadgets = [];
    this.save();
  }
}

module.exports = { ConfigStore, parseSettingsIni };
