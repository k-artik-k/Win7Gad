const path = require('path');
const fs = require('fs');
const { app } = require('electron');

const resolvedPathCache = new Map();

function getAppRoot() {
  return path.resolve(__dirname, '../..');
}

function getUserDataDir() {
  return app.getPath('userData');
}

function getUserGadgetsDir() {
  const dir = path.join(getUserDataDir(), 'UserGadgets');
  fs.mkdirSync(dir, { recursive: true });
  return dir;
}

function getBuiltinGadgetsDir() {
  if (app.isPackaged) {
    const packaged = path.join(process.resourcesPath, 'Gadgets');
    if (fs.existsSync(packaged)) return packaged;
  }
  const parentGadgets = path.resolve(getAppRoot(), '../Gadgets');
  if (fs.existsSync(parentGadgets)) return parentGadgets;
  return path.join(getAppRoot(), 'Gadgets');
}

function getDefaultSettingsIniPath() {
  if (app.isPackaged) {
    const packaged = path.join(process.resourcesPath, 'default-settings.ini');
    if (fs.existsSync(packaged)) return packaged;
  }
  return path.resolve(getAppRoot(), '../settings.ini');
}

function getChromeAssetPath(filename) {
  return path.join(getAppRoot(), 'assets', 'chrome', filename);
}

function getRendererPath(filename) {
  return path.join(getAppRoot(), 'src', 'renderer', filename);
}

function getPreloadPath(filename) {
  return path.join(getAppRoot(), 'src', 'preload', filename);
}

/**
 * Resolves a relative path inside baseDir case-insensitively across
 * Windows, macOS (case-sensitive APFS), and Linux filesystems while
 * guaranteeing the final path stays inside baseDir.
 */
function resolveCaseInsensitivePath(baseDir, relPath) {
  if (!baseDir) return null;
  const resolvedBase = path.resolve(baseDir);
  const cleaned = String(relPath || '')
    .replace(/\\/g, '/')
    .split('?')[0]
    .split('#')[0];

  const segments = cleaned
    .split('/')
    .filter((s) => s !== '' && s !== '.');

  const normalizedStack = [];
  for (const seg of segments) {
    if (seg === '..') {
      if (normalizedStack.length > 0) {
        normalizedStack.pop();
      } else {
        return null;
      }
    } else {
      normalizedStack.push(seg);
    }
  }

  const cacheKey = resolvedBase + '::' + normalizedStack.join('/').toLowerCase();
  if (resolvedPathCache.has(cacheKey)) {
    const cached = resolvedPathCache.get(cacheKey);
    if (fs.existsSync(cached)) return cached;
    resolvedPathCache.delete(cacheKey);
  }

  let current = resolvedBase;
  for (const targetSeg of normalizedStack) {
    const direct = path.join(current, targetSeg);
    if (fs.existsSync(direct)) {
      current = direct;
      continue;
    }
    let entries;
    try {
      entries = fs.readdirSync(current);
    } catch {
      return null;
    }
    const lowerTarget = targetSeg.toLowerCase();
    const match = entries.find((e) => e.toLowerCase() === lowerTarget);
    if (!match) return null;
    current = path.join(current, match);
  }

  const finalResolved = path.resolve(current);
  if (
    finalResolved !== resolvedBase &&
    !finalResolved.startsWith(resolvedBase + path.sep)
  ) {
    return null;
  }

  resolvedPathCache.set(cacheKey, finalResolved);
  return finalResolved;
}

/**
 * Decodes UTF-16LE, UTF-16BE, or UTF-8 buffers cleanly to a JS string.
 */
function decodeTextBuffer(buf) {
  if (!buf || buf.length === 0) return '';
  if (buf.length >= 2 && buf[0] === 0xff && buf[1] === 0xfe) {
    return buf.subarray(2).toString('utf16le');
  }
  if (buf.length >= 2 && buf[0] === 0xfe && buf[1] === 0xff) {
    const swapped = Buffer.allocUnsafe(buf.length - 2);
    for (let i = 2; i + 1 < buf.length; i += 2) {
      swapped[i - 2] = buf[i + 1];
      swapped[i - 1] = buf[i];
    }
    return swapped.toString('utf16le');
  }
  if (buf.length >= 3 && buf[0] === 0xef && buf[1] === 0xbb && buf[2] === 0xbf) {
    return buf.subarray(3).toString('utf8');
  }
  // Heuristic UTF-16LE without BOM
  if (buf.length >= 4 && buf[1] === 0x00 && buf[3] === 0x00 && buf[0] !== 0x00) {
    return buf.toString('utf16le');
  }
  return buf.toString('utf8');
}

module.exports = {
  getAppRoot,
  getUserDataDir,
  getUserGadgetsDir,
  getBuiltinGadgetsDir,
  getDefaultSettingsIniPath,
  getChromeAssetPath,
  getRendererPath,
  getPreloadPath,
  resolveCaseInsensitivePath,
  decodeTextBuffer,
};
