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

use crate::config::{AppConfig, GadgetInstanceConfig, ZOrderMode};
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
use crate::theme::AppearanceTheme;
use crate::win32::autostart::set_autostart;
use crate::win32::context_menu::{cmd, show_gadget_context_menu};
use crate::win32::desktop_layer::bring_to_front_temporarily;
use crate::win32::dialogs::{
    show_gallery_window, show_options_dialog, sync_gallery_if_open, take_pending_gallery_add,
    take_pending_options_save, WM_APP_GALLERY_ADD, WM_APP_GALLERY_TOGGLE_AUTOSTART,
    WM_APP_GALLERY_TOGGLE_THEME, WM_APP_OPTIONS_APPLIED,
};
use crate::win32::dpi::{get_monitor_or_primary, scale_dip_to_px, scale_px_to_dip};
use crate::win32::layered_window::LayeredSurface;
use crate::win32::tray::{
    TrayIcon, ID_TRAY_AUTOSTART, ID_TRAY_BRING_FRONT, ID_TRAY_DESKTOP_LAYER_ALL, ID_TRAY_EXIT,
    ID_TRAY_GALLERY, ID_TRAY_THEME_DARK, ID_TRAY_THEME_LIGHT, ID_TRAY_TOPMOST_ALL,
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
    ToggleAutoStart,
    SetAllLayer(ZOrderMode),
    AddGadget(String),
    ShowOptions(String),
    ApplySavedOptions,
    GadgetContextMenu(HWND),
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
    pub hosts: Vec<GadgetHost>,
    pub flyout: FlyoutHost,
    pub tray: Option<TrayIcon>,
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
        let tray = TrayIcon::new(coord_hwnd);

        let mut hosts = Vec::with_capacity(config.instances.len());
        for inst in config.instances.iter().cloned() {
            hosts.push(GadgetHost::create(inst));
        }
        let flyout = FlyoutHost::new();

        let mut st = AppState {
            coord_hwnd,
            config,
            hub,
            hosts,
            flyout,
            tray,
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
        for h in &mut self.hosts {
            h.clamp_screen_pos();
            h.set_visible(true, false);
            h.dirty = true;
        }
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
        snap: &ServiceSnapshot,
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
            GadgetAction::TriggerFxFetch => {
                self.hub.trigger_fx_fetch(true);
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

    fn find_open_desktop_slot(&self, w_dip: f32, h_dip: f32) -> (i32, i32) {
        let mon = get_monitor_or_primary(self.config.monitor_index);
        let gw = scale_dip_to_px(w_dip, 96);
        let gh = scale_dip_to_px(h_dip, 96);
        // Cascade columns moving leftward from right work edge cleanly
        for col in 0..4 {
            let cand_x = mon.work_rect.right - 22 - gw - col * 240;
            let mut cand_y = mon.work_rect.top + 24;
            while cand_y + gh <= mon.work_rect.bottom - 16 {
                let overlaps = self.hosts.iter().any(|h| {
                    let ow = scale_dip_to_px(h.cfg.width, h.dpi);
                    let oh = scale_dip_to_px(h.cfg.height, h.dpi);
                    cand_x < h.screen_x + ow
                        && cand_x + gw > h.screen_x
                        && cand_y < h.screen_y + oh
                        && cand_y + gh > h.screen_y
                });
                if !overlaps {
                    return (cand_x, cand_y);
                }
                cand_y += 46;
            }
        }
        (mon.work_rect.left + 80 + (self.hosts.len() as i32 * 24) % 300, mon.work_rect.top + 80)
    }

    pub fn add_gadget_instance(&mut self, gadget_id: &str) {
        let g = create_gadget(gadget_id, &HashMap::new());
        let (w, h) = g.default_size();
        let (fx, fy) = self.find_open_desktop_slot(w, h);
        let unique_id = format!(
            "{}_{}",
            gadget_id,
            Instant::now().elapsed().as_nanos() ^ (self.hosts.len() as u128 * 97 + 13)
        );
        let inst = GadgetInstanceConfig {
            instance_id: unique_id,
            gadget_id: gadget_id.to_string(),
            docked: false,
            dock_order: self.hosts.len(),
            x: fx,
            y: fy,
            width: w,
            height: h,
            opacity: 100,
            z_order: ZOrderMode::DesktopLayer,
            settings: HashMap::new(),
        };
        let host = GadgetHost::create(inst);
        self.hosts.push(host);
        self.sync_service_needs();
        self.relayout_and_render_all();
        self.save_config();
        sync_gallery_if_open(&self.config);
    }

    fn toggle_gadget_size(&mut self, idx: usize) {
        if idx >= self.hosts.len() {
            return;
        }
        let (dw, dh) = self.hosts[idx].gadget.default_size();
        let Some((aw, ah)) = self.hosts[idx].gadget.expanded_size() else {
            return;
        };
        let currently_default = (self.hosts[idx].cfg.width - dw).abs() < 4.0;
        let (nw, nh) = if currently_default { (aw, ah) } else { (dw, dh) };
        self.hosts[idx].cfg.width = nw;
        self.hosts[idx].cfg.height = nh;
        self.hosts[idx].clamp_screen_pos();
        self.hosts[idx].dirty = true;
        self.render_dirty_hosts();
        self.save_config();
    }

    fn process_cmd(&mut self, cmd: AppCmd) {
        match cmd {
            AppCmd::OpenGallery => {
                show_gallery_window(self.coord_hwnd, catalog(), &self.config);
            }
            AppCmd::BringAllFront => {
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
                sync_gallery_if_open(&self.config);
            }
            AppCmd::ToggleAutoStart => {
                self.config.auto_start = !self.config.auto_start;
                set_autostart(self.config.auto_start);
                self.save_config();
                sync_gallery_if_open(&self.config);
            }
            AppCmd::SetAllLayer(mode) => {
                for h in &mut self.hosts {
                    h.cfg.z_order = mode;
                    h.update_z_order(false);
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
                let res = self.hosts[idx].gadget.resizable();
                let has_opt = !self.hosts[idx].gadget.settings_schema().is_empty();
                if let Some(sel) = show_gadget_context_menu(self.coord_hwnd, &inst, res, has_opt) {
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
                            self.save_config();
                            sync_gallery_if_open(&self.config);
                        }
                        cmd::SIZE_TOGGLE => {
                            self.toggle_gadget_size(idx);
                        }
                        cmd::LAYER_TOPMOST => {
                            self.hosts[idx].cfg.z_order = ZOrderMode::AlwaysOnTop;
                            self.hosts[idx].update_z_order(false);
                            self.save_config();
                        }
                        cmd::LAYER_NORMAL => {
                            self.hosts[idx].cfg.z_order = ZOrderMode::Normal;
                            self.hosts[idx].update_z_order(false);
                            self.save_config();
                        }
                        cmd::LAYER_DESKTOP => {
                            self.hosts[idx].cfg.z_order = ZOrderMode::DesktopLayer;
                            self.hosts[idx].update_z_order(false);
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
            AppCmd::ExitApp => unsafe {
                PostQuitMessage(0);
            },
        }
    }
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
                st.hosts[idx].surface.commit_to_window(
                    st.hosts[idx].hwnd,
                    nx,
                    ny,
                    st.hosts[idx].cfg.opacity,
                );
            }
            return;
        }

        let x = scale_px_to_dip(px_x, st.hosts[idx].dpi);
        let y = scale_px_to_dip(px_y, st.hosts[idx].dpi);
        let mut redraw = false;
        if !st.hosts[idx].hovered {
            st.hosts[idx].hovered = true;
            redraw = true;
        }
        let next_btn = st.hosts[idx].chrome_hit(x, y);
        if next_btn != st.hosts[idx].hover_btn {
            st.hosts[idx].hover_btn = next_btn;
            redraw = true;
        }
        let w = st.hosts[idx].cfg.width;
        let h_dip = st.hosts[idx].cfg.height;
        if x <= w && st.hosts[idx].gadget.on_mouse_move(MousePoint { x, y }, w, h_dip) {
            redraw = true;
        }
        if redraw {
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
                h.hover_btn = None;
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
                    st.save_config();
                    sync_gallery_if_open(&st.config);
                    return;
                }
                ChromeHit::SizeToggle => {
                    st.toggle_gadget_size(idx);
                    return;
                }
                ChromeHit::Options => {
                    push_cmd(st.coord_hwnd, AppCmd::ShowOptions(inst_id));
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
        if x > w {
            return;
        }
        let snap = st.snapshot_clone();
        let act = st.hosts[idx]
            .gadget
            .on_mouse_down(MousePoint { x, y }, btn, w, h_dip, &snap);
        if act != GadgetAction::None {
            st.apply_gadget_action(idx, act, &snap);
            st.render_dirty_hosts();
        } else {
            // Allow dragging gadget anywhere from non-button areas just like Win7 Desktop Gadgets
            start_drag(&mut st.hosts[idx]);
            st.active_drag_hwnd = Some(hwnd);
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
        if st.hosts[idx].drag_moved_dist > 5 {
            st.hosts[idx].clamp_screen_pos();
            st.hosts[idx].dirty = true;
            st.render_dirty_hosts();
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
                ID_TRAY_GALLERY => push_cmd(hwnd, AppCmd::OpenGallery),
                ID_TRAY_THEME_DARK => push_cmd(hwnd, AppCmd::ToggleTheme(AppearanceTheme::Dark)),
                ID_TRAY_THEME_LIGHT => push_cmd(hwnd, AppCmd::ToggleTheme(AppearanceTheme::Light)),
                ID_TRAY_TOPMOST_ALL => push_cmd(hwnd, AppCmd::SetAllLayer(ZOrderMode::AlwaysOnTop)),
                ID_TRAY_DESKTOP_LAYER_ALL => {
                    push_cmd(hwnd, AppCmd::SetAllLayer(ZOrderMode::DesktopLayer))
                }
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
        WM_APP_GALLERY_TOGGLE_AUTOSTART => {
            push_cmd(hwnd, AppCmd::ToggleAutoStart);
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

/// Offline visual verification exporter covering all 23 gadgets + Win7 Gallery-style flyouts
pub fn verify_render_all(out_dir: &Path) -> Result<usize, String> {
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;

    let mut snap = ServiceSnapshot::default();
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
    snap.rss_by_url.insert(
        crate::services::rss::preset_feeds()[0].0.to_string(),
        crate::services::default_offline_rss_seed(),
    );
    snap.weather_by_city.insert(
        "seattle".to_string(),
        crate::services::weather::WeatherReport::default(),
    );

    let mut count = 0usize;
    for theme in [AppearanceTheme::Dark, AppearanceTheme::Light] {
        let prefix = if theme == AppearanceTheme::Dark {
            "dark"
        } else {
            "light"
        };
        for id in ALL_GADGET_IDS {
            let p = out_dir.join(format!("{}_{}.png", prefix, id));
            GadgetHost::render_offline(id, theme, &snap, 96, &p)?;
            count += 1;
        }
    }

    // Weather flyout render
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
