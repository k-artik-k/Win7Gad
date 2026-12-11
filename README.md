<div align="center">

<img src="win7-sidebar/assets/icons/app_icon.png" width="88" alt="Win7 Sidebar Icon" />

# Win7 Sidebar ✨

**Authentic Windows 7 Desktop Gadgets — pure Rust + Win32 + Direct2D for Windows 10 & Windows 11.**

[![Latest Release](https://img.shields.io/github/v/release/k-artik-k/Win7Gad?color=2b7de9&label=Latest%20Release)](https://github.com/k-artik-k/Win7Gad/releases/latest)
[![Native Engine](https://img.shields.io/badge/Built%20With-Pure%20Rust%20%2B%20Win32%20%2B%20Direct2D-orange)](docs/how-it-works.md)
[![Windows](https://img.shields.io/badge/Platform-Windows%2010%20%26%2011%20x64-0078d4)](https://github.com/k-artik-k/Win7Gad/releases)
[![Legacy Archives](https://img.shields.io/badge/Legacy-v1%20%26%20v2%20Preserved-7f8ea3)](https://github.com/k-artik-k/Win7Gad/branches)

</div>

---

No Electron. No WebView2. No Chromium. Just one tiny **4.6 MB standalone native executable** inside [`win7-sidebar/`](win7-sidebar/) rendering Windows 7's exact extracted artwork directly over your desktop with hardware-accelerated **Direct2D Aero surfaces** and **23 Classic & Modern gadgets** (~56 MB total RAM).

<div align="center">
  <img src="docs/images/showcase-dark.png" width="90%" alt="All 23 Native Rust Windows 7 Desktop Gadgets (Dark Glass)" />
</div>

## What's Inside 🌼

- **All 9 Original Windows 7 Reverse-Engineered Gadgets** — **Clock** *(8 classic dials)*, **Calendar** *(orange tear-off day card & monthly grid)*, **CPU Meter** *(dual chrome dials)*, **Weather** *(sky themes + 3-day flyout)*, **Currency** *(gold FX card + live Open-ER rates)*, **Feed Headlines** *(blue Aero RSS/Atom reader + story flyout)*, **Picture Puzzle** *(4×4 sliding tile game)*, **Slide Show** *(framed tulip gallery & folder playback)*, and **Windows Media Center** *(tile mosaic launcher + live media hook)*
- **Plus 4 Classic Desk Cards & 10 Modern Native Utilities** — Digital Clock, Sticky Notes *(inline typing)*, Network Meter, System Uptime, Battery & Power, Disk Usage, WASAPI Audio Volume, Wi-Fi Signal, Stopwatch & Timer, World Clocks, To-Do List, WinRT Music Controls, Clipboard History, and System Monitor
- **Authentic Floating Desktop Gadgets UX** — No cluttered side rail! Gadgets float right on your wallpaper (`Desktop Layer` behind normal windows or `Always on Top`), complete with Windows 7's **3-state hover toolbar** *(Close, Larger/Smaller Size, Options, Drag Grip)*, native white-and-sapphire **Desktop Gadgets Gallery**, right-click context menu, tray controls, Per-Monitor V2 DPI scaling, and Dark Glass / Light Frosted modes

## Download 🎁

Grab `Win7Sidebar.exe` *(or the portable zip)* from the **[Releases page](https://github.com/k-artik-k/Win7Gad/releases/latest)** — unzip and double-click to launch directly onto your Windows 10 / 11 desktop. Zero runtime dependencies needed!

## Docs & Story 📚

- **[Idea & Story](docs/idea-and-story.md)** — From Electron `v1` & `v2` to pure-Rust native Windows 7 Desktop Gadgets
- **[How It Works](docs/how-it-works.md)** — Inside `win7-sidebar/`: `UpdateLayeredWindow`, Direct2D Aero compositing, hover sprite sheets & OS collectors
- **[23 Gadgets Guide](docs/gadgets-and-features.md)** — Every classic & modern gadget, interaction, and Gallery option
- **[Win7 Internals Notes](docs/reverse-engineering.md)** — Reverse-engineering notes from original `sidebar.exe` & `.Gadget` resources

## Legacy Versions Preserved 🕰️

Looking for the earlier Electron builds? Both are safely preserved:

- **Win7Gad v2 (Cross-platform Electron preservation runtime for Windows, macOS & Linux):** [`v2` branch](https://github.com/k-artik-k/Win7Gad/tree/v2) · [`v2.0.0` release](https://github.com/k-artik-k/Win7Gad/releases/tag/v2.0.0)
- **Win7Gad v1 (Original February 2026 recreation):** [`v1` branch](https://github.com/k-artik-k/Win7Gad/tree/v1) · [`v1.0.0` release](https://github.com/k-artik-k/Win7Gad/releases/tag/v1.0.0)

---

<div align="center">
Made with nostalgia, pure Win32 Aero, and Rust 🦀✨
</div>
