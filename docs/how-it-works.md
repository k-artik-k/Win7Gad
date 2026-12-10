# ⚙️ How It Works & Native Architecture

**Win7 Sidebar v3** is a single-binary pure Rust Windows application built directly over Microsoft Win32, COM, WinRT, Direct2D, DirectWrite, and WinHTTP APIs (`windows` crate 0.58). Zero browser engines or HTML/CSS/JS runtimes exist anywhere.

```mermaid
flowchart TB
  subgraph UI["Win32 Windowing & Aero Surface Layer (Main UI Thread)"]
    COORD["Win7SidebarCoordWnd (Tray, Clipboard Listener, Smart Scheduler)"]
    RAIL["SidebarWindow (Dock Rail + Page Switcher)"]
    HOST["GadgetHost (20 Layered Per-Monitor V2 HWNDs + Hover Chrome)"]
    FLYOUT["FlyoutHost (Positioned Aero Detail Popup)"]
    DLG["Native Win32 Gallery & Dynamic Options Dialogs"]
  end

  subgraph GFX["Direct2D / DirectWrite Pipeline"]
    DIB["32-bit Top-Down Premultiplied ARGB DIBSection"]
    D2D["ID2D1DCRenderTarget + DirectWrite Segoe UI"]
    ULW["UpdateLayeredWindow(ULW_ALPHA)"]
    ASSETS["307 Embedded Win7 PNG & ICO Assets (include_bytes!)"]
  end

  subgraph OS["Native Windows 10/11 ServiceHub (Worker Thread)"]
    SYS["GetSystemTimes, GlobalMemoryStatusEx, K32GetPerformanceInfo, GetLogicalDriveStringsW, GetSystemPowerStatus"]
    NET["GetIfTable2 + GetIpAddrTable + wlanapi.dll (WlanQueryInterface)"]
    MEDIA["WASAPI IAudioEndpointVolume + WinRT SMTC Media Controls"]
    WEB["WinHTTP HTTPS + Open-Meteo Forecast API + quick-xml RSS/Atom"]
  end

  OS -->|Snapshot + WM_APP_SERVICE_TICK| COORD
  COORD --> RAIL
  COORD --> HOST
  COORD --> FLYOUT
  COORD --> DLG
  HOST --> D2D
  ASSETS --> DIB
  DIB --> D2D --> ULW
```

---

## 1. Per-Pixel Alpha Glass Rendering (`UpdateLayeredWindow` + Direct2D)

Every Sidebar rail, gadget card, and flyout window uses `WS_EX_LAYERED | WS_EX_TOOLWINDOW`:

1. `LayeredSurface` (`src/win32/layered_window.rs`) creates a 32-bit top-down `BI_RGB` DIBSection (`CreateDIBSection`) paired with a Direct2D `ID2D1DCRenderTarget` via `BindDC`.
2. Embedded original Win7 assets (`src/assets.rs`) are decoded once into premultiplied BGRA buffers and uploaded lazily per render target into GPU/D2D `ID2D1Bitmap` caches.
3. [`Canvas`](../src/gadgets/canvas.rs) draws Vista/7 layered gradients, top specular reflections, inner highlight bevels, rotated analog clock/CPU needles (`Matrix3x2`), PerfMon sparklines, and **DirectWrite `Segoe UI`** text with subtle dark-mode drop shadows.
4. `UpdateLayeredWindow` with `AC_SRC_ALPHA` commits the 32-bit premultiplied buffer directly to the Desktop Window Manager (DWM) — giving flicker-free transparency, clean per-gadget opacity (`20%`–`100%`), and sharp 3px Aero rims.

---

## 2. Windows 10 & Windows 11 Desktop Layer Integration

Windows 11 24H2 changed `Progman` / `WorkerW` composition with `WS_EX_NOREDIRECTIONBITMAP`, which breaks legacy Win7 child-parented layered HWNDs if `SetParent` is used on `WorkerW`.

Instead, [`desktop_layer.rs`](../src/win32/desktop_layer.rs) cleanly supports three explicit per-gadget modes:

- **Always on Top**: `HWND_TOPMOST` with no owner.
- **Normal Layer**: Standard Z-order participating alongside normal windows.
- **Desktop Layer**: Links `GWLP_HWNDPARENT` cleanly to `FindWindowW("Progman", None)` and clamps `WM_WINDOWPOSCHANGING` (`hwndInsertAfter = HWND_BOTTOM`), keeping gadgets visible right above the wallpaper (even across `Win+D`) while remaining behind normal application windows!

---

## 3. Modular `Gadget` Trait & Selective Service Scheduling

Every gadget implements a single self-contained trait (`src/gadgets/mod.rs`) specifying:

- `default_size()` & `expanded_size()` (for Normal vs Expanded toggle)
- `service_needs()` (`sys`, `disks`, `battery`, `net`, `wifi`, `audio`, `media`)
- `tick_interval_ms()` (`100ms` while stopwatch runs vs `60,000ms` idle for static Sticky Notes!)
- `settings_schema()` (auto-generates native Win32 Options dialogs with Textboxes, Dropdowns, Checkboxes, Numeric ranges, and `IFileOpenDialog` folder pickers)
- `render()` & `render_flyout()` + interactive `on_mouse_*`, `on_char`, `on_mouse_wheel` returning typed `GadgetAction` commands.

The central [`ServiceHub`](../src/services/mod.rs) builds the **union of `ServiceNeeds`** across currently active gadgets, so collectors (like WASAPI Audio, Native Wi-Fi WLAN scans, Disk enumeration, or `GetIfTable2` NIC stats) never wake up when no gadget using them is open.

---

## 4. Persistence & Self-Contained Binary

All user layout, dock side, active monitor, appearance theme (`Dark` / `Light`), startup toggle (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`), and per-instance gadget settings persist automatically to `%APPDATA%\Win7SidebarRust\config.json`.
