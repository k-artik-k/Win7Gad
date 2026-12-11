# ⚙️ How It Works & Native Architecture

**Win7 Sidebar (`win7-sidebar/`)** is a single-binary pure Rust Windows application built directly over Microsoft Win32, COM, WinRT, Direct2D, DirectWrite, and WinHTTP APIs (`windows` crate 0.58). Zero browser engines, WebView2, or HTML/CSS/JS runtimes exist anywhere.

```mermaid
flowchart TB
  subgraph UI["Win32 Windowing & Floating Chrome (win7-sidebar/src/)"]
    COORD["Win7SidebarCoordWnd (Tray, Clipboard Listener, Smart Scheduler)"]
    HOST["GadgetHost (Floating Per-Monitor V2 HWNDs + 26 DIP Sprite Hover Bar)"]
    FLYOUT["FlyoutHost (Positioned Aero Detail Popups)"]
    DLG["Native Win32 Desktop Gadgets Gallery & Options Dialogs"]
  end

  subgraph GFX["Direct2D / DirectWrite Surface Pipeline"]
    DIB["32-bit Top-Down Premultiplied ARGB DIBSection"]
    D2D["ID2D1DCRenderTarget + DirectWrite Segoe UI"]
    ULW["UpdateLayeredWindow(ULW_ALPHA)"]
    ASSETS["Embedded Win7 Sprite Sheets & Gadget PNGs (include_bytes!)"]
  end

  subgraph OS["Native Windows 10/11 ServiceHub (Worker Thread)"]
    SYS["GetSystemTimes, GlobalMemoryStatusEx, K32GetPerformanceInfo, GetLogicalDriveStringsW, GetSystemPowerStatus"]
    NET["GetIfTable2 + GetIpAddrTable + wlanapi.dll (WlanQueryInterface)"]
    MEDIA["WASAPI IAudioEndpointVolume + WinRT SMTC Media Controls"]
    WEB["WinHTTP HTTPS + Open-Meteo Weather + Open-ER FX + quick-xml RSS/Atom"]
  end

  OS -->|Snapshot + WM_APP_SERVICE_TICK| COORD
  COORD --> HOST
  COORD --> FLYOUT
  COORD --> DLG
  HOST --> D2D
  ASSETS --> DIB
  DIB --> D2D --> ULW
```

---

## 1. Per-Pixel Alpha Surfaces (`UpdateLayeredWindow` + Direct2D)

Every floating gadget card and flyout window uses `WS_EX_LAYERED | WS_EX_TOOLWINDOW`:

1. [`LayeredSurface`](../win7-sidebar/src/win32/layered_window.rs) allocates a 32-bit top-down `BI_RGB` DIBSection (`CreateDIBSection`) paired with a Direct2D `ID2D1DCRenderTarget` via `BindDC`.
2. Extracted original Windows 7 artwork embedded via [`assets.rs`](../win7-sidebar/src/assets.rs) is decoded once into premultiplied BGRA buffers (with strict decode limits) and cached lazily into D2D `ID2D1Bitmap`s per render target.
3. [`Canvas`](../win7-sidebar/src/gadgets/canvas.rs) adds `draw_bitmap_src` sprite-sheet slicing — clipping normal, hover, and pressed states cleanly from `sidebar.exe`'s 3-state hover toolbar (`rcdata_4000`–`4004`) and gallery navigation sheets (`rcdata_20012` / `20015`) alongside DirectWrite `Segoe UI` text and rotated `Matrix3x2` clock/CPU needles.
4. `UpdateLayeredWindow` with `AC_SRC_ALPHA` commits the 32-bit premultiplied buffer directly to DWM, giving flicker-free Aero shadows, hover toolbars (`+26 DIP` right chrome gutter), and `20%`–`100%` per-gadget opacity.

---

## 2. Windows 10 & Windows 11 Desktop Layer Integration

Windows 11 24H2 changed `Progman` / `WorkerW` composition with `WS_EX_NOREDIRECTIONBITMAP`, which breaks legacy Win7 child-parented layered HWNDs if `SetParent` targets `WorkerW`.

Instead, [`desktop_layer.rs`](../win7-sidebar/src/win32/desktop_layer.rs) supports three explicit per-gadget layers:

- **Desktop Layer (Default)**: Links `GWLP_HWNDPARENT` cleanly to `FindWindowW("Progman", None)` and clamps `WM_WINDOWPOSCHANGING` (`hwndInsertAfter = HWND_BOTTOM`), keeping gadgets visible right above the wallpaper (surviving `Win+D` and desktop focus changes) while staying behind normal windows.
- **Normal Layer**: Participates alongside standard windows.
- **Always on Top**: `HWND_TOPMOST` with no owner.

---

## 3. Native Desktop Gadgets Gallery & Dynamic Options

[`dialogs.rs`](../win7-sidebar/src/win32/dialogs.rs) renders Windows 7's iconic white-and-sapphire **Desktop Gadgets Gallery** using Direct2D:

- Browse all **23 gadgets** with paged `◄` / `►` navigation, embedded 64px icons, active badge counts (`✔ 1`), single-click footer metadata, and **double-click** (or right-click `Add`) to place gadgets cleanly onto the desktop without overlap.
- Each gadget's `settings_schema()` dynamically builds native Win32 Options dialogs with textboxes, dropdown lists, checkboxes, sliders/numeric inputs, and `IFileOpenDialog` folder pickers.

---

## 4. Modular `Gadget` Trait & Selective Service Scheduling

Every gadget implements a single self-contained trait (`win7-sidebar/src/gadgets/mod.rs`) specifying:

- `default_size()` & optional `expanded_size()` (for Small/Normal vs Large size toggle)
- `service_needs()` (`sys`, `disks`, `battery`, `net`, `wifi`, `audio`, `media`)
- `tick_interval_ms()` (`100ms` when stopwatch ticks vs `60,000ms` idle for static notes)
- Interactive `on_mouse_*`, `on_char`, `on_mouse_wheel`, plus optional `render_flyout()`

The central [`ServiceHub`](../win7-sidebar/src/services/mod.rs) polls ONLY the union of `ServiceNeeds` requested by currently open gadgets, keeps WinHTTP downloads strict HTTPS with size/header safeguards ([`http.rs`](../win7-sidebar/src/services/http.rs)), and persists layout/settings automatically to `%APPDATA%\Win7SidebarRust\config.json` ([`config.rs`](../win7-sidebar/src/config.rs)).
