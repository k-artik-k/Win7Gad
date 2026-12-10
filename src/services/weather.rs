use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::app_data_dir;
use crate::services::http::{http_get_string, url_encode};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeatherForecastDay {
    pub day_label: String,
    pub t_min_c: f32,
    pub t_max_c: f32,
    pub icon_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeatherReport {
    pub city_display: String,
    pub temp_c: f32,
    pub feels_c: f32,
    pub humidity: i32,
    pub wind_kph: f32,
    pub condition_text: String,
    pub icon_key: String,
    pub bg_key: String,
    pub forecast: Vec<WeatherForecastDay>,
    pub fetched_ok: bool,
}

impl Default for WeatherReport {
    fn default() -> Self {
        Self {
            city_display: "Seattle".to_string(),
            temp_c: 18.0,
            feels_c: 17.5,
            humidity: 64,
            wind_kph: 11.0,
            condition_text: "Partly Cloudy".to_string(),
            icon_key: "w_30".to_string(),
            bg_key: "weather_cloudy_bg".to_string(),
            forecast: Vec::new(),
            fetched_ok: false,
        }
    }
}

pub fn fetch_weather(city: &str) -> Result<WeatherReport, String> {
    let query = if city.trim().is_empty() {
        "Seattle"
    } else {
        city.trim()
    };
    let geo_url = format!(
        "https://geocoding-api.open-meteo.com/v1/search?name={}&count=1&language=en&format=json",
        url_encode(query)
    );
    let geo_raw = http_get_string(&geo_url, 6000)?;
    let geo_json: Value = serde_json::from_str(&geo_raw).map_err(|e| e.to_string())?;
    let first = geo_json["results"]
        .as_array()
        .and_then(|a| a.first())
        .ok_or_else(|| format!("City '{}' not found", query))?;

    let lat = first["latitude"].as_f64().ok_or("Missing lat")?;
    let lon = first["longitude"].as_f64().ok_or("Missing lon")?;
    let name = first["name"].as_str().unwrap_or(query);
    let admin = first["country_code"].as_str().unwrap_or("");
    let city_display = if admin.is_empty() {
        name.to_string()
    } else {
        format!("{}, {}", name, admin)
    };

    let wx_url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.4}&longitude={:.4}&current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min&forecast_days=4&timezone=auto",
        lat, lon
    );
    let wx_raw = http_get_string(&wx_url, 6000)?;
    let wx: Value = serde_json::from_str(&wx_raw).map_err(|e| e.to_string())?;

    let cur = &wx["current"];
    let temp_c = cur["temperature_2m"].as_f64().unwrap_or(20.0) as f32;
    let feels_c = cur["apparent_temperature"].as_f64().unwrap_or(temp_c as f64) as f32;
    let humidity = cur["relative_humidity_2m"].as_i64().unwrap_or(50) as i32;
    let wind_kph = cur["wind_speed_10m"].as_f64().unwrap_or(8.0) as f32;
    let code = cur["weather_code"].as_i64().unwrap_or(1) as i32;
    let is_day = cur["is_day"].as_i64().unwrap_or(1) != 0;

    let (condition_text, icon_key, bg_key) = map_wmo_to_win7(code, is_day);

    let mut forecast = Vec::new();
    if let (Some(dates), Some(codes), Some(tmaxs), Some(tmins)) = (
        wx["daily"]["time"].as_array(),
        wx["daily"]["weather_code"].as_array(),
        wx["daily"]["temperature_2m_max"].as_array(),
        wx["daily"]["temperature_2m_min"].as_array(),
    ) {
        for i in 1..dates.len().min(4) {
            let ds = dates[i].as_str().unwrap_or("");
            let dc = codes[i].as_i64().unwrap_or(1) as i32;
            let (_, d_icon, _) = map_wmo_to_win7(dc, true);
            forecast.push(WeatherForecastDay {
                day_label: short_weekday_from_ymd(ds),
                t_max_c: tmaxs[i].as_f64().unwrap_or(temp_c as f64) as f32,
                t_min_c: tmins[i].as_f64().unwrap_or(temp_c as f64) as f32,
                icon_key: d_icon.to_string(),
            });
        }
    }

    let report = WeatherReport {
        city_display,
        temp_c,
        feels_c,
        humidity,
        wind_kph,
        condition_text: condition_text.to_string(),
        icon_key: icon_key.to_string(),
        bg_key: bg_key.to_string(),
        forecast,
        fetched_ok: true,
    };
    save_weather_cache(query, &report);
    Ok(report)
}

pub fn load_weather_cache(city: &str) -> Option<WeatherReport> {
    let path = app_data_dir().join("weather_cache.json");
    let raw = std::fs::read_to_string(path).ok()?;
    let map: serde_json::Map<String, Value> = serde_json::from_str(&raw).ok()?;
    let v = map.get(&city.trim().to_lowercase())?;
    serde_json::from_value(v.clone()).ok()
}

fn save_weather_cache(city: &str, report: &WeatherReport) {
    let path = app_data_dir().join("weather_cache.json");
    let mut map: serde_json::Map<String, Value> = std::fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    if let Ok(v) = serde_json::to_value(report) {
        map.insert(city.trim().to_lowercase(), v);
        if let Ok(text) = serde_json::to_string_pretty(&map) {
            let _ = std::fs::write(path, text);
        }
    }
}

fn short_weekday_from_ymd(ymd: &str) -> String {
    if let Ok(d) = chrono::NaiveDate::parse_from_str(ymd, "%Y-%m-%d") {
        d.format("%a").to_string()
    } else {
        ymd.chars().take(3).collect()
    }
}

pub fn map_wmo_to_win7(code: i32, is_day: bool) -> (&'static str, &'static str, &'static str) {
    match code {
        0 => {
            if is_day {
                ("Sunny", "w_32", "weather_sunny_bg")
            } else {
                ("Clear Night", "w_31", "weather_night_bg")
            }
        }
        1 | 2 => {
            if is_day {
                ("Partly Cloudy", "w_30", "weather_sunny_bg")
            } else {
                ("Partly Clear", "w_29", "weather_night_bg")
            }
        }
        3 => {
            if is_day {
                ("Cloudy", "w_26", "weather_cloudy_bg")
            } else {
                ("Mostly Cloudy", "w_28", "weather_night_bg")
            }
        }
        45 | 48 => ("Foggy", "w_20", "weather_cloudy_bg"),
        51 | 53 | 55 => ("Light Drizzle", "w_9", "weather_rain_bg"),
        56 | 57 | 66 | 67 => ("Freezing Rain", "w_1", "weather_snow_bg"),
        61 | 63 | 80 | 81 => ("Showers", "w_11", "weather_rain_bg"),
        65 | 82 => ("Heavy Rain", "w_12", "weather_rain_bg"),
        71 | 73 | 85 => ("Light Snow", "w_14", "weather_snow_bg"),
        75 | 77 | 86 => ("Snow", "w_16", "weather_snow_bg"),
        95 => ("Thunderstorm", "w_4", "weather_rain_bg"),
        96 | 99 => ("Severe Storm", "w_3", "weather_rain_bg"),
        _ => ("Mostly Clear", "w_34", "weather_cloudy_bg"),
    }
}
