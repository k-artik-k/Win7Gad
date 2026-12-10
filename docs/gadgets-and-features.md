# 🧩 All 20 Built-in Gadgets & Sidebar Features

<div align="center">
  <img src="images/showcase-dark.png" width="48%" alt="Dark Glass Theme" />
  <img src="images/showcase-light.png" width="48%" alt="Light Frosted Theme" />
</div>

---

## Classic Windows 7 Gadgets (10)

| # | Gadget | Highlights & Original Assets | Interactions & Options |
| :--- | :--- | :--- | :--- |
| **1** | **Clock (`analog_clock`)** | All 8 original Win7 clock skins (`system`, `modern`, `trad`, `flower`, `square`, `diner`, `crono`, `novelty`) with brass/chrome dial center dots & smooth sweeping second hand | Choose skin, toggle second hand, custom label & expanded size |
| **2** | **Digital Clock (`digital_clock`)** | Recessed Aero LCD clock display with bold `HH:MM`, AM/PM badge, raised seconds & formatted date footer | Toggle 24-hour / 12-hour format, seconds, and long/short date |
| **3** | **Calendar (`calendar`)** | Authentic orange Win7 tear-off day sheet & double-wide monthly grid (`cal_double_bkg`, `cal_rings`) | Click `<` `>` to browse months, click title to jump to Today, or click sheet to switch Day / Month view |
| **4** | **Weather (`weather`)** | Original Win7 atmospheric sky themes (`sunny`, `cloudy`, `rain`, `snow`, `night`) + sky condition icons powered by Open-Meteo API | Live city lookup (°C / °F), manual refresh button `↻`, expandable 3-day strip & clickable Flyout popup |
| **5** | **CPU & RAM Meter (`cpu_ram`)** | Classic dual brushed-metal analog speedometer gauges (`back.png`, `dial.png`, `dialdot.png`, `glass.png`) + live CPU history sparkline | Native `GetSystemTimes` + `GlobalMemoryStatusEx`, Normal & Large sizes, toggle sparkline |
| **6** | **Network Meter (`network`)** | Live Download (`↓`) and Upload (`↑`) rates with PerfMon grid sparkline, session Rx/Tx bytes & active local IPv4 | Backed by `GetIfTable2` filtering hardware LAN/Wi-Fi adapters |
| **7** | **Picture Slide Show (`slideshow`)** | Framed Aero gallery cycling `.jpg`/`.png` photos from any folder with embedded Win7 Tulip showcase default | Hover controls (`◀`, `❚❚`/`▶`, `▶`), native folder picker (`IFileOpenDialog`), interval & crop fit |
| **8** | **Sticky Notes (`sticky_notes`)** | Classic translucent pastel paper notes with 5 color swatches (Butter Yellow, Pink, Mint, Sky Blue, Ivory) | Click to type directly on the note (`Enter` newline, `Backspace`), `✕` clear, auto-saves to JSON |
| **9** | **Feed Headlines (`rss_reader`)** | Multi-line RSS 2.0 & Atom reader with preset feeds (`Hacker News`, `BBC World`, `NASA`, `Rust Blog`) or any custom URL | Scroll headlines with mouse wheel, click story for full Flyout summary + *Open in Browser* |
| **10** | **System Uptime (`uptime`)** | Continuous session timer (`HH:MM:SS` / `Xd ...`), computed last boot timestamp, hostname & active process/thread counts | Backed by `GetTickCount64` + `K32GetPerformanceInfo` |

---

## Modern Native Gadgets (10)

| # | Gadget | Native Windows API | Interactions & Options |
| :--- | :--- | :--- | :--- |
| **11** | **Battery & Power (`battery`)** | `GetSystemPowerStatus` | Live battery glow bar, AC mains status, charging indicator & remaining runtime estimate |
| **12** | **Disk Usage (`disk_usage`)** | `GetLogicalDriveStringsW` + `GetDiskFreeSpaceExW` | Explorer-style blue bars turning crimson above 90% usage; mouse wheel scrolls multiple volumes |
| **13** | **Audio Volume (`audio_volume`)** | WASAPI `IAudioEndpointVolume` | Click/drag slider bar or scroll mouse wheel anywhere on the gadget to change volume; click speaker to mute |
| **14** | **Wi-Fi Monitor (`wifi_info`)** | `wlanapi.dll` (`WlanQueryInterface`) | 5-bar signal visualizer, active SSID, Rx/Tx Mbps link speeds & decoded security protocol (`WPA2-PSK • AES`) |
| **15** | **Timer & Stopwatch (`timer_stopwatch`)** | High-precision `Instant` + Win32 notify chime | Switch between 0.1s Stopwatch and Countdown Timer (`-1m`, `+1m`, `+5m`) with audible completion alert |
| **16** | **World Clocks (`world_clocks`)** | Win32 UTC + IANA DST rules (`chrono-tz`) | Monitor 3–4 global cities (`New York`, `London`, `Tokyo`, `New Delhi`, etc.) with ☀/🌙 day-night badges |
| **17** | **To-Do List (`todo_list`)** | Persistent JSON config | Click checkbox to complete, `✕` to remove, type in bottom bar + `Enter` to add new tasks |
| **18** | **Music Controls (`music_player`)** | WinRT `GlobalSystemMediaTransportControls` | Live Now Playing track/artist/app + working `⏮` `▶/❚❚` `⏭` controls for Spotify, browsers & players |
| **19** | **Clipboard History (`clipboard_history`)** | `AddClipboardFormatListener` (`WM_CLIPBOARDUPDATE`) | Captures text snippets automatically with timestamps; scroll list & click any snippet to copy back |
| **20** | **System Monitor (`custom_sysinfo`)** | Combined Registry + Win32 Hardware/OS telemetry | Toggle OS edition/build, CPU model & load, RAM, primary drive free space, IPv4 & uptime in Options |

---

## Sidebar & Window Controls

- **Top Sidebar Rail Bar**: `+` opens the native **Desktop Gadgets Gallery**, `◀ 1/2 ▶` switches pages when docked gadgets overflow vertically, `◐/☀` toggles Dark/Light Aero glass, `⇥/⇤` flips Left/Right monitor edge.
- **Drag-to-Detach & Drag-to-Dock**: Drag any docked gadget away from the Sidebar to float it anywhere on the desktop; drag floating gadgets back onto the rail to snap into order.
- **Hover Chrome & Right-Click Menu**: Drag grip, Dock/Undock toggle, Options (`⚙`), Close (`✕`), Size (`Normal` / `Expanded`), Opacity (`20%`–`100%`), Window Layer (`Always on Top`, `Normal`, `Desktop Layer`), and Reorder Up/Down.
- **Tray Menu**: Left-click brings gadgets to front; double-click opens Gallery; right-click controls Sidebar visibility, Dock Side, Theme, Topmost/Desktop layering, and Auto-Start with Windows.
