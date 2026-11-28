const fs = require('fs');
const path = require('path');
const { protocol, nativeImage } = require('electron');
const {
  getChromeAssetPath,
  getRendererPath,
  resolveCaseInsensitivePath,
  decodeTextBuffer,
} = require('./paths');

const MIME_MAP = {
  '.html': 'text/html; charset=utf-8',
  '.htm': 'text/html; charset=utf-8',
  '.js': 'application/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.xml': 'application/xml; charset=utf-8',
  '.xsl': 'application/xml; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.png': 'image/png',
  '.jpg': 'image/jpeg',
  '.jpeg': 'image/jpeg',
  '.gif': 'image/gif',
  '.bmp': 'image/bmp',
  '.ico': 'image/x-icon',
  '.svg': 'image/svg+xml',
  '.wav': 'audio/wav',
  '.mp3': 'audio/mpeg',
  '.webp': 'image/webp',
};

function getMimeType(filePath) {
  const ext = path.extname(filePath).toLowerCase();
  return MIME_MAP[ext] || 'application/octet-stream';
}

const GADGET_QUIRKS_CSS = `<style id="__sidebar_ie_quirks_base__">
html, body {
  background: transparent !important;
  margin: 0;
  padding: 0;
  overflow: hidden;
  -webkit-font-smoothing: antialiased;
  user-select: none;
}
* {
  box-sizing: border-box;
}
input, textarea, select, button {
  user-select: text;
  box-sizing: border-box;
}
img {
  -webkit-user-drag: none;
}
q, var {
  display: inline-block;
}
q::before, q::after {
  content: none;
}
g\\:background, g\\:image, g\\:text {
  display: block;
  box-sizing: content-box;
}
textarea[style*="z-index:-2"],
textarea[style*="z-index: -2"],
textarea[style*="z-index:-1"],
textarea[style*="z-index: -1"] {
  opacity: 0 !important;
  pointer-events: none !important;
}
</style>`;

/**
 * Normalizes unitless CSS dimensions so IE-era CSS multi-value rules like
 * `padding: 9 0 6 0;` or inline `style="width:130; height:149;"` render identically
 * in modern Chromium.
 */
function normalizeCssText(css) {
  let out = css;

  // Convert IE alpha(opacity=N) or alpha(style=0, opacity=N) filter in stylesheets to standard CSS opacity
  out = out.replace(
    /\bfilter\s*:\s*[^;{}]*?\balpha\s*\([^)]*?\bopacity\s*=\s*(\d+(?:\.\d+)?)[^)]*\)[^;{}]*([;}])/gi,
    (m, op, end) => `opacity: ${(Math.max(0, Math.min(100, Number(op))) / 100).toFixed(3)}${end}`
  );

  // Normalize unitless box lengths in property values: margin, padding, top, left, right, bottom, width, height, font-size, border-width
  out = out.replace(
    /(\b(?:margin|padding|margin-top|margin-right|margin-bottom|margin-left|padding-top|padding-right|padding-bottom|padding-left|top|left|right|bottom|width|height|min-width|min-height|max-width|max-height|font-size|border-width|border-spacing|text-indent)\s*:\s*)([^;{}]+?)(\s*(?:!important)?\s*[;\}])/gi,
    (full, prop, val, end) => {
      const trimmed = val.trim();
      if (/^(?:auto|inherit|initial|unset|none|normal|0)$/i.test(trimmed)) {
        return full;
      }
      // Do not rewrite expressions or url(...) or calc(...)
      if (/(?:expression|calc|url)\s*\(/i.test(trimmed)) {
        return full;
      }
      const fixedVal = trimmed.replace(
        /(^|\s)(-?\d+(?:\.\d+)?|\.\d+)(?=\s|$)/g,
        (m, lead, num) => {
          if (num === '0' || num === '0.0') return `${lead}0px`;
          return `${lead}${num}px`;
        }
      );
      return prop + fixedVal + end;
    }
  );

  // Add cross-platform Segoe UI clean fallback metrics
  out = out.replace(
    /\bfont-family\s*:\s*([^;{}]+)(;|})/gi,
    (m, val, end) => {
      const lower = val.toLowerCase();
      if (lower.includes('segoe ui') && !lower.includes('sans-serif')) {
        return `font-family: "Segoe UI", "Helvetica Neue", "Liberation Sans", Arial, sans-serif${end}`;
      }
      if ((lower.trim() === 'segoe' || lower.includes('"segoe"')) && !lower.includes('sans-serif')) {
        return `font-family: "Segoe UI", "Helvetica Neue", "Liberation Sans", Arial, sans-serif${end}`;
      }
      return m;
    }
  );

  return out;
}

/**
 * Transforms MSHTML-specific HTML constructs into standards-compliant HTML/JS
 * that Chromium parses cleanly in Quirks Mode while preserving original asset semantics.
 */
function transformGadgetHtml(rawHtml) {
  let html = rawHtml;

  // Replace charset=unicode or charset=utf-16 meta tags with utf-8
  html = html.replace(
    /(<meta[^>]*charset\s*=\s*["']?)(?:unicode|utf-16(?:le|be)?)(["']?[^>]*>)/gi,
    '$1utf-8$2'
  );

  // Neutralize VBScript blocks (functions are polyfilled in gadgetPreload.js)
  html = html.replace(
    /<script\b[^>]*\blanguage\s*=\s*["']?vbscript["']?[^>]*>[\s\S]*?<\/script>/gi,
    '<!-- vbscript neutralized; handled by preload polyfill -->'
  );

  // Transform IE `<script language="javascript" for="objId"> function objId::EvName(...) { ... }</script>`
  html = html.replace(
    /<script\b([^>]*?)\bfor\s*=\s*["']?([A-Za-z0-9_$-]+)["']?([^>]*)>([\s\S]*?)<\/script>/gi,
    (full, pre, targetId, post, body) => {
      const transformedBody = body.replace(
        /function\s+([A-Za-z0-9_$-]+)::([A-Za-z0-9_$-]+)\s*\(([^)]*)\)\s*\{/g,
        (fnMatch, obj, ev, params) =>
          `window.__attachForEvent(${JSON.stringify(obj)}, ${JSON.stringify(ev)}, function(${params}) {`
      );
      // Close the matching brace carefully only if replacement occurred
      if (transformedBody !== body) {
        let result = body;
        // Handle single or multiple handlers robustly via paren-matched rewrite
        result = rewriteForHandlers(body);
        return `<script${pre}${post}>\n${result}\n</script>`;
      }
      return `<script${pre}${post}>\n${body}\n</script>`;
    }
  );

  // Preserve `<XML id="...">...</XML>` exact raw XML inside an encoded attribute so case is preserved
  html = html.replace(
    /<xml\b([^>]*)>([\s\S]*?)<\/xml>/gi,
    (full, attrs, inner) => {
      const b64 = Buffer.from(inner, 'utf8').toString('base64');
      return `<xml${attrs} data-raw-xml-b64="${b64}" style="display:none;"></xml>`;
    }
  );

  // Expand self-closing custom `<g:image />`, `<g:text />`, `<g:background />` tags
  // because HTML5 parser does NOT honor `/>` on custom/unknown elements
  html = html.replace(
    /<(g:(?:image|text|background))\b([^>]*?)\/>/gi,
    '<$1$2></$1>'
  );

  // Normalize inline <style> blocks
  html = html.replace(
    /(<style\b[^>]*>)([\s\S]*?)(<\/style>)/gi,
    (m, open, css, close) => open + normalizeCssText(css) + close
  );

  // Normalize inline style="..." unitless multi-values when multiple numbers exist (e.g. `padding: 9 0 6 0`)
  html = html.replace(
    /\bstyle\s*=\s*"([^"]*)"/gi,
    (m, styleStr) => `style="${normalizeCssText(styleStr).replace(/"/g, '&quot;')}"`
  );

  // Ensure `<meta charset="utf-8">` and Quirks baseline CSS live at the start of `<head>` (while preserving NO <!DOCTYPE> so Quirks Mode stays active)
  if (/<head\b[^>]*>/i.test(html)) {
    html = html.replace(
      /(<head\b[^>]*>)/i,
      `$1\n<meta charset="utf-8">\n${GADGET_QUIRKS_CSS}`
    );
  } else {
    html = `<meta charset="utf-8">\n${GADGET_QUIRKS_CSS}\n` + html;
  }

  return html;
}

function rewriteForHandlers(body) {
  const re = /function\s+([A-Za-z0-9_$-]+)::([A-Za-z0-9_$-]+)\s*\(([^)]*)\)\s*\{/g;
  let out = '';
  let lastIndex = 0;
  let m;
  while ((m = re.exec(body)) !== null) {
    out += body.slice(lastIndex, m.index);
    const openBraceIdx = re.lastIndex - 1;
    let depth = 1;
    let i = openBraceIdx + 1;
    let inStr = null;
    while (i < body.length && depth > 0) {
      const ch = body[i];
      if (inStr) {
        if (ch === '\\') {
          i += 2;
          continue;
        }
        if (ch === inStr) inStr = null;
      } else {
        if (ch === '"' || ch === "'" || ch === '`') inStr = ch;
        else if (ch === '{') depth++;
        else if (ch === '}') depth--;
      }
      i++;
    }
    const inner = body.slice(openBraceIdx + 1, i - 1);
    out += `if (window.__attachForEvent) window.__attachForEvent(${JSON.stringify(m[1])}, ${JSON.stringify(m[2])}, function(${m[3]}) {${inner}});`;
    lastIndex = i;
    re.lastIndex = i;
  }
  out += body.slice(lastIndex);
  return out;
}

function resolveGadgetResourceFile(catalog, folderName, relParts) {
  const baseDir = catalog.getBaseDirForFolder(folderName);
  if (!baseDir) return null;

  const relJoined = relParts.join('/');
  let found = resolveCaseInsensitivePath(baseDir, relJoined);
  if (found && fs.existsSync(found)) return found;

  // Fallback for gadgets where `<locale>/foo.html` references `images/bar.png` at root OR vice versa
  const g = catalog.get(folderName);
  if (g && g.localeDir) {
    const locPrefix = g.localeDir.toLowerCase() + '/';
    if (relJoined.toLowerCase().startsWith(locPrefix)) {
      const withoutLoc = relJoined.slice(locPrefix.length);
      found = resolveCaseInsensitivePath(baseDir, withoutLoc);
      if (found && fs.existsSync(found)) return found;
    } else {
      found = resolveCaseInsensitivePath(path.join(baseDir, g.localeDir), relJoined);
      if (found && fs.existsSync(found)) return found;
    }
  }
  return null;
}

function resolveFilesystemOrGadgetImagePath(rawPath, catalog) {
  let decoded = '';
  try {
    decoded = decodeURIComponent(rawPath);
  } catch {
    decoded = rawPath;
  }
  // Handle Windows paths encoded in URL `/C:/...` -> `C:/...`
  if (/^\/[A-Za-z]:[\\/]/.test(decoded)) {
    decoded = decoded.slice(1);
  }
  decoded = decoded.replace(/\\/g, path.sep);

  if (fs.existsSync(decoded) && fs.statSync(decoded).isFile()) {
    return decoded;
  }

  // Try matching a gadget asset URL or path suffix `<Foo.Gadget>/...`
  const gadgetMatch = decoded.replace(/\\/g, '/').match(/([^/]+\.gadget)\/(.+)$/i);
  if (gadgetMatch) {
    const resolved = resolveGadgetResourceFile(
      catalog,
      gadgetMatch[1],
      gadgetMatch[2].split('/')
    );
    if (resolved) return resolved;
  }
  return null;
}

function registerPrivilegedSchemes() {
  protocol.registerSchemesAsPrivileged([
    {
      scheme: 'gadget',
      privileges: {
        standard: true,
        secure: true,
        supportFetchAPI: true,
        corsEnabled: true,
        allowServiceWorkers: true,
      },
    },
    {
      scheme: 'gimage',
      privileges: {
        standard: false,
        secure: true,
        supportFetchAPI: true,
        corsEnabled: true,
      },
    },
    {
      scheme: 'gbackground',
      privileges: {
        standard: false,
        secure: true,
        supportFetchAPI: true,
        corsEnabled: true,
      },
    },
  ]);
}

function registerProtocolHandlers(catalog) {
  protocol.handle('gadget', async (request) => {
    try {
      const url = new URL(request.url);
      const pathname = decodeURIComponent(url.pathname || '/');
      const parts = pathname.split('/').filter(Boolean);

      if (parts[0] === 'ui' && parts.length >= 2) {
        const filePath = resolveCaseInsensitivePath(
          path.dirname(getRendererPath('index.html')),
          parts.slice(1).join('/')
        );
        if (!filePath || !fs.existsSync(filePath)) {
          return new Response('Not found', { status: 404 });
        }
        return new Response(fs.readFileSync(filePath), {
          headers: { 'Content-Type': getMimeType(filePath) },
        });
      }

      if (parts[0] === 'chrome' && parts.length >= 2) {
        const filePath = resolveCaseInsensitivePath(
          path.dirname(getChromeAssetPath('app_icon.png')),
          parts.slice(1).join('/')
        );
        if (!filePath || !fs.existsSync(filePath)) {
          return new Response('Not found', { status: 404 });
        }
        return new Response(fs.readFileSync(filePath), {
          headers: { 'Content-Type': getMimeType(filePath) },
        });
      }

      if (parts[0] === 'gadgets' && parts.length >= 3) {
        const folderName = parts[1];
        const relParts = parts.slice(2);
        const filePath = resolveGadgetResourceFile(catalog, folderName, relParts);
        if (!filePath || !fs.existsSync(filePath)) {
          return new Response(`Gadget asset not found: ${pathname}`, { status: 404 });
        }

        const ext = path.extname(filePath).toLowerCase();
        const rawBuf = fs.readFileSync(filePath);

        if (ext === '.html' || ext === '.htm') {
          const text = decodeTextBuffer(rawBuf);
          const transformed = transformGadgetHtml(text);
          return new Response(Buffer.from(transformed, 'utf8'), {
            headers: { 'Content-Type': 'text/html; charset=utf-8' },
          });
        }

        if (ext === '.css') {
          const text = normalizeCssText(decodeTextBuffer(rawBuf));
          return new Response(Buffer.from(text, 'utf8'), {
            headers: { 'Content-Type': 'text/css; charset=utf-8' },
          });
        }

        if (ext === '.js' || ext === '.xml' || ext === '.xsl' || ext === '.json') {
          const text = decodeTextBuffer(rawBuf);
          return new Response(Buffer.from(text, 'utf8'), {
            headers: { 'Content-Type': getMimeType(filePath) },
          });
        }

        return new Response(rawBuf, {
          headers: { 'Content-Type': getMimeType(filePath) },
        });
      }

      return new Response('Unknown gadget route', { status: 404 });
    } catch (err) {
      return new Response(`Protocol error: ${err.message}`, { status: 500 });
    }
  });

  const handleImageScheme = async (request) => {
    try {
      const rawUrl = request.url;
      const qIdx = rawUrl.indexOf('?');
      const basePart = qIdx >= 0 ? rawUrl.slice(0, qIdx) : rawUrl;
      const queryStr = qIdx >= 0 ? rawUrl.slice(qIdx + 1) : '';
      const params = new URLSearchParams(queryStr);

      let pathPart = basePart.replace(/^g(?:image|background):\/+/i, '/');
      if (/^\/[A-Za-z]:/.test(pathPart)) {
        pathPart = pathPart.slice(1);
      }

      const filePath = resolveFilesystemOrGadgetImagePath(pathPart, catalog);
      if (!filePath) {
        return new Response('Image not found', { status: 404 });
      }

      const reqW = parseInt(params.get('width') || '0', 10);
      const reqH = parseInt(params.get('height') || '0', 10);

      if (reqW > 0 || reqH > 0) {
        const img = nativeImage.createFromPath(filePath);
        if (!img.isEmpty()) {
          const orig = img.getSize();
          if (orig.width > 0 && orig.height > 0) {
            const maxW = reqW > 0 ? reqW : Math.round((orig.width * reqH) / orig.height);
            const maxH = reqH > 0 ? reqH : Math.round((orig.height * reqW) / orig.width);
            const scale = Math.min(maxW / orig.width, maxH / orig.height, 1);
            const targetW = Math.max(1, Math.round(orig.width * scale));
            const targetH = Math.max(1, Math.round(orig.height * scale));
            const resized = img.resize({
              width: targetW,
              height: targetH,
              quality: 'better',
            });
            return new Response(resized.toPNG(), {
              headers: { 'Content-Type': 'image/png' },
            });
          }
        }
      }

      return new Response(fs.readFileSync(filePath), {
        headers: { 'Content-Type': getMimeType(filePath) },
      });
    } catch (err) {
      return new Response(`Image error: ${err.message}`, { status: 500 });
    }
  };

  protocol.handle('gimage', handleImageScheme);
  protocol.handle('gbackground', handleImageScheme);
}

module.exports = {
  registerPrivilegedSchemes,
  registerProtocolHandlers,
  normalizeCssText,
  transformGadgetHtml,
};
