//! Where notifications pop up. KDE centres them over the panel with the tray,
//! but never checks that they stay on the screen: with a short panel in a
//! corner, the close button ends up outside. So we name the corner instead,
//! unless you chose a place yourself.
use crate::ini::Ini;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

const GROUP: &str = "[Notifications]";
const KEY: &str = "PopupPosition";
/// KDE's own default, the one that centres.
const LOOSE: &str = "CloseToWidget";

/// What we asked for, and what stood there before.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Moved {
    pub to: String,
    pub before: Option<String>,
}

/// The place that fits a tray on a short panel. None: KDE gets it right.
pub fn corner(applets: &Ini, views: &Ini) -> Option<&'static str> {
    let groups = applets.groups();
    let tray = groups.iter().find(|g| {
        g.contains("][Applets][")
            && applets.get(g, "plugin").as_deref() == Some("org.kde.plasma.systemtray")
    })?;
    let panel = tray.split("[Applets]").next()?;
    let id = panel.strip_prefix("[Containments][")?.strip_suffix(']')?;
    let view = format!("[PlasmaViews][Panel {id}]");
    let is = |k: &str| views.get(&view, k);
    // 0 is a panel along the whole edge, which has room for a notification.
    if is("panelLengthMode").is_none_or(|m| m == "0") {
        return None;
    }
    // Qt's alignment: 1 left, 2 right, anything else the middle.
    let side = is("alignment").and_then(|a| a.parse::<u32>().ok());
    let left = side.is_some_and(|a| a & 1 != 0);
    let right = side.is_some_and(|a| a & 2 != 0);
    match applets.get(panel, "location").as_deref() {
        Some("3") if left => Some("TopLeft"),
        Some("3") if right => Some("TopRight"),
        Some("4") if left => Some("BottomLeft"),
        Some("4") if right => Some("BottomRight"),
        // In the middle there is room on both sides.
        _ => None,
    }
}

fn load(note: &Path) -> Option<Moved> {
    serde_json::from_str(&fs::read_to_string(note).ok()?).ok()
}

/// Ask for `want`, or with None give your own setting back. True if KDE's
/// file changed. `note` remembers what was there.
pub fn aim(file: &Path, note: &Path, want: Option<&str>) -> Result<bool> {
    let mut ini = Ini::load(file)?;
    let now = ini.get(GROUP, KEY);
    let moved = load(note);
    // Changed since by somebody else: it is theirs, and stays.
    let ours = moved
        .as_ref()
        .is_some_and(|m| now.as_deref() == Some(&m.to));
    let before = match moved {
        Some(m) if ours => m.before,
        _ => now.clone(),
    };
    let free = before.as_deref().is_none_or(|b| b == LOOSE);
    match want.filter(|_| free) {
        Some(to) => {
            if ours && now.as_deref() == Some(to) {
                return Ok(false);
            }
            // The way back first.
            let to = to.to_owned();
            crate::ini::write_atomic(
                note,
                &serde_json::to_vec(&Moved {
                    to: to.clone(),
                    before,
                })?,
            )?;
            ini.set(GROUP, KEY, &to);
        }
        None => {
            if !ours {
                let _ = fs::remove_file(note);
                return Ok(false);
            }
            match &before {
                Some(b) => ini.set(GROUP, KEY, b),
                None => ini.unset(GROUP, KEY),
            }
            if ini.group_lines(GROUP).is_some_and(|l| l.is_empty()) {
                ini.put_group(GROUP, None);
            }
        }
    }
    if ini.text().trim().is_empty() {
        let _ = fs::remove_file(file);
    } else {
        ini.save(file)?;
    }
    if want.filter(|_| free).is_none() {
        let _ = fs::remove_file(note);
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn desk(edge: &str, mode: &str, align: &str) -> (Ini, Ini) {
        (
            Ini::parse(&format!(
                "[Containments][7]\nlocation={edge}\nplugin=org.kde.panel\n\n[Containments][7][Applets][9]\nplugin=org.kde.plasma.systemtray\n"
            )),
            Ini::parse(&format!(
                "[PlasmaViews][Panel 7]\nalignment={align}\npanelLengthMode={mode}\n"
            )),
        )
    }

    #[test]
    fn only_a_short_panel_in_a_corner_needs_it() {
        for (edge, mode, align, want) in [
            ("3", "1", "2", Some("TopRight")),
            ("4", "1", "2", Some("BottomRight")),
            ("3", "1", "1", Some("TopLeft")),
            ("3", "1", "132", None),
            ("4", "0", "132", None),
            ("5", "1", "2", None),
        ] {
            let (a, v) = desk(edge, mode, align);
            assert_eq!(corner(&a, &v), want, "{edge} {mode} {align}");
        }
    }

    #[test]
    fn your_setting_comes_back_and_your_choice_wins() {
        let dir = std::env::temp_dir().join(format!("fresnel-notices-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (f, n) = (dir.join("rc"), dir.join("note"));
        let read = || fs::read_to_string(&f).unwrap_or_default();
        // Nothing there: nothing is left behind.
        assert!(aim(&f, &n, Some("TopRight")).unwrap());
        assert!(!aim(&f, &n, Some("TopRight")).unwrap());
        assert!(read().contains("PopupPosition=TopRight"));
        assert!(aim(&f, &n, Some("BottomRight")).unwrap());
        assert!(aim(&f, &n, None).unwrap());
        assert!(!f.exists() && !n.exists());
        // Other settings stay as they were.
        let old =
            "[DoNotDisturb]\nWhenScreensMirrored=false\n\n[Notifications]\nPopupTimeout=7000\n";
        fs::write(&f, old).unwrap();
        aim(&f, &n, Some("TopRight")).unwrap();
        aim(&f, &n, None).unwrap();
        assert_eq!(read(), old);
        // Chosen before, or changed while we were on: hands off.
        let own = "[Notifications]\nPopupPosition=BottomLeft\n";
        fs::write(&f, own).unwrap();
        assert!(!aim(&f, &n, Some("TopRight")).unwrap());
        assert_eq!(read(), own);
        fs::write(&f, "").unwrap();
        aim(&f, &n, Some("TopRight")).unwrap();
        fs::write(&f, own).unwrap();
        assert!(!aim(&f, &n, None).unwrap());
        assert_eq!(read(), own);
        fs::remove_dir_all(dir).unwrap();
    }
}
