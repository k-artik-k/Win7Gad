# ⚙️ How It Works

Win7Gad v2 acts as a drop-in **cross-platform host compatibility layer** around the untouched original Windows 7 `.Gadget` packages inside modern Electron + Chromium.

```mermaid
flowchart LR
  subgraph Original["Untouched Original Assets"]
    G["Gadgets/*.Gadget (UTF-16LE HTML/JS/CSS + PNG)"]
    INI["settings.ini Layout"]
  end

  subgraph Main["Electron Main Process"]
    PROTO["gadget:// & gimage:// Protocol Proxy"]
    SYS["SystemServices (CPU/RAM/Time/Shell)"]
    WEB["WebAndMediaServices (Open-Meteo, FX, RSS)"]
    WM["WindowManager (Rail, Host, Flyouts, Options)"]
  end

  subgraph Preload["Renderer Preload Compatibility Layer"]
    IE["IE5 / Trident Quirks Shims & <g:*> Elements"]
    OBJ["window.System.* & ActiveXObject Bridges"]
  end

  G --> PROTO
  INI --> WM
  PROTO --> IE
  SYS --> OBJ
  WEB --> OBJ
  IE --> WM
  OBJ --> WM
```

---

## 1. Custom Protocol Pipeline (`gadget://` & `gimage://`)

Instead of modifying original files on disk, Chromium requests every gadget resource through [`protocol.js`](../sidebar-app/src/main/protocol.js):

- **UTF-16LE/BE → UTF-8 Transcoding**: Automatically detects BOMs (`FF FE`, `FE FF`, `EF BB BF`) and null-byte patterns in original 2009 gadget files and serves valid UTF-8 to Blink.
- **Cross-Platform Case-Insensitive Resolution**: On Windows NTFS, `Weather.html` vs `weather.html` and `Images/` vs `images/` work automatically; on Linux (`ext4`) and case-sensitive macOS APFS, `resolveCaseInsensitivePath()` walks directory entries case-insensitively with path-traversal protection.
- **IE Quirks Normalization**:
  - Preserves absence of `<!DOCTYPE>` so Chromium renders in **Quirks Mode** (`box-sizing: border-box`, inline `<q>`/`<var>` sizing).
  - Expands self-closing `<g:image />`, `<g:text />`, and `<g:background />` tags so Chromium's HTML5 parser builds sibling nodes instead of nesting hands inside each other.
  - Converts `<script for="factory"> function factory::StatusChanged(...)` blocks into event hooks.
  - Base64-captures `<XML id="...">` data islands (`Calendar.Gadget`) before HTML lowercasing can lose attributes.
  - Fixes bare numeric multi-value CSS rules like `padding: 9 0 6 0;` and static `filter: alpha(opacity=0)` rules.
  - Hides IE's accessibility `<textarea style="z-index:-2">` layers (`CPU.Gadget`) that only worked behind layered DIB windows.
- **On-the-Fly Thumbnail Resizing (`gimage:///`)**: Decodes `gimage:///<path>?width=W&height=H` URLs (`SlideShow.Gadget`, `MediaCenter.Gadget`) and resizes images cleanly while preserving aspect ratio via Electron `nativeImage`.

---

## 2. Preload Compatibility & Scripting Object Model

[`gadgetPreload.js`](../sidebar-app/src/preload/gadgetPreload.js) injects the full Windows Sidebar Scripting Object Model directly into each gadget frame before any page scripts run:

- **`window.System.*`**:
  - `System.Gadget`: lifecycle hooks (`onDock`, `onUndock`, `onShowSettings`, `onSettingsClosing` with `event.cancel`, `onSettingsClosed`), persistent per-instance `Settings`, `Flyout`, and `Sidebar.dockSide`.
  - `System.Machine`: real cross-platform CPU core usage % (sampled via `os.cpus()` deltas), available/total RAM MB (`os.freemem()`, `/proc/meminfo` on Linux, `vm_stat` on macOS), and battery/AC `PowerStatus`.
  - `System.Time`: 55 Win32 `TIME_ZONE_INFORMATION` zones with proper Win32 bias sign (`UTC = local + Bias`), IANA zone mapping, and DST-accurate `getLocalTime(tz)`.
  - `System.Shell`: OS known folders (`Pictures`, `Videos`, `Music`, `Documents`), directory listing, native OS `chooseFolder`/`chooseFile` dialogs, and `execute()`.
- **IE5 / MSHTML Quirks Shims**:
  - Maps Chromium `MouseEvent.button` (`0/1/2`) to IE bitmask values (`1/4/2`), tracks global `window.event`, aliases `fromElement`/`toElement`, and polyfills `attachEvent`/`detachEvent`/`fireEvent`.
  - Bridges `runtimeStyle` (`posLeft`, `posTop`, `posWidth`, `posHeight`), bare numeric CSS setters (`style.left = 56`), `style.styleFloat`, and `document.createElement('<table ...>')`.
  - Mirrors static expando attributes (`divType`, `d`, `m`, `index`) onto JS properties, restores JScript `Date.prototype.getYear()` behavior (`2026` instead of `126`), wraps callable collections (`getElementsByTagName("HTML")(0)`, `options(i)`), provides `img.disabled` support, and polyfills `VBScript` date/locale helpers.
  - Implements `<g:background>`, `<g:image>` (`Rotation`, `addShadow`, `addGlow`), `<g:text>`, and `.filters` (`alpha`, `RevealTrans`, `DXImageTransform` CSS transitions).

---

## 3. Window Hosting, Flyouts & Settings Windows

Each active gadget instance runs inside a frameless transparent window ([`gadgetHost.html`](../sidebar-app/src/renderer/gadgetHost.html)) carrying an `<iframe name="gadgetFrame">` and the Aero hover pill (`Close`, `Detach/Attach`, `Options`, `Drag`).

Because Flyout popups and Options dialogs are launched via same-origin `window.open()` (`setWindowOpenHandler`), `flyout.html` and `settings.html` execute in the **exact same renderer process** as the gadget (`window.opener === mainGadgetWin`). That preserves synchronous cross-window MSHTML references like `System.Gadget.document.parentWindow` without broken IPC serialization.

---

## 4. Modern Web & Media Backends (`ActiveXObject` Bridges)

[`wlServices.js`](../sidebar-app/src/main/wlServices.js) replaces legacy COM/ActiveX providers cleanly:

- **`wlsrvc.WLServices` (`weather`)**: Queries **Open-Meteo Forecast & Geocoding APIs**, resolves IP auto-location, supports city disambiguation search, caches responses on disk (`RetCode = 1507` offline fallback), and maps WMO weather codes + day/night state onto all **47 classic Weather icons**.
- **`wlsrvc.WLServices` (`Currency`)**: Fetches live FX exchange rates (`open.er-api.com`) with 12-hour persistent disk cache, static fallback table, `Convert()`, and normalized sorting via `LCMapName()`.
- **`Microsoft.FeedsManager`**: Pre-syncs and parses RSS/Atom XML feeds (`BBC News - World`, `NASA Breaking News`, `Hacker News`, `NPR Top Stories`) with persistent per-item read/unread tracking, headline pagination, and click-to-open Flyout reader.
- **`MediaCenterSidebarGadget.Controller`**: Scans local user `Videos`/`Pictures` libraries alongside built-in showcase channels and opens files natively or inside [`mediaViewer.html`](../sidebar-app/src/renderer/mediaViewer.html).
