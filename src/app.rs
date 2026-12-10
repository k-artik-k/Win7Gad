use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use windows::core::{w, HSTRING};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetCursorPos, GetMessageW, KillTimer,
    PostQuitMessage, RegisterClassW, SetTimer, TranslateMessage, HWND_MESSAGE, MSG, SW_SHOWNORMAL,
    WM_CLIPBOARDUPDATE, WM_COMMAND, WM_DISPLAYCHANGE, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
    WM_RBUTTONUP, WM_TIMER, WNDCLASSW,
};

use crate::config::{AppConfig, DockSide, GadgetInstanceConfig, ZOrderMode};
use crate::gadgets::{
    catalog, create_gadget, GadgetAction, MouseBtn, MousePoint, ALL_GADGET_IDS,
};
use crate::gadget_host::{ChromeHit, FlyoutHost, GadgetHost};
use crate::services::audio::{set_master_volume_percent, toggle_master_mute};
use crate::services::clipboard::{
    read_clipboard_text, register_clipboard_listener, unregister_clipboard_listener,
    write_clipboard_text,
};
use crate::services::http::is_safe_http_url;
use crate::services::media::{media_next, media_play_pause, media_prev};
use crate::services::{ServiceHub, ServiceNeeds, ServiceSnapshot, WM_APP_SERVICE_TICK};
use crate::sidebar::{drain_sidebar_events, SidebarEvent, SidebarWindow};
use crate::theme::AppearanceTheme;
use crate::win32::autostart::set_autostart;
use crate::win32::context_menu::{
    cmd, show_gadget_context_menu, show_sidebar_context_menu,
};
use crate::win32::desktop_layer::bring_to_front_temporarily;
use crate::win32::dialogs::{
    show_gallery_window, show_options_dialog, sync_gallery_if_open, take_pending_gallery_add,
    take_pending_options_save, WM_APP_GALLERY_ADD, WM_APP_GALLERY_TOGGLE_AUTOSTART,
    WM_APP_GALLERY_TOGGLE_SIDE, WM_APP_GALLERY_TOGGLE_THEME, WM_APP_GALLERY_TOGGLE_TOPMOST,
    WM_APP_OPTIONS_APPLIED,
};
use crate::win32::dpi::{scale_dip_to_px, scale_px_to_dip};
use crate::win32::layered_window::LayeredSurface;
use crate::win32::tray::{
    TrayIcon, ID_TRAY_AUTOSTART, ID_TRAY_BRING_FRONT, ID_TRAY_DESKTOP_LAYER_ALL,
    ID_TRAY_DOCK_LEFT, ID_TRAY_DOCK_RIGHT, ID_TRAY_EXIT, ID_TRAY_GALLERY,
    ID_TRAY_SHOW_SIDEBAR, ID_TRAY_THEME_DARK, ID_TRAY_THEME_LIGHT, ID_TRAY_TOPMOST,
    WM_TRAY_CALLBACK,
};

const TIMER_TICK_ID: usize = 1;
const WM_APP_RUN_PENDING: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 250;

static COORD_CLASS: OnceLock<()> = OnceLock::new();

#[derive(Debug, Clone)]
enum AppCmd {
    OpenGallery,
    BringAllFront,
    ToggleTheme(AppearanceTheme),
    ToggleSide(DockSide),
    ToggleSidebarVisible,
    ToggleSidebarTopmost,
    ToggleAutoStart,
    SetAllDesktopLayer,
    AddGadget(String),
    ShowOptions(String),
    ApplySavedOptions,
    GadgetContextMenu(HWND),
    SidebarContextMenu,
    ExitApp,
}

thread_local! {
    static APP_STATE: RefCell<Option<AppState>> = const { RefCell::new(None) };
    static CMD_QUEUE: RefCell<VecDeque<AppCmd>> = const { RefCell::new(VecDeque::new()) };
}

fn push_cmd(coord_hwnd: HWND, cmd: AppCmd) {
    CMD_QUEUE.with(|q| q.borrow_mut().push_back(cmd));
    if !coord_hwnd.0.is_null() {
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                coord_hwnd,
                WM_APP_RUN_PENDING,
                WPARAM(0),
                LPARAM(0),
            );
        }
    }
}

fn with_app<F: FnOnce(&mut AppState)>(f: F) {
    APP_STATE.with(|cell| {
        if let Ok(mut b) = cell.try_borrow_mut() {
            if let Some(ref mut st) = *b {
                f(st);
            }
        }
    });
}

pub struct AppState {
    pub coord_hwnd: HWND,
    pub config: AppConfig,
    pub hub: Arc<ServiceHub>,
    pub sidebar: SidebarWindow,
    pub hosts: Vec<GadgetHost>,
    pub flyout: FlyoutHost,
    pub tray: Option<TrayIcon>,
    pub total_pages: usize,
    pub active_drag_hwnd: Option<HWND>,
    pub focused_hwnd: Option<HWND>,
}

impl AppState {
    pub fn run() {
        let config = AppConfig::load_or_default();

        COORD_CLASS.get_or_init(|| unsafe {
            let wc = WNDCLASSW {
                lpfnWndProc: Some(coord_wnd_proc),
                hInstance: GetModuleHandleW(None).unwrap_or_default().into(),
                lpszClassName: w!("Win7SidebarCoordWnd"),
                ..Default::default()
            };
            RegisterClassW(&wc);
        });

        let coord_hwnd = unsafe {
            CreateWindowExW(
                Default::default(),
                w!("Win7SidebarCoordWnd"),
                w!("Win7SidebarCoordinator"),
                Default::default(),
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                None,
                GetModuleHandleW(None).unwrap_or_default(),
                None,
            )
            .expect("Failed creating coordinator HWND")
        };

        register_clipboard_listener(coord_hwnd);

        let hub = ServiceHub::start(coord_hwnd);
        let sidebar = SidebarWindow::create(&config);
        let tray = TrayIcon::new(coord_hwnd);

        let mut hosts = Vec::with_capacity(config.instances.len());
        for inst in config.instances.iter().cloned() {
            let h = GadgetHost::create(inst);
            hosts.push(h);
        }
        let flyout = FlyoutHost::new();

        let mut st = AppState {
            coord_hwnd,
            config,
            hub,
            sidebar,
            hosts,
            flyout,
            tray,
            total_pages: 1,
            active_drag_hwnd: None,
            focused_hwnd: None,
        };

        if let Some(t) = read_clipboard_text(coord_hwnd) {
            st.hub.push_clipboard_entry(t);
        }

        st.sync_service_needs();
        st.relayout_and_render_all();

        APP_STATE.with(|c| *c.borrow_mut() = Some(st));

        unsafe {
            SetTimer(coord_hwnd, TIMER_TICK_ID, 120, None);
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let _ = KillTimer(coord_hwnd, TIMER_TICK_ID);
            unregister_clipboard_listener(coord_hwnd);
        }

        APP_STATE.with(|c| {
            if let Some(mut st) = c.borrow_mut().take() {
                st.hub.stop();
                st.save_config();
            }
        });
    }

    pub fn snapshot_clone(&self) -> ServiceSnapshot {
        self.hub
            .snapshot
            .read()
            .map(|s| s.clone())
            .unwrap_or_default()
    }

    pub fn sync_service_needs(&self) {
        let mut union = ServiceNeeds::default();
        for h in &self.hosts {
            let n = h.gadget.service_needs();
            union.sys |= n.sys;
            union.disks |= n.disks;
            union.battery |= n.battery;
            union.net |= n.net;
            union.wifi |= n.wifi;
            union.audio |= n.audio;
            union.media |= n.media;
        }
        self.hub.update_needs(union);
    }

    pub fn save_config(&mut self) {
        for h in &mut self.hosts {
            h.sync_exported_settings();
        }
        self.config.instances = self.hosts.iter().map(|h| h.cfg.clone()).collect();
        self.config.save();
    }

    pub fn relayout_and_render_all(&mut self) {
        self.sidebar.sync_geometry(&self.config);

        // Sort docked order values continuously 0..n
        let mut docked_indices: Vec<usize> = self
            .hosts
            .iter()
            .enumerate()
            .filter(|(_, h)| h.cfg.docked)
            .map(|(i, _)| i)
            .collect();
        docked_indices.sort_by_key(|&i| self.hosts[i].cfg.dock_order);
        for (order, &idx) in docked_indices.iter().enumerate() {
            self.hosts[idx].cfg.dock_order = order;
        }

        // Paginate docked gadgets within sidebar work area height
        let sb_rect = self.sidebar.rect;
        let dpi = self.sidebar.dpi;
        let pad_top = scale_dip_to_px(40.0, dpi);
        let pad_gap = scale_dip_to_px(8.0, dpi);
        let pad_bottom = scale_dip_to_px(10.0, dpi);
        let max_y = (sb_rect.bottom - pad_bottom).max(sb_rect.top + pad_top + 60);

        let mut pages: Vec<Vec<(usize, i32)>> = vec![Vec::new()];
        let mut cur_y = sb_rect.top + pad_top;
        for &idx in &docked_indices {
            let gh_px = scale_dip_to_px(self.hosts[idx].cfg.height, dpi);
            if !pages.last().unwrap().is_empty() && cur_y + gh_px > max_y {
                pages.push(Vec::new());
                cur_y = sb_rect.top + pad_top;
            }
            pages.last_mut().unwrap().push((idx, cur_y));
            cur_y += gh_px + pad_gap;
        }

        self.total_pages = pages.len().max(1);
        if self.config.sidebar_page >= self.total_pages {
            self.config.sidebar_page = self.total_pages - 1;
        }

        let active_page = self.config.sidebar_page;
        let sb_visible = self.config.sidebar_visible;
        let sb_topmost = self.config.sidebar_always_on_top;

        for (p_idx, items) in pages.into_iter().enumerate() {
            for (h_idx, y_px) in items {
                let gw_px = scale_dip_to_px(self.hosts[h_idx].cfg.width, dpi);
                let sb_w = sb_rect.right - sb_rect.left;
                let x_px = sb_rect.left + ((sb_w - gw_px) / 2).max(2);
                self.hosts[h_idx].screen_x = x_px;
                self.hosts[h_idx].screen_y = y_px;
                self.hosts[h_idx].cfg.x = x_px;
                self.hosts[h_idx].cfg.y = y_px;
                let show = sb_visible && p_idx == active_page;
                self.hosts[h_idx].set_visible(show, sb_topmost);
                if show {
                    self.hosts[h_idx].dirty = true;
                }
            }
        }

        for h in &mut self.hosts {
            if !h.cfg.docked {
                h.clamp_screen_pos();
                h.set_visible(true, sb_topmost);
                h.dirty = true;
            }
        }

        self.sidebar.render(&self.config, self.total_pages);
        let snap = self.snapshot_clone();
        for h in &mut self.hosts {
            if h.dirty {
                h.render(&self.config, &snap);
            }
        }
    }

    pub fn render_dirty_hosts(&mut self) {
        let snap = self.snapshot_clone();
        for h in &mut self.hosts {
            if h.dirty {
                h.render(&self.config, &snap);
            }
        }
        if let Some(ref owner_id) = self.flyout.owner_instance_id.clone() {
            if let Some(host) = self.hosts.iter().find(|h| &h.cfg.instance_id == owner_id) {
                self.flyout.render(host, &self.config, &snap);
            }
        }
    }

    pub fn handle_tick(&mut self) {
        // Process any queued sidebar interactions safely
        for ev in drain_sidebar_events() {
            match ev {
                SidebarEvent::OpenGallery => push_cmd(self.coord_hwnd, AppCmd::OpenGallery),
                SidebarEvent::PrevPage => {
                    if self.total_pages > 1 {
                        self.config.sidebar_page = if self.config.sidebar_page == 0 {
                            self.total_pages - 1
                        } else {
                            self.config.sidebar_page - 1
                        };
                        self.relayout_and_render_all();
                        self.save_config();
                    }
                }
                SidebarEvent::NextPage => {
                    if self.total_pages > 1 {
                        self.config.sidebar_page = (self.config.sidebar_page + 1) % self.total_pages;
                        self.relayout_and_render_all();
                        self.save_config();
                    }
                }
                SidebarEvent::ScrollPage(delta) => {
                    if self.total_pages > 1 {
                        if delta < 0 {
                            self.config.sidebar_page =
                                (self.config.sidebar_page + 1) % self.total_pages;
                        } else {
                            self.config.sidebar_page = if self.config.sidebar_page == 0 {
                                self.total_pages - 1
                            } else {
                                self.config.sidebar_page - 1
                            };
                        }
                        self.relayout_and_render_all();
                        self.save_config();
                    }
                }
                SidebarEvent::ToggleTheme => {
                    let next = match self.config.theme {
                        AppearanceTheme::Dark => AppearanceTheme::Light,
                        AppearanceTheme::Light => AppearanceTheme::Dark,
                    };
                    push_cmd(self.coord_hwnd, AppCmd::ToggleTheme(next));
                }
                SidebarEvent::ToggleSide => {
                    let next = match self.config.dock_side {
                        DockSide::Left => DockSide::Right,
                        DockSide::Right => DockSide::Left,
                    };
                    push_cmd(self.coord_hwnd, AppCmd::ToggleSide(next));
                }
                SidebarEvent::ContextMenu => push_cmd(self.coord_hwnd, AppCmd::SidebarContextMenu),
            }
        }

        let now = Instant::now();
        let snap = self.snapshot_clone();
        let mut actions: Vec<(usize, GadgetAction)> = Vec::new();
        for (i, h) in self.hosts.iter_mut().enumerate() {
            if h.next_tick_at <= now {
                let act = h.gadget.on_tick(&snap);
                h.schedule_next_tick();
                if act != GadgetAction::None {
                    actions.push((i, act));
                }
            }
        }
        for (idx, act) in actions {
            self.apply_gadget_action(idx, act, &snap);
        }
        self.render_dirty_hosts();
    }

    pub fn apply_gadget_action(
        &mut self,
        idx: usize,
        act: GadgetAction,
        snap: &crate::services::ServiceSnapshot,
    ) {
        if idx >= self.hosts.len() {
            return;
        }
        match act {
            GadgetAction::None => {}
            GadgetAction::Redraw => {
                self.hosts[idx].dirty = true;
            }
            GadgetAction::RedrawAndSave => {
                self.hosts[idx].dirty = true;
                self.save_config();
            }
            GadgetAction::OpenFlyout => {
                let host = &self.hosts[idx];
                if host.gadget.has_flyout() {
                    self.flyout.open_for(host, &self.config, snap);
                }
            }
            GadgetAction::CloseFlyout => {
                self.flyout.close();
            }
            GadgetAction::OpenUrl(url) => {
                if is_safe_http_url(&url) {
                    unsafe {
                        let _ = ShellExecuteW(
                            None,
                            w!("open"),
                            &HSTRING::from(url.trim()),
                            None,
                            None,
                            SW_SHOWNORMAL,
                        );
                    }
                }
            }
            GadgetAction::CopyToClipboard(text) => {
                let _ = write_clipboard_text(self.coord_hwnd, &text);
                self.hosts[idx].dirty = true;
            }
            GadgetAction::TriggerWeatherFetch(city) => {
                self.hub.trigger_weather_fetch(&city, true);
            }
            GadgetAction::TriggerRssFetch(url) => {
                self.hub.trigger_rss_fetch(&url, true);
            }
            GadgetAction::SetVolume(pct) => {
                set_master_volume_percent(pct);
                if let Ok(mut s) = self.hub.snapshot.write() {
                    s.audio.volume_percent = pct;
                    s.audio.muted = false;
                }
                self.hosts[idx].dirty = true;
            }
            GadgetAction::ToggleMute => {
                toggle_master_mute();
                let fresh = crate::services::audio::sample_audio();
                if let Ok(mut s) = self.hub.snapshot.write() {
                    s.audio = fresh;
                }
                self.hosts[idx].dirty = true;
            }
            GadgetAction::MediaPlayPause => media_play_pause(),
            GadgetAction::MediaNext => media_next(),
            GadgetAction::MediaPrev => media_prev(),
            GadgetAction::ShowOptions => {
                let id = self.hosts[idx].cfg.instance_id.clone();
                push_cmd(self.coord_hwnd, AppCmd::ShowOptions(id));
            }
        }
    }

    pub fn add_gadget_instance(&mut self, gadget_id: &str) {
        let g = create_gadget(gadget_id, &HashMap::new());
        let (w, h) = g.default_size();
        let next_order = self
            .hosts
            .iter()
            .filter(|x| x.cfg.docked)
            .map(|x| x.cfg.dock_order + 1)
            .max()
            .unwrap_or(0);
        let unique_id = format!(
            "{}_{}",
            gadget_id,
            Instant::now().elapsed().as_nanos() ^ (self.hosts.len() as u128 * 97 + 13)
        );
        let can_dock = self.config.sidebar_visible && g.supports_dock();
        let (fx, fy) = if can_dock {
            (0, 0)
        } else {
            let offset = (self.hosts.len() as i32) * 28;
            (320 + offset % 280, 120 + offset % 200)
        };
        let inst = GadgetInstanceConfig {
            instance_id: unique_id,
            gadget_id: gadget_id.to_string(),
            docked: can_dock,
            dock_order: next_order,
            x: fx,
            y: fy,
            width: w,
            height: h,
            opacity: 100,
            z_order: ZOrderMode::Normal,
            settings: HashMap::new(),
        };
        let host = GadgetHost::create(inst);
        self.hosts.push(host);
        self.sync_service_needs();
        self.relayout_and_render_all();
        self.save_config();
    }

    fn process_cmd(&mut self, cmd: AppCmd) {
        match cmd {
            AppCmd::OpenGallery => {
                show_gallery_window(self.coord_hwnd, catalog(), &self.config);
            }
            AppCmd::BringAllFront => {
                if self.config.sidebar_visible {
                    bring_to_front_temporarily(self.sidebar.hwnd);
                }
                for h in &self.hosts {
                    if !h.hwnd.0.is_null() {
                        bring_to_front_temporarily(h.hwnd);
                    }
                }
            }
            AppCmd::ToggleTheme(t) => {
                self.config.theme = t;
                self.relayout_and_render_all();
                self.save_config();
                show_gallery_sync(&self.config);
            }
            AppCmd::ToggleSide(side) => {
                self.config.dock_side = side;
                self.relayout_and_render_all();
                self.save_config();
                show_gallery_sync(&self.config);
            }
            AppCmd::ToggleSidebarVisible => {
                self.config.sidebar_visible = !self.config.sidebar_visible;
                self.relayout_and_render_all();
                self.save_config();
            }
            AppCmd::ToggleSidebarTopmost => {
                self.config.sidebar_always_on_top = !self.config.sidebar_always_on_top;
                self.relayout_and_render_all();
                self.save_config();
                show_gallery_sync(&self.config);
            }
            AppCmd::ToggleAutoStart => {
                self.config.auto_start = !self.config.auto_start;
                set_autostart(self.config.auto_start);
                self.save_config();
                show_gallery_sync(&self.config);
            }
            AppCmd::SetAllDesktopLayer => {
                for h in &mut self.hosts {
                    if !h.cfg.docked {
                        h.cfg.z_order = ZOrderMode::DesktopLayer;
                        h.update_z_order(self.config.sidebar_always_on_top);
                    }
                }
                self.save_config();
            }
            AppCmd::AddGadget(id) => {
                self.add_gadget_instance(&id);
            }
            AppCmd::ShowOptions(inst_id) => {
                if let Some(h) = self.hosts.iter().find(|h| h.cfg.instance_id == inst_id) {
                    let schema = h.gadget.settings_schema();
                    if !schema.is_empty() {
                        show_options_dialog(
                            self.coord_hwnd,
                            inst_id,
                            h.gadget.name().to_string(),
                            schema,
                            self.config.theme == AppearanceTheme::Dark,
                        );
                    }
                }
            }
            AppCmd::ApplySavedOptions => {
                if let Some((inst_id, map)) = take_pending_options_save() {
                    if let Some(idx) = self.hosts.iter().position(|h| h.cfg.instance_id == inst_id) {
                        for (k, v) in &map {
                            self.hosts[idx].cfg.settings.insert(k.clone(), v.clone());
                        }
                        self.hosts[idx].gadget.apply_settings(&map);
                        self.hosts[idx].next_tick_at = Instant::now();
                        self.hosts[idx].dirty = true;
                        self.sync_service_needs();
                        self.render_dirty_hosts();
                        self.save_config();
                    }
                }
            }
            AppCmd::GadgetContextMenu(hwnd) => {
                let Some(idx) = self.hosts.iter().position(|h| h.hwnd == hwnd) else {
                    return;
                };
                let inst = self.hosts[idx].cfg.clone();
                let sup_dock = self.hosts[idx].gadget.supports_dock();
                let res = self.hosts[idx].gadget.resizable();
                let has_opt = !self.hosts[idx].gadget.settings_schema().is_empty();
                if let Some(sel) =
                    show_gadget_context_menu(self.coord_hwnd, &inst, sup_dock, res, has_opt)
                {
                    match sel {
                        cmd::ADD_GADGETS => push_cmd(self.coord_hwnd, AppCmd::OpenGallery),
                        cmd::OPTIONS => {
                            push_cmd(self.coord_hwnd, AppCmd::ShowOptions(inst.instance_id))
                        }
                        cmd::CLOSE_GADGET => {
                            if self.flyout.owner_instance_id.as_deref() == Some(&inst.instance_id) {
                                self.flyout.close();
                            }
                            self.hosts.remove(idx);
                            self.sync_service_needs();
                            self.relayout_and_render_all();
                            self.save_config();
                        }
                        cmd::DOCK_TOGGLE => {
                            let will_dock = !self.hosts[idx].cfg.docked;
                            self.hosts[idx].cfg.docked = will_dock;
                            if will_dock {
                                self.config.sidebar_visible = true;
                                self.hosts[idx].cfg.dock_order = self.hosts.len();
                            } else {
                                let offset = if self.config.dock_side == DockSide::Right {
                                    -200
                                } else {
                                    200
                                };
                                self.hosts[idx].screen_x += offset;
                                self.hosts[idx].cfg.x = self.hosts[idx].screen_x;
                            }
                            self.relayout_and_render_all();
                            self.save_config();
                        }
                        cmd::MOVE_UP => {
                            self.move_docked_order(idx, -1);
                        }
                        cmd::MOVE_DOWN => {
                            self.move_docked_order(idx, 1);
                        }
                        cmd::SIZE_NORMAL => {
                            let (dw, dh) = self.hosts[idx].gadget.default_size();
                            self.hosts[idx].cfg.width = dw;
                            self.hosts[idx].cfg.height = dh;
                            self.relayout_and_render_all();
                            self.save_config();
                        }
                        cmd::SIZE_LARGE => {
                            if let Some((ew, eh)) = self.hosts[idx].gadget.expanded_size() {
                                self.hosts[idx].cfg.width = ew;
                                self.hosts[idx].cfg.height = eh;
                                self.relayout_and_render_all();
                                self.save_config();
                            }
                        }
                        cmd::LAYER_TOPMOST => {
                            self.hosts[idx].cfg.z_order = ZOrderMode::AlwaysOnTop;
                            self.hosts[idx].update_z_order(self.config.sidebar_always_on_top);
                            self.save_config();
                        }
                        cmd::LAYER_NORMAL => {
                            self.hosts[idx].cfg.z_order = ZOrderMode::Normal;
                            self.hosts[idx].update_z_order(self.config.sidebar_always_on_top);
                            self.save_config();
                        }
                        cmd::LAYER_DESKTOP => {
                            self.hosts[idx].cfg.z_order = ZOrderMode::DesktopLayer;
                            self.hosts[idx].update_z_order(self.config.sidebar_always_on_top);
                            self.save_config();
                        }
                        cmd::OPACITY_20..=cmd::OPACITY_100 => {
                            let pct = match sel {
                                cmd::OPACITY_20 => 20,
                                cmd::OPACITY_40 => 40,
                                cmd::OPACITY_60 => 60,
                                cmd::OPACITY_80 => 80,
                                _ => 100,
                            };
                            self.hosts[idx].cfg.opacity = pct;
                            self.hosts[idx].dirty = true;
                            self.render_dirty_hosts();
                            self.save_config();
                        }
                        _ => {}
                    }
                }
            }
            AppCmd::SidebarContextMenu => {
                if let Some(sel) = show_sidebar_context_menu(self.coord_hwnd, &self.config) {
                    match sel {
                        cmd::ADD_GADGETS => push_cmd(self.coord_hwnd, AppCmd::OpenGallery),
                        cmd::SIDE_LEFT => push_cmd(self.coord_hwnd, AppCmd::ToggleSide(DockSide::Left)),
                        cmd::SIDE_RIGHT => push_cmd(self.coord_hwnd, AppCmd::ToggleSide(DockSide::Right)),
                        cmd::THEME_DARK => {
                            push_cmd(self.coord_hwnd, AppCmd::ToggleTheme(AppearanceTheme::Dark))
                        }
                        cmd::THEME_LIGHT => {
                            push_cmd(self.coord_hwnd, AppCmd::ToggleTheme(AppearanceTheme::Light))
                        }
                        cmd::SIDEBAR_TOPMOST => {
                            push_cmd(self.coord_hwnd, AppCmd::ToggleSidebarTopmost)
                        }
                        cmd::AUTOSTART => push_cmd(self.coord_hwnd, AppCmd::ToggleAutoStart),
                        cmd::SHOW_SIDEBAR => push_cmd(self.coord_hwnd, AppCmd::ToggleSidebarVisible),
                        cmd::EXIT => push_cmd(self.coord_hwnd, AppCmd::ExitApp),
                        _ => {}
                    }
                }
            }
            AppCmd::ExitApp => unsafe {
                PostQuitMessage(0);
            },
        }
    }

    fn move_docked_order(&mut self, host_idx: usize, delta: isize) {
        let mut docked: Vec<usize> = self
            .hosts
            .iter()
            .enumerate()
            .filter(|(_, h)| h.cfg.docked)
            .map(|(i, _)| i)
            .collect();
        docked.sort_by_key(|&i| self.hosts[i].cfg.dock_order);
        let Some(pos) = docked.iter().position(|&i| i == host_idx) else {
            return;
        };
        let target = (pos as isize + delta).clamp(0, (docked.len() as isize) - 1) as usize;
        if target != pos {
            docked.swap(pos, target);
            for (o, &i) in docked.iter().enumerate() {
                self.hosts[i].cfg.dock_order = o;
            }
            self.relayout_and_render_all();
            self.save_config();
        }
    }
}

fn show_gallery_sync(config: &AppConfig) {
    sync_gallery_if_open(config);
}

pub fn on_sidebar_mouse_move(px_x: i32, px_y: i32) {
    with_app(|st| {
        st.sidebar.set_hover_px(px_x, px_y);
        st.sidebar.render(&st.config, st.total_pages);
    });
}

pub fn on_sidebar_mouse_leave() {
    with_app(|st| {
        st.sidebar.clear_hover();
        st.sidebar.render(&st.config, st.total_pages);
    });
}

pub fn on_sidebar_mouse_down(px_x: i32, px_y: i32) {
    with_app(|st| {
        if let Some(ev) = st.sidebar.hit_test_px(px_x, px_y) {
            match ev {
                SidebarEvent::OpenGallery => push_cmd(st.coord_hwnd, AppCmd::OpenGallery),
                SidebarEvent::PrevPage => {
                    if st.total_pages > 1 {
                        st.config.sidebar_page = if st.config.sidebar_page == 0 {
                            st.total_pages - 1
                        } else {
                            st.config.sidebar_page - 1
                        };
                        st.relayout_and_render_all();
                        st.save_config();
                    }
                }
                SidebarEvent::NextPage => {
                    if st.total_pages > 1 {
                        st.config.sidebar_page = (st.config.sidebar_page + 1) % st.total_pages;
                        st.relayout_and_render_all();
                        st.save_config();
                    }
                }
                SidebarEvent::ToggleTheme => {
                    let next = if st.config.theme == AppearanceTheme::Dark {
                        AppearanceTheme::Light
                    } else {
                        AppearanceTheme::Dark
                    };
                    push_cmd(st.coord_hwnd, AppCmd::ToggleTheme(next));
                }
                SidebarEvent::ToggleSide => {
                    let next = if st.config.dock_side == DockSide::Right {
                        DockSide::Left
                    } else {
                        DockSide::Right
                    };
                    push_cmd(st.coord_hwnd, AppCmd::ToggleSide(next));
                }
                _ => {}
            }
        }
    });
}

pub fn on_gadget_mouse_move(hwnd: HWND, px_x: i32, px_y: i32) {
    with_app(|st| {
        let Some(idx) = st.hosts.iter().position(|h| h.hwnd == hwnd) else {
            return;
        };
        if st.hosts[idx].dragging {
            let mut cur = POINT::default();
            unsafe {
                let _ = GetCursorPos(&mut cur);
            }
            let dx = cur.x - st.hosts[idx].drag_origin_cursor.x;
            let dy = cur.y - st.hosts[idx].drag_origin_cursor.y;
            st.hosts[idx].drag_moved_dist = dx.abs().max(dy.abs());
            if st.hosts[idx].drag_moved_dist > 5 {
                let nx = st.hosts[idx].drag_origin_win.x + dx;
                let ny = st.hosts[idx].drag_origin_win.y + dy;
                st.hosts[idx].screen_x = nx;
                st.hosts[idx].screen_y = ny;
                st.hosts[idx].cfg.x = nx;
                st.hosts[idx].cfg.y = ny;
                if st.hosts[idx].cfg.docked && dx.abs() > 36 {
                    st.hosts[idx].cfg.docked = false;
                }
                st.hosts[idx].surface.commit_to_window(
                    st.hosts[idx].hwnd,
                    nx,
                    ny,
                    st.hosts[idx].cfg.opacity,
                );
            }
            return;
        }

        let mut redraw = false;
        for (i, h) in st.hosts.iter_mut().enumerate() {
            if i == idx && !h.hovered {
                h.hovered = true;
                redraw = true;
            }
        }
        let x = scale_px_to_dip(px_x, st.hosts[idx].dpi);
        let y = scale_px_to_dip(px_y, st.hosts[idx].dpi);
        let w = st.hosts[idx].cfg.width;
        let h_dip = st.hosts[idx].cfg.height;
        if st.hosts[idx].gadget.on_mouse_move(MousePoint { x, y }, w, h_dip) || redraw {
            st.hosts[idx].dirty = true;
            st.render_dirty_hosts();
        }
    });
}

pub fn on_gadget_mouse_leave(hwnd: HWND) {
    with_app(|st| {
        if let Some(h) = st.hosts.iter_mut().find(|h| h.hwnd == hwnd) {
            if h.hovered && !h.dragging {
                h.hovered = false;
                h.dirty = true;
            }
        }
        st.render_dirty_hosts();
    });
}

pub fn on_gadget_mouse_down(hwnd: HWND, btn: MouseBtn, px_x: i32, px_y: i32) {
    with_app(|st| {
        let Some(idx) = st.hosts.iter().position(|h| h.hwnd == hwnd) else {
            return;
        };
        if btn == MouseBtn::Right {
            push_cmd(st.coord_hwnd, AppCmd::GadgetContextMenu(hwnd));
            return;
        }

        for (i, h) in st.hosts.iter_mut().enumerate() {
            let new_f = i == idx;
            if h.focused != new_f {
                h.focused = new_f;
                h.dirty = true;
            }
        }
        st.focused_hwnd = Some(hwnd);

        let x = scale_px_to_dip(px_x, st.hosts[idx].dpi);
        let y = scale_px_to_dip(px_y, st.hosts[idx].dpi);
        st.hosts[idx].hovered = true;

        if let Some(hit) = st.hosts[idx].chrome_hit(x, y) {
            let inst_id = st.hosts[idx].cfg.instance_id.clone();
            match hit {
                ChromeHit::Close => {
                    if st.flyout.owner_instance_id.as_deref() == Some(&inst_id) {
                        st.flyout.close();
                    }
                    st.hosts.remove(idx);
                    st.sync_service_needs();
                    st.relayout_and_render_all();
                    st.save_config();
                    return;
                }
                ChromeHit::Options => {
                    push_cmd(st.coord_hwnd, AppCmd::ShowOptions(inst_id));
                    return;
                }
                ChromeHit::DockToggle => {
                    let will_dock = !st.hosts[idx].cfg.docked;
                    st.hosts[idx].cfg.docked = will_dock;
                    if will_dock {
                        st.config.sidebar_visible = true;
                        st.hosts[idx].cfg.dock_order = st.hosts.len();
                    } else {
                        let offset = if st.config.dock_side == DockSide::Right {
                            -200
                        } else {
                            200
                        };
                        st.hosts[idx].screen_x += offset;
                        st.hosts[idx].cfg.x = st.hosts[idx].screen_x;
                    }
                    st.relayout_and_render_all();
                    st.save_config();
                    return;
                }
                ChromeHit::Drag => {
                    start_drag(&mut st.hosts[idx]);
                    st.active_drag_hwnd = Some(hwnd);
                    return;
                }
            }
        }

        let w = st.hosts[idx].cfg.width;
        let h_dip = st.hosts[idx].cfg.height;
        let snap = st.snapshot_clone();
        let act = st.hosts[idx]
            .gadget
            .on_mouse_down(MousePoint { x, y }, btn, w, h_dip, &snap);
        if act != GadgetAction::None {
            st.apply_gadget_action(idx, act, &snap);
            st.render_dirty_hosts();
        } else {
            // Allow dragging by empty top header area (y < 24)
            if y < 24.0 {
                start_drag(&mut st.hosts[idx]);
                st.active_drag_hwnd = Some(hwnd);
            } else {
                st.render_dirty_hosts();
            }
        }
    });
}

fn start_drag(host: &mut GadgetHost) {
    let mut cur = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut cur);
    }
    host.dragging = true;
    host.drag_origin_cursor = cur;
    host.drag_origin_win = POINT {
        x: host.screen_x,
        y: host.screen_y,
    };
    host.drag_moved_dist = 0;
}

pub fn on_gadget_mouse_up(hwnd: HWND) {
    with_app(|st| {
        st.active_drag_hwnd = None;
        let Some(idx) = st.hosts.iter().position(|h| h.hwnd == hwnd) else {
            return;
        };
        if !st.hosts[idx].dragging {
            return;
        }
        st.hosts[idx].dragging = false;
        let moved = st.hosts[idx].drag_moved_dist > 5;
        if moved {
            let mut cur = POINT::default();
            unsafe {
                let _ = GetCursorPos(&mut cur);
            }
            if st.config.sidebar_visible
                && st.sidebar.contains_screen_pt(cur)
                && st.hosts[idx].gadget.supports_dock()
            {
                st.hosts[idx].cfg.docked = true;
                // Place cleanly at dropped Y order relative to other docked gadgets
                let drop_y = cur.y;
                let mut order = 0usize;
                for (i, other) in st.hosts.iter().enumerate() {
                    if i != idx && other.cfg.docked && other.screen_y < drop_y {
                        order += 1;
                    }
                }
                st.hosts[idx].cfg.dock_order = order;
                for (i, other) in st.hosts.iter_mut().enumerate() {
                    if i != idx && other.cfg.docked && other.cfg.dock_order >= order {
                        other.cfg.dock_order += 1;
                    }
                }
            }
            st.relayout_and_render_all();
            st.save_config();
        }
    });
}

pub fn on_gadget_mouse_wheel(hwnd: HWND, delta: i32, screen_pt: POINT) {
    with_app(|st| {
        let Some(idx) = st.hosts.iter().position(|h| h.hwnd == hwnd) else {
            return;
        };
        let x = scale_px_to_dip(screen_pt.x - st.hosts[idx].screen_x, st.hosts[idx].dpi);
        let y = scale_px_to_dip(screen_pt.y - st.hosts[idx].screen_y, st.hosts[idx].dpi);
        let w = st.hosts[idx].cfg.width;
        let h_dip = st.hosts[idx].cfg.height;
        if st.hosts[idx]
            .gadget
            .on_mouse_wheel(delta, MousePoint { x, y }, w, h_dip)
        {
            st.hosts[idx].dirty = true;
            if st.hosts[idx].gadget.id() == "audio_volume" {
                let fresh = crate::services::audio::sample_audio();
                if let Ok(mut s) = st.hub.snapshot.write() {
                    s.audio = fresh;
                }
            }
            st.render_dirty_hosts();
        }
    });
}

pub fn on_gadget_char(hwnd: HWND, ch: char) {
    with_app(|st| {
        let Some(idx) = st.hosts.iter().position(|h| h.hwnd == hwnd) else {
            return;
        };
        let act = st.hosts[idx].gadget.on_char(ch);
        if act != GadgetAction::None {
            let snap = st.snapshot_clone();
            st.apply_gadget_action(idx, act, &snap);
            st.render_dirty_hosts();
        }
    });
}

pub fn on_gadget_key_down(hwnd: HWND, vk: u32) {
    with_app(|st| {
        let Some(idx) = st.hosts.iter().position(|h| h.hwnd == hwnd) else {
            return;
        };
        let act = st.hosts[idx].gadget.on_key_down(vk);
        if act != GadgetAction::None {
            let snap = st.snapshot_clone();
            st.apply_gadget_action(idx, act, &snap);
            st.render_dirty_hosts();
        }
    });
}

pub fn on_flyout_deactivate() {
    with_app(|st| {
        st.flyout.close();
    });
}

pub fn on_flyout_click(px_x: i32, px_y: i32) {
    with_app(|st| {
        let Some(owner_id) = st.flyout.owner_instance_id.clone() else {
            return;
        };
        let Some(idx) = st.hosts.iter().position(|h| h.cfg.instance_id == owner_id) else {
            return;
        };
        let x = scale_px_to_dip(px_x, st.flyout.dpi);
        let y = scale_px_to_dip(px_y, st.flyout.dpi);
        let fw = st.flyout.width_dip;
        let fh = st.flyout.height_dip;
        let snap = st.snapshot_clone();
        let act = st.hosts[idx]
            .gadget
            .on_flyout_click(MousePoint { x, y }, fw, fh, &snap);
        if act != GadgetAction::None {
            st.apply_gadget_action(idx, act, &snap);
            st.render_dirty_hosts();
        }
    });
}

pub fn on_dpi_or_display_changed() {
    with_app(|st| {
        st.relayout_and_render_all();
    });
}

unsafe extern "system" fn coord_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TIMER if wparam.0 == TIMER_TICK_ID => {
            with_app(|st| st.handle_tick());
            LRESULT(0)
        }
        WM_APP_SERVICE_TICK => {
            with_app(|st| st.handle_tick());
            LRESULT(0)
        }
        WM_CLIPBOARDUPDATE => {
            if let Some(txt) = read_clipboard_text(hwnd) {
                with_app(|st| {
                    st.hub.push_clipboard_entry(txt);
                });
            }
            LRESULT(0)
        }
        WM_DISPLAYCHANGE => {
            with_app(|st| st.relayout_and_render_all());
            LRESULT(0)
        }
        WM_TRAY_CALLBACK => {
            let mouse_msg = (lparam.0 & 0xFFFF) as u32;
            match mouse_msg {
                WM_RBUTTONUP => {
                    with_app(|st| {
                        if let Some(ref tray) = st.tray {
                            tray.show_menu(&st.config);
                        }
                    });
                }
                WM_LBUTTONDBLCLK => {
                    push_cmd(hwnd, AppCmd::OpenGallery);
                }
                WM_LBUTTONDOWN => {
                    push_cmd(hwnd, AppCmd::BringAllFront);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = wparam.0 & 0xFFFF;
            match id {
                ID_TRAY_SHOW_SIDEBAR => push_cmd(hwnd, AppCmd::ToggleSidebarVisible),
                ID_TRAY_DOCK_LEFT => push_cmd(hwnd, AppCmd::ToggleSide(DockSide::Left)),
                ID_TRAY_DOCK_RIGHT => push_cmd(hwnd, AppCmd::ToggleSide(DockSide::Right)),
                ID_TRAY_GALLERY => push_cmd(hwnd, AppCmd::OpenGallery),
                ID_TRAY_THEME_DARK => {
                    push_cmd(hwnd, AppCmd::ToggleTheme(AppearanceTheme::Dark))
                }
                ID_TRAY_THEME_LIGHT => {
                    push_cmd(hwnd, AppCmd::ToggleTheme(AppearanceTheme::Light))
                }
                ID_TRAY_TOPMOST => push_cmd(hwnd, AppCmd::ToggleSidebarTopmost),
                ID_TRAY_DESKTOP_LAYER_ALL => push_cmd(hwnd, AppCmd::SetAllDesktopLayer),
                ID_TRAY_AUTOSTART => push_cmd(hwnd, AppCmd::ToggleAutoStart),
                ID_TRAY_BRING_FRONT => push_cmd(hwnd, AppCmd::BringAllFront),
                ID_TRAY_EXIT => push_cmd(hwnd, AppCmd::ExitApp),
                _ => {}
            }
            LRESULT(0)
        }
        WM_APP_GALLERY_ADD => {
            if let Some(id) = take_pending_gallery_add() {
                push_cmd(hwnd, AppCmd::AddGadget(id));
            }
            LRESULT(0)
        }
        WM_APP_GALLERY_TOGGLE_THEME => {
            with_app(|st| {
                let next = if st.config.theme == AppearanceTheme::Dark {
                    AppearanceTheme::Light
                } else {
                    AppearanceTheme::Dark
                };
                push_cmd(hwnd, AppCmd::ToggleTheme(next));
            });
            LRESULT(0)
        }
        WM_APP_GALLERY_TOGGLE_SIDE => {
            with_app(|st| {
                let next = if st.config.dock_side == DockSide::Right {
                    DockSide::Left
                } else {
                    DockSide::Right
                };
                push_cmd(hwnd, AppCmd::ToggleSide(next));
            });
            LRESULT(0)
        }
        WM_APP_GALLERY_TOGGLE_AUTOSTART => {
            push_cmd(hwnd, AppCmd::ToggleAutoStart);
            LRESULT(0)
        }
        WM_APP_GALLERY_TOGGLE_TOPMOST => {
            push_cmd(hwnd, AppCmd::ToggleSidebarTopmost);
            LRESULT(0)
        }
        WM_APP_OPTIONS_APPLIED => {
            push_cmd(hwnd, AppCmd::ApplySavedOptions);
            LRESULT(0)
        }
        WM_APP_RUN_PENDING => {
            loop {
                let next = CMD_QUEUE.with(|q| q.borrow_mut().pop_front());
                let Some(c) = next else {
                    break;
                };
                with_app(|st| st.process_cmd(c));
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// Offline screenshot/render self-test for all 20 gadgets + Sidebar (Dark & Light Aero themes)
pub fn verify_render_all(out_dir: &Path) -> Result<usize, String> {
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;

    let mut snap = crate::services::ServiceSnapshot::default();
    let mut cpu = crate::services::system_info::CpuSampler::default();
    let _ = cpu.sample();
    std::thread::sleep(Duration::from_millis(120));
    let cpu_pct = cpu.sample();
    crate::services::system_info::sample_memory_and_uptime(&mut snap.sys, cpu_pct);
    snap.disks = crate::services::system_info::sample_disks();
    snap.battery = crate::services::system_info::sample_battery();
    let mut net = crate::services::network::NetworkSampler::default();
    net.sample(&mut snap.net);
    std::thread::sleep(Duration::from_millis(120));
    net.sample(&mut snap.net);
    snap.wifi = crate::services::network::sample_wifi();
    snap.audio = crate::services::audio::sample_audio();
    snap.media = crate::services::media::sample_media();

    let mut count = 0usize;
    let mut cfg = AppConfig::default();

    for theme in [AppearanceTheme::Dark, AppearanceTheme::Light] {
        let prefix = if theme == AppearanceTheme::Dark {
            "dark"
        } else {
            "light"
        };
        cfg.theme = theme;
        let mut sb_surface = LayeredSurface::new(164, 720, 96);
        SidebarWindow::render_offline(&mut sb_surface, &cfg, 2);
        let sb_path = out_dir.join(format!("{}_sidebar.png", prefix));
        sb_surface.save_png(&sb_path)?;
        count += 1;

        for id in ALL_GADGET_IDS {
            let p = out_dir.join(format!("{}_{}.png", prefix, id));
            GadgetHost::render_offline(id, theme, &snap, 96, &p)?;
            count += 1;
        }
    }

    // Also render Weather flyout sample
    let wx = create_gadget("weather", &HashMap::new());
    let (fw, fh) = wx.flyout_size();
    let mut fly_surf = LayeredSurface::new(fw as u32, fh as u32, 96);
    {
        let mut c = crate::gadgets::canvas::Canvas::begin(
            &mut fly_surf,
            AppearanceTheme::Dark,
            fw,
            fh,
        );
        wx.render_flyout(&mut c, &snap, fw, fh);
        c.end();
    }
    fly_surf.save_png(&out_dir.join("dark_weather_flyout.png"))?;
    count += 1;

    Ok(count)
}
