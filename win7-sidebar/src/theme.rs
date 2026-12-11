use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AppearanceTheme {
    Dark,
    Light,
}

impl Default for AppearanceTheme {
    fn default() -> Self {
        Self::Dark
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AeroPalette {
    pub bg_top: D2D1_COLOR_F,
    pub bg_bottom: D2D1_COLOR_F,
    pub glass_shine_top: D2D1_COLOR_F,
    pub glass_shine_mid: D2D1_COLOR_F,
    pub border_outer: D2D1_COLOR_F,
    pub border_inner: D2D1_COLOR_F,
    pub border_focus: D2D1_COLOR_F,
    pub text_primary: D2D1_COLOR_F,
    pub text_secondary: D2D1_COLOR_F,
    pub text_muted: D2D1_COLOR_F,
    pub text_shadow: D2D1_COLOR_F,
    pub accent_blue: D2D1_COLOR_F,
    pub accent_bright: D2D1_COLOR_F,
    pub divider: D2D1_COLOR_F,
    pub meter_track: D2D1_COLOR_F,
    pub surface_subtle: D2D1_COLOR_F,
    pub surface_hover: D2D1_COLOR_F,
}

pub const fn rgba(r: u8, g: u8, b: u8, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: (r as f32) / 255.0,
        g: (g as f32) / 255.0,
        b: (b as f32) / 255.0,
        a,
    }
}

impl AppearanceTheme {
    pub fn palette(self) -> AeroPalette {
        match self {
            AppearanceTheme::Dark => AeroPalette {
                bg_top: rgba(24, 34, 48, 0.84),
                bg_bottom: rgba(11, 17, 26, 0.90),
                glass_shine_top: rgba(255, 255, 255, 0.22),
                glass_shine_mid: rgba(255, 255, 255, 0.04),
                border_outer: rgba(8, 12, 18, 0.86),
                border_inner: rgba(255, 255, 255, 0.34),
                border_focus: rgba(118, 198, 255, 0.85),
                text_primary: rgba(245, 249, 255, 1.0),
                text_secondary: rgba(188, 212, 238, 0.95),
                text_muted: rgba(138, 162, 188, 0.88),
                text_shadow: rgba(0, 0, 0, 0.72),
                accent_blue: rgba(56, 148, 232, 0.95),
                accent_bright: rgba(114, 198, 255, 1.0),
                divider: rgba(255, 255, 255, 0.14),
                meter_track: rgba(255, 255, 255, 0.14),
                surface_subtle: rgba(255, 255, 255, 0.08),
                surface_hover: rgba(110, 186, 255, 0.24),
            },
            AppearanceTheme::Light => AeroPalette {
                bg_top: rgba(235, 244, 252, 0.88),
                bg_bottom: rgba(206, 224, 242, 0.92),
                glass_shine_top: rgba(255, 255, 255, 0.72),
                glass_shine_mid: rgba(255, 255, 255, 0.18),
                border_outer: rgba(88, 112, 138, 0.82),
                border_inner: rgba(255, 255, 255, 0.90),
                border_focus: rgba(34, 122, 214, 0.90),
                text_primary: rgba(18, 34, 54, 1.0),
                text_secondary: rgba(46, 72, 102, 0.96),
                text_muted: rgba(88, 110, 136, 0.92),
                text_shadow: rgba(255, 255, 255, 0.65),
                accent_blue: rgba(28, 118, 206, 0.95),
                accent_bright: rgba(56, 152, 238, 1.0),
                divider: rgba(65, 95, 128, 0.22),
                meter_track: rgba(45, 72, 102, 0.16),
                surface_subtle: rgba(255, 255, 255, 0.45),
                surface_hover: rgba(74, 156, 238, 0.22),
            },
        }
    }
}
