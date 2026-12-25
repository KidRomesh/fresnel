//! One look at the machine: load, heat, memory, fan and battery.
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

fn text(p: impl AsRef<Path>) -> Option<String> {
    fs::read_to_string(p).ok().map(|s| s.trim().to_owned())
}

fn number(p: impl AsRef<Path>) -> Option<u64> {
    text(p)?.parse().ok()
}

fn entries(dir: PathBuf) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .collect();
    all.sort();
    all
}

/// Highest reading of one kind (`temp`, `fan`) from a sensor chip.
fn highest(chip: &Path, kind: &str) -> Option<u64> {
    entries(chip.to_owned())
        .iter()
        .filter(|f| {
            let n = f.file_name().unwrap_or_default().to_string_lossy();
            n.starts_with(kind) && n.ends_with("_input")
        })
        .filter_map(number)
        .max()
}

/// Everything, as the widget wants it. `root` is `/`, except in tests.
pub fn read(root: &Path) -> Value {
    let chips = entries(root.join("sys/class/hwmon"));
    let heat = |names: &[&str]| {
        chips
            .iter()
            .filter(|c| text(c.join("name")).is_some_and(|n| names.contains(&n.as_str())))
            .find_map(|c| highest(c, "temp"))
            .map(|t| t as f64 / 1000.0)
    };
    json!({
        "host": text(root.join("proc/sys/kernel/hostname")).unwrap_or_default(),
        "cpu": cpu(root, heat(&["k10temp", "zenpower", "coretemp"]).or_else(|| zone(root))),
        "gpu": gpu(root, heat(&["amdgpu"])),
        "mem": memory(root),
        "fan": chips.iter().filter_map(|c| highest(c, "fan")).max(),
        "battery": battery(root),
        "disk": disk(root),
    })
}

fn zone(root: &Path) -> Option<f64> {
    number(root.join("sys/class/thermal/thermal_zone0/temp")).map(|t| t as f64 / 1000.0)
}

/// Counters since start-up; the widget works out the load between two looks.
fn cpu(root: &Path, temp: Option<f64>) -> Value {
    let stat = text(root.join("proc/stat")).unwrap_or_default();
    let n: Vec<u64> = stat
        .lines()
        .next()
        .unwrap_or_default()
        .split_whitespace()
        .skip(1)
        .take(8)
        .filter_map(|v| v.parse().ok())
        .collect();
    let total: u64 = n.iter().sum();
    let idle = n.get(3).unwrap_or(&0) + n.get(4).unwrap_or(&0);
    json!({ "busy": total - idle, "total": total, "temp": temp })
}

fn memory(root: &Path) -> Value {
    let info = text(root.join("proc/meminfo")).unwrap_or_default();
    let get = |key: &str| -> u64 {
        info.lines()
            .find_map(|l| l.strip_prefix(key)?.split_whitespace().next()?.parse().ok())
            .unwrap_or(0)
            * 1024
    };
    let total = get("MemTotal:");
    json!({ "used": total.saturating_sub(get("MemAvailable:")), "total": total })
}

/// The disk your files are on.
fn disk(root: &Path) -> Value {
    if root != Path::new("/") {
        return json!({});
    }
    let home = std::env::var_os("HOME").unwrap_or_else(|| "/".into());
    let mut c = Command::new("df");
    c.args(["-Pk", "--"]).arg(home);
    c.output()
        .ok()
        .and_then(|o| parse_df(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or_else(|| json!({}))
}

fn parse_df(text: &str) -> Option<Value> {
    // Device names may have spaces, so count from the percent sign.
    let words: Vec<&str> = text.lines().nth(1)?.split_whitespace().collect();
    let at = words.iter().position(|w| w.ends_with('%'))?;
    let n = |back: usize| words.get(at.checked_sub(back)?)?.parse::<u64>().ok();
    let (used, free) = (n(2)? * 1024, n(1)? * 1024);
    Some(json!({ "used": used, "total": used + free }))
}

fn battery(root: &Path) -> Value {
    entries(root.join("sys/class/power_supply"))
        .iter()
        // A mouse has a battery too, but its scope says "Device".
        .find(|s| {
            text(s.join("type")).as_deref() == Some("Battery")
                && text(s.join("scope")).as_deref() != Some("Device")
        })
        .and_then(|s| {
            let level = number(s.join("capacity"))?;
            let charging = text(s.join("status")).as_deref() == Some("Charging");
            Some(json!({ "level": level, "charging": charging }))
        })
        .unwrap_or_else(|| json!({}))
}

fn gpu(root: &Path, amd_heat: Option<f64>) -> Value {
    let nvidia = entries(root.join("sys/bus/pci/devices"))
        .into_iter()
        .find(|d| {
            text(d.join("vendor")).as_deref() == Some("0x10de")
                && text(d.join("class")).is_some_and(|c| c.starts_with("0x03"))
        });
    if let Some(card) = nvidia {
        // Asking the card anything would wake it, and that costs battery.
        if text(card.join("power/runtime_status")).as_deref() != Some("active") {
            return json!({ "state": "asleep" });
        }
        return ask_nvidia().unwrap_or_else(|| json!({ "state": "none" }));
    }
    entries(root.join("sys/class/drm"))
        .iter()
        .find_map(|c| number(c.join("device/gpu_busy_percent")))
        .map_or_else(
            || json!({ "state": "none" }),
            |use_| json!({ "state": "on", "use": use_, "temp": amd_heat }),
        )
}

fn ask_nvidia() -> Option<Value> {
    let mut child = Command::new("nvidia-smi")
        .args([
            "--query-gpu=utilization.gpu,temperature.gpu",
            "--format=csv,noheader,nounits",
        ])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    for _ in 0..100 {
        if child.try_wait().ok()?.is_some() {
            let out = child.wait_with_output().ok()?;
            return parse_nvidia(&String::from_utf8_lossy(&out.stdout));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = child.kill();
    let _ = child.wait();
    None
}

fn parse_nvidia(line: &str) -> Option<Value> {
    let mut n = line
        .lines()
        .next()?
        .split(',')
        .map(|v| v.trim().parse::<f64>().ok());
    Some(json!({ "state": "on", "use": n.next()??, "temp": n.next().flatten() }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_disk() {
        let out = "Filesystem 1024-blocks Used Available Capacity Mounted on\nmy disk 1000 600 300 67% /home\n";
        let want = json!({ "used": 600 * 1024, "total": 900 * 1024 });
        assert_eq!(parse_df(out), Some(want));
        assert_eq!(parse_df("df: no\n"), None);
    }

    #[test]
    fn reads_a_laptop() {
        let root = std::env::temp_dir().join(format!("fresnel-vitals-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let put = |p: &str, v: &str| {
            let f = root.join(p);
            fs::create_dir_all(f.parent().unwrap()).unwrap();
            fs::write(f, v).unwrap();
        };
        put("proc/stat", "cpu  100 0 50 800 50 0 0 0 0 0\ncpu0 1 2 3\n");
        put(
            "proc/meminfo",
            "MemTotal: 1000 kB\nMemFree: 10 kB\nMemAvailable: 400 kB\n",
        );
        put("proc/sys/kernel/hostname", "lizzie\n");
        put("sys/class/hwmon/hwmon0/name", "k10temp\n");
        put("sys/class/hwmon/hwmon0/temp1_input", "62125\n");
        put("sys/class/hwmon/hwmon1/name", "asus\n");
        put("sys/class/hwmon/hwmon1/fan1_input", "2400\n");
        put("sys/class/hwmon/hwmon1/fan2_input", "2600\n");
        put("sys/class/power_supply/AC/type", "Mains");
        put("sys/class/power_supply/a-mouse/type", "Battery");
        put("sys/class/power_supply/a-mouse/scope", "Device");
        put("sys/class/power_supply/a-mouse/capacity", "7");
        put("sys/class/power_supply/BAT1/type", "Battery");
        put("sys/class/power_supply/BAT1/capacity", "80");
        put("sys/class/power_supply/BAT1/status", "Charging");
        put("sys/bus/pci/devices/0000:01:00.0/vendor", "0x10de");
        put("sys/bus/pci/devices/0000:01:00.0/class", "0x030000");
        put(
            "sys/bus/pci/devices/0000:01:00.0/power/runtime_status",
            "suspended",
        );
        let v = read(&root);
        assert_eq!(v["host"], "lizzie");
        assert_eq!(
            (&v["cpu"]["busy"], &v["cpu"]["total"]),
            (&json!(150), &json!(1000))
        );
        assert_eq!(v["cpu"]["temp"], 62.125);
        assert_eq!(
            v["mem"],
            json!({ "used": 600 * 1024, "total": 1000 * 1024 })
        );
        assert_eq!(v["fan"], 2600);
        assert_eq!(v["battery"], json!({ "level": 80, "charging": true }));
        assert_eq!(v["gpu"], json!({ "state": "asleep" }));
        // Nothing there at all is fine too.
        let v = read(Path::new("/nonexistent"));
        assert_eq!(
            (&v["gpu"]["state"], &v["battery"]),
            (&json!("none"), &json!({}))
        );
    }

    #[test]
    fn reads_nvidia() {
        assert_eq!(
            parse_nvidia("61, 58\n"),
            Some(json!({ "state": "on", "use": 61.0, "temp": 58.0 }))
        );
        assert_eq!(parse_nvidia("No devices were found\n"), None);
    }
}
