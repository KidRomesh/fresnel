//! Sun and moon, worked out here: no network, no key, a few lines of astronomy.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Place {
    pub name: String,
    pub lat: f64,
    pub lon: f64,
}

const DAY: f64 = 86400.0;

fn julian(unix: f64) -> f64 {
    unix / DAY + 2_440_587.5
}
fn unix(julian: f64) -> f64 {
    (julian - 2_440_587.5) * DAY
}

/// Sunrise and sunset of the day around `now`, in seconds since 1970.
/// None where the sun doesn't rise or doesn't set.
pub fn sun(now: f64, lat: f64, lon: f64) -> Option<(f64, f64)> {
    // The solar day whose noon is closest.
    let n = (julian(now) - 2_451_545.0 + lon / 360.0).round();
    let mean = n - lon / 360.0;
    let m = (357.5291 + 0.985_600_28 * mean)
        .rem_euclid(360.0)
        .to_radians();
    let c = 1.9148 * m.sin() + 0.02 * (2.0 * m).sin() + 0.0003 * (3.0 * m).sin();
    let l = (m.to_degrees() + c + 180.0 + 102.9372)
        .rem_euclid(360.0)
        .to_radians();
    let noon = 2_451_545.0 + mean + 0.0053 * m.sin() - 0.0069 * (2.0 * l).sin();
    let dec = (l.sin() * 23.4397f64.to_radians().sin()).asin();
    let lat = lat.to_radians();
    // The edge of the sun, bent upwards a little by the air.
    let cos = ((-0.833f64).to_radians().sin() - lat.sin() * dec.sin()) / (lat.cos() * dec.cos());
    if !(-1.0..=1.0).contains(&cos) {
        return None;
    }
    let half = cos.acos().to_degrees() / 360.0;
    Some((unix(noon - half), unix(noon + half)))
}

/// Is it day there? Where the sun never sets or rises, by season.
pub fn is_day(now: f64, place: &Place) -> bool {
    match sun(now, place.lat, place.lon) {
        Some((up, down)) => (up..down).contains(&now),
        None => {
            let summer = (80.0..266.0).contains(&((now / DAY).rem_euclid(365.2425)));
            summer == (place.lat > 0.0)
        }
    }
}

/// New moon `k` counted from January 2000; `k + 0.5` is a full moon.
fn phase_time(k: f64) -> f64 {
    let t = k / 1236.85;
    let mean = 2_451_550.097_66 + 29.530_588_861 * k + 0.000_154_37 * t * t;
    let rad = |d: f64| d.rem_euclid(360.0).to_radians();
    let e = 1.0 - 0.002_516 * t;
    let m = rad(2.5534 + 29.105_356_7 * k);
    let a = rad(201.5643 + 385.816_935_28 * k + 0.010_758_2 * t * t);
    let f = rad(160.7108 + 390.670_502_84 * k);
    let full = (k.rem_euclid(1.0) - 0.5).abs() < 0.1;
    let (big, sunny) = if full {
        (-0.406_14, 0.173_02)
    } else {
        (-0.4072, 0.172_41)
    };
    // The page is in Dynamical Time, about 70 seconds ahead of the clock.
    unix(
        mean + big * a.sin()
            + sunny * e * m.sin()
            + 0.016_1 * (2.0 * a).sin()
            + 0.010_4 * (2.0 * f).sin()
            + 0.007_4 * e * (a - m).sin()
            - 0.005_1 * e * (a + m).sin()
            + 0.002_1 * e * e * (2.0 * m).sin(),
    ) - 70.0
}

pub fn moon(now: f64) -> Value {
    let mut k = ((julian(now) - 2_451_550.1) / 29.530_588_861).floor() + 1.0;
    while phase_time(k) > now {
        k -= 1.0;
    }
    let (new, full, next) = (phase_time(k), phase_time(k + 0.5), phase_time(k + 1.0));
    let waxing = now < full;
    // 0 new, 0.5 full, 1 new again.
    let phase = if waxing {
        0.5 * (now - new) / (full - new)
    } else {
        0.5 + 0.5 * (now - full) / (next - full)
    };
    let lit = (1.0 - (std::f64::consts::TAU * phase).cos()) / 2.0;
    let near = |t: f64| (now - t).abs() < 0.75 * DAY;
    let name = if near(new) || near(next) {
        "New moon"
    } else if near(full) {
        "Full moon"
    } else if (phase - 0.25).abs() < 0.025 {
        "First quarter"
    } else if (phase - 0.75).abs() < 0.025 {
        "Last quarter"
    } else {
        match (waxing, lit < 0.5) {
            (true, true) => "Waxing crescent",
            (true, false) => "Waxing gibbous",
            (false, false) => "Waning gibbous",
            (false, true) => "Waning crescent",
        }
    };
    let next_full = if now < full {
        full
    } else {
        phase_time(k + 1.5)
    };
    json!({ "phase": phase, "lit": lit, "name": name, "next_full": next_full, "next_new": next })
}

pub fn read(now: f64, place: &Place, guessed: bool) -> Value {
    let today = sun(now, place.lat, place.lon);
    let tomorrow = sun(now + DAY, place.lat, place.lon);
    json!({
        "now": now,
        "sunrise": today.map(|t| t.0),
        "sunset": today.map(|t| t.1),
        "next_sunrise": tomorrow.map(|t| t.0),
        "day": is_day(now, place),
        "moon": moon(now),
        "place": place.name,
        "guessed": guessed,
    })
}

/// A rough place from the time zone, so the sun works before you say where you are.
pub fn guess(root: &Path) -> Option<Place> {
    let link = fs::read_link(root.join("etc/localtime")).ok()?;
    let link = link.to_string_lossy();
    let zone = link.split("zoneinfo/").nth(1)?.to_owned();
    let info = root.join("usr/share/zoneinfo");
    let tab = fs::read_to_string(info.join("zone.tab")).ok()?;
    let find = |zone: &str| {
        tab.lines().filter(|l| !l.starts_with('#')).find_map(|l| {
            let mut f = l.split('\t').skip(1);
            let at = f.next()?;
            (f.next()? == zone).then(|| coordinates(at)).flatten()
        })
    };
    // Old names, like Asia/Calcutta, are only listed as links.
    let at = find(&zone).or_else(|| {
        let links = fs::read_to_string(info.join("tzdata.zi")).ok()?;
        links.lines().find_map(|l| {
            let mut f = l.strip_prefix("L ")?.split(' ');
            let real = f.next()?;
            (f.next()? == zone).then(|| find(real)).flatten()
        })
    })?;
    let name = zone.rsplit('/').next()?.replace('_', " ");
    Some(Place {
        name,
        lat: at.0,
        lon: at.1,
    })
}

/// `+2232+08822` or `+404251-0740023`: degrees, minutes, maybe seconds.
fn coordinates(s: &str) -> Option<(f64, f64)> {
    let split = s[1..].find(['+', '-'])? + 1;
    let one = |s: &str, degrees: usize| -> Option<f64> {
        let (sign, d) = (if s.starts_with('-') { -1.0 } else { 1.0 }, &s[1..]);
        let part = |a: usize, b: usize| d.get(a..b).and_then(|v| v.parse::<f64>().ok());
        let seconds = part(degrees + 2, degrees + 4).unwrap_or(0.0);
        Some(sign * (part(0, degrees)? + part(degrees, degrees + 2)? / 60.0 + seconds / 3600.0))
    };
    Some((one(&s[..split], 2)?, one(&s[split..], 3)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, minutes: f64) {
        assert!(
            (a - b).abs() < minutes * 60.0,
            "{} minutes apart",
            (a - b) / 60.0
        );
    }

    #[test]
    fn sun_over_chennai_and_oslo() {
        // 24 Dec 2026, 12:00 IST. Almanac: about 6:27 and 17:48 IST.
        let (up, down) = sun(1_798_093_800.0, 13.083, 80.27).unwrap();
        close(up, 1_798_073_820.0, 4.0);
        close(down, 1_798_114_680.0, 4.0);
        // Equinox: day and night nearly equal everywhere.
        let (up, down) = sun(1_774_008_000.0, 59.9, 10.7).unwrap();
        close(down - up, 12.2 * 3600.0, 12.0);
        // Tromsø in December has no sunrise, and in June no sunset.
        assert!(sun(1_798_093_800.0, 69.6, 18.9).is_none());
        let tromso = Place {
            name: String::new(),
            lat: 69.6,
            lon: 18.9,
        };
        assert!(!is_day(1_798_093_800.0, &tromso));
        assert!(is_day(1_782_000_000.0, &tromso));
    }

    #[test]
    fn known_moons() {
        // Total solar eclipse of 12 Aug 2026: new moon 17:37 UTC.
        close(
            moon(1_786_300_000.0)["next_new"].as_f64().unwrap(),
            1_786_556_220.0,
            12.0,
        );
        // Total lunar eclipse of 3 Mar 2026: full moon 11:38 UTC.
        close(
            moon(1_772_300_000.0)["next_full"].as_f64().unwrap(),
            1_772_537_880.0,
            12.0,
        );
        assert_eq!(moon(1_772_537_880.0)["name"], "Full moon");
        assert!(moon(1_772_537_880.0)["lit"].as_f64().unwrap() > 0.999);
        assert_eq!(moon(1_786_556_220.0 + 4.0 * DAY)["name"], "Waxing crescent");
    }

    #[test]
    fn places_from_time_zones() {
        assert_eq!(
            coordinates("+2232+08822").map(|c| (c.0 * 60.0).round()),
            Some(1352.0)
        );
        let ny = coordinates("+404251-0740023").unwrap();
        assert!((ny.0 - 40.714).abs() < 0.01 && (ny.1 + 74.006).abs() < 0.01);
        let root = std::env::temp_dir().join(format!("fresnel-tz-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let info = root.join("usr/share/zoneinfo");
        fs::create_dir_all(&info).unwrap();
        fs::create_dir_all(root.join("etc")).unwrap();
        fs::write(
            info.join("zone.tab"),
            "# c\nIN\t+2232+08822\tAsia/Kolkata\n",
        )
        .unwrap();
        fs::write(info.join("tzdata.zi"), "L Asia/Kolkata Asia/Calcutta\n").unwrap();
        std::os::unix::fs::symlink(
            "../usr/share/zoneinfo/Asia/Calcutta",
            root.join("etc/localtime"),
        )
        .unwrap();
        let p = guess(&root).unwrap();
        assert_eq!(p.name, "Calcutta");
        assert!((p.lon - 88.37).abs() < 0.01);
    }
}
