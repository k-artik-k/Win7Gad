<div align="center">

<img src="assets/icons/app_icon.png" width="88" alt="Win7 Sidebar Icon" />

# Win7 Sidebar ✨

**The nostalgic Windows Vista / 7 Desktop Gadgets & Aero Sidebar — rebuilt from the ground up in pure Rust for Windows 10 & Windows 11.**

[![Latest Release](https://img.shields.io/github/v/release/k-artik-k/Win7Gad?color=2b7de9&label=Latest%20Release)](https://github.com/k-artik-k/Win7Gad/releases/latest)
[![Native Engine](https://img.shields.io/badge/Built%20With-Pure%20Rust%20%2B%20Win32%20%2B%20Direct2D-orange)](docs/how-it-works.md)
[![Windows](https://img.shields.io/badge/Platform-Windows%2010%20%26%2011%20x64-0078d4)](https://github.com/k-artik-k/Win7Gad/releases)
[![Legacy Archives](https://img.shields.io/badge/Legacy-v1%20%26%20v2%20Preserved-7f8ea3)](https://github.com/k-artik-k/Win7Gad/branches)

</div>

---

No Electron. No WebView2. No Chromium. Just one tiny **3.7 MB standalone native Windows executable** painting crisp hardware-accelerated **Direct2D & DirectWrite Aero Glass** onto transparent `UpdateLayeredWindow` surfaces with **20 built-in Classic & Modern gadgets** (~45 MB total RAM).

<div align="center">
  <img src="docs/images/showcase-dark.png" width="88%" alt="All 20 Native Rust Aero Gadgets (Dark Glass)" />
</div>

## What's Inside 🌼

- **10 Classic Windows 7 Favorites** — Analog Clock *(8 original dials)*, Digital Clock, Calendar *(tear-off day sheet & monthly grid)*, Weather *(with 3-day flyout)*, CPU & RAM Meter, Network Monitor, Picture Slide Show, Sticky Notes *(inline typing)*, Feed Headlines *(RSS/Atom)*, and System Uptime
- **10 Useful Modern Gadgets** — Battery & Power, Disk Usage, WASAPI Audio Volume, Native Wi-Fi Signal, Timer & Stopwatch, World Clocks, To-Do List, Music Controls *(WinRT)*, Clipboard History, and System Summary
- **True Aero Desktop Behavior** — Left/Right sidebar dock, multi-page rail, drag-to-detach & reorder, expandable sizes, **Always on Top / Desktop Layer** (`Progman` owner + `HWND_BOTTOM`), Per-Monitor V2 DPI scaling, Dark Glass & Light Frosted themes, tray menu, and auto-start with Windows

## Download 🎁

Grab the standalone executable from the **[Releases page](https://github.com/k-artik-k/Win7Gad/releases/latest)** — unzip and double-click `Win7Sidebar.exe`. Zero runtime dependencies required!

## Docs & Story 📚

- **[Idea & Story](docs/idea-and-story.md)** — From Electron `v1` & `v2` to pure native Rust `v3`
- **[How It Works](docs/how-it-works.md)** — Win32 `UpdateLayeredWindow`, Direct2D, desktop layering & OS collectors
- **[20 Gadgets Guide](docs/gadgets-and-features.md)** — Every classic & modern gadget, interaction, and shortcut
- **[Win7 Internals Notes](docs/reverse-engineering.md)** — Asset extraction & classic Windows 7 behavior notes

## Legacy Versions Preserved 🕰️

Looking for the earlier cross-platform / Electron releases? Both are safely preserved:

- **Win7Gad v2 (Cross-platform Electron preservation runtime for Windows, macOS & Linux):** [`v2` branch](https://github.com/k-artik-k/Win7Gad/tree/v2) · [`v2.0.0` release](https://github.com/k-artik-k/Win7Gad/releases/tag/v2.0.0)
- **Win7Gad v1 (Original February 2026 recreation):** [`v1` branch](https://github.com/k-artik-k/Win7Gad/tree/v1) · [`v1.0.0` release](https://github.com/k-artik-k/Win7Gad/releases/tag/v1.0.0)

---

<div align="center">
Made with nostalgia, pure Win32 glass, and Rust 🦀✨
</div>
