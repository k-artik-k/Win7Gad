# 💡 Idea & Story

## Where It Started: Win7Gad v1 (February 2026)

Nine months ago, **Win7Gad v1** started out of pure nostalgia for Windows 7's desktop gadgets — those tiny floating pieces of glossy glass that gave a desktop character without getting in the way.

In **v1**, we recreated **three gadgets from scratch** in Electron (`Clock`, `Calendar`, and `Picture Puzzle`) alongside a glass sidebar dock and NSIS installer. That original hand-built milestone is preserved verbatim on the **[`v1` branch](https://github.com/k-artik-k/Win7Gad/tree/v1)** and **[`v1.0.0` release](https://github.com/k-artik-k/Win7Gad/releases/tag/v1.0.0)**.

---

## Why Original Windows 7 `sidebar.exe` Broke

When trying to run the original 2009 Windows 7 `sidebar.exe` on **Windows 11** (or bring it to **macOS** and **Linux**), several architectural walls stood in the way:

1. **Retired Web Services** — Weather (`weather.service.msn.com`), Currency (`money.service.msn.com`), and live gallery metadata pointed at decommissioned 2009 MSN/Windows Live endpoints inside `wlsrvc.dll`.
2. **Removed MSHTML / Trident Quirks Engine & ActiveX** — Original gadgets rely on Internet Explorer Quirks Mode (`VBScript`, `<XML>` data islands, `ActiveXObject`, `DXImageTransform.Microsoft.*`, `<script for="obj">`, `<g:background>` / `<g:image>` / `<g:text>`, `navigator.userLanguage`, and `event.button === 1`).
3. **32-bit Win32 + Aero DWM Coupling** — `sidebar.exe` is a 32-bit x86 binary tightly wired into Win32 Registry overrides, IE Feeds (`Microsoft.FeedsManager`), COM TypeLibs, and Aero Glass DWM APIs.
4. **Windows-Only Paths & UTF-16LE Assets** — Every gadget `.html` and `.js` file is encoded in **UTF-16LE**, and code references asset directories with mixed casing (e.g., `Images/in_sidebar/` vs `images/in_sidebar/` or `js/Main.js` vs `js/main.js`), which silently breaks on case-sensitive macOS/Linux filesystems.

---

## The Win7Gad v2 Idea: Preservation Instead of Rewrite

Instead of manually re-coding 9 gadgets pixel by pixel and losing micro-behaviors (like Calendar's paper curl flip, Clock's 8 skins and 56 sorted timezones, Currency's dynamic multi-row resize card, or Weather's 47 sky states + moon phases):

> **Build a faithful cross-platform Windows Sidebar Host & Compatibility Runtime in Electron, and run the actual original 2009 Microsoft gadget HTML/CSS/JS/PNG packages untouched.**

Result:
- All **9 original gadgets** run faithfully with their real assets intact.
- Original extracted `sidebar.exe` UI sprites power the Gallery, hover toolbar, context menu, and Sidebar rail.
- Every retired external dependency (`wlsrvc.dll`, `Microsoft.FeedsManager`, `System.Machine`, `System.Time`, `MCESidebarCtrl.dll`) is cleanly backed by modern cross-platform Electron/Node APIs and live free APIs — working identically on **Windows 11, macOS, and Linux**.
