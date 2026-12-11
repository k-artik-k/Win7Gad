# 💡 Idea & Story

## Why Recreate Windows 7 Desktop Gadgets Again — This Time in Native Rust?

Windows Vista and Windows 7 Desktop Gadgets felt calm and personal: brushed chrome meters, glossy glass highlights, tear-off orange calendar sheets, and subtle desktop tools sitting right above your wallpaper — without bulky browser runtimes or web dashboard cards.

This project evolved across **three distinct chapters**:

1. **[Win7Gad v1 (Feb 2026)](https://github.com/k-artik-k/Win7Gad/tree/v1)** — Our original nostalgic prototype built in Electron with 3 hand-crafted gadgets (`Clock`, `Calendar`, and `Picture Puzzle`).
2. **[Win7Gad v2 (Electron Preservation Runtime)](https://github.com/k-artik-k/Win7Gad/tree/v2)** — Reverse-engineered Microsoft's original 2009 `sidebar.exe` and `Gadgets/` packages so all 9 classic Windows 7 gadgets rendered accurately with their original chrome hover toolbars and white-and-sapphire Gallery.
3. **Win7Gad v3.1 (Current `main` — `win7-sidebar/`, Pure Rust Native)** — Combines the **pure-Rust Win32 + Direct2D architecture** with the **authentic Windows 7 floating UX and original extracted artwork** from `v2` — completely removing Electron, Chromium, WebView2, HTML, CSS, and JavaScript.

---

## Why Go 100% Native on Windows 10 & 11?

Shipping desktop widgets inside a ~100+ MB Chromium bundle with multiple renderer processes always felt backwards compared to the lean native Windows experience.

Going pure Rust native inside `win7-sidebar/` delivers:

| Metric | Electron v2 Runtime | Rust Native v3.1 (`win7-sidebar/`) |
| :--- | :--- | :--- |
| **Distributable binary** | ~100+ MB bundle + ASAR + Chromium | **4.62 MB single `Win7Sidebar.exe`** |
| **Live memory footprint** | ~280–420 MB across GPU + renderer processes | **~56 MB total Working Set** |
| **Idle CPU usage** | Chromium compositor wakeups | **Smart per-gadget scheduler (~0% idle)** |
| **OS telemetry fidelity** | Approximate Node polling | **Direct Win32 `GetSystemTimes`, WASAPI, `wlanapi.dll`, WinRT SMTC, `GetIfTable2`** |
| **Visuals & UX** | HTML/CSS gadget windows | **Original Win7 `sidebar.exe` chrome sprites & gadget PNGs rendered via Direct2D** |

---

## Design Philosophy: Pure Desktop Gadgets, No Side Rail Clutter

True to how most people actually used Windows 7 Desktop Gadgets:

- **Float straight on your wallpaper**: No forced dark side-rail strip blocking screen space — gadgets float independently on `Desktop Layer` (`Progman` owner + `HWND_BOTTOM`) or `Always on Top`.
- **Hover Chrome from `sidebar.exe`**: Moving the pointer over any gadget reveals Windows 7's vertical glass toolbar (`Close`, `Larger/Smaller Size`, `Options`, `Drag Grip`) clipped directly from the 3-state sprite sheets.
- **Authentic original gadget skins**: Includes all 9 classic Windows 7 skin sets (`Calendar`, `Clock`, `CPU Meter`, `Weather`, `Currency`, `Feed Headlines`, `Picture Puzzle`, `Slide Show`, and `Windows Media Center`), paired with modern Windows 10/11 utilities in matching Aero Dark Glass and Light Frosted themes.
