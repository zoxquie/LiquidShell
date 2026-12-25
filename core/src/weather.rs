//! Reads Open-Meteo answers (free, no account).
use serde_json::Value;
#[derive(Clone, Debug, Default, PartialEq)] pub struct Day { pub code: u32, pub hi: f32, pub lo: f32, pub rain: u32 }
#[derive(Clone, Debug, Default, PartialEq)] pub struct Now { pub temp: f32, pub feels: f32, pub code: u32, pub day: bool, pub wind: f32, pub humid: f32, pub days: Vec<Day>, pub hours: Vec<(u32, f32, u32)> }
pub fn path(lat: f64, lon: f64, f: bool) -> String { format!("/v1/forecast?latitude={lat:.3}&longitude={lon:.3}&current=temperature_2m,apparent_temperature,relative_humidity_2m,is_day,weather_code,wind_speed_10m&hourly=temperature_2m,weather_code&daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max&timezone=auto&forecast_days=6{}", if f { "&temperature_unit=fahrenheit&wind_speed_unit=mph" } else { "" }) }
pub fn parse(v: &Value) -> Option<Now> {
    let c = &v["current"]; let f = |x: &Value| x.as_f64().unwrap_or(0.) as f32; c["temperature_2m"].as_f64()?; let d = &v["daily"]; let n = d["time"].as_array().map(|a| a.len()).unwrap_or(0).min(7);
    let t = c["time"].as_str().unwrap_or(""); let hs = &v["hourly"]; let start = hs["time"].as_array().and_then(|a| a.iter().position(|x| x.as_str().is_some_and(|x| x.len() >= 13 && t.len() >= 13 && x[..13] >= t[..13]))).unwrap_or(0);
    Some(Now { temp: f(&c["temperature_2m"]), feels: f(&c["apparent_temperature"]), code: c["weather_code"].as_u64().unwrap_or(0) as u32, day: c["is_day"].as_u64().unwrap_or(1) == 1, wind: f(&c["wind_speed_10m"]), humid: f(&c["relative_humidity_2m"]),
        days: (0..n).map(|i| Day { code: d["weather_code"][i].as_u64().unwrap_or(0) as u32, hi: f(&d["temperature_2m_max"][i]), lo: f(&d["temperature_2m_min"][i]), rain: d["precipitation_probability_max"][i].as_f64().unwrap_or(0.) as u32 }).collect(),
        hours: (0..6).map(|k| start + 1 + k * 2).filter_map(|i| Some((hs["time"][i].as_str()?.get(11..13)?.parse().ok()?, f(&hs["temperature_2m"][i]), hs["weather_code"][i].as_u64()? as u32))).collect() })
}
/// WMO weather codes.
pub fn label(c: u32) -> &'static str { match c { 0 => "Clear", 1 => "Mostly clear", 2 => "Partly cloudy", 3 => "Cloudy", 45 | 48 => "Fog", 51..=57 => "Drizzle", 61..=67 => "Rain", 71..=77 => "Snow", 80..=82 => "Showers", 85 | 86 => "Snow showers", 95..=99 => "Thunderstorm", _ => "Unknown" } }
pub fn icon(c: u32, day: bool) -> &'static str { match c { 0 | 1 => if day { "sun" } else { "moon" }, 2 => "partly", 3 => "cloud", 45 | 48 => "fog", 51..=67 | 80..=82 => "rain", 71..=77 | 85 | 86 => "snow", 95..=99 => "storm", _ => "cloud" } }
/// Places matching a typed name: (label, latitude, longitude).
pub fn places(v: &Value) -> Vec<(String, f64, f64)> { v["results"].as_array().map(|a| a.iter().filter_map(|r| { let s = |k: &str| r[k].as_str().unwrap_or("").to_string(); let mut n = s("name"); for k in ["admin1", "country"] { let x = s(k); if !x.is_empty() && !n.contains(&x) { n += ", "; n += &x; } } Some((n, r["latitude"].as_f64()?, r["longitude"].as_f64()?)) }).collect()).unwrap_or_default() }
#[cfg(test)] mod t { use super::*; use serde_json::json;
    #[test] fn reads() { let v = json!({"current": {"time": "2026-12-24T03:00", "temperature_2m": 4.2, "apparent_temperature": 1.0, "is_day": 0, "weather_code": 61, "wind_speed_10m": 9, "relative_humidity_2m": 80}, "hourly": {"time": ["2026-12-24T02:00", "2026-12-24T03:00", "2026-12-24T04:00", "2026-12-24T05:00", "2026-12-24T06:00"], "temperature_2m": [1, 2, 3, 4, 5], "weather_code": [0, 0, 3, 3, 61]}, "daily": {"time": ["a", "b"], "weather_code": [61, 0], "temperature_2m_max": [6, 7], "temperature_2m_min": [1, 2], "precipitation_probability_max": [70, null]}});
        let n = parse(&v).unwrap(); assert_eq!(n.temp, 4.2); assert_eq!(n.days[0].rain, 70); assert_eq!(n.hours, vec![(4, 3., 3), (6, 5., 61)]); assert_eq!(label(n.code), "Rain"); assert_eq!(icon(0, false), "moon"); assert!(parse(&json!({"error": true})).is_none()); }
    #[test] fn finds_places() { let v = json!({"results": [{"name": "Dallas", "admin1": "Texas", "country": "United States", "latitude": 32.78, "longitude": -96.8}]}); assert_eq!(places(&v)[0].0, "Dallas, Texas, United States"); }
}
