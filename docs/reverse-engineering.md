# 🔍 Reverse Engineering Notes

Win7Gad v2 was built by analyzing the original 2009 Windows 7 Sidebar distribution (`sidebar.exe`, `sbdrop.dll`, `wlsrvc.dll`, `*.mui`, `MCESidebarCtrl.dll`, `settings.ini`, and all 9 `.Gadget` packages) with **REA (Reverse Engineer Anything)** before writing the runtime host.

---

## Binary & Managed Inspection Summary

| Artifact | Format | Key Extracted Facts |
|---|---|---|
| `sidebar.exe` | Native PE32 (`x86`, `0x014c`), 109 resources | Embedded **46 KB COM TypeLib** defining `ISidebar*`/`IGadget*` interfaces, 4 icon groups (`icon_15.png` 256×256 Desktop Gadgets icon), 42 UI PNGs (`rcdata_4000`–`4040`, `20012`–`20104`), tray `.ico` (`rcdata_4035`), and gallery art (`rcdata_5004`). |
| `Sidebar.exe.mui` | Resource PE32 (`en-US`), 38 resources | Exact context menu **2001** strings (`Add gadgets...`, `Move`, `Size` → `Small size`/`Large size`, `Always on top`, `Opacity` `20%`–`100%`, `Options`, `Close gadget`), dialog templates, and error strings. |
| `wlsrvc.dll` | Native PE32, 30.8 KB TypeLib | Exact contracts for `WLServices.GetService("weather")` and `"Currency"`, retired `weather.service.msn.com/data.aspx` & `money.service.msn.com/StockQuotes.aspx` URLs, HTTP status codes (`200`, `1506`, `1507`, `404`), `Forecast`/`ForeCast` casing, `Convert`, and `LCMapName`. |
| `sbdrop.dll` | Native PE32, 14 resources | Shell drop handler interface and drag-preview resources. |
| `MCESidebarCtrl.dll` | `.NET v2.0.50727` AnyCPU IL | Managed COM class `MediaCenterSidebarGadget.Controller` exposing `GetContentSourceList`, `GetString`, `IsTVSetupDone`, `LaunchMCE`, `LaunchMCEWithParameter`, `CheckItemChanged`, and `Unload`. |
| `Gadgets/*.Gadget` | 39 UTF-16LE HTML/JS/CSS + 9 XML manifests | AST & API audit across 42,330 JS AST nodes uncovered all IE-only dependencies: `System.*`, `ActiveXObject`, `VBScript`, `<XML>` islands, `DXImageTransform`, self-closing `<g:*/>`, unitless multi-value CSS, `for="factory"`, and mixed-case asset paths. |

---

## Notable IE / MSHTML Quirks Discovered

1. **Left-Click Mouse Button Mismatch**: Several gadgets (`Clock`, `PicturePuzzle`) check `if (event.button == 1)` for left-click (MSHTML bitmask), whereas modern browsers emit `0`.
2. **Settings Unset Sentinel (`""`)**: Gadgets test unset settings against `""` (`SlideShow.js`: `this.slideFolder == ""`, `MediaCenter`: `== ""`), requiring absent keys to return `""` instead of `undefined` or `null`.
3. **`Calendar` `vbsFirstDayOfWeek` & `getYear()`**:
   - VBScript returns `1` for Sunday (`vbsSunday`), so `Calendar` calculates `first = vbsFirstDayOfWeek() - 1`; returning `0` caused `-1` array indexing into day names.
   - `Calendar` calls `d.getYear()` expecting JScript behavior (`2026`, not ECMAScript `126` → `1926`) and relies on `<div divType="changeMonth">` static attributes exposed as camelCase JS properties (`o.divType`).
4. **Intrinsic `<g:background>` Resize Trick**: `Weather`, `Currency`, and `Calendar` switch background images and immediately assign `background.style.width = 0` to snap the background element to the new bitmap's intrinsic dimensions.
5. **RSS `BackgroundSyncStatus`**: `RSSFeeds.js` treats `BackgroundSyncStatus == 0` as *"Windows Feed Background Sync disabled"* and locks into the *"View headlines"* opt-in prompt; returning `1` unlocks immediate headline loading.
6. **Self-Closing `<g:image />`**: Under HTML5 parsing rules, `<g:image id="hour" />` does not self-close unknown tags, causing subsequent clock/CPU hands to nest inside one another until explicitly expanded to `<g:image ...></g:image>`.
