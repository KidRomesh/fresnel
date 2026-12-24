//! Weather from Open-Meteo (free, no key). Fetched with curl, which every
//! Arch system has, and kept for a while so nothing is asked twice.
use crate::ini::write_atomic;
use crate::sky::Place;
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const FRESH: u64 = 20 * 60;
/// Older than this says nothing about now.
const STALE: u64 = 12 * 3600;

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn fetch(url: &str) -> Result<Value> {
    let out = Command::new("curl")
        .args([
            "-fsS",
            "--proto",
            "=https",
            "--max-time",
            "12",
            "--max-filesize",
            "500000",
            "--",
        ])
        .arg(url)
        .output()
        .context("curl is missing")?;
    if !out.status.success() {
        bail!(
            "no answer from Open-Meteo: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    serde_json::from_slice(&out.stdout).context("Open-Meteo sent something unexpected")
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b if b.is_ascii_alphanumeric() => (b as char).to_string(),
            b => format!("%{b:02X}"),
        })
        .collect()
}

/// Places with this name, best match first.
pub fn find(name: &str) -> Result<Vec<Value>> {
    let v = fetch(&format!(
        "https://geocoding-api.open-meteo.com/v1/search?count=5&name={}",
        encode(name)
    ))?;
    Ok(places(&v))
}

fn places(v: &Value) -> Vec<Value> {
    v["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| {
            let part = |k: &str| r[k].as_str().unwrap_or_default();
            let mut at = vec![part("admin1"), part("country")];
            at.retain(|s| !s.is_empty() && *s != part("name"));
            Some(json!({
                "name": r["name"].as_str()?, "detail": at.join(", "),
                "lat": r["latitude"].as_f64()?, "lon": r["longitude"].as_f64()?,
            }))
        })
        .collect()
}

/// What the card shows. `fahrenheit` only changes the numbers at the end.
pub fn read(cache: &Path, place: &Place, fahrenheit: bool) -> Result<Value> {
    let key = format!("{:.2},{:.2}", place.lat, place.lon);
    let kept = fs::read(cache)
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .filter(|v| v["key"] == key.as_str());
    let age = kept
        .as_ref()
        .map(|v| now().saturating_sub(v["at"].as_u64().unwrap_or(0)));
    if let (Some(v), Some(0..FRESH)) = (&kept, age) {
        return card(v, place, fahrenheit);
    }
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.2}&longitude={:.2}\
         &current=temperature_2m,apparent_temperature,relative_humidity_2m,is_day,weather_code,wind_speed_10m\
         &daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=5&timeformat=unixtime",
        place.lat, place.lon
    );
    match fetch(&url) {
        Ok(data) => {
            let v = json!({ "key": key, "at": now(), "data": data });
            let shown = card(&v, place, fahrenheit)?;
            write_atomic(cache, &serde_json::to_vec(&v)?)?;
            Ok(shown)
        }
        // Offline: yesterday evening's is no use, this morning's still is.
        Err(e) => match (kept, age) {
            (Some(v), Some(0..STALE)) => card(&v, place, fahrenheit),
            _ => Err(e),
        },
    }
}

/// Words and a KDE icon for the code meteorologists use.
fn words(code: u64, day: bool) -> (&'static str, &'static str) {
    match (code, day) {
        (0, true) => ("Clear", "weather-clear"),
        (0, false) => ("Clear", "weather-clear-night"),
        (1, true) => ("Mostly clear", "weather-few-clouds"),
        (1, false) => ("Mostly clear", "weather-few-clouds-night"),
        (2, true) => ("Some clouds", "weather-clouds"),
        (2, false) => ("Some clouds", "weather-clouds-night"),
        (3, _) => ("Cloudy", "weather-overcast"),
        (45 | 48, _) => ("Fog", "weather-fog"),
        (51..=57, _) => ("Drizzle", "weather-showers-scattered"),
        (61..=67, _) => ("Rain", "weather-showers"),
        (71..=77, _) => ("Snow", "weather-snow"),
        (80..=82, _) => ("Showers", "weather-showers"),
        (85 | 86, _) => ("Snow showers", "weather-snow-scattered"),
        (95..=99, _) => ("Thunderstorm", "weather-storm"),
        _ => ("", "weather-none-available"),
    }
}

fn card(v: &Value, place: &Place, fahrenheit: bool) -> Result<Value> {
    let (c, d) = (&v["data"]["current"], &v["data"]["daily"]);
    let warm = |t: &Value| -> Option<i64> {
        let t = t.as_f64()?;
        Some(if fahrenheit { t * 1.8 + 32.0 } else { t }.round() as i64)
    };
    let temp = warm(&c["temperature_2m"]).context("Open-Meteo sent no temperature")?;
    let (text, icon) = words(c["weather_code"].as_u64().unwrap_or(999), c["is_day"] != 0);
    let days: Vec<Value> = (0..5)
        .filter_map(|i| {
            let (text, icon) = words(d["weather_code"][i].as_u64()?, true);
            Some(json!({
                "at": d["time"][i].as_i64()?, "text": text, "icon": icon,
                "high": warm(&d["temperature_2m_max"][i])?, "low": warm(&d["temperature_2m_min"][i])?,
            }))
        })
        .collect();
    Ok(json!({
        "place": place.name, "at": v["at"], "temp": temp, "text": text, "icon": icon,
        "feels": warm(&c["apparent_temperature"]), "humidity": c["relative_humidity_2m"],
        "wind": c["wind_speed_10m"].as_f64().map(|w| w.round()), "unit": if fahrenheit { "F" } else { "C" },
        "offset": v["data"]["utc_offset_seconds"], "days": days,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_a_card_and_keeps_it() {
        let data = json!({ "utc_offset_seconds": 19800,
            "current": { "temperature_2m": 27.4, "apparent_temperature": 30.6, "relative_humidity_2m": 74, "is_day": 0, "weather_code": 1, "wind_speed_10m": 11.6 },
            "daily": { "time": [1, 2], "weather_code": [3, 61], "temperature_2m_max": [29.6, 28.0], "temperature_2m_min": [22.5, 21.0] } });
        let place = Place {
            name: "Chennai".into(),
            lat: 13.083,
            lon: 80.27,
        };
        let file =
            std::env::temp_dir().join(format!("fresnel-weather-{}.json", std::process::id()));
        write_atomic(
            &file,
            &serde_json::to_vec(&json!({ "key": "13.08,80.27", "at": now() - 60, "data": data }))
                .unwrap(),
        )
        .unwrap();
        // Fresh enough, so no network is touched.
        let c = read(&file, &place, false).unwrap();
        assert_eq!(
            (&c["temp"], &c["icon"], &c["wind"]),
            (&json!(27), &json!("weather-few-clouds-night"), &json!(12.0))
        );
        assert_eq!(
            (&c["days"][1]["text"], &c["days"][0]["high"]),
            (&json!("Rain"), &json!(30))
        );
        assert_eq!(read(&file, &place, true).unwrap()["temp"], 81);
        assert_eq!(encode("São Paulo"), "S%C3%A3o%20Paulo");
        assert!(card(&json!({ "data": {} }), &place, false).is_err());
    }

    #[test]
    fn reads_places() {
        let v = json!({ "results": [{ "name": "Chennai", "latitude": 13.08784, "longitude": 80.27847, "country": "India", "admin1": "Tamil Nadu" }, { "name": "x" }] });
        assert_eq!(
            places(&v),
            [
                json!({ "name": "Chennai", "detail": "Tamil Nadu, India", "lat": 13.08784, "lon": 80.27847 })
            ]
        );
        assert!(places(&json!({})).is_empty());
    }
}
