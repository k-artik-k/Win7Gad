const { ipcRenderer } = require('electron');

(function bootstrapGadgetPreload() {
  const href = String(window.location.href || '');

  function resolveInstanceId() {
    const arg = process.argv.find((a) => a.startsWith('--gadget-instance-id='));
    if (arg) return arg.slice('--gadget-instance-id='.length);
    try {
      const sp = new URLSearchParams(window.location.search);
      if (sp.get('instanceId')) return sp.get('instanceId');
    } catch {
      // ignore
    }
    try {
      if (window.parent && window.parent !== window && window.parent.__GADGET_INSTANCE_ID__) {
        return window.parent.__GADGET_INSTANCE_ID__;
      }
    } catch {
      // ignore
    }
    try {
      if (window.opener && window.opener.__GADGET_INSTANCE_ID__) {
        return window.opener.__GADGET_INSTANCE_ID__;
      }
    } catch {
      // ignore
    }
    return '';
  }

  const instanceId = resolveInstanceId();
  window.__GADGET_INSTANCE_ID__ = instanceId;

  // 1. Gadget Host Wrapper Chrome UI (modern HTML, no IE shims)
  if (/^gadget:\/\/app\/ui\/gadgetHost\.html/i.test(href)) {
    const ctx = ipcRenderer.sendSync('sync:init-context', instanceId);
    window.__GADGET_HOST_API__ = {
      context: ctx,
      close: () => ipcRenderer.send('gadget:close', instanceId),
      toggleDock: () => ipcRenderer.send('gadget:toggle-dock', instanceId),
      openContextMenu: () => ipcRenderer.send('gadget:context-menu', instanceId),
      dragStart: (sx, sy) => ipcRenderer.send('gadget:drag-start', { instanceId, screenX: sx, screenY: sy }),
      dragMove: (sx, sy) => ipcRenderer.send('gadget:drag-move', { instanceId, screenX: sx, screenY: sy }),
      dragEnd: () => ipcRenderer.send('gadget:drag-end', instanceId),
      resizeHost: (w, h) => ipcRenderer.send('gadget:resize', { instanceId, width: w, height: h }),
      onHasOptions: (cb) => ipcRenderer.on('gadget:has-options', (_e, val) => cb(val)),
      onHostConfigChanged: (cb) => ipcRenderer.on('gadget:host-config-changed', (_e, val) => cb(val)),
      onOpenOptionsTrigger: (cb) => ipcRenderer.on('gadget:open-options-trigger', () => cb()),
      onFlashMove: (cb) => ipcRenderer.on('gadget:flash-move', () => cb()),
      onFlyoutHidden: (cb) => ipcRenderer.on('gadget:flyout-hidden', () => cb()),
    };
    return;
  }

  // 2. Settings Dialog Wrapper UI (modern HTML footer OK/Cancel)
  if (/^gadget:\/\/app\/ui\/settingsDialog\.html/i.test(href)) {
    const ctx = ipcRenderer.sendSync('sync:init-context', instanceId);
    window.__SETTINGS_HOST_API__ = {
      context: ctx,
      resizeDialog: (w, h) => ipcRenderer.send('settings-dialog:resize', { instanceId, width: w, height: h }),
    };
    return;
  }

  // Only install full Sidebar + ActiveX + IE Quirks inside actual Gadget pages
  if (!/^gadget:\/\/app\/gadgets\//i.test(href)) {
    return;
  }

  const isFlyout = window === window.top && Boolean(window.opener);
  const isSettings = window.name === 'settingsContentFrame';
  const mainGadgetWin = isSettings
    ? (window.parent && window.parent.opener ? window.parent.opener : window.parent)
    : (isFlyout ? window.opener : window);

  const ctx = ipcRenderer.sendSync('sync:init-context', instanceId);
  const gadgetMeta = ctx.gadget || { id: 'Gadget', name: 'Gadget', dirPath: '', folderName: '' };

  function resolveAssetUrl(rawSrc) {
    if (!rawSrc) return '';
    let s = String(rawSrc).trim();
    const urlMatch = s.match(/^url\((['"]?)(.*?)\1\)$/i);
    if (urlMatch) s = urlMatch[2].trim();
    if (!s) return '';
    if (/^(?:gadget|gimage|gbackground|data|http|https|blob):/i.test(s)) return s;
    if (/^file:\/\/\//i.test(s)) {
      let fp = decodeURIComponent(s.replace(/^file:\/+/i, '/'));
      if (/^\/[A-Za-z]:/.test(fp)) fp = fp.slice(1);
      return `gimage:///${encodeURIComponent(fp)}`;
    }
    // Check absolute filesystem path (Windows C:\... or POSIX /...)
    if (/^[A-Za-z]:[\\/]/.test(s) || s.startsWith('/')) {
      return `gimage:///${encodeURIComponent(s)}`;
    }
    const cleanRel = s.replace(/\\/g, '/');
    try {
      return new URL(cleanRel, window.location.href).href;
    } catch {
      return cleanRel;
    }
  }

  // =========================================================================
  // SECTION 1: IE5 / Trident Quirks DOM Compatibility Layer
  // =========================================================================

  // Patch MouseEvent.prototype.button so IE button codes (1=left, 2=right, 4=middle) match gadget code
  try {
    const origBtnDesc = Object.getOwnPropertyDescriptor(MouseEvent.prototype, 'button');
    if (origBtnDesc && origBtnDesc.get) {
      Object.defineProperty(MouseEvent.prototype, 'button', {
        configurable: true,
        get() {
          const b = origBtnDesc.get.call(this);
          if (b === 0) return 1;
          if (b === 1) return 4;
          if (b === 2) return 2;
          return b;
        },
      });
    }
  } catch {
    // ignore
  }

  // Polyfill fromElement / toElement on MouseEvent if missing
  if (!('fromElement' in MouseEvent.prototype)) {
    Object.defineProperty(MouseEvent.prototype, 'fromElement', {
      configurable: true,
      get() { return this.relatedTarget; },
    });
  }
  if (!('toElement' in MouseEvent.prototype)) {
    Object.defineProperty(MouseEvent.prototype, 'toElement', {
      configurable: true,
      get() { return this.relatedTarget; },
    });
  }

  // Global window.event tracking across capture listeners
  let currentWindowEvent = null;
  const evTypes = [
    'click', 'dblclick', 'mousedown', 'mouseup', 'mousemove',
    'mouseover', 'mouseout', 'mouseenter', 'mouseleave',
    'keydown', 'keyup', 'keypress', 'change', 'input', 'submit',
    'focus', 'blur', 'focusin', 'focusout', 'wheel', 'mousewheel',
  ];
  for (const t of evTypes) {
    window.addEventListener(t, (e) => {
      currentWindowEvent = e;
    }, true);
  }
  try {
    const nativeEventDesc = Object.getOwnPropertyDescriptor(window, 'event');
    Object.defineProperty(window, 'event', {
      configurable: true,
      get() {
        const nat = nativeEventDesc && nativeEventDesc.get ? nativeEventDesc.get.call(window) : undefined;
        return nat || currentWindowEvent;
      },
    });
  } catch {
    // Chromium already defines window.event inside handlers
  }

  // navigator IE aliases & screen DPI metrics
  try {
    Object.defineProperty(navigator, 'userLanguage', { get: () => (navigator.language || 'en-us').toLowerCase(), configurable: true });
    Object.defineProperty(navigator, 'systemLanguage', { get: () => (navigator.language || 'en-us').toLowerCase(), configurable: true });
    Object.defineProperty(navigator, 'browserLanguage', { get: () => (navigator.language || 'en-us').toLowerCase(), configurable: true });
  } catch {
    // ignore
  }
  // JScript / IE Quirks `Date.prototype.getYear()` returns 4-digit year outside 1900..1999
  Date.prototype.getYear = function () {
    const y = this.getFullYear();
    return y >= 1900 && y < 2000 ? y - 1900 : y;
  };
  try {
    Object.defineProperty(screen, 'logicalXDPI', { value: 96, configurable: true });
    Object.defineProperty(screen, 'logicalYDPI', { value: 96, configurable: true });
    Object.defineProperty(screen, 'deviceXDPI', {
      get: () => Math.round((window.devicePixelRatio || 1) * 96),
      configurable: true,
    });
    Object.defineProperty(screen, 'deviceYDPI', {
      get: () => Math.round((window.devicePixelRatio || 1) * 96),
      configurable: true,
    });
  } catch {
    // ignore
  }

  window.toStaticHTML = function (html) {
    return String(html || '')
      .replace(/<script\b[\s\S]*?<\/script>/gi, '')
      .replace(/\son[a-z]+\s*=\s*(?:"[^"]*"|'[^']*'|[^\s>]+)/gi, '');
  };

  // VBScript polyfills (used by Calendar, Weather, MediaCenter)
  window.vbsGetLocale = () => 1033;
  window.vbsFirstDayOfWeek = () => 1; // 1 = vbSunday in VBScript
  window.vbsDayOfWeek = (d) => {
    const dt = d ? new Date(d) : new Date();
    return dt.getDay() + 1;
  };
  window.vbsMonthNameShort = (m) => {
    const names = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
    return names[(Number(m) - 1 + 12) % 12] || '';
  };
  window.vbsMonthNameLong = (m) => {
    const names = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];
    return names[(Number(m) - 1 + 12) % 12] || '';
  };
  window.vbsWeekDayNameShort = (d) => {
    const names = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];
    return names[(Number(d) - 1 + 7) % 7] || '';
  };
  window.vbsWeekDayNameLong = (d) => {
    const names = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'];
    return names[(Number(d) - 1 + 7) % 7] || '';
  };
  window.alertVB = (msg) => {
    console.warn('[Gadget alertVB]', msg);
  };

  // `<script for="obj" ...>` event attachment
  const pendingForEvents = [];
  window.__attachForEvent = function (objId, evName, fn) {
    pendingForEvents.push({ objId, evName, fn });
    const el = document.getElementById(objId);
    if (el) {
      el['__on_' + evName] = fn;
      el.addEventListener(evName, (e) => fn(e.detail !== undefined ? e.detail : e));
    }
  };
  document.addEventListener('DOMContentLoaded', () => {
    for (const item of pendingForEvents) {
      const el = document.getElementById(item.objId);
      if (el && !el['__on_' + item.evName]) {
        el['__on_' + item.evName] = item.fn;
        el.addEventListener(item.evName, (e) => item.fn(e.detail !== undefined ? e.detail : e));
      }
    }
  });

  // attachEvent / detachEvent / fireEvent / setCapture / releaseCapture
  const attachMap = new WeakMap();
  function polyfillAttachEvent(proto) {
    if (!proto) return;
    proto.attachEvent = function (evName, fn) {
      if (typeof fn !== 'function') return false;
      const type = String(evName || '').replace(/^on/i, '').toLowerCase();
      let map = attachMap.get(this);
      if (!map) {
        map = new Map();
        attachMap.set(this, map);
      }
      const key = `${type}::${fn.toString().slice(0, 64)}`;
      const wrapper = (e) => fn.call(this, e);
      map.set(fn, { type, wrapper, key });
      this.addEventListener(type, wrapper, false);
      return true;
    };
    proto.detachEvent = function (evName, fn) {
      const map = attachMap.get(this);
      if (!map) return;
      const rec = map.get(fn);
      if (rec) {
        this.removeEventListener(rec.type, rec.wrapper, false);
        map.delete(fn);
      }
    };
    proto.fireEvent = function (evName, evObj) {
      const type = String(evName || '').replace(/^on/i, '').toLowerCase();
      const ev = new Event(type, { bubbles: true, cancelable: true });
      if (evObj && typeof evObj === 'object') Object.assign(ev, evObj);
      return this.dispatchEvent(ev);
    };
  }
  polyfillAttachEvent(window);
  polyfillAttachEvent(Document.prototype);
  polyfillAttachEvent(Element.prototype);

  Element.prototype.setCapture = Element.prototype.setCapture || function () {};
  Document.prototype.releaseCapture = Document.prototype.releaseCapture || function () {};
  Element.prototype.createTextRange = Element.prototype.createTextRange || function () {
    return { collapse() {}, moveStart() {}, moveEnd() {}, select() {}, text: '' };
  };

  // Document.createElement('<tag ...>') IE syntax support
  const nativeCreateElement = Document.prototype.createElement;
  Document.prototype.createElement = function (tagName, options) {
    if (typeof tagName === 'string' && tagName.trim().startsWith('<')) {
      const trimmed = tagName.trim();
      const isTableRow = /^<(tr|tbody|thead|tfoot)\b/i.test(trimmed);
      const isTableCell = /^<(td|th)\b/i.test(trimmed);
      const tmp = nativeCreateElement.call(this, isTableCell ? 'tr' : isTableRow ? 'table' : 'div');
      tmp.innerHTML = trimmed;
      if (tmp.firstElementChild) {
        return tmp.firstElementChild;
      }
    }
    return nativeCreateElement.call(this, tagName, options);
  };

  // Wrap Element.prototype.setAttribute for IE `className` and expando JS property mirror
  const nativeSetAttribute = Element.prototype.setAttribute;
  const nativeGetAttribute = Element.prototype.getAttribute;
  const standardAttrs = new Set(['id', 'class', 'style', 'src', 'href', 'type', 'value', 'name', 'title', 'alt', 'tabindex', 'disabled', 'checked', 'selected', 'readonly', 'dir', 'lang', 'for', 'width', 'height', 'border', 'cellpadding', 'cellspacing', 'colspan', 'rowspan', 'align', 'valign', 'nowrap', 'usemap', 'shape', 'coords', 'unselectable', 'hidefocus', 'data-raw-xml-b64']);
  function hydrateCustomAttributes(el) {
    if (!el || !el.attributes || el.__customAttrsHydrated) return;
    el.__customAttrsHydrated = true;
    for (let i = 0; i < el.attributes.length; i++) {
      const a = el.attributes[i];
      const low = a.name.toLowerCase();
      if (!standardAttrs.has(low) && !low.startsWith('data-') && !low.startsWith('on')) {
        if (el[a.name] === undefined) {
          try { el[a.name] = a.value; } catch { /* ignore */ }
        }
      }
    }
  }
  Object.defineProperty(HTMLElement.prototype, 'divType', {
    configurable: true,
    get() {
      return this.__ie_divType !== undefined
        ? this.__ie_divType
        : (nativeGetAttribute.call(this, 'divtype') ?? undefined);
    },
    set(v) {
      this.__ie_divType = v;
      try { nativeSetAttribute.call(this, 'divtype', String(v)); } catch { /* ignore */ }
    },
  });
  Element.prototype.setAttribute = function (name, value) {
    if (typeof name === 'string') {
      const low = name.toLowerCase();
      if (low === 'classname') {
        this.className = value;
        return;
      }
      if (!standardAttrs.has(low)) {
        try { this[name] = value; } catch { /* ignore */ }
      }
    }
    nativeSetAttribute.call(this, name, value);
  };
  Element.prototype.getAttribute = function (name, flags) {
    if (typeof name === 'string' && name.toLowerCase() === 'classname') {
      return this.className || '';
    }
    const val = nativeGetAttribute.call(this, name);
    if (val === null && typeof name === 'string' && !standardAttrs.has(name.toLowerCase()) && this[name] !== undefined) {
      return this[name];
    }
    return val;
  };

  // Img / arbitrary element `.disabled` polyfill (used by PicturePuzzle)
  try {
    const origInputDisabled = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'disabled');
    const origSelectDisabled = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'disabled');
    const origBtnDisabled = Object.getOwnPropertyDescriptor(HTMLButtonElement.prototype, 'disabled');
    Object.defineProperty(HTMLElement.prototype, 'disabled', {
      configurable: true,
      get() {
        if (this instanceof HTMLInputElement && origInputDisabled?.get) return origInputDisabled.get.call(this);
        if (this instanceof HTMLSelectElement && origSelectDisabled?.get) return origSelectDisabled.get.call(this);
        if (this instanceof HTMLButtonElement && origBtnDisabled?.get) return origBtnDisabled.get.call(this);
        return Boolean(this.__ieDisabled);
      },
      set(v) {
        if (this instanceof HTMLInputElement && origInputDisabled?.set) return origInputDisabled.set.call(this, Boolean(v));
        if (this instanceof HTMLSelectElement && origSelectDisabled?.set) return origSelectDisabled.set.call(this, Boolean(v));
        if (this instanceof HTMLButtonElement && origBtnDisabled?.set) return origBtnDisabled.set.call(this, Boolean(v));
        const boolVal = v === true || v === 'true' || v === 'disabled';
        this.__ieDisabled = boolVal;
        this.style.pointerEvents = boolVal ? 'none' : '';
      },
    });
  } catch {
    // ignore
  }

  // CSSStyleDeclaration IE properties (styleFloat, pos*, pixel*, numeric px auto-append)
  try {
    const pxProps = ['left', 'top', 'right', 'bottom', 'width', 'height', 'backgroundPositionX', 'backgroundPositionY'];
    for (const p of pxProps) {
      const desc = Object.getOwnPropertyDescriptor(CSSStyleDeclaration.prototype, p);
      if (desc && desc.set && desc.get) {
        Object.defineProperty(CSSStyleDeclaration.prototype, p, {
          configurable: true,
          get() { return desc.get.call(this); },
          set(v) {
            let val = v;
            if (typeof val === 'number' && Number.isFinite(val)) {
              val = `${val}px`;
            } else if (typeof val === 'string' && /^-?\d+(?:\.\d+)?$/.test(val.trim())) {
              val = `${val.trim()}px`;
            }
            desc.set.call(this, val);
          },
        });
      }
    }

    const posProps = [
      ['posLeft', 'left', parseFloat],
      ['posTop', 'top', parseFloat],
      ['posWidth', 'width', parseFloat],
      ['posHeight', 'height', parseFloat],
      ['pixelLeft', 'left', (x) => parseInt(x, 10) || 0],
      ['pixelTop', 'top', (x) => parseInt(x, 10) || 0],
      ['pixelWidth', 'width', (x) => parseInt(x, 10) || 0],
      ['pixelHeight', 'height', (x) => parseInt(x, 10) || 0],
    ];
    for (const [alias, targetProp, parser] of posProps) {
      Object.defineProperty(CSSStyleDeclaration.prototype, alias, {
        configurable: true,
        get() { return parser(this[targetProp]) || 0; },
        set(v) {
          const n = Number(v);
          this[targetProp] = Number.isFinite(n) ? `${n}px` : v;
        },
      });
    }

    Object.defineProperty(CSSStyleDeclaration.prototype, 'styleFloat', {
      configurable: true,
      get() { return this.cssFloat; },
      set(v) { this.cssFloat = v; },
    });

    // Hook `style.filter = "alpha(opacity=50)"`
    const filterDesc = Object.getOwnPropertyDescriptor(CSSStyleDeclaration.prototype, 'filter');
    if (filterDesc && filterDesc.set && filterDesc.get) {
      Object.defineProperty(CSSStyleDeclaration.prototype, 'filter', {
        configurable: true,
        get() { return filterDesc.get.call(this); },
        set(v) {
          const str = String(v || '');
          const alphaMatch = str.match(/opacity\s*=\s*(\d+(?:\.\d+)?)/i);
          if (/alpha\(/i.test(str) && alphaMatch) {
            this.opacity = String(Math.max(0, Math.min(1, Number(alphaMatch[1]) / 100)));
            return;
          }
          if (/progid:DXImageTransform/i.test(str)) {
            return; // handled via el.filters
          }
          filterDesc.set.call(this, v);
        },
      });
    }
  } catch {
    // ignore
  }

  Object.defineProperty(Element.prototype, 'currentStyle', {
    configurable: true,
    get() { return window.getComputedStyle(this); },
  });
  Object.defineProperty(Element.prototype, 'runtimeStyle', {
    configurable: true,
    get() { return this.style; },
  });

  // Callable collection wrapper (makes `coll(i)` and `coll.tags(tag)` work like IE)
  function makeCallableCollection(collection) {
    if (!collection) return collection;
    const fn = function (idx) {
      if (typeof idx === 'number' || /^\d+$/.test(String(idx))) {
        return collection[Number(idx)] || null;
      }
      return collection.namedItem ? collection.namedItem(idx) : collection[idx] || null;
    };
    return new Proxy(fn, {
      get(_t, prop) {
        if (prop === 'tags') {
          return (tagName) => {
            const upper = String(tagName || '').toLowerCase();
            const arr = Array.from(collection).filter(
              (el) => el.tagName && el.tagName.toLowerCase() === upper
            );
            return makeCallableCollection(Object.assign(arr, {
              item: (i) => arr[i] || null,
              namedItem: (n) => arr.find((e) => e.id === n || e.name === n) || null,
            }));
          };
        }
        const val = collection[prop];
        if (typeof val === 'function') return val.bind(collection);
        return val;
      },
      set(_t, prop, value) {
        collection[prop] = value;
        return true;
      },
    });
  }

  const natDocByTag = Document.prototype.getElementsByTagName;
  Document.prototype.getElementsByTagName = function (t) {
    return makeCallableCollection(natDocByTag.call(this, t));
  };
  const natElByTag = Element.prototype.getElementsByTagName;
  Element.prototype.getElementsByTagName = function (t) {
    return makeCallableCollection(natElByTag.call(this, t));
  };
  const natDocByName = Document.prototype.getElementsByName;
  Document.prototype.getElementsByName = function (n) {
    return makeCallableCollection(natDocByName.call(this, n));
  };
  const natSelectOptionsDesc = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'options');
  if (natSelectOptionsDesc && natSelectOptionsDesc.get) {
    Object.defineProperty(HTMLSelectElement.prototype, 'options', {
      configurable: true,
      get() { return makeCallableCollection(natSelectOptionsDesc.get.call(this)); },
    });
  }
  Object.defineProperty(Element.prototype, 'all', {
    configurable: true,
    get() { return makeCallableCollection(this.getElementsByTagName('*')); },
  });
  Object.defineProperty(Document.prototype, 'all', {
    configurable: true,
    get() { return makeCallableCollection(this.getElementsByTagName('*')); },
  });

  // Case-insensitive getElementById fallback (for `Main` vs `main`, etc.)
  const natGetById = Document.prototype.getElementById;
  Document.prototype.getElementById = function (id) {
    const direct = natGetById.call(this, id);
    if (direct) return direct;
    if (!id) return null;
    const low = String(id).toLowerCase();
    const all = this.querySelectorAll('[id],[name]');
    for (const el of all) {
      if ((el.id && el.id.toLowerCase() === low) || (el.getAttribute('name') || '').toLowerCase() === low) {
        return el;
      }
    }
    return null;
  };

  // `HTMLElement.prototype.filters` DXImageTransform proxy (Opacity & Smooth Transitions)
  Object.defineProperty(HTMLElement.prototype, 'filters', {
    configurable: true,
    get() {
      if (this.__ieFiltersProxy) return this.__ieFiltersProxy;
      const el = this;
      const makeAlphaObj = () => {
        let isEnabled = true;
        const alpha = {
          get opacity() {
            const cur = el.style.opacity;
            return cur === '' ? 100 : Math.round(Number(cur) * 100);
          },
          set opacity(v) {
            const num = Math.max(0, Math.min(100, Number(v) || 0));
            el.style.opacity = String(num / 100);
          },
          get Opacity() { return this.opacity; },
          set Opacity(v) { this.opacity = v; },
          get Enabled() { return isEnabled; },
          set Enabled(v) { isEnabled = Boolean(v); },
          get enabled() { return isEnabled; },
          set enabled(v) { isEnabled = Boolean(v); },
        };
        return alpha;
      };
      const makeTransitionObj = () => {
        const trans = {
          Duration: 0.6,
          Percent: 0,
          Status: 0,
          Enabled: true,
          get enabled() { return this.Enabled; },
          set enabled(v) { this.Enabled = Boolean(v); },
          get duration() { return this.Duration; },
          set duration(v) { this.Duration = Number(v) || 0.6; },
          get opacity() {
            const cur = el.style.opacity;
            return cur === '' ? 100 : Math.round(Number(cur) * 100);
          },
          set opacity(v) {
            const num = Math.max(0, Math.min(100, Number(v) || 0));
            el.style.opacity = String(num / 100);
          },
          apply() {
            el.style.transition = 'none';
            el.style.opacity = '0.02';
          },
          Apply() { this.apply(); },
          play(dur) {
            const d = Number(dur || this.Duration || 0.5);
            requestAnimationFrame(() => {
              el.style.transition = `opacity ${d}s ease-in-out`;
              el.style.opacity = '1';
            });
          },
          Play(dur) { this.play(dur); },
          stop() {
            el.style.transition = 'none';
            el.style.opacity = '1';
          },
          Stop() { this.stop(); },
        };
        return trans;
      };
      const registry = {
        alpha: makeAlphaObj(),
        transition: makeTransitionObj(),
        item(key) {
          if (typeof key === 'number' || /^\d+$/.test(String(key))) {
            return Number(key) === 0 ? registry.transition : registry.alpha;
          }
          if (/alpha/i.test(String(key))) return registry.alpha;
          return registry.transition;
        },
        length: 1,
      };
      const callable = function (key) { return registry.item(key); };
      this.__ieFiltersProxy = new Proxy(callable, {
        get(_t, prop) {
          if (typeof prop === 'symbol') return registry[prop];
          if (prop === 'length') return 1;
          if (prop === 'item') return registry.item;
          if (prop === 0 || prop === '0') return registry.transition;
          if (/alpha/i.test(String(prop))) return registry.alpha;
          return registry.transition;
        },
      });
      return this.__ieFiltersProxy;
    },
  });

  // `<XML id="...">` Data Islands support (Calendar)
  function attachXmlIslandApi(el) {
    if (!el || el.__xmlIslandEnhanced) return;
    el.__xmlIslandEnhanced = true;
    const rawB64 = el.getAttribute('data-raw-xml-b64');
    let xmlStr = '';
    if (rawB64) {
      try {
        xmlStr = decodeURIComponent(escape(atob(rawB64)));
      } catch {
        xmlStr = atob(rawB64);
      }
    } else {
      xmlStr = el.innerHTML;
    }
    const wrapped = `<xmlroot>${xmlStr}</xmlroot>`;
    const doc = new DOMParser().parseFromString(wrapped, 'text/xml');
    const docEl = doc.documentElement ? (doc.documentElement.firstElementChild || doc.documentElement) : null;
    if (docEl) {
      attachXmlNodeMethods(docEl, doc);
    }
    attachXmlNodeMethods(doc, doc);
    Object.defineProperty(el, 'XMLDocument', { get: () => doc, configurable: true });
    Object.defineProperty(el, 'documentElement', { get: () => docEl, configurable: true });
    el.selectSingleNode = (xp) => doc.selectSingleNode(xp);
    el.selectNodes = (xp) => doc.selectNodes(xp);
  }

  function attachXmlNodeMethods(node, ownerDoc) {
    if (!node || node.__xmlEnhanced) return;
    node.__xmlEnhanced = true;
    node.selectSingleNode = function (xpath) {
      try {
        const res = ownerDoc.evaluate(xpath, this, null, XPathResult.FIRST_ORDERED_NODE_TYPE, null);
        const found = res.singleNodeValue;
        if (found) attachXmlNodeMethods(found, ownerDoc);
        return found;
      } catch {
        return null;
      }
    };
    node.selectNodes = function (xpath) {
      const list = [];
      try {
        const res = ownerDoc.evaluate(xpath, this, null, XPathResult.ORDERED_NODE_SNAPSHOT_TYPE, null);
        for (let i = 0; i < res.snapshotLength; i++) {
          const item = res.snapshotItem(i);
          attachXmlNodeMethods(item, ownerDoc);
          list.push(item);
        }
      } catch {
        // ignore
      }
      return list;
    };
    Object.defineProperty(node, 'text', {
      configurable: true,
      get() { return this.textContent; },
    });
  }

  // =========================================================================
  // SECTION 2: Custom <g:background>, <g:image>, <g:text> Elements
  // =========================================================================

  function applyTransformStyle(el) {
    const rot = Number(el.__gRotation || 0);
    el.style.transformOrigin = '50% 50%';
    el.style.transform = rot ? `rotate(${rot}deg)` : '';
  }

  function upgradeGTextElement(el) {
    if (el.__gUpgraded) return el;
    el.__gUpgraded = true;
    el.style.position = el.style.position || 'absolute';
    el.style.whiteSpace = 'nowrap';
    el.style.pointerEvents = 'none';

    const state = {
      value: el.textContent || '',
      font: 'Segoe UI',
      fontSize: 12,
      align: 'left',
      color: '#ffffff',
      opacity: 100,
    };

    const sync = () => {
      el.textContent = state.value;
      el.style.fontFamily = state.font;
      el.style.fontSize = typeof state.fontSize === 'number' ? `${state.fontSize}px` : state.fontSize;
      el.style.textAlign = state.align;
      el.style.color = state.color;
      el.style.opacity = String(Math.max(0, Math.min(1, state.opacity / 100)));
    };
    sync();

    Object.defineProperties(el, {
      value: { get: () => state.value, set: (v) => { state.value = String(v ?? ''); sync(); } },
      font: { get: () => state.font, set: (v) => { state.font = String(v || 'Segoe UI'); sync(); } },
      fontSize: { get: () => state.fontSize, set: (v) => { state.fontSize = v; sync(); } },
      align: { get: () => state.align, set: (v) => { state.align = String(v || 'left'); sync(); } },
      color: { get: () => state.color, set: (v) => { state.color = String(v || '#fff'); sync(); } },
      opacity: { get: () => state.opacity, set: (v) => { state.opacity = Number(v); sync(); } },
      top: { get: () => parseFloat(el.style.top) || 0, set: (v) => { el.style.top = v; } },
      left: { get: () => parseFloat(el.style.left) || 0, set: (v) => { el.style.left = v; } },
      width: { get: () => parseFloat(el.style.width) || el.offsetWidth || 0, set: (v) => { el.style.width = v; } },
      height: { get: () => parseFloat(el.style.height) || el.offsetHeight || 0, set: (v) => { el.style.height = v; } },
      Rotation: {
        get: () => el.__gRotation || 0,
        set: (deg) => { el.__gRotation = Number(deg) || 0; applyTransformStyle(el); },
      },
      addShadow: {
        value: (color, radius, alpha, dx = 1, dy = 1) => {
          el.style.textShadow = `${dx}px ${dy}px ${radius || 2}px ${color || 'rgba(0,0,0,0.6)'}`;
        },
      },
      addGlow: {
        value: (color, radius) => {
          el.style.textShadow = `0 0 ${radius || 4}px ${color || '#ffffff'}`;
        },
      },
    });
    return el;
  }

  function upgradeGImageElement(el) {
    if (el.__gUpgraded) return el;
    el.__gUpgraded = true;

    const initSrc = el.getAttribute('src') || '';
    const initW = el.getAttribute('width') || el.style.width;
    const initH = el.getAttribute('height') || el.style.height;
    el.style.display = 'block';
    if (!el.style.position) el.style.position = 'absolute';
    el.style.backgroundRepeat = 'no-repeat';
    el.style.backgroundPosition = 'center center';
    el.style.backgroundSize = '100% 100%';
    el.style.pointerEvents = 'none';
    if (initW) el.style.width = initW;
    if (initH) el.style.height = initH;

    let currentRawSrc = initSrc;
    let currentOpacity = 100;
    const probeImg = new Image();

    probeImg.onload = () => {
      if (!el.style.width || el.style.width === '0px' || el.style.width === 'auto') {
        if (probeImg.naturalWidth > 0) el.style.width = `${probeImg.naturalWidth}px`;
      }
      if (!el.style.height || el.style.height === '0px' || el.style.height === 'auto') {
        if (probeImg.naturalHeight > 0) el.style.height = `${probeImg.naturalHeight}px`;
      }
    };

    const setSrc = (val) => {
      currentRawSrc = String(val || '');
      const resolved = resolveAssetUrl(currentRawSrc);
      if (resolved) {
        probeImg.src = resolved;
        el.style.backgroundImage = `url("${resolved}")`;
      } else {
        el.style.backgroundImage = 'none';
      }
    };
    if (initSrc) setSrc(initSrc);

    Object.defineProperties(el, {
      src: { get: () => currentRawSrc, set: setSrc, configurable: true },
      opacity: {
        configurable: true,
        get: () => currentOpacity,
        set: (v) => {
          currentOpacity = Math.max(0, Math.min(100, Number(v) || 0));
          el.style.opacity = String(currentOpacity / 100);
        },
      },
      top: { get: () => parseFloat(el.style.top) || 0, set: (v) => { el.style.top = v; }, configurable: true },
      left: { get: () => parseFloat(el.style.left) || 0, set: (v) => { el.style.left = v; }, configurable: true },
      width: { get: () => parseFloat(el.style.width) || el.offsetWidth || 0, set: (v) => { el.style.width = v; }, configurable: true },
      height: { get: () => parseFloat(el.style.height) || el.offsetHeight || 0, set: (v) => { el.style.height = v; }, configurable: true },
      Rotation: {
        configurable: true,
        get: () => el.__gRotation || 0,
        set: (deg) => { el.__gRotation = Number(deg) || 0; applyTransformStyle(el); },
      },
      blur: { value: (r) => { el.style.filter = `blur(${Number(r) || 0}px)`; }, configurable: true },
      brightness: { value: () => {}, configurable: true },
      softedge: { value: () => {}, configurable: true },
      addShadow: {
        configurable: true,
        value: (color, radius, _alpha, dx = 1, dy = 1) => {
          el.style.filter = `drop-shadow(${dx}px ${dy}px ${radius || 3}px ${color || 'rgba(0,0,0,0.5)'})`;
        },
      },
      addGlow: {
        configurable: true,
        value: (color, radius) => {
          el.style.filter = `drop-shadow(0 0 ${radius || 4}px ${color || '#ffffff'})`;
        },
      },
    });
    return el;
  }

  function upgradeGBackgroundElement(el) {
    if (el.__gUpgraded) return el;
    el.__gUpgraded = true;

    el.style.display = 'block';
    if (!el.style.position) el.style.position = 'relative';
    el.style.backgroundRepeat = 'no-repeat';
    el.style.backgroundPosition = '0px 0px';
    el.style.backgroundSize = '100% 100%';

    let currentSrc = el.getAttribute('src') || '';
    const probeImg = new Image();

    const syncIntrinsicSize = () => {
      if (probeImg.naturalWidth > 0 && (el.__forceIntrinsicNextLoad || !el.style.width || el.style.width === '0px')) {
        el.style.width = `${probeImg.naturalWidth}px`;
      }
      if (probeImg.naturalHeight > 0 && (el.__forceIntrinsicNextLoad || !el.style.height || el.style.height === '0px')) {
        el.style.height = `${probeImg.naturalHeight}px`;
      }
      el.__forceIntrinsicNextLoad = false;
    };
    probeImg.onload = syncIntrinsicSize;

    const setBgSrc = (val) => {
      const nextSrc = String(val || '');
      if (nextSrc !== currentSrc) {
        el.__forceIntrinsicNextLoad = true;
      }
      currentSrc = nextSrc;
      const resolved = resolveAssetUrl(currentSrc);
      if (resolved) {
        probeImg.src = resolved;
        el.style.backgroundImage = `url("${resolved}")`;
      } else {
        el.style.backgroundImage = 'none';
      }
    };
    if (currentSrc) setBgSrc(currentSrc);

    // Watch `el.style.width = 0` resize-to-intrinsic trick (used by Calendar, Weather, Currency)
    const styleObserver = new MutationObserver(() => {
      if (el.style.width === '0px') {
        if (!el.__forceIntrinsicNextLoad && probeImg.complete && probeImg.naturalWidth > 0) {
          el.style.width = `${probeImg.naturalWidth}px`;
        } else {
          el.__forceIntrinsicNextLoad = true;
        }
      }
      if (el.style.height === '0px') {
        if (!el.__forceIntrinsicNextLoad && probeImg.complete && probeImg.naturalHeight > 0) {
          el.style.height = `${probeImg.naturalHeight}px`;
        } else {
          el.__forceIntrinsicNextLoad = true;
        }
      }
    });
    styleObserver.observe(el, { attributes: true, attributeFilter: ['style'] });

    Object.defineProperties(el, {
      src: { get: () => currentSrc, set: setBgSrc, configurable: true },
      addImageObject: {
        configurable: true,
        value: (src, left = 0, top = 0) => {
          const gImg = document.createElement('g:image');
          upgradeGImageElement(gImg);
          gImg.setAttribute('data-g-dyn', '1');
          gImg.style.zIndex = '2';
          gImg.left = left;
          gImg.top = top;
          gImg.src = src;
          el.appendChild(gImg);
          return gImg;
        },
      },
      addTextObject: {
        configurable: true,
        value: (text, font, fontSize, color, left = 0, top = 0) => {
          const gTxt = document.createElement('g:text');
          upgradeGTextElement(gTxt);
          gTxt.setAttribute('data-g-dyn', '1');
          gTxt.style.zIndex = '3';
          gTxt.value = text;
          if (font) gTxt.font = font;
          if (fontSize) gTxt.fontSize = fontSize;
          if (color) gTxt.color = color;
          gTxt.left = left;
          gTxt.top = top;
          el.appendChild(gTxt);
          return gTxt;
        },
      },
      removeObjects: {
        configurable: true,
        value: () => {
          for (const ch of Array.from(el.querySelectorAll('[data-g-dyn="1"]'))) {
            ch.remove();
          }
        },
      },
    });
    return el;
  }

  // `<object id="factory" classid="clsid:9DCC3CC8-...">` IE Location API (`LocationDisp.LatLongReportFactory`)
  function attachLocationFactoryApi(el) {
    if (!el || el.__locFactoryAttached) return;
    const cid = (el.getAttribute('classid') || '').toLowerCase();
    if (!cid.includes('9dcc3cc8') && (el.id || '').toLowerCase() !== 'factory') return;
    el.__locFactoryAttached = true;
    Object.defineProperties(el, {
      Status: {
        configurable: true,
        get: () => 4, // REPORT_RUNNING
      },
      LatLongReport: {
        configurable: true,
        get: () => {
          const geo = ipcRenderer.sendSync('sync:auto-location') || { lat: 47.6062, lon: -122.3321 };
          return {
            Latitude: Number(geo.lat),
            Longitude: Number(geo.lon),
            ErrorRadius: 1000,
            Altitude: 0,
            Timestamp: new Date(),
          };
        },
      },
      ListenForReports: { value: () => {}, configurable: true },
      StopListeningForReports: { value: () => {}, configurable: true },
      RequestPermissions: { value: () => true, configurable: true },
    });
  }

  function scanAndUpgradeCustomNodes(root) {
    if (!root || !root.querySelectorAll) return;
    if (root.nodeType === 1) hydrateCustomAttributes(root);
    for (const el of root.querySelectorAll('*')) hydrateCustomAttributes(el);
    for (const el of root.querySelectorAll('g\\:background')) upgradeGBackgroundElement(el);
    for (const el of root.querySelectorAll('g\\:image')) upgradeGImageElement(el);
    for (const el of root.querySelectorAll('g\\:text')) upgradeGTextElement(el);
    for (const el of root.querySelectorAll('xml')) attachXmlIslandApi(el);
    for (const el of root.querySelectorAll('object')) attachLocationFactoryApi(el);
  }

  const mo = new MutationObserver((mutations) => {
    for (const m of mutations) {
      for (const n of m.addedNodes) {
        if (n.nodeType !== 1) continue;
        const tag = (n.tagName || '').toLowerCase();
        hydrateCustomAttributes(n);
        if (tag === 'g:background') upgradeGBackgroundElement(n);
        else if (tag === 'g:image') upgradeGImageElement(n);
        else if (tag === 'g:text') upgradeGTextElement(n);
        else if (tag === 'xml') attachXmlIslandApi(n);
        scanAndUpgradeCustomNodes(n);
      }
    }
  });
  mo.observe(document, { childList: true, subtree: true });

  // =========================================================================
  // SECTION 3: Window Sizing, Flyout, Settings Dialog Hooks & IPC Sync
  // =========================================================================

  let flyoutWindowRef = null;
  let flyoutFileValue = '';
  let settingsUIValue = '';
  let currentDocked = ctx.instance ? Boolean(ctx.instance.docked) : true;
  let currentDockSide = ctx.dockSide || 'right';

  function reportBodySize() {
    if (!document.body) return;
    const cs = window.getComputedStyle(document.body);
    const w = parseFloat(document.body.style.width) || parseFloat(cs.width) || document.body.scrollWidth;
    const h = parseFloat(document.body.style.height) || parseFloat(cs.height) || document.body.scrollHeight;
    if (w > 10 && h > 10) {
      if (isFlyout) {
        ipcRenderer.send('flyout:resize', { instanceId, width: w, height: h });
      } else if (isSettings) {
        if (window.parent && window.parent.__updateSettingsDialogSize) {
          window.parent.__updateSettingsDialogSize(w, h);
        }
      } else {
        ipcRenderer.send('gadget:resize', { instanceId, width: w, height: h });
      }
    }
  }

  window.addEventListener('DOMContentLoaded', () => {
    scanAndUpgradeCustomNodes(document.documentElement);
    reportBodySize();

    if (document.body) {
      const bodyObserver = new MutationObserver(() => reportBodySize());
      bodyObserver.observe(document.body, { attributes: true, attributeFilter: ['style', 'class'], childList: false });
      try {
        new ResizeObserver(() => reportBodySize()).observe(document.body);
      } catch {
        // ignore
      }
    }

    // Intercept right-click context menu on main gadget frame (not inside text inputs)
    if (!isFlyout && !isSettings) {
      document.addEventListener('contextmenu', (e) => {
        const tag = (e.target && e.target.tagName ? e.target.tagName : '').toLowerCase();
        if (tag === 'input' || tag === 'textarea' || tag === 'select') return;
        e.preventDefault();
        ipcRenderer.send('gadget:context-menu', instanceId);
      });
    }
  });
  window.addEventListener('load', () => {
    scanAndUpgradeCustomNodes(document.documentElement);
    reportBodySize();
    setTimeout(reportBodySize, 80);
  });

  // Main-gadget lifecycle hooks invoked by Host Chrome / Settings Dialog / Flyout
  if (!isFlyout && !isSettings) {
    window.__setDockStateFromHost = (docked, dockSide) => {
      const changed = currentDocked !== Boolean(docked);
      const sideChanged = currentDockSide !== dockSide;
      currentDocked = Boolean(docked);
      currentDockSide = dockSide;
      if (sideChanged && typeof window.System?.Gadget?.Sidebar?.onDockSideChanged === 'function') {
        try { window.System.Gadget.Sidebar.onDockSideChanged(); } catch { /* ignore */ }
      }
      if (changed) {
        const fn = currentDocked ? window.System?.Gadget?.onDock : window.System?.Gadget?.onUndock;
        if (typeof fn === 'function') {
          try { fn(); } catch (err) { console.error(err); }
        }
        reportBodySize();
      }
    };

    window.__onFlyoutHiddenFromHost = () => {
      flyoutWindowRef = null;
      if (typeof window.System?.Gadget?.Flyout?.onHide === 'function') {
        try { window.System.Gadget.Flyout.onHide(); } catch (err) { console.error(err); }
      }
    };

    window.__openSettingsDialog = () => {
      if (!settingsUIValue) return;
      if (typeof window.System?.Gadget?.onShowSettings === 'function') {
        try { window.System.Gadget.onShowSettings(); } catch { /* ignore */ }
      }
      const settingsUrl = resolveAssetUrl(settingsUIValue);
      const hostUrl = `gadget://app/ui/settingsDialog.html?instanceId=${encodeURIComponent(instanceId)}&title=${encodeURIComponent(gadgetMeta.name + ' Options')}&src=${encodeURIComponent(settingsUrl)}`;
      window.open(hostUrl, `__gadget_settings_${instanceId}`, 'width=360,height=340');
    };

    window.__fireSettingsClosing = (closeAction) => {
      const ev = {
        closeAction,
        Action: { commit: 0, cancel: 1 },
        cancel: false,
      };
      if (typeof window.System?.Gadget?.onSettingsClosing === 'function') {
        try {
          window.System.Gadget.onSettingsClosing(ev);
        } catch (err) {
          console.error('[Gadget] onSettingsClosing error:', err);
        }
      }
      return Boolean(ev.cancel);
    };

    window.__fireSettingsClosed = (closeAction) => {
      const ev = {
        closeAction,
        Action: { commit: 0, cancel: 1 },
        cancel: false,
      };
      if (typeof window.System?.Gadget?.onSettingsClosed === 'function') {
        try {
          window.System.Gadget.onSettingsClosed(ev);
        } catch (err) {
          console.error('[Gadget] onSettingsClosed error:', err);
        }
      }
      setTimeout(reportBodySize, 50);
    };
  }

  // =========================================================================
  // SECTION 4: `window.System` Scripting Object Model
  // =========================================================================

  let cachedMachine = ctx.machine;
  let lastMachineFetch = Date.now();
  function getFreshMachine() {
    const now = Date.now();
    if (now - lastMachineFetch > 500) {
      cachedMachine = ipcRenderer.sendSync('sync:machine-info');
      lastMachineFetch = now;
    }
    return cachedMachine;
  }

  const timeZonesList = ctx.timeZonesData?.zones || [];
  const currentTzObj = ctx.timeZonesData?.currentZone || timeZonesList[0];

  function wrapShellItem(raw) {
    if (!raw) return null;
    const item = {
      path: raw.path,
      name: raw.name,
      isFolder: Boolean(raw.isFolder),
      isLink: Boolean(raw.isLink),
      isFileSystem: raw.isFileSystem !== false,
      modifyDate: raw.modifyDate ? new Date(raw.modifyDate) : new Date(),
      size: raw.size || 0,
      type: raw.type || '',
      metadata: (key) => {
        if (String(key).toLowerCase() === 'dimensions') return '';
        return '';
      },
      link: null,
    };
    if (item.isFolder) {
      Object.defineProperty(item, 'SHFolder', {
        get() {
          const list = ipcRenderer.sendSync('sync:shell-list', raw.path) || [];
          const wrappedList = list.map(wrapShellItem);
          const coll = {
            count: wrappedList.length,
            item: (i) => wrappedList[Number(i)] || null,
          };
          return { Items: coll };
        },
      });
    }
    return item;
  }

  const systemGadgetObj = {
    get docked() { return mainGadgetWin === window ? currentDocked : Boolean(mainGadgetWin.System.Gadget.docked); },
    get visible() { return true; },
    get opacity() { return ctx.instance ? ctx.instance.opacity : 100; },
    get path() { return gadgetMeta.dirPath; },
    platformVersion: '1.0',
    version: gadgetMeta.version || '1.0.0.0',
    get background() { return document.getElementById('background')?.src || ''; },
    set background(v) {
      const bg = document.getElementById('background');
      if (bg) bg.src = v;
    },
    get settingsUI() {
      return mainGadgetWin === window ? settingsUIValue : mainGadgetWin.System.Gadget.settingsUI;
    },
    set settingsUI(v) {
      if (mainGadgetWin === window) {
        settingsUIValue = String(v || '');
        ipcRenderer.send('gadget:set-settings-ui', { instanceId, file: settingsUIValue });
      } else {
        mainGadgetWin.System.Gadget.settingsUI = v;
      }
    },
    get document() {
      const targetDoc = mainGadgetWin.document;
      if (targetDoc && !targetDoc.parentWindow) {
        try {
          Object.defineProperty(targetDoc, 'parentWindow', { get: () => mainGadgetWin, configurable: true });
        } catch {
          // ignore
        }
      }
      return targetDoc;
    },
    close: () => ipcRenderer.send('gadget:close', instanceId),
    beginTransition: () => {},
    endTransition: () => {},
    onDock: null,
    onUndock: null,
    onShowSettings: null,
    onSettingsClosing: null,
    onSettingsClosed: null,
    visibilityChanged: null,
    Sidebar: {
      get dockSide() { return currentDockSide; },
      onDockSideChanged: null,
    },
    SideShow: {
      enabled: false,
      addText() {},
      addImage() {},
      remove() {},
      removeAll() {},
      setFriendlyName() {},
      applicationEvent: null,
    },
    Settings: {
      read: (key) => ipcRenderer.sendSync('sync:settings-read', { instanceId, key: String(key) }),
      readString: (key) => ipcRenderer.sendSync('sync:settings-read-string', { instanceId, key: String(key) }),
      write: (key, val) => ipcRenderer.sendSync('sync:settings-write', { instanceId, key: String(key), value: val }),
      writeString: (key, val) => ipcRenderer.sendSync('sync:settings-write-string', { instanceId, key: String(key), value: val }),
    },
    Flyout: {
      get file() { return flyoutFileValue; },
      set file(v) {
        flyoutFileValue = String(v || '');
        ipcRenderer.send('gadget:set-flyout-file', { instanceId, file: flyoutFileValue });
      },
      get show() {
        return isFlyout ? true : Boolean(flyoutWindowRef && !flyoutWindowRef.closed);
      },
      set show(v) {
        const wantShow = Boolean(v);
        if (isFlyout) {
          if (!wantShow) ipcRenderer.send('flyout:close', instanceId);
          return;
        }
        if (wantShow) {
          if (!flyoutFileValue) return;
          const flyUrl = resolveAssetUrl(flyoutFileValue);
          flyoutWindowRef = window.open(flyUrl, `__gadget_flyout_${instanceId}`, 'width=300,height=260');
          if (flyoutWindowRef) {
            flyoutWindowRef.addEventListener('load', () => {
              try {
                if (typeof systemGadgetObj.Flyout.onShow === 'function') {
                  systemGadgetObj.Flyout.onShow();
                }
              } catch (err) {
                console.error('[Gadget Flyout] onShow error:', err);
              }
            });
          }
        } else {
          if (flyoutWindowRef && !flyoutWindowRef.closed) {
            flyoutWindowRef.close();
          }
          flyoutWindowRef = null;
          ipcRenderer.send('flyout:close', instanceId);
        }
      },
      get document() {
        if (isFlyout) return window.document;
        if (flyoutWindowRef && !flyoutWindowRef.closed) {
          const d = flyoutWindowRef.document;
          if (d && !d.parentWindow) {
            Object.defineProperty(d, 'parentWindow', { get: () => flyoutWindowRef, configurable: true });
          }
          return d;
        }
        return null;
      },
      onShow: null,
      onHide: null,
    },
  };

  // Ensure document.parentWindow is always set on gadget windows too
  try {
    Object.defineProperty(Document.prototype, 'parentWindow', {
      configurable: true,
      get() { return this.defaultView || window; },
    });
  } catch {
    // ignore
  }

  window.System = {
    Gadget: systemGadgetObj,
    Machine: {
      get totalMemory() { return getFreshMachine().totalMemory; },
      get availableMemory() { return getFreshMachine().availableMemory; },
      get processorArchitecture() { return getFreshMachine().processorArchitecture; },
      CPUs: {
        get count() { return (getFreshMachine().cpus || []).length; },
        item: (i) => (getFreshMachine().cpus || [])[Number(i)] || { name: 'CPU', usagePercentage: 0 },
      },
      PowerStatus: {
        get batteryStatus() { return getFreshMachine().powerStatus.batteryStatus; },
        get batteryCapacityTotal() { return getFreshMachine().powerStatus.batteryCapacityTotal; },
        get batteryPercentRemaining() { return getFreshMachine().powerStatus.batteryPercentRemaining; },
        get batteryCapacityRemaining() { return getFreshMachine().powerStatus.batteryCapacityRemaining; },
        get isPowerLineConnected() { return getFreshMachine().powerStatus.isPowerLineConnected; },
        get isBatteryCharging() { return getFreshMachine().powerStatus.isBatteryCharging; },
        powerLineStatusChanged: null,
      },
    },
    Time: {
      timeZones: {
        count: timeZonesList.length,
        item: (i) => timeZonesList[Number(i)] || null,
      },
      currentTimeZone: currentTzObj,
      getLocalTime: (tz) => ipcRenderer.sendSync('sync:local-time', tz || currentTzObj),
    },
    Shell: {
      knownFolderPath: (nameOrGuid) => {
        const res = ipcRenderer.sendSync('sync:known-folder', String(nameOrGuid || 'Pictures'));
        return res ? res.path : '';
      },
      knownFolder: (nameOrGuid) => {
        const res = wrapShellItem(ipcRenderer.sendSync('sync:known-folder', String(nameOrGuid || 'Pictures')));
        return {
          Self: res,
          get Items() { return res && res.SHFolder ? res.SHFolder.Items : { count: 0, item: () => null }; },
        };
      },
      itemFromPath: (p) => wrapShellItem(ipcRenderer.sendSync('sync:shell-item', String(p || ''))),
      chooseFolder: (title, _opts) => wrapShellItem(ipcRenderer.sendSync('sync:choose-folder', { instanceId, title: String(title || 'Select Folder') })),
      chooseFile: (forOpen, filter, initDir, title) => wrapShellItem(ipcRenderer.sendSync('sync:choose-file', { instanceId, forOpen: forOpen !== false, filter, initDir, title })),
      saveFileDialog: (filter, pathArg) => ipcRenderer.sendSync('sync:choose-file', { instanceId, forOpen: false, filter, initDir: pathArg })?.path || '',
      execute: (file, args, dir) => ipcRenderer.send('shell:execute', { file, args, dir }),
      drive: (letter) => ({
        driveLetter: String(letter || 'C').replace(':', ''),
        isReady: true,
        freeSpace: 100000,
        totalSize: 500000,
      }),
      RecycleBin: {
        get sizeUsed() { return ipcRenderer.sendSync('sync:recycle-info').size; },
        get fileCount() { return ipcRenderer.sendSync('sync:recycle-info').itemCount; },
        emptyAll() {},
        showRecycleSettings() {},
      },
    },
    Environment: {
      machineName: process.env.COMPUTERNAME || process.env.HOSTNAME || 'DESKTOP',
      getEnvironmentVariable: (name) => ipcRenderer.sendSync('sync:env-var', String(name || '')),
    },
    Sound: {
      beep: () => ipcRenderer.send('sound:beep'),
      playSound: (file) => {
        try {
          const url = resolveAssetUrl(file);
          if (url) new Audio(url).play().catch(() => {});
        } catch {
          // ignore
        }
      },
    },
    Debug: {
      outputString: (s) => console.debug(`[Gadget:${gadgetMeta.name}]`, s),
    },
    Network: {
      Wireless: {
        primaryDNSAddress: '',
        secondaryDNSAddress: '',
        ipv4Address: '127.0.0.1',
        ipv6Address: '',
        ssid: 'Connected',
        signalStrength: 100,
        connectionChanged: null,
        signalStrengthChanged: null,
      },
    },
  };

  // =========================================================================
  // SECTION 5: ActiveXObject Shims (Weather, Currency, RSS, MediaCenter, XMLDOM)
  // =========================================================================

  function createWLServices() {
    return {
      GetService(serviceName) {
        const sName = String(serviceName || '').toLowerCase();

        if (sName === 'weather') {
          const svc = {
            RequiresNetwork: true,
            RefreshInterval: 900000,
            OnDataReady: null,
            Celsius: false,
            LCID: 1033,
            _lastResult: null,
            async _runSearch(ipcChannel, payload) {
              if (this._lastResult) this._lastResult.RequestPending = true;
              const raw = await ipcRenderer.invoke(ipcChannel, payload);
              const wrappedItems = (raw.items || []).map((it) => {
                const forecasts = (it.forecasts || []).map((f) => ({ ...f }));
                return {
                  ...it,
                  Forecast: (i) => forecasts[Number(i)] || null,
                  ForeCast: (i) => forecasts[Number(i)] || null,
                };
              });
              const resultObj = {
                RequestPending: false,
                RetCode: raw.RetCode,
                Timestamp: raw.Timestamp,
                Cached: raw.Cached,
                Count: wrappedItems.length,
                count: wrappedItems.length,
                item: (i) => wrappedItems[Number(i)] || null,
                Item: (i) => wrappedItems[Number(i)] || null,
              };
              this._lastResult = resultObj;
              if (typeof this.OnDataReady === 'function') {
                this.OnDataReady(resultObj);
              }
            },
            SearchByCode(code) {
              this._runSearch('wl:weather-search-code', { code, celsius: Boolean(this.Celsius) });
            },
            SearchByLocation(query) {
              this._runSearch('wl:weather-search-location', { query, celsius: Boolean(this.Celsius) });
            },
          };
          return svc;
        }

        if (sName === 'currency') {
          const svc = {
            RefreshInterval: 1800000,
            OnDataReady: null,
            LCID: 1033,
            async GetCurrencies() {
              const raw = await ipcRenderer.invoke('wl:get-currencies');
              const items = (raw.items || []).map((c) => ({
                Symbol: c.Symbol,
                Name: c.Name,
                Last: c.Last,
                Change: c.Change,
                Percent: c.Percent,
                LCMapName: (s) => String(s || c.Name).normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase(),
              }));
              const rateMap = new Map();
              for (const c of items) {
                rateMap.set(c.Symbol.toUpperCase(), c.Last);
                rateMap.set(c.Name.toLowerCase(), c.Last);
              }
              const findRate = (symOrName) => {
                const key = String(symOrName || '').trim();
                if (rateMap.has(key.toUpperCase())) return rateMap.get(key.toUpperCase());
                if (rateMap.has(key.toLowerCase())) return rateMap.get(key.toLowerCase());
                const m = key.match(/\b([A-Z]{3})\b/);
                if (m && rateMap.has(m[1])) return rateMap.get(m[1]);
                return null;
              };
              const resultObj = {
                RequestPending: false,
                RetCode: raw.RetCode,
                Timestamp: raw.Timestamp,
                Cached: raw.Cached,
                Count: items.length,
                count: items.length,
                item: (i) => items[Number(i)] || null,
                Item: (i) => items[Number(i)] || null,
                Convert(amount, fromSymbol, toSymbol, decimals = 2) {
                  const clean = String(amount).replace(/,/g, '').trim();
                  const num = Number(clean);
                  if (!clean || !Number.isFinite(num)) {
                    throw new Error('Invalid conversion amount');
                  }
                  const rFrom = findRate(fromSymbol) || 1;
                  const rTo = findRate(toSymbol) || 1;
                  const val = (num / rFrom) * rTo;
                  return val.toFixed(Math.max(0, Math.min(6, Number(decimals) || 2)));
                },
              };
              if (typeof this.OnDataReady === 'function') {
                this.OnDataReady(resultObj);
              }
            },
          };
          return svc;
        }

        return {};
      },
    };
  }

  function createFeedsManager() {
    let feedsData = ctx.feedsData || { feeds: [] };
    let syncStatus = 1; // 1 = Feeds Background Sync enabled

    function buildFeedProxy(f, idx = 0) {
      const feedPath = `\\${f.name}`;
      const localId = `feed-${idx}-${f.name.replace(/[^a-z0-9]/gi, '_')}`;
      const lastDate = f.lastDownloadTime ? new Date(f.lastDownloadTime) : new Date();
      const items = (f.items || []).map((it, itemIdx) => ({
        get Title() { return it.Title; },
        get title() { return it.Title; },
        get Link() { return it.Link; },
        get link() { return it.Link; },
        get Description() { return it.Description; },
        get description() { return it.Description; },
        get PubDate() { return new Date(it.PubDate); },
        get pubDate() { return new Date(it.PubDate); },
        get Modified() { return new Date(it.PubDate || lastDate); },
        get Guid() { return it.Guid; },
        get LocalId() { return `${localId}-item-${itemIdx}`; },
        get localId() { return `${localId}-item-${itemIdx}`; },
        get Comments() { return ''; },
        get Author() { return f.name; },
        get IsRead() { return Boolean(it.IsRead); },
        set IsRead(val) {
          it.IsRead = Boolean(val);
          ipcRenderer.invoke('rss:mark-read', { feedName: f.name, guid: it.Guid, isRead: it.IsRead, all: false });
        },
        MarkAsRead() { this.IsRead = true; },
      }));
      return {
        get Name() { return f.name; },
        get name() { return f.name; },
        get Path() { return feedPath; },
        get path() { return feedPath; },
        get LocalId() { return localId; },
        get localId() { return localId; },
        get Url() { return f.url; },
        get URL() { return f.url; },
        get Link() { return f.link || f.url; },
        get Description() { return f.description || ''; },
        get LastDownloadTime() { return lastDate; },
        get LastWriteTime() { return lastDate; },
        get LastDownloadError() { return f.lastDownloadError || 0; },
        get DownloadStatus() { return 0; },
        get UnreadItemCount() { return items.filter((i) => !i.IsRead).length; },
        get ItemCount() { return items.length; },
        Items: {
          get Count() { return items.length; },
          get count() { return items.length; },
          Item: (i) => items[Number(i)] || null,
          item: (i) => items[Number(i)] || null,
        },
        GetItem: (id) => items.find((it) => it.LocalId === id || it.Guid === id) || null,
        getItem: (id) => items.find((it) => it.LocalId === id || it.Guid === id) || null,
        GetItemByEffectiveId: (id) => items.find((it) => it.LocalId === id || it.Guid === id) || null,
        MarkAllItemsRead() {
          for (const it of items) it.IsRead = true;
          ipcRenderer.invoke('rss:mark-read', { feedName: f.name, all: true, isRead: true });
        },
        Download() {
          ipcRenderer.invoke('rss:sync', { url: f.url }).then((updated) => {
            if (updated) feedsData = updated;
          });
        },
        AsyncDownload() { this.Download(); },
      };
    }

    const rootFolder = {
      Name: '',
      name: '',
      Path: '',
      path: '',
      IsRoot: true,
      get Feeds() {
        const list = (feedsData.feeds || []).map((f, idx) => buildFeedProxy(f, idx));
        return {
          get Count() { return list.length; },
          get count() { return list.length; },
          Item: (i) => list[Number(i)] || null,
          item: (i) => list[Number(i)] || null,
        };
      },
      Subfolders: {
        Count: 0,
        count: 0,
        Item: () => null,
        item: () => null,
      },
    };

    if (!feedsData.feeds || feedsData.feeds.every((f) => !f.items || f.items.length === 0)) {
      ipcRenderer.invoke('rss:sync', {}).then((updated) => {
        if (updated) feedsData = updated;
      });
    }

    const findFeed = (nameOrUrlOrPath) => {
      const q = String(nameOrUrlOrPath || '').replace(/^\\+/, '');
      const idx = (feedsData.feeds || []).findIndex(
        (f) => f.name === q || f.url === nameOrUrlOrPath || `\\${f.name}` === nameOrUrlOrPath
      );
      return idx >= 0 ? buildFeedProxy(feedsData.feeds[idx], idx) : null;
    };

    const getItemById = (itemId) => {
      const feeds = feedsData.feeds || [];
      for (let idx = 0; idx < feeds.length; idx++) {
        const fp = buildFeedProxy(feeds[idx], idx);
        const hit = fp.GetItem(itemId);
        if (hit) return hit;
      }
      return null;
    };

    return {
      RootFolder: rootFolder,
      get BackgroundSyncStatus() { return syncStatus; },
      BackgroundSync(action) {
        if (action === 0) syncStatus = 0;
        else {
          syncStatus = 1;
          ipcRenderer.invoke('rss:sync', {}).then((updated) => {
            if (updated) feedsData = updated;
          });
        }
      },
      ExistsFolder: (p) => !p || p === '' || p === '\\',
      GetFolder: () => rootFolder,
      ExistsFeed: (nameOrUrl) => Boolean(findFeed(nameOrUrl)),
      GetFeed: (nameOrUrl) => findFeed(nameOrUrl),
      GetFeedByUrl: (url) => findFeed(url),
      GetItem: (id) => getItemById(id),
    };
  }

  function createMediaCenterController() {
    const mediaData = ctx.mediaData || ipcRenderer.sendSync('sync:media-data');
    return {
      GetString: (id) => (mediaData.strings || [])[Number(id)] || '',
      IsTVSetupDone: () => Boolean(mediaData.isTVSetupDone),
      Unload: () => {},
      CheckItemChanged: () => false,
      LaunchMCE: (idx) => ipcRenderer.send('mce:launch', idx ? String(idx) : ''),
      LaunchMCEWithParameter: (param) => ipcRenderer.send('mce:launch', param || ''),
      GetContentSourceList() {
        const sources = (mediaData.sources || []).map((s) => {
          const items = (s.Items || []).map((it) => ({ ...it }));
          return {
            SourceName: s.SourceName,
            SourceType: s.SourceType,
            LaunchUrl: s.LaunchUrl,
            ContentCount: items.length,
            GetContentAt: (i) => items[Number(i)] || null,
          };
        });
        return {
          SourceCount: sources.length,
          GetSourceAt: (i) => sources[Number(i)] || null,
        };
      },
    };
  }

  function createXmlDom() {
    const state = {
      async: false,
      validateOnParse: false,
      doc: null,
      parseError: { errorCode: 0, reason: '', line: 0 },
    };
    const obj = {
      get async() { return state.async; },
      set async(v) { state.async = Boolean(v); },
      get validateOnParse() { return state.validateOnParse; },
      set validateOnParse(v) { state.validateOnParse = Boolean(v); },
      get parseError() { return state.parseError; },
      get documentElement() { return state.doc ? state.doc.documentElement : null; },
      loadXML(xmlStr) {
        try {
          const d = new DOMParser().parseFromString(String(xmlStr || ''), 'text/xml');
          state.doc = d;
          const pe = d.querySelector('parsererror');
          if (pe) {
            state.parseError = { errorCode: 1, reason: pe.textContent, line: 1 };
            return false;
          }
          if (d.documentElement) attachXmlNodeMethods(d.documentElement, d);
          attachXmlNodeMethods(d, d);
          state.parseError = { errorCode: 0, reason: '', line: 0 };
          return true;
        } catch (err) {
          state.parseError = { errorCode: 1, reason: err.message, line: 1 };
          return false;
        }
      },
      load(urlOrPath) {
        try {
          const xhr = new XMLHttpRequest();
          xhr.open('GET', resolveAssetUrl(urlOrPath), false);
          xhr.send();
          if (xhr.status >= 200 && xhr.status < 300) {
            return this.loadXML(xhr.responseText);
          }
        } catch {
          // ignore
        }
        return false;
      },
      selectSingleNode(xp) { return state.doc ? state.doc.selectSingleNode(xp) : null; },
      selectNodes(xp) { return state.doc ? state.doc.selectNodes(xp) : []; },
      transformNode(xslDom) {
        try {
          const xslt = new XSLTProcessor();
          const xslDoc = xslDom.documentElement ? xslDom.documentElement.ownerDocument : xslDom;
          xslt.importStylesheet(xslDoc);
          const frag = xslt.transformToFragment(state.doc, document);
          const div = document.createElement('div');
          div.appendChild(frag);
          return div.innerHTML;
        } catch {
          return '';
        }
      },
    };
    return obj;
  }

  window.ActiveXObject = function ActiveXObject(progId) {
    const id = String(progId || '').toLowerCase();
    if (id.includes('wlsrvc')) return createWLServices();
    if (id.includes('feedsmanager')) return createFeedsManager();
    if (id.includes('mediacentersidebargadget')) return createMediaCenterController();
    if (id.includes('xmldom') || id.includes('msxml')) return createXmlDom();
    if (id.includes('xmlhttp')) return new XMLHttpRequest();
    console.warn('[Gadget] Unsupported ActiveXObject:', progId);
    return {};
  };
})();
