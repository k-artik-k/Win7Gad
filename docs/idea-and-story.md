# 💡 Idea & Story

## Why Recreate Windows 7 Gadgets Again — This Time in Native Rust?

Windows Vista and Windows 7 Desktop Gadgets had a special warmth: frosted Aero Glass frames, fine specular highlights, brushed steel dials, and calm glanceable utility that sat comfortably on your wallpaper without begging for attention.

This project evolved across **three distinct chapters**:

1. **[Win7Gad v1 (Feb 2026)](https://github.com/k-artik-k/Win7Gad/tree/v1)** — Our original nostalgic prototype built in Electron with 3 hand-crafted gadgets (`Clock`, `Calendar`, and `Picture Puzzle`) and a glass sidebar dock.
2. **[Win7Gad v2 (Electron Preservation Runtime)](https://github.com/k-artik-k/Win7Gad/tree/v2)** — Reverse-engineered Microsoft's original 2009 `sidebar.exe` and `Gadgets/` packages so all 9 classic HTML/JS gadgets worked across Windows, macOS, and Linux.
3. **Win7Gad v3 (Current `main` — 100% Pure Rust Native)** — Rebuilt **from scratch in pure Rust + Win32 + Direct2D**, throwing out Electron, Chromium, WebView2, HTML, CSS, and JavaScript completely.

---

## Why Go 100% Native on Windows 10 & 11?

Shipping a tiny desktop clock and CPU meter inside a ~150 MB Chromium bundle with multiple renderer processes always felt slightly backwards compared to the original lean C++/GDI+ Windows Sidebar experience.

Going pure Rust native delivers:

| Metric | Electron v2 Runtime | Rust Native v3 |
| :--- | :--- | :--- |
| **Distributable binary** | ~100+ MB bundle + ASAR + Chromium | **3.69 MB single `Win7Sidebar.exe`** |
| **Live memory footprint** | ~280–420 MB across GPU + renderer processes | **~45 MB total Working Set** |
| **Idle CPU usage** | Chromium Compositor wakeups | **Smart per-gadget scheduler (~0% idle)** |
| **OS telemetry fidelity** | Approximate Node `os` polling | **Direct Win32 `GetSystemTimes`, WASAPI, `wlanapi.dll`, WinRT SMTC, `GetIfTable2`** |
| **Asset portability** | Loose folders + external DLL/font quirks | **307 original PNGs & ICO compiled right inside `.exe`** |

---

## Design Philosophy: Aero, Not Modern Web Cards

Instead of soft oversized pill cards and generic Tailwind UI gradients, every surface follows Vista / Windows 7 proportions:

- **Crisp 3–4px corners** with a 1px dark outer rim and 1px inner specular highlight bevel.
- **Vertical glass gradient** with a top specular sheen band (`glass_shine_top` → `glass_shine_mid`).
- **Original Win7 bitmaps preserved**: All 8 clock dial & hand textures, both dual-dial CPU/RAM chrome gauges & glass reflections, Calendar orange tear-off sheets, 47 Weather sky scenes & icons, and Sidebar toolbar hover buttons (`chrome_close`, `chrome_options`, `chrome_drag`, `chrome_dock`, `chrome_undock`).
- **Both themes included**: **Aero Dark Glass** and **Aero Light Frosted**.
