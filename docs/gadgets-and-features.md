# 🧩 All 23 Built-in Gadgets & Desktop Features

<div align="center">
  <img src="images/showcase-dark.png" width="49%" alt="All 23 Gadgets — Dark Glass Theme" />
  <img src="images/showcase-light.png" width="49%" alt="All 23 Gadgets — Light Frosted Theme" />
</div>

---

## Classic Windows 7 Gadgets (13)

Includes all **9 original Windows 7 reverse-engineered gadgets** with extracted skins plus **4 classic desk essentials**:

| # | Gadget | Highlights & Original Win7 Artwork | Interactions & Options |
| :--- | :--- | :--- | :--- |
| **1** | **Clock (`analog_clock`)** | All 8 original Win7 clock skins (`system`, `modern`, `trad`, `flower`, `square`, `diner`, `crono`, `novelty`) with matching minute/hour/second hands & glass shine | Choose dial skin, toggle second hand, custom clock title & Large/Normal toggle |
| **2** | **Calendar (`calendar`)** | Authentic orange Win7 tear-off day sheet (`orange-docked.png`) & double-wide monthly grid (`cal_double_bkg`, `cal_rings`) | Click `<` `>` to browse months, click month header to jump to Today, or click card to switch Day/Month view |
| **3** | **CPU Meter (`cpu_ram`)** | Authentic brushed-metal dual speedometer dials (`back.png`, `dial.png`, `dialdot.png`, `glass.png`) + live CPU history sparkline | Native `GetSystemTimes` + `GlobalMemoryStatusEx`; supports Large dual-gauge size |
| **4** | **Weather (`weather`)** | Authentic Win7 sky glass scenes (`undocked_*.png`, `docked_*.png`) & sky icons powered by Open-Meteo API | Live city search (°C / °F), expandable 3-day strip & clickable Flyout popup (`Feels like`, humidity, wind) |
| **5** | **Currency (`currency`)** | Metallic gold FX converter card (`base-undocked-2.png` / `base-docked.png`) backed by Open-ER live & cached rates | Click input strip and type any amount directly, pick base/target currencies in Options |
| **6** | **Feed Headlines (`rss_reader`)** | Deep blue Win7 RSS/Atom glass card (`rssBackBlue_Large.png`, `navBack.png`, `flyoutBack.png`) with preset feeds (`Hacker News`, `BBC World`, `NASA`, `Rust Blog`) or custom URL | Scroll or click pill arrows (`▲ 1-4 ▼`) to browse stories; click any headline for full Flyout summary + *Open in Browser* |
| **7** | **Picture Puzzle (`puzzle`)** | Classic 15-tile wooden sliding puzzle (`background.png`, 11 scenic Win7 photos, carved tile bevels & move counter) | Click adjacent tiles to slide, shuffle (`⇄`), hold `?` button to peek solved reference, choose puzzle image in Options |
| **8** | **Slide Show (`slideshow`)** | Framed gallery matte (`blank.png`) cycling `.jpg`/`.png` photos from any folder with embedded Win7 Tulips default | Hover controls (`◀`, `❚❚`/`▶`, `▶`), native `IFileOpenDialog` folder picker, slide interval & fit mode |
| **9** | **Windows Media Center (`media_center`)** | Rich Win7 QuickLaunch cover collage (`Gadget_Main_Background_QuickLaunch.png`, blue tile orb & live SMTC title hook) | Click center card or transport area to Play/Pause, Previous, or Next active media |
| **10** | **Digital Clock (`digital_clock`)** | Recessed Aero LCD clock display with crisp `HH:MM`, AM/PM indicator, seconds & formatted date footer | Toggle 24-hour / 12-hour format, seconds, and long/short date |
| **11** | **Network Meter (`network`)** | Live Download (`↓`) & Upload (`↑`) rates with PerfMon grid sparkline, session totals & active IPv4 address | Backed by `GetIfTable2` automatically choosing active wired/Wi-Fi adapters |
| **12** | **Sticky Notes (`sticky_notes`)** | Translucent pastel paper notes with 5 color swatches (Butter Yellow, Pink, Mint, Sky Blue, Ivory) | Click card to type inline (`Enter` newline, `Backspace`), `✕` clear, auto-saves to JSON |
| **13** | **System Uptime (`uptime`)** | Continuous session timer (`1d HH:MM:SS`), computed boot timestamp, hostname & active process/thread counts | Backed by `GetTickCount64` + `K32GetPerformanceInfo` |

<div align="center">
  <img src="images/weather.png" height="145" alt="Weather" />
  <img src="images/weather-flyout.png" height="145" alt="Weather Flyout" />
  <img src="images/currency.png" height="145" alt="Currency" />
  <img src="images/puzzle.png" height="145" alt="Picture Puzzle" />
  <img src="images/media-center.png" height="145" alt="Windows Media Center" />
</div>

---

## Modern Native Gadgets (10)

| # | Gadget | Native Windows API | Interactions & Options |
| :--- | :--- | :--- | :--- |
| **14** | **Battery & Power (`battery`)** | `GetSystemPowerStatus` | Live battery glow bar, AC mains status, charging indicator & remaining runtime estimate |
| **15** | **Disk Usage (`disk_usage`)** | `GetLogicalDriveStringsW` + `GetDiskFreeSpaceExW` | Explorer-style bars turning crimson above 90% usage; mouse wheel scrolls volumes |
| **16** | **Audio Volume (`audio_volume`)** | WASAPI `IAudioEndpointVolume` | Drag slider bar or scroll mouse wheel anywhere over the card to adjust volume; click speaker to mute |
| **17** | **Wi-Fi Signal (`wifi_info`)** | `wlanapi.dll` (`WlanQueryInterface`) | 5-bar signal visualizer, active SSID, Rx/Tx Mbps link speed & security protocol |
| **18** | **Stopwatch & Timer (`timer_stopwatch`)** | High-precision `Instant` + Win32 chime | Switch between 0.1s Stopwatch and Countdown Timer (`-1m`, `+1m`, `+5m`) |
| **19** | **World Clocks (`world_clocks`)** | Win32 UTC + IANA DST rules (`chrono-tz`) | Track up to 4 global cities (`New York`, `London`, `Tokyo`, `New Delhi`, etc.) with ☀/🌙 day-night badges |
| **20** | **To-Do List (`todo_list`)** | Persistent JSON config | Click checkbox to complete, `✕` to remove, type in bottom bar + `Enter` to add tasks |
| **21** | **Music Controls (`music_player`)** | WinRT `GlobalSystemMediaTransportControls` | Live Now Playing track/artist/player + working `⏮` `▶/❚❚` `⏭` controls |
| **22** | **Clipboard History (`clipboard_history`)** | `AddClipboardFormatListener` (`WM_CLIPBOARDUPDATE`) | Captures text clips with timestamps (automatically ignores password-manager hidden formats); click any entry to copy back |
| **23** | **System Monitor (`custom_sysinfo`)** | Registry + Win32 Hardware/OS telemetry | Toggle OS edition/build, CPU model & load, RAM, primary drive free space, IPv4 & uptime in Options |

---

## Desktop Behavior, Hover Toolbar & Gallery

- **Floating Windows 7 Experience**: Gadgets float freely across single or multi-monitor desktops cleanly anchored on the **Desktop Layer** (`Progman` owner + `HWND_BOTTOM`, behind normal apps) — switchable anytime per gadget or globally to **Always on Top** or **Normal**.
- **3-State Hover Chrome Strip**: Hover any gadget to reveal its vertical floating glass toolbar (`Close`, optional `Larger/Smaller Size`, optional `Options`, and `Drag Handle`) positioned to the right edge (`+26 DIP`).
- **Desktop Gadgets Gallery**: Double-click the tray icon *(or right-click → Add gadgets…)* to open the paged **Desktop Gadgets Gallery** featuring live active count badges, one-line gadget descriptions, and double-click / context-menu adding.
- **Tray Menu**: Quick toggle for **All Gadgets Visible**, **Add Gadgets Gallery**, **Theme (`Dark Glass` / `Light Frosted`)**, **Desktop Layer / Always on Top**, **Show Desktop Shortcut**, **Start with Windows**, and **Reset Layout**.
