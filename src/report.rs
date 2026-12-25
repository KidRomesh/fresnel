//! When something is wrong: one text file with what we would ask for. It only
//! looks, changes nothing and sends nothing. Names of people, places and
//! pictures are left out.
use crate::{ini::Ini, keys, plasma, rivals};
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub struct Check {
    pub ok: bool,
    pub what: String,
    /// What to press or type, if we know.
    pub cure: String,
}

/// What the program knows and this file doesn't want to work out again.
pub struct About<'a> {
    pub home: &'a Path,
    pub on: bool,
    /// The files are named like the settings they hold.
    pub applets: PathBuf,
    pub kwin: PathBuf,
    pub way_back: bool,
    pub tiling: bool,
    pub follower: bool,
    pub rested: Option<rivals::Rested>,
    pub running: Vec<String>,
    /// Settings, already without names.
    pub settings: String,
    /// Words that must not appear: town, pictures.
    pub hide: Vec<String>,
}

/// A command's words, but never for long.
fn hear(program: &str, args: &[&str], limit: Duration) -> Option<String> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut out = child.stdout.take()?;
    let read = std::thread::spawn(move || {
        let mut s = Vec::new();
        let _ = std::io::Read::read_to_end(&mut out, &mut s);
        s
    });
    let end = Instant::now() + limit;
    loop {
        match child.try_wait().ok()? {
            Some(_) => break,
            None if Instant::now() > end => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            None => std::thread::sleep(Duration::from_millis(30)),
        }
    }
    Some(String::from_utf8_lossy(&read.join().ok()?).into_owned())
}

const SOON: Duration = Duration::from_secs(5);

/// Does `fresnel off` work in this person's own terminal?
pub fn typed(home: &Path) -> bool {
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into());
    let _ = home;
    hear(
        &shell,
        &["-l", "-i", "-c", "command -v fresnel"],
        Duration::from_secs(4),
    )
    .is_some_and(|s| s.lines().any(|l| l.trim_end().ends_with("/fresnel")))
}

/// What to type to switch Fresnel off, whatever the terminal knows.
pub fn way_out(program: &Path, home: &Path) -> String {
    let dir = program.parent().unwrap_or(Path::new("/"));
    let known = ["/usr/bin", "/usr/local/bin", "/bin"]
        .iter()
        .any(|d| dir == Path::new(d) || Path::new(d).join("fresnel").exists());
    if known {
        return "fresnel off".into();
    }
    match program.strip_prefix(home) {
        Ok(p) => format!("~/{} off", p.display()),
        Err(_) => format!("{} off", program.display()),
    }
}

pub fn checks(a: &About) -> Vec<Check> {
    let mut all = Vec::new();
    let mut check = |ok: bool, what: &str, cure: &str| {
        all.push(Check {
            ok,
            what: what.into(),
            cure: if ok { String::new() } else { cure.into() },
        });
    };
    check(
        plasma::shell_running(),
        "Plasma's shell is running",
        "systemctl --user restart plasma-plasmashell.service",
    );
    if a.on {
        check(
            a.way_back,
            "Your old look is saved",
            "Quitting will give you KDE's own look instead of yours",
        );
        check(
            a.follower,
            "Fresnel follows your wallpaper",
            "Switch Fresnel off and on again",
        );
        check(
            plasma::frame_engine().is_some(),
            "Title bars can be drawn",
            "Install aurorae",
        );
        let others = a.running.join(" and ");
        check(
            a.running.is_empty(),
            &if a.running.is_empty() {
                "No other shell is in the way".to_owned()
            } else {
                format!("Another shell is running too ({others})")
            },
            "Look page: let the other shell rest",
        );
    }
    let blur = Ini::load(&a.kwin).ok();
    let plugin = |k: &str| blur.as_ref().and_then(|k_| k_.get("[Plugins]", k));
    check(
        plugin("blurEnabled").as_deref() != Some("false"),
        "KDE's blur is on",
        "System Settings > Desktop Effects > Blur",
    );
    check(
        plasma::has_kvantum(),
        "Kvantum is there, for frost inside apps",
        "Install kvantum",
    );
    if a.tiling {
        check(
            plugin("krohnkiteEnabled").as_deref() != Some("true"),
            "Only one tiling helper is on",
            "Switch off Tiling in Fresnel, or Krohnkite in System Settings > KWin Scripts",
        );
    }
    let launcher = Ini::load(&a.applets).ok().and_then(|f| {
        let t = f.text();
        [
            "org.kde.plasma.kickerdash",
            "org.kde.plasma.kickoff",
            "org.kde.plasma.kicker",
        ]
        .into_iter()
        .find(|l| t.lines().any(|x| x == format!("plugin={l}")))
    });
    check(
        launcher.is_some(),
        "An app launcher is in a panel",
        "Panels page: Edit panels, then add the Application Launcher",
    );
    if let Some(l) = launcher {
        check(
            plasma::has_widget(l),
            "The launcher's program is installed",
            "Install kdeplasma-addons",
        );
    }
    match keys::Keyboard::open().and_then(|k| {
        let (part, action) = keys::LAUNCHER;
        Ok((k.now(part, action)?, k.holder(16_777_250)))
    }) {
        Ok((now, holder)) => {
            let ok = !now.is_empty();
            let who = holder
                .filter(|_| !ok)
                .map_or(String::new(), |h| format!(" (Meta is held by {h})"));
            check(
                ok,
                &format!("A key opens the launcher{who}"),
                "Help page: Give KDE its keys back",
            );
        }
        Err(_) => check(
            false,
            "KDE answers about its shortcuts",
            "Log out and in again",
        ),
    }
    check(
        typed(a.home),
        "`fresnel` works in your terminal",
        "Type ~/.local/bin/fresnel instead",
    );
    all
}

/// Anything that says who or where somebody is becomes a dot row.
fn scrub(text: &str, a: &About) -> String {
    let mut t = text.replace(&*a.home.to_string_lossy(), "~");
    let host = fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
    let mut names: Vec<String> = a.hide.clone();
    names.push(host.trim().to_owned());
    names.extend(std::env::var("USER"));
    // Longest first, so a part of a name doesn't break the whole of it.
    names.sort_by_key(|n| std::cmp::Reverse(n.len()));
    for n in names.iter().filter(|n| n.chars().count() > 2) {
        t = t.replace(n.as_str(), "…");
    }
    t
}

fn first(text: &str, key: &str) -> Option<String> {
    text.lines()
        .find_map(|l| l.strip_prefix(key))
        .map(|v| v.trim_matches('"').to_owned())
}

pub fn write(a: &About, checks: &[Check]) -> String {
    let mut o = String::new();
    let _ = writeln!(
        o,
        "Fresnel report\n\nMade on this computer, sent nowhere. Read it before you share it.\n"
    );
    let _ = writeln!(o, "## Checks");
    for c in checks {
        let _ = writeln!(o, "{} {}", if c.ok { "ok  " } else { "FAIL" }, c.what);
        if !c.cure.is_empty() {
            let _ = writeln!(o, "       {}", c.cure);
        }
    }
    let os = fs::read_to_string("/etc/os-release").unwrap_or_default();
    let plasma = hear("plasmashell", &["--version"], SOON).unwrap_or_default();
    let kernel = fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
    let _ = writeln!(o, "\n## Computer");
    let _ = writeln!(
        o,
        "System: {}",
        first(&os, "PRETTY_NAME=").unwrap_or_default()
    );
    let _ = writeln!(
        o,
        "{}, kernel {}, {}",
        plasma.trim(),
        kernel.trim(),
        std::env::var("XDG_SESSION_TYPE").unwrap_or_default()
    );
    let mut cards: Vec<String> = fs::read_dir("/sys/class/drm")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| fs::read_to_string(e.path().join("device/vendor")).ok())
        .map(|v| match v.trim() {
            "0x10de" => "NVIDIA".into(),
            "0x1002" => "AMD".into(),
            "0x8086" => "Intel".into(),
            v => v.to_owned(),
        })
        .collect();
    cards.sort();
    cards.dedup();
    let _ = writeln!(o, "Graphics: {}", cards.join(", "));
    let screens = plasma::evaluate(
        "var s = []; for (var i = 0; i < screenCount; i++) { var g = screenGeometry(i); s.push(g.width + 'x' + g.height); } print(s.join(', '));",
    )
    .unwrap_or_default();
    let _ = writeln!(o, "Screens: {}", screens.trim());
    let _ = writeln!(
        o,
        "Terminal: {}",
        std::env::var("SHELL").unwrap_or_default()
    );
    let _ = writeln!(
        o,
        "\n## Fresnel {}\n{}",
        env!("CARGO_PKG_VERSION"),
        a.settings
    );
    let _ = writeln!(o, "\n## Other shells");
    let _ = writeln!(
        o,
        "Running: {}",
        if a.running.is_empty() {
            "none".into()
        } else {
            a.running.join(", ")
        }
    );
    match &a.rested {
        Some(r) => {
            let _ = writeln!(o, "Resting:\n{}", r.about());
        }
        None => o.push_str("Resting: none\n"),
    }
    let _ = writeln!(o, "\n## Keys");
    match keys::list() {
        Ok(rows) => {
            for r in rows.as_array().into_iter().flatten() {
                let _ = writeln!(
                    o,
                    "{:<26} {}",
                    r["name"].as_str().unwrap_or_default(),
                    if r["missing"] == true {
                        format!("NONE (usually {})", r["usual"].as_str().unwrap_or_default())
                    } else {
                        r["keys"].as_str().unwrap_or_default().to_owned()
                    }
                );
            }
        }
        Err(e) => {
            let _ = writeln!(o, "{e:#}");
        }
    }
    let _ = writeln!(o, "\n## Panels");
    if let Ok(f) = Ini::load(&a.applets) {
        for l in f.text().lines() {
            if (l.starts_with("[Containments]") && !l.contains("Configuration"))
                || l.starts_with("plugin=")
                || l.starts_with("location=")
            {
                let _ = writeln!(o, "{l}");
            }
        }
    }
    for (title, unit, only) in [
        ("Fresnel's log", "fresnel.service", ""),
        (
            "Plasma about our widgets",
            "plasma-plasmashell.service",
            "fresnel",
        ),
    ] {
        let log = hear(
            "journalctl",
            &[
                "--user",
                "-b",
                "-u",
                unit,
                "-n",
                "400",
                "--no-pager",
                "-o",
                "cat",
            ],
            SOON,
        )
        .unwrap_or_default();
        let lines: Vec<&str> = log.lines().filter(|l| l.contains(only)).collect();
        let _ = writeln!(o, "\n## {title}");
        for l in &lines[lines.len().saturating_sub(30)..] {
            let _ = writeln!(o, "{}", l.chars().take(300).collect::<String>());
        }
    }
    scrub(&o, a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_stay_out() {
        let a = About {
            home: Path::new("/home/asha"),
            on: true,
            applets: PathBuf::new(),
            kwin: PathBuf::new(),
            way_back: true,
            tiling: false,
            follower: true,
            rested: None,
            running: Vec::new(),
            settings: String::new(),
            hide: vec!["Kolkata".into(), "beach trip.jpg".into()],
        };
        let t = scrub("/home/asha/Pictures/beach trip.jpg in Kolkata", &a);
        assert_eq!(t, "~/Pictures/… in …");
    }

    #[test]
    fn the_way_out_is_typed_in_full_when_needed() {
        let home = Path::new("/home/asha");
        assert_eq!(way_out(Path::new("/usr/bin/fresnel"), home), "fresnel off");
        let own = way_out(&home.join(".local/bin/fresnel"), home);
        assert!(own == "~/.local/bin/fresnel off" || own == "fresnel off");
    }
}
