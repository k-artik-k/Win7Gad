use std::collections::HashMap;
use serde_json::Value;

use crate::config::app_data_dir;
use crate::services::http::http_get_string;

#[derive(Debug, Clone)]
pub struct FxRates {
    pub rates_from_usd: HashMap<String, f64>,
    pub live: bool,
}

impl Default for FxRates {
    fn default() -> Self {
        let mut m = HashMap::new();
        for (sym, r) in [
            ("USD", 1.0),
            ("EUR", 0.92),
            ("GBP", 0.79),
            ("JPY", 151.5),
            ("INR", 84.3),
            ("CAD", 1.38),
            ("AUD", 1.52),
            ("CHF", 0.88),
            ("CNY", 7.24),
            ("SGD", 1.34),
            ("AED", 3.6725),
            ("KRW", 1385.0),
        ] {
            m.insert(sym.to_string(), r);
        }
        Self {
            rates_from_usd: m,
            live: false,
        }
    }
}

impl FxRates {
    pub fn convert(&self, amount: f64, from: &str, to: &str) -> f64 {
        let rf = self.rates_from_usd.get(from).copied().unwrap_or(1.0).max(0.000001);
        let rt = self.rates_from_usd.get(to).copied().unwrap_or(1.0);
        (amount / rf) * rt
    }
}

pub fn currency_choices() -> Vec<(&'static str, &'static str)> {
    vec![
        ("USD", "US Dollar (USD)"),
        ("EUR", "Euro (EUR)"),
        ("GBP", "British Pound (GBP)"),
        ("JPY", "Japanese Yen (JPY)"),
        ("INR", "Indian Rupee (INR)"),
        ("CAD", "Canadian Dollar (CAD)"),
        ("AUD", "Australian Dollar (AUD)"),
        ("CHF", "Swiss Franc (CHF)"),
        ("CNY", "Chinese Yuan (CNY)"),
        ("SGD", "Singapore Dollar (SGD)"),
        ("AED", "UAE Dirham (AED)"),
        ("KRW", "South Korean Won (KRW)"),
    ]
}

pub fn fetch_fx_rates() -> Result<FxRates, String> {
    let raw = http_get_string("https://open.er-api.com/v6/latest/USD", 6000)?;
    let v: Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let obj = v["rates"].as_object().ok_or("Missing rates object")?;
    let mut rates = FxRates::default().rates_from_usd;
    for (k, val) in obj {
        if let Some(f) = val.as_f64() {
            if f.is_finite() && f > 0.0 {
                rates.insert(k.to_uppercase(), f);
            }
        }
    }
    let res = FxRates {
        rates_from_usd: rates,
        live: true,
    };
    save_fx_cache(&res);
    Ok(res)
}

pub fn load_fx_cache() -> Option<FxRates> {
    let p = app_data_dir().join("fx_cache.json");
    let raw = std::fs::read_to_string(p).ok()?;
    let m: HashMap<String, f64> = serde_json::from_str(&raw).ok()?;
    if m.is_empty() {
        return None;
    }
    Some(FxRates {
        rates_from_usd: m,
        live: true,
    })
}

fn save_fx_cache(fx: &FxRates) {
    let p = app_data_dir().join("fx_cache.json");
    if let Ok(json) = serde_json::to_string(&fx.rates_from_usd) {
        let _ = std::fs::write(p, json);
    }
}
