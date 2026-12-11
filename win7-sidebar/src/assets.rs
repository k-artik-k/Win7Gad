use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

use image::GenericImageView;

#[derive(Clone)]
pub struct DecodedBitmap {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

pub struct AssetStore {
    embedded: HashMap<&'static str, DecodedBitmap>,
    dynamic: RwLock<HashMap<String, DecodedBitmap>>,
}

static STORE: OnceLock<AssetStore> = OnceLock::new();

pub fn raw_tray_ico_bytes() -> &'static [u8] {
    include_bytes!("../assets/icons/sidebar_tray.ico")
}

pub fn assets() -> &'static AssetStore {
    STORE.get_or_init(|| {
        let mut map = HashMap::new();
        let pairs: &[(&'static str, &'static [u8])] = &[
            // App & Gallery Icons
            ("app_icon", include_bytes!("../assets/icons/app_icon.png")),
            ("icon_15", include_bytes!("../assets/icons/icon_15.png")),
            ("icon_clock", include_bytes!("../assets/gadgets/clock/icon.png")),
            ("icon_calendar", include_bytes!("../assets/gadgets/calendar/icon.png")),
            ("icon_cpu", include_bytes!("../assets/gadgets/cpu/icon.png")),
            ("icon_weather", include_bytes!("../assets/gadgets/weather/icon.png")),
            ("icon_currency", include_bytes!("../assets/gadgets/currency/icon.png")),
            ("icon_rss", include_bytes!("../assets/gadgets/rss/icon.png")),
            ("icon_puzzle", include_bytes!("../assets/gadgets/puzzle/icon.png")),
            ("icon_slideshow", include_bytes!("../assets/gadgets/slideshow/icon.png")),
            ("icon_mediacenter", include_bytes!("../assets/gadgets/mediacenter/logo.png")),

            // Extracted Win7 sidebar.exe Hover Chrome & Gallery Sprites
            ("chrome_close", include_bytes!("../assets/chrome/rcdata_4000.png")),
            ("chrome_options", include_bytes!("../assets/chrome/rcdata_4001.png")),
            ("chrome_drag", include_bytes!("../assets/chrome/rcdata_4002.png")),
            ("chrome_size_small", include_bytes!("../assets/chrome/rcdata_4003.png")),
            ("chrome_size_large", include_bytes!("../assets/chrome/rcdata_4004.png")),
            ("chrome_nav_arrow", include_bytes!("../assets/chrome/rcdata_4030.png")),
            ("gal_arrow_left", include_bytes!("../assets/chrome/rcdata_20012.png")),
            ("gal_arrow_right", include_bytes!("../assets/chrome/rcdata_20015.png")),
            ("gal_details_btn", include_bytes!("../assets/chrome/rcdata_20018.png")),
            ("gal_toolbar_bg", include_bytes!("../assets/chrome/rcdata_20045.png")),
            ("chrome_search", include_bytes!("../assets/chrome/rcdata_5004.png")),

            // Clock 8 authentic Win7 dials + hands
            ("clock_modern", include_bytes!("../assets/gadgets/clock/modern.png")),
            ("clock_modern_h", include_bytes!("../assets/gadgets/clock/modern_h.png")),
            ("clock_modern_m", include_bytes!("../assets/gadgets/clock/modern_m.png")),
            ("clock_modern_s", include_bytes!("../assets/gadgets/clock/modern_s.png")),
            ("clock_modern_dot", include_bytes!("../assets/gadgets/clock/modern_dot.png")),
            ("clock_trad", include_bytes!("../assets/gadgets/clock/trad.png")),
            ("clock_trad_h", include_bytes!("../assets/gadgets/clock/trad_h.png")),
            ("clock_trad_m", include_bytes!("../assets/gadgets/clock/trad_m.png")),
            ("clock_trad_s", include_bytes!("../assets/gadgets/clock/trad_s.png")),
            ("clock_trad_dot", include_bytes!("../assets/gadgets/clock/trad_dot.png")),
            ("clock_flower", include_bytes!("../assets/gadgets/clock/flower.png")),
            ("clock_flower_h", include_bytes!("../assets/gadgets/clock/flower_h.png")),
            ("clock_flower_m", include_bytes!("../assets/gadgets/clock/flower_m.png")),
            ("clock_flower_s", include_bytes!("../assets/gadgets/clock/flower_s.png")),
            ("clock_flower_dot", include_bytes!("../assets/gadgets/clock/flower_dot.png")),
            ("clock_square", include_bytes!("../assets/gadgets/clock/square.png")),
            ("clock_square_h", include_bytes!("../assets/gadgets/clock/square_h.png")),
            ("clock_square_m", include_bytes!("../assets/gadgets/clock/square_m.png")),
            ("clock_square_s", include_bytes!("../assets/gadgets/clock/square_s.png")),
            ("clock_square_dot", include_bytes!("../assets/gadgets/clock/square_dot.png")),
            ("clock_diner", include_bytes!("../assets/gadgets/clock/diner.png")),
            ("clock_diner_h", include_bytes!("../assets/gadgets/clock/diner_h.png")),
            ("clock_diner_m", include_bytes!("../assets/gadgets/clock/diner_m.png")),
            ("clock_diner_s", include_bytes!("../assets/gadgets/clock/diner_s.png")),
            ("clock_diner_dot", include_bytes!("../assets/gadgets/clock/diner_dot.png")),
            ("clock_novelty", include_bytes!("../assets/gadgets/clock/novelty.png")),
            ("clock_novelty_h", include_bytes!("../assets/gadgets/clock/novelty_h.png")),
            ("clock_novelty_m", include_bytes!("../assets/gadgets/clock/novelty_m.png")),
            ("clock_novelty_s", include_bytes!("../assets/gadgets/clock/novelty_s.png")),
            ("clock_novelty_dot", include_bytes!("../assets/gadgets/clock/novelty_dot.png")),
            ("clock_crono", include_bytes!("../assets/gadgets/clock/cronometer.png")),
            ("clock_crono_h", include_bytes!("../assets/gadgets/clock/cronometer_h.png")),
            ("clock_crono_m", include_bytes!("../assets/gadgets/clock/cronometer_m.png")),
            ("clock_crono_s", include_bytes!("../assets/gadgets/clock/cronometer_s.png")),
            ("clock_crono_dot", include_bytes!("../assets/gadgets/clock/cronometer_dot.png")),
            ("clock_system", include_bytes!("../assets/gadgets/clock/system.png")),
            ("clock_system_h", include_bytes!("../assets/gadgets/clock/system_h.png")),
            ("clock_system_m", include_bytes!("../assets/gadgets/clock/system_m.png")),
            ("clock_system_s", include_bytes!("../assets/gadgets/clock/system_s.png")),
            ("clock_system_dot", include_bytes!("../assets/gadgets/clock/system_dot.png")),

            // CPU & RAM Meter
            ("cpu_back", include_bytes!("../assets/gadgets/cpu/back.png")),
            ("cpu_back_lrg", include_bytes!("../assets/gadgets/cpu/back_lrg.png")),
            ("cpu_dial", include_bytes!("../assets/gadgets/cpu/dial.png")),
            ("cpu_dial_lrg", include_bytes!("../assets/gadgets/cpu/dial_lrg.png")),
            ("cpu_dial_sml", include_bytes!("../assets/gadgets/cpu/dial_sml.png")),
            ("cpu_dial_lrg_sml", include_bytes!("../assets/gadgets/cpu/dial_lrg_sml.png")),
            ("cpu_dialdot", include_bytes!("../assets/gadgets/cpu/dialdot.png")),
            ("cpu_dialdot_lrg", include_bytes!("../assets/gadgets/cpu/dialdot_lrg.png")),
            ("cpu_glass", include_bytes!("../assets/gadgets/cpu/glass.png")),
            ("cpu_glass_lrg", include_bytes!("../assets/gadgets/cpu/glass_lrg.png")),

            // Calendar
            ("cal_single_orange", include_bytes!("../assets/gadgets/calendar/calendar_single_orange.png")),
            ("cal_single", include_bytes!("../assets/gadgets/calendar/calendar_single.png")),
            ("cal_double_bkg", include_bytes!("../assets/gadgets/calendar/calendar_double_bkg.png")),
            ("cal_rings", include_bytes!("../assets/gadgets/calendar/calendar_ring_docked.png")),
            ("cal_curl", include_bytes!("../assets/gadgets/calendar/curl.png")),

            // Weather compact & extended authentic Win7 sprites
            ("wx_dock_sun", include_bytes!("../assets/gadgets/weather/docked_blue_sun.png")),
            ("wx_dock_partly", include_bytes!("../assets/gadgets/weather/docked_blue_partly-cloudy.png")),
            ("wx_dock_cloudy", include_bytes!("../assets/gadgets/weather/docked_gray_cloudy.png")),
            ("wx_dock_rain", include_bytes!("../assets/gadgets/weather/docked_gray_rainy.png")),
            ("wx_dock_snow", include_bytes!("../assets/gadgets/weather/docked_blue_snow.png")),
            ("wx_dock_storm", include_bytes!("../assets/gadgets/weather/docked_gray_thunderstorm.png")),
            ("wx_dock_foggy", include_bytes!("../assets/gadgets/weather/docked_gray_foggy.png")),
            ("wx_dock_night", include_bytes!("../assets/gadgets/weather/docked_black_moon-full.png")),
            ("wx_dock_night_partly", include_bytes!("../assets/gadgets/weather/docked_black_moon-full_partly-cloudy.png")),
            ("wx_undock_sun", include_bytes!("../assets/gadgets/weather/undocked_blue_sun.png")),
            ("wx_undock_partly", include_bytes!("../assets/gadgets/weather/undocked_blue_partly-cloudy.png")),
            ("wx_undock_cloudy", include_bytes!("../assets/gadgets/weather/undocked_gray_cloudy.png")),
            ("wx_undock_rain", include_bytes!("../assets/gadgets/weather/undocked_gray_rainy.png")),
            ("wx_undock_snow", include_bytes!("../assets/gadgets/weather/undocked_blue_snow.png")),
            ("wx_undock_storm", include_bytes!("../assets/gadgets/weather/undocked_gray_thunderstorm.png")),
            ("wx_undock_foggy", include_bytes!("../assets/gadgets/weather/undocked_gray_foggy.png")),
            ("wx_undock_night", include_bytes!("../assets/gadgets/weather/undocked_black_moon-full.png")),
            ("wx_undock_night_partly", include_bytes!("../assets/gadgets/weather/undocked_black_moon-full_partly-cloudy.png")),
            ("wx_div_v", include_bytes!("../assets/gadgets/weather/divider-vertical.png")),
            ("w_1", include_bytes!("../assets/gadgets/weather/1.png")),
            ("w_3", include_bytes!("../assets/gadgets/weather/3.png")),
            ("w_4", include_bytes!("../assets/gadgets/weather/4.png")),
            ("w_8", include_bytes!("../assets/gadgets/weather/8.png")),
            ("w_9", include_bytes!("../assets/gadgets/weather/9.png")),
            ("w_10", include_bytes!("../assets/gadgets/weather/10.png")),
            ("w_11", include_bytes!("../assets/gadgets/weather/11.png")),
            ("w_12", include_bytes!("../assets/gadgets/weather/12.png")),
            ("w_13", include_bytes!("../assets/gadgets/weather/13.png")),
            ("w_14", include_bytes!("../assets/gadgets/weather/14.png")),
            ("w_15", include_bytes!("../assets/gadgets/weather/15.png")),
            ("w_16", include_bytes!("../assets/gadgets/weather/16.png")),
            ("w_20", include_bytes!("../assets/gadgets/weather/20.png")),
            ("w_26", include_bytes!("../assets/gadgets/weather/26.png")),
            ("w_28", include_bytes!("../assets/gadgets/weather/28.png")),
            ("w_29", include_bytes!("../assets/gadgets/weather/29.png")),
            ("w_30", include_bytes!("../assets/gadgets/weather/30.png")),
            ("w_31", include_bytes!("../assets/gadgets/weather/31.png")),
            ("w_32", include_bytes!("../assets/gadgets/weather/32.png")),
            ("w_33", include_bytes!("../assets/gadgets/weather/33.png")),
            ("w_34", include_bytes!("../assets/gadgets/weather/34.png")),
            ("w_39", include_bytes!("../assets/gadgets/weather/39.png")),
            ("w_45", include_bytes!("../assets/gadgets/weather/45.png")),

            // RSS Feed Headlines
            ("rss_back_dock", include_bytes!("../assets/gadgets/rss/rssBackBlue_docked.png")),
            ("rss_back_undock", include_bytes!("../assets/gadgets/rss/rssBackBlue_Undocked.png")),
            ("rss_flyout_bg", include_bytes!("../assets/gadgets/rss/flyoutBack.png")),
            ("rss_nav_bg", include_bytes!("../assets/gadgets/rss/navBack.png")),
            ("rss_up_off", include_bytes!("../assets/gadgets/rss/buttonUp_Off.png")),
            ("rss_up_on", include_bytes!("../assets/gadgets/rss/buttonUp_On.png")),
            ("rss_down_off", include_bytes!("../assets/gadgets/rss/buttonDown_Off.png")),
            ("rss_down_on", include_bytes!("../assets/gadgets/rss/buttonDown_On.png")),
            ("rss_hover_dock", include_bytes!("../assets/gadgets/rss/item_hover_docked.png")),
            ("rss_hover_float", include_bytes!("../assets/gadgets/rss/item_hover_floating.png")),

            // Currency
            ("curr_dock", include_bytes!("../assets/gadgets/currency/base-docked.png")),
            ("curr_undock_2", include_bytes!("../assets/gadgets/currency/base-undocked-2.png")),
            ("curr_undock_3", include_bytes!("../assets/gadgets/currency/base-undocked-3.png")),
            ("curr_add_up", include_bytes!("../assets/gadgets/currency/add_up.png")),
            ("curr_add_over", include_bytes!("../assets/gadgets/currency/add_over.png")),
            ("curr_del_up", include_bytes!("../assets/gadgets/currency/delete_up.png")),
            ("curr_del_over", include_bytes!("../assets/gadgets/currency/delete_over.png")),
            ("curr_info", include_bytes!("../assets/gadgets/currency/info.png")),

            // Picture Puzzle
            ("puzzle_bg", include_bytes!("../assets/gadgets/puzzle/background.png")),
            ("puzzle_daisies", include_bytes!("../assets/gadgets/puzzle/daisies.png")),
            ("puzzle_tile_bezel", include_bytes!("../assets/gadgets/puzzle/tile_bezel.png")),
            ("puzzle_shuffle_up", include_bytes!("../assets/gadgets/puzzle/shuffle_up.png")),
            ("puzzle_shuffle_over", include_bytes!("../assets/gadgets/puzzle/shuffle_over.png")),
            ("puzzle_hint_up", include_bytes!("../assets/gadgets/puzzle/hint_up.png")),
            ("puzzle_hint_over", include_bytes!("../assets/gadgets/puzzle/hint_over.png")),
            ("puzzle_1", include_bytes!("../assets/gadgets/puzzle/1.png")),
            ("puzzle_2", include_bytes!("../assets/gadgets/puzzle/2.png")),
            ("puzzle_3", include_bytes!("../assets/gadgets/puzzle/3.png")),
            ("puzzle_4", include_bytes!("../assets/gadgets/puzzle/4.png")),
            ("puzzle_5", include_bytes!("../assets/gadgets/puzzle/5.png")),
            ("puzzle_6", include_bytes!("../assets/gadgets/puzzle/6.png")),
            ("puzzle_7", include_bytes!("../assets/gadgets/puzzle/7.png")),
            ("puzzle_8", include_bytes!("../assets/gadgets/puzzle/8.png")),
            ("puzzle_9", include_bytes!("../assets/gadgets/puzzle/9.png")),
            ("puzzle_10", include_bytes!("../assets/gadgets/puzzle/10.png")),
            ("puzzle_11", include_bytes!("../assets/gadgets/puzzle/11.png")),

            // Slide Show
            ("ss_blank", include_bytes!("../assets/gadgets/slideshow/blank.png")),
            ("slideshow_tulip", include_bytes!("../assets/gadgets/slideshow/Tulip.jpg")),
            ("ss_prev_rest", include_bytes!("../assets/gadgets/slideshow/prev_rest.png")),
            ("ss_prev_hov", include_bytes!("../assets/gadgets/slideshow/prev_hov.png")),
            ("ss_next_rest", include_bytes!("../assets/gadgets/slideshow/next_rest.png")),
            ("ss_next_hov", include_bytes!("../assets/gadgets/slideshow/next_hov.png")),
            ("ss_play_rest", include_bytes!("../assets/gadgets/slideshow/play_rest.png")),
            ("ss_play_hov", include_bytes!("../assets/gadgets/slideshow/play_hov.png")),
            ("ss_pause_rest", include_bytes!("../assets/gadgets/slideshow/pause_rest.png")),
            ("ss_pause_hov", include_bytes!("../assets/gadgets/slideshow/pause_hov.png")),

            // Media Center
            ("mce_quicklaunch", include_bytes!("../assets/gadgets/mediacenter/Gadget_Main_Background_QuickLaunch.png")),
            ("mce_main_bg", include_bytes!("../assets/gadgets/mediacenter/main_background.png")),
            ("mce_gradient", include_bytes!("../assets/gadgets/mediacenter/Gadget_Main_Gradient.png")),
            ("mce_logo", include_bytes!("../assets/gadgets/mediacenter/ehshellLogo.png")),
            ("mce_wordmark", include_bytes!("../assets/gadgets/mediacenter/Gadget_WMC_LogoText.png")),
            ("mce_play", include_bytes!("../assets/gadgets/mediacenter/button_play.png")),
            ("mce_btn_left", include_bytes!("../assets/gadgets/mediacenter/button_left_mouseout.png")),
            ("mce_btn_right", include_bytes!("../assets/gadgets/mediacenter/button_right_mouseout.png")),
            ("mce_flyout_bg", include_bytes!("../assets/gadgets/mediacenter/flyout_background.png")),
        ];

        for (k, bytes) in pairs {
            if let Some(bmp) = decode_to_premul_bgra(bytes) {
                map.insert(*k, bmp);
            }
        }

        AssetStore {
            embedded: map,
            dynamic: RwLock::new(HashMap::new()),
        }
    })
}

pub fn decode_to_premul_bgra(bytes: &[u8]) -> Option<DecodedBitmap> {
    let img = image::load_from_memory(bytes).ok()?;
    let (w, h) = img.dimensions();
    let rgba = img.to_rgba8();
    let mut bgra = Vec::with_capacity((w * h * 4) as usize);
    for px in rgba.pixels() {
        let a = px[3] as u32;
        let r = (px[0] as u32 * a + 127) / 255;
        let g = (px[1] as u32 * a + 127) / 255;
        let b = (px[2] as u32 * a + 127) / 255;
        bgra.push(b as u8);
        bgra.push(g as u8);
        bgra.push(r as u8);
        bgra.push(a as u8);
    }
    Some(DecodedBitmap {
        width: w,
        height: h,
        bgra,
    })
}

impl AssetStore {
    pub fn get(&self, key: &str) -> Option<DecodedBitmap> {
        if let Some(b) = self.embedded.get(key) {
            return Some(b.clone());
        }
        let guard = self.dynamic.read().ok()?;
        guard.get(key).cloned()
    }

    pub fn load_file_cached(&self, path: &str, max_dim: u32) -> Option<String> {
        let key = format!("file:{}@{}", path, max_dim);
        {
            let g = self.dynamic.read().ok()?;
            if g.contains_key(&key) {
                return Some(key);
            }
        }
        let meta = std::fs::metadata(path).ok()?;
        if !meta.is_file() || meta.len() > 20 * 1024 * 1024 {
            return None;
        }
        let bytes = std::fs::read(path).ok()?;
        let mut reader = image::ImageReader::new(std::io::Cursor::new(&bytes))
            .with_guessed_format()
            .ok()?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(8192);
        limits.max_image_height = Some(8192);
        limits.max_alloc = Some(128 * 1024 * 1024);
        reader.limits(limits);
        let img = reader.decode().ok()?;
        let (w, h) = img.dimensions();
        if w > 8192 || h > 8192 || (w as u64 * h as u64) > 32_000_000 {
            return None;
        }
        let resized = if max_dim > 0 && (w > max_dim || h > max_dim) {
            img.resize(max_dim, max_dim, image::imageops::FilterType::Triangle)
        } else {
            img
        };
        let (rw, rh) = resized.dimensions();
        let rgba = resized.to_rgba8();
        let mut bgra = Vec::with_capacity((rw * rh * 4) as usize);
        for px in rgba.pixels() {
            let a = px[3] as u32;
            let r = (px[0] as u32 * a + 127) / 255;
            let g = (px[1] as u32 * a + 127) / 255;
            let b = (px[2] as u32 * a + 127) / 255;
            bgra.push(b as u8);
            bgra.push(g as u8);
            bgra.push(r as u8);
            bgra.push(a as u8);
        }
        if let Ok(mut g) = self.dynamic.write() {
            if g.len() > 24 {
                g.clear();
            }
            g.insert(
                key.clone(),
                DecodedBitmap {
                    width: rw,
                    height: rh,
                    bgra,
                },
            );
        }
        Some(key)
    }
}
