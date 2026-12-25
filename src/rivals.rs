//! Other shells. Two of them can't share one desktop, so while Fresnel is on
//! the other one rests, and it comes back when Fresnel goes. Their own
//! settings are never touched: only how they start is noted and undone.
use crate::ini::Ini;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

const STOCK: &str = "org.kde.plasma.desktop";
const PLASMA: &str = "plasma-plasmashell.service";
/// Programs that draw a bar, a dock or a whole shell.
const KNOWN: [(&str, &str); 9] = [
    ("waybar", "Waybar"),
    ("latte-dock", "Latte Dock"),
    ("plank", "Plank"),
    ("cairo-dock", "Cairo-Dock"),
    ("eww", "Eww"),
    ("ags", "AGS"),
    ("dms", "DankMaterialShell"),
    ("hyprpanel", "HyprPanel"),
    ("skwd-walld", "skwd"),
];
/// Services that count even while their program isn't running.
const SERVICES: [(&str, &str); 1] = [("skwd-daemon.service", "skwd")];

/// One other shell, and all that is needed to bring it back.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Rival {
    pub name: String,
    /// The systemd user service it runs in, if it has one of its own.
    unit: Option<String>,
    /// How that service was kept from starting: `disabled` or `masked`.
    #[serde(default)]
    kept: Option<String>,
    /// The command line, for one that was simply started.
    command: Vec<String>,
    folder: PathBuf,
    env: Vec<(String, String)>,
    #[serde(skip)]
    pid: u32,
}

#[derive(Serialize, Deserialize, Default, Debug)]
pub struct Rested {
    pub rivals: Vec<Rival>,
    /// The layout package Plasma's own shell was told to use instead of KDE's.
    package: Option<String>,
    /// Plasma's own shell wasn't running, and maybe wasn't allowed to.
    plasma_off: bool,
    plasma_masked: bool,
}

impl Rested {
    /// Add what an interrupted earlier try had noted.
    pub fn merge(&mut self, old: Rested) {
        for r in old.rivals {
            if !self.rivals.iter().any(|n| n.name == r.name) {
                self.rivals.push(r);
            }
        }
        self.package = self.package.take().or(old.package);
        self.plasma_off |= old.plasma_off;
        self.plasma_masked |= old.plasma_masked;
    }
    /// For a report: what rests and how, without anybody's paths.
    pub fn about(&self) -> String {
        let mut lines: Vec<String> = self
            .rivals
            .iter()
            .map(|r| {
                let unit = r.unit.as_deref().unwrap_or("started by hand");
                let now = r
                    .unit
                    .as_deref()
                    .map_or(String::new(), |u| say(&["is-active", u]));
                format!(
                    "  {}: {unit}, {}, now {now}",
                    r.name,
                    r.kept.as_deref().unwrap_or("only stopped")
                )
            })
            .collect();
        if let Some(p) = &self.package {
            lines.push(format!("  Plasma was set up for {p}"));
        }
        if self.plasma_off {
            lines.push("  Plasma's own shell was off".into());
        }
        lines.join("\n")
    }
    pub fn is_empty(&self) -> bool {
        self.rivals.is_empty() && self.package.is_none() && !self.plasma_off
    }
    /// Can they come back while Fresnel stays? Not when Plasma's own shell was
    /// set up for them: that is one or the other.
    pub fn may_wake(&self) -> bool {
        self.package.is_none() && !self.plasma_off
    }
    /// What to call them in a sentence.
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for r in &self.rivals {
            if !names.contains(&r.name) {
                names.push(r.name.clone());
            }
        }
        if names.is_empty()
            && let Some(p) = &self.package
        {
            names.push(title(p.trim_end_matches(".desktop")));
        }
        if names.is_empty() && self.plasma_off {
            names.push("Another shell".into());
        }
        names
    }
}

fn proc() -> PathBuf {
    std::env::var_os("FRESNEL_TEST_PROC").map_or_else(|| "/proc".into(), PathBuf::from)
}

fn title(s: &str) -> String {
    let word = s.rsplit(['/', '.']).next().unwrap_or(s);
    let word = word.trim_end_matches("-shell").replace(['-', '_'], " ");
    let mut c = word.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// What a command line is, if it is a shell we know.
fn recognise(argv: &[String]) -> Option<String> {
    let base = |s: &String| {
        s.rsplit('/')
            .next()
            .unwrap_or_default()
            .trim_start_matches('.')
            .trim_end_matches("-wrapped")
            .to_owned()
    };
    let mut program = base(argv.first()?);
    let mut rest = &argv[1..];
    // Scripts show up as their interpreter first.
    if ["python", "bash", "sh", "gjs", "node", "bun"]
        .iter()
        .any(|i| program.starts_with(i) && program.len() < i.len() + 6)
        && let Some(script) = rest.iter().position(|a| !a.starts_with('-'))
    {
        program = base(&rest[script]);
        rest = &rest[script + 1..];
    }
    if program == "quickshell" || program == "qs" {
        // `qs ipc call …` only talks to a running one.
        let words = ["ipc", "list", "log", "kill", "msg"];
        if rest.iter().any(|a| words.contains(&a.as_str())) {
            return None;
        }
        let after = |short: &str, long: &str| {
            rest.iter().enumerate().find_map(|(i, a)| {
                if a == short || a == long {
                    return rest.get(i + 1).cloned();
                }
                a.strip_prefix(&format!("{long}=")).map(str::to_owned)
            })
        };
        let name = after("-c", "--config").or_else(|| {
            let p = after("-p", "--path")?;
            let p = Path::new(p.trim_end_matches('/'));
            // …/quickshell/caelestia/shell.qml: the folder has the name.
            let p = if p.extension().is_some() {
                p.parent()?
            } else {
                p
            };
            Some(p.file_name()?.to_string_lossy().into_owned())
        });
        return Some(match name.as_deref() {
            None | Some("quickshell" | "shell") => "Quickshell".into(),
            Some(n) => title(n),
        });
    }
    if program == "caelestia" && rest.first().is_some_and(|a| a == "shell") {
        // The same shell, started by its own command.
        let only_talks = rest.iter().skip(1).any(|a| !a.starts_with('-'));
        return (!only_talks).then(|| "Caelestia".into());
    }
    KNOWN
        .iter()
        .find(|k| k.0 == program)
        .map(|k| k.1.to_owned())
}

/// The service a process lives in, from `/proc/PID/cgroup`.
fn service(cgroup: &str) -> Option<String> {
    let path = cgroup.lines().next_back()?.rsplit(':').next()?;
    path.split('/')
        .rev()
        .find(|p| p.ends_with(".service"))
        .filter(|u| !u.starts_with("user@") && !u.starts_with("plasma-"))
        .map(str::to_owned)
}

fn say(args: &[&str]) -> String {
    Command::new("systemctl")
        .arg("--user")
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_default()
}

fn told(args: &[&str]) -> bool {
    let mut c = Command::new("systemctl");
    c.arg("--user").args(args);
    crate::plasma::run(c, Duration::from_secs(20)).is_ok()
}

/// Started by hand from a terminal, a shell sits in the terminal's service.
/// Those are made on the spot, and stopping one would close the terminal.
fn its_own(unit: &str) -> bool {
    say(&["show", "-p", "Transient", "--value", unit]) == "no"
}

fn processes() -> Vec<(u32, Vec<String>)> {
    use std::os::unix::fs::MetadataExt;
    let me = fs::metadata("/proc/self").map(|m| m.uid()).ok();
    fs::read_dir(proc())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let pid = e.file_name().to_str()?.parse().ok()?;
            if e.metadata().ok().map(|m| m.uid()) != me {
                return None;
            }
            let line = fs::read(e.path().join("cmdline")).ok()?;
            let argv: Vec<String> = line
                .split(|b| *b == 0)
                .map(|a| String::from_utf8_lossy(a).into_owned())
                .collect();
            let end = argv.iter().rposition(|a| !a.is_empty())? + 1;
            Some((pid, argv[..end].to_vec()))
        })
        .collect()
}

/// Who else is running this desktop?
pub fn find(views: &Path) -> Rested {
    let mut rivals: Vec<Rival> = Vec::new();
    for (pid, command) in processes() {
        let Some(name) = recognise(&command) else {
            continue;
        };
        let dir = proc().join(pid.to_string());
        let unit = fs::read_to_string(dir.join("cgroup"))
            .ok()
            .and_then(|c| service(&c))
            .filter(|u| its_own(u));
        if unit.is_some() && rivals.iter().any(|r| r.unit == unit) {
            continue;
        }
        // Enough to start it the same way: its own switches and where Qt looks.
        let env = fs::read(dir.join("environ"))
            .unwrap_or_default()
            .split(|b| *b == 0)
            .filter_map(|l| {
                let (k, v) = std::str::from_utf8(l).ok()?.split_once('=')?;
                let wanted = ["QS_", "CAELESTIA_", "QML", "QT_", "QSG_"];
                (k == "PATH" || wanted.iter().any(|w| k.starts_with(w)))
                    .then(|| (k.to_owned(), v.to_owned()))
            })
            .collect();
        rivals.push(Rival {
            name,
            unit,
            kept: None,
            command,
            folder: fs::read_link(dir.join("cwd")).unwrap_or_else(|_| "/".into()),
            env,
            pid,
        });
    }
    // A process that is only a child of one we have needs no second mention.
    if rivals.iter().any(|r| r.unit.is_some()) {
        let named: Vec<String> = rivals
            .iter()
            .filter(|r| r.unit.is_some())
            .map(|r| r.name.clone())
            .collect();
        rivals.retain(|r| r.unit.is_some() || !named.contains(&r.name));
    }
    for (unit, name) in SERVICES {
        let there =
            say(&["is-enabled", unit]) == "enabled" || say(&["is-active", unit]) == "active";
        if there && !rivals.iter().any(|r| r.unit.as_deref() == Some(unit)) {
            rivals.push(Rival {
                name: name.into(),
                unit: Some(unit.into()),
                kept: None,
                command: Vec::new(),
                folder: "/".into(),
                env: Vec::new(),
                pid: 0,
            });
        }
    }
    let package = Ini::load(views)
        .ok()
        .and_then(|v| v.get("[Shell]", "ShellPackage"))
        .filter(|p| !p.is_empty() && p != STOCK);
    let masked = say(&["is-enabled", PLASMA]) == "masked";
    Rested {
        // Without any other shell, a stopped plasmashell is just a hiccup.
        plasma_off: (masked || !rivals.is_empty()) && !crate::plasma::shell_running(),
        plasma_masked: masked,
        rivals,
        package,
    }
}

fn gone(pid: u32) -> bool {
    !proc().join(pid.to_string()).exists()
}

fn end(pid: u32) {
    if pid < 2 {
        return;
    }
    for signal in ["-TERM", "-KILL"] {
        let _ = Command::new("kill")
            .args([signal, &pid.to_string()])
            .stderr(Stdio::null())
            .status();
        for _ in 0..30 {
            if gone(pid) {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

/// Stop them, and keep them from starting at login. `note` writes down the way
/// back before each step that changes something.
pub fn rest(
    found: &mut Rested,
    views: &Path,
    mut note: impl FnMut(&Rested) -> Result<()>,
) -> Result<()> {
    note(found)?;
    for i in 0..found.rivals.len() {
        if found.rivals[i].kept.is_some() {
            continue;
        }
        if let Some(unit) = found.rivals[i].unit.clone() {
            let how = if say(&["is-enabled", &unit]) == "enabled" {
                "disabled"
            } else {
                "masked"
            };
            found.rivals[i].kept = Some(how.into());
            note(found)?;
            told(&["stop", &unit]);
            told(&[if how == "disabled" { "disable" } else { "mask" }, &unit]);
        } else {
            end(found.rivals[i].pid);
        }
    }
    if found.package.is_some() {
        if crate::plasma::shell_running() {
            crate::plasma::pause_shell()?;
        }
        let mut v = Ini::load(views)?;
        v.unset("[Shell]", "ShellPackage");
        if v.group_lines("[Shell]").is_some_and(|l| l.is_empty()) {
            v.put_group("[Shell]", None);
        }
        v.save(views)?;
    }
    if found.plasma_masked {
        told(&["unmask", PLASMA]);
    }
    if !crate::plasma::shell_running() {
        crate::plasma::start_shell()?;
        for _ in 0..60 {
            if crate::plasma::hung().is_ok_and(|h| !h.is_empty()) {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(300));
        }
        anyhow::bail!("Plasma's own shell didn't start");
    }
    Ok(())
}

/// Put everything back the way `rest` found it. Goes on when a step fails:
/// from a text console only the part for the next login can work.
pub fn bring_back(rested: &Rested, views: &Path) -> Result<()> {
    if rested.package.is_some() || rested.plasma_off {
        // Whatever goes wrong here, the other shell must still start below.
        let live = crate::plasma::shell_running();
        if live {
            let _ = crate::plasma::pause_shell();
        }
        if let Some(p) = &rested.package
            && let Ok(mut v) = Ini::load(views)
        {
            v.set("[Shell]", "ShellPackage", p);
            let _ = v.save(views);
        }
        if rested.plasma_masked {
            told(&["mask", PLASMA]);
        } else if live && !rested.plasma_off {
            let _ = crate::plasma::start_shell();
        }
    }
    let mut stuck: Vec<&str> = Vec::new();
    for r in &rested.rivals {
        if let Some(unit) = &r.unit {
            let free = match r.kept.as_deref() {
                Some("disabled") => told(&["enable", unit]),
                Some(_) => told(&["unmask", unit]),
                None => continue,
            };
            if !free {
                stuck.push(&r.name);
            }
            told(&["reset-failed", unit]);
            told(&["start", unit]);
        } else if !r.command.is_empty() {
            let mut c = Command::new("systemd-run");
            c.args(["--user", "--collect", "--quiet"])
                .arg(format!("--working-directory={}", r.folder.display()));
            for (k, v) in &r.env {
                c.arg(format!("--setenv={k}={v}"));
            }
            c.arg("--").args(&r.command);
            // It may well start by itself at the next login.
            let _ = crate::plasma::run(c, Duration::from_secs(10));
        }
    }
    if !stuck.is_empty() {
        anyhow::bail!("{} couldn't be switched back on", stuck.join(" and "));
    }
    Ok(())
}

/// Some are started at login in ways we can't see. End those again.
pub fn hush(rested: &Rested) {
    for (pid, command) in processes() {
        if recognise(&command).is_some_and(|n| rested.rivals.iter().any(|r| r.name == n)) {
            end(pid);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_a_shell_when_it_sees_one() {
        let is = |s: &str| recognise(&s.split(' ').map(str::to_owned).collect::<Vec<_>>());
        let some = |s: &str| Some(s.to_owned());
        assert_eq!(is("qs -c caelestia -n -d"), some("Caelestia"));
        assert_eq!(
            is("/usr/bin/quickshell -n -p /home/x/.config/quickshell/caelestia/shell.qml"),
            some("Caelestia")
        );
        assert_eq!(
            is("/usr/bin/.quickshell-wrapped --config=noctalia-shell"),
            some("Noctalia")
        );
        assert_eq!(is("quickshell"), some("Quickshell"));
        assert_eq!(is("python3 /usr/bin/caelestia shell -d"), some("Caelestia"));
        assert_eq!(is("waybar"), some("Waybar"));
        // Tools that only talk to one, editors, and everything else.
        for s in [
            "qs -c caelestia ipc call drawers toggle",
            "caelestia shell drawers toggle",
            "caelestia wallpaper -f a.png",
            "nano waybar",
            "python3 waybar.py",
            "plasmashell --no-respawn",
            "bash",
            "/home/x/.local/state/fresnel/keeper watch",
        ] {
            assert_eq!(is(s), None, "{s}");
        }
    }

    #[test]
    fn finds_the_service() {
        let at = |p: &str| {
            service(&format!(
                "0::/user.slice/user-1000.slice/user@1000.service/{p}\n"
            ))
        };
        assert_eq!(
            at("session.slice/caelestia-shell.service").as_deref(),
            Some("caelestia-shell.service")
        );
        assert_eq!(
            at("app.slice/app-caelestiashell@autostart.service").as_deref(),
            Some("app-caelestiashell@autostart.service")
        );
        assert_eq!(at("app.slice/app-org.kde.konsole-4242.scope"), None);
        assert_eq!(at("session.slice/plasma-plasmashell.service"), None);
        assert_eq!(service("0::/user.slice/session-2.scope"), None);
    }
}
