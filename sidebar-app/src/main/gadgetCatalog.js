const fs = require('fs');
const path = require('path');
const {
  getBuiltinGadgetsDir,
  getUserGadgetsDir,
  resolveCaseInsensitivePath,
  decodeTextBuffer,
} = require('./paths');

function stripXmlComments(xml) {
  return xml.replace(/<!--[\s\S]*?-->/g, '');
}

function decodeXmlEntities(str) {
  return String(str || '')
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&amp;/g, '&')
    .replace(/&quot;/g, '"')
    .replace(/&#39;|&apos;/g, "'")
    .trim();
}

function extractTagText(xml, tagName) {
  const re = new RegExp(`<${tagName}\\b[^>]*>([\\s\\S]*?)<\\/${tagName}>`, 'i');
  const m = xml.match(re);
  return m ? decodeXmlEntities(m[1].replace(/<[^>]+>/g, '')) : '';
}

function extractTagAttr(xml, tagName, attrName) {
  const tagRe = new RegExp(`<${tagName}\\b([^>]*)>`, 'i');
  const tagMatch = xml.match(tagRe);
  if (!tagMatch) return '';
  const attrRe = new RegExp(`\\b${attrName}\\s*=\\s*["']([^"']*)["']`, 'i');
  const attrMatch = tagMatch[1].match(attrRe);
  return attrMatch ? decodeXmlEntities(attrMatch[1]) : '';
}

function findLocaleSubdir(gadgetDir) {
  const preferred = ['en-US', 'en', 'en-GB'];
  let entries = [];
  try {
    entries = fs.readdirSync(gadgetDir, { withFileTypes: true });
  } catch {
    return null;
  }
  for (const pref of preferred) {
    const found = entries.find(
      (e) => e.isDirectory() && e.name.toLowerCase() === pref.toLowerCase()
    );
    if (found && resolveCaseInsensitivePath(path.join(gadgetDir, found.name), 'gadget.xml')) {
      return found.name;
    }
  }
  for (const e of entries) {
    if (
      e.isDirectory() &&
      resolveCaseInsensitivePath(path.join(gadgetDir, e.name), 'gadget.xml')
    ) {
      return e.name;
    }
  }
  return null;
}

/**
 * Resolves a manifest-relative file (base html, icon, defaultImage) against
 * localeDir first, then gadgetDir root, case-insensitively.
 */
function resolveManifestAsset(gadgetDir, localeDir, assetSrc) {
  if (!assetSrc) return null;
  const cleanSrc = assetSrc.replace(/\\/g, '/').replace(/^\/+/, '');
  if (localeDir) {
    const inLocale = resolveCaseInsensitivePath(
      path.join(gadgetDir, localeDir),
      cleanSrc
    );
    if (inLocale && fs.existsSync(inLocale)) {
      return path.relative(gadgetDir, inLocale).replace(/\\/g, '/');
    }
  }
  const inRoot = resolveCaseInsensitivePath(gadgetDir, cleanSrc);
  if (inRoot && fs.existsSync(inRoot)) {
    return path.relative(gadgetDir, inRoot).replace(/\\/g, '/');
  }
  return null;
}

function parseGadgetFolder(gadgetDir, isBuiltin) {
  const folderName = path.basename(gadgetDir);
  const localeDir = findLocaleSubdir(gadgetDir);
  const xmlPath = localeDir
    ? resolveCaseInsensitivePath(path.join(gadgetDir, localeDir), 'gadget.xml')
    : resolveCaseInsensitivePath(gadgetDir, 'gadget.xml');

  if (!xmlPath || !fs.existsSync(xmlPath)) return null;

  const rawXml = stripXmlComments(decodeTextBuffer(fs.readFileSync(xmlPath)));
  const name = extractTagText(rawXml, 'name') || folderName.replace(/\.gadget$/i, '');
  const namespace = extractTagText(rawXml, 'namespace') || 'microsoft.windows';
  const version = extractTagText(rawXml, 'version') || '1.0.0.0';
  const copyright = extractTagText(rawXml, 'copyright') || '';
  const description = extractTagText(rawXml, 'description') || '';
  const authorName = extractTagAttr(rawXml, 'author', 'name') || '';
  const authorUrl = extractTagAttr(rawXml, 'info', 'url') || '';
  const authorText = extractTagAttr(rawXml, 'info', 'text') || authorUrl;

  const baseSrcAttr = extractTagAttr(rawXml, 'base', 'src') || 'index.html';
  const iconSrcAttr = extractTagAttr(rawXml, 'icon', 'src') || 'icon.png';
  const defaultImgAttr = extractTagAttr(rawXml, 'defaultImage', 'src') || 'drag.png';
  const logoSrcAttr = extractTagAttr(rawXml, 'logo', 'src') || 'logo.png';

  const baseRelPath = resolveManifestAsset(gadgetDir, localeDir, baseSrcAttr);
  if (!baseRelPath) return null;

  const iconRelPath = resolveManifestAsset(gadgetDir, localeDir, iconSrcAttr);
  const defaultImgRelPath =
    resolveManifestAsset(gadgetDir, localeDir, defaultImgAttr) || iconRelPath;
  const logoRelPath = resolveManifestAsset(gadgetDir, localeDir, logoSrcAttr);

  const encFolder = encodeURIComponent(folderName);
  const toGadgetUrl = (rel) =>
    rel
      ? `gadget://app/gadgets/${encFolder}/${rel.split('/').map(encodeURIComponent).join('/')}`
      : '';

  return {
    id: folderName,
    folderName,
    dirPath: gadgetDir,
    localeDir: localeDir || '',
    isBuiltin,
    name,
    namespace,
    version,
    copyright,
    description,
    authorName,
    authorUrl,
    authorText,
    baseRelPath,
    iconRelPath: iconRelPath || '',
    defaultImgRelPath: defaultImgRelPath || '',
    logoRelPath: logoRelPath || '',
    entryUrl: toGadgetUrl(baseRelPath),
    iconUrl: toGadgetUrl(iconRelPath),
    defaultImageUrl: toGadgetUrl(defaultImgRelPath),
    logoUrl: toGadgetUrl(logoRelPath),
    hasSizeStates: computeSupportsSizeStates(folderName, gadgetDir, baseRelPath),
  };
}

function computeSupportsSizeStates(folderName, gadgetDir, baseRelPath) {
  try {
    const abs = path.join(gadgetDir, baseRelPath);
    const parent = path.dirname(abs);
    const entries = fs.readdirSync(parent, { withFileTypes: true });
    const jsDir = entries.find((e) => e.isDirectory() && e.name.toLowerCase() === 'js');
    const searchDirs = [parent];
    if (jsDir) searchDirs.push(path.join(parent, jsDir.name));
    const rootJs = path.join(gadgetDir, 'js');
    if (fs.existsSync(rootJs)) searchDirs.push(rootJs);

    for (const d of searchDirs) {
      for (const f of fs.readdirSync(d)) {
        if (f.toLowerCase().endsWith('.js')) {
          const content = decodeTextBuffer(fs.readFileSync(path.join(d, f)));
          if (content.includes('onDock') || content.includes('onUndock')) {
            return true;
          }
        }
      }
    }
  } catch {
    // ignore
  }
  return ['Clock.Gadget', 'Weather.Gadget', 'Calendar.Gadget', 'CPU.Gadget', 'Currency.Gadget', 'SlideShow.Gadget', 'PicturePuzzle.Gadget', 'RSSFeeds.Gadget', 'MediaCenter.Gadget'].some(
    (g) => g.toLowerCase() === folderName.toLowerCase()
  );
}

class GadgetCatalog {
  constructor() {
    this.gadgets = new Map();
    this.refresh();
  }

  refresh() {
    this.gadgets.clear();
    const roots = [
      { dir: getBuiltinGadgetsDir(), builtin: true },
      { dir: getUserGadgetsDir(), builtin: false },
    ];

    for (const { dir, builtin } of roots) {
      if (!dir || !fs.existsSync(dir)) continue;
      let entries;
      try {
        entries = fs.readdirSync(dir, { withFileTypes: true });
      } catch {
        continue;
      }
      for (const entry of entries) {
        if (!entry.isDirectory()) continue;
        if (!entry.name.toLowerCase().endsWith('.gadget')) continue;
        const parsed = parseGadgetFolder(path.join(dir, entry.name), builtin);
        if (parsed) {
          this.gadgets.set(parsed.id.toLowerCase(), parsed);
        }
      }
    }
  }

  list(hiddenIds = []) {
    const hiddenSet = new Set((hiddenIds || []).map((x) => x.toLowerCase()));
    return Array.from(this.gadgets.values())
      .filter((g) => !hiddenSet.has(g.id.toLowerCase()))
      .sort((a, b) => a.name.localeCompare(b.name));
  }

  get(gadgetId) {
    if (!gadgetId) return null;
    const exact = this.gadgets.get(String(gadgetId).toLowerCase());
    if (exact) return exact;
    const alt = `${String(gadgetId)}.gadget`.toLowerCase();
    return this.gadgets.get(alt) || null;
  }

  getBaseDirForFolder(folderName) {
    const g = this.get(folderName);
    if (g) return g.dirPath;
    const builtin = resolveCaseInsensitivePath(getBuiltinGadgetsDir(), folderName);
    if (builtin) return builtin;
    return resolveCaseInsensitivePath(getUserGadgetsDir(), folderName);
  }
}

module.exports = { GadgetCatalog };
