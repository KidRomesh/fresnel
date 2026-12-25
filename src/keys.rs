//! Keyboard shortcuts. They are KDE's; Fresnel shows them, and gives KDE back
//! the ones another shell had taken when that shell goes to rest.
use crate::plasma;
use anyhow::{Context, Result};
use std::fs;
use std::path::Path;
use zbus::blocking::Connection;

/// Qt's way of writing keys down: a sequence of up to four, zero for none.
type Keys = Vec<(Vec<i32>,)>;

const NONE: i32 = 0;
/// Take these keys as given, whatever was saved for the action.
const AS_GIVEN: u32 = 4;
pub const LAUNCHER: (&str, &str) = ("plasmashell", "activate application launcher");
/// Shells that keep keys for themselves, by the name KDE knows them.
const TAKERS: [&str; 2] = ["caelestia", "quickshell"];

/// What people look for, in the order they look for it.
const LIST: [(&str, &str, &str); 18] = [
    ("Open the app launcher", LAUNCHER.0, LAUNCHER.1),
    (
        "Search and run anything",
        "org.kde.krunner.desktop",
        "_launch",
    ),
    ("See all windows", "kwin", "Overview"),
    ("Show the desktop", "kwin", "Show Desktop"),
    ("Switch windows", "kwin", "Walk Through Windows"),
    ("Close a window", "kwin", "Window Close"),
    ("Maximise a window", "kwin", "Window Maximize"),
    ("Window to the left half", "kwin", "Window Quick Tile Left"),
    (
        "Window to the right half",
        "kwin",
        "Window Quick Tile Right",
    ),
    ("Tiling on or off", "kwin", "FresnelTiling"),
    ("Next desktop", "kwin", "Switch One Desktop to the Right"),
    ("Previous desktop", "kwin", "Switch One Desktop to the Left"),
    ("Files", "org.kde.dolphin.desktop", "_launch"),
    ("Terminal", "org.kde.konsole.desktop", "_launch"),
    ("Screenshot", "org.kde.spectacle.desktop", "_launch"),
    (
        "Screenshot of a part",
        "org.kde.spectacle.desktop",
        "RectangularRegionScreenShot",
    ),
    ("Clipboard history", "plasmashell", "show-on-mouse-pos"),
    ("Lock the screen", "ksmserver", "Lock Session"),
];

const NAMES: [(i32, &str); 24] = [
    (0x00, "Esc"),
    (0x01, "Tab"),
    (0x02, "Backtab"),
    (0x03, "Backspace"),
    (0x04, "Return"),
    (0x05, "Enter"),
    (0x06, "Ins"),
    (0x07, "Del"),
    (0x08, "Pause"),
    (0x09, "Print"),
    (0x10, "Home"),
    (0x11, "End"),
    (0x12, "Left"),
    (0x13, "Up"),
    (0x14, "Right"),
    (0x15, "Down"),
    (0x16, "PgUp"),
    (0x17, "PgDown"),
    (0x20, "Shift"),
    (0x21, "Ctrl"),
    (0x22, "Meta"),
    (0x23, "Alt"),
    (0x55, "Menu"),
    (0x58, "Help"),
];
const HELD: [(i32, &str); 5] = [
    (0x1000_0000, "Meta"),
    (0x0400_0000, "Ctrl"),
    (0x0800_0000, "Alt"),
    (0x0200_0000, "Shift"),
    (0x2000_0000, "Num"),
];
const SPECIAL: i32 = 0x0100_0000;

/// One key press as people write it: `Meta+Shift+T`.
fn spell(key: i32) -> Option<String> {
    if key == NONE {
        return None;
    }
    let mut parts: Vec<String> = HELD
        .iter()
        .filter(|h| key & h.0 != 0)
        .map(|h| h.1.to_owned())
        .collect();
    let bare = key & 0x01ff_ffff;
    parts.push(if bare == 0x20 {
        "Space".into()
    } else if bare & SPECIAL == 0 {
        char::from_u32(bare as u32)?.to_string()
    } else {
        let code = bare - SPECIAL;
        match NAMES.iter().find(|n| n.0 == code) {
            Some(n) => n.1.to_owned(),
            None if (0x30..0x30 + 35).contains(&code) => format!("F{}", code - 0x2f),
            None => "a special key".into(),
        }
    });
    Some(parts.join("+"))
}

/// The way back, from Qt's portable text.
fn read(text: &str) -> Option<i32> {
    // Only the first press of a sequence; nobody binds longer ones to a shell.
    let text = text.split(", ").next()?.trim();
    let (mut held, mut key) = (0, None);
    let mut rest = text;
    loop {
        // The plus key itself: "Meta++".
        let cut = rest.get(1..)?.find('+').map(|i| i + 1);
        let word = cut.map_or(rest, |i| &rest[..i]);
        if cut.is_some() {
            held |= HELD.iter().find(|h| h.1 == word)?.0;
            rest = &rest[cut? + 1..];
            continue;
        }
        let code = NAMES
            .iter()
            .find(|n| n.1 == word)
            .map(|n| SPECIAL + n.0)
            .or_else(|| {
                let n: i32 = word.strip_prefix('F')?.parse().ok()?;
                (1..=35).contains(&n).then_some(SPECIAL + 0x2f + n)
            })
            .or_else(|| (word == "Space").then_some(0x20))
            .or_else(|| {
                let mut c = word.chars();
                let one = c.next()?;
                c.next()
                    .is_none()
                    .then(|| one.to_uppercase().next().map(|u| u as i32))?
            });
        key = key.or(code);
        break;
    }
    key.map(|k| k | held)
}

fn pressed(keys: &Keys) -> Vec<i32> {
    keys.iter()
        .filter_map(|k| k.0.first().copied())
        .filter(|k| *k != NONE)
        .collect()
}

pub struct Keyboard(Connection);

impl Keyboard {
    pub fn open() -> Result<Self> {
        Ok(Keyboard(plasma::bus()?))
    }
    fn call<B, R>(&self, method: &str, body: &B) -> Result<R>
    where
        B: serde::Serialize + zbus::zvariant::DynamicType,
        R: serde::de::DeserializeOwned + zbus::zvariant::Type,
    {
        let reply = self
            .0
            .call_method(
                Some("org.kde.kglobalaccel"),
                "/kglobalaccel",
                Some("org.kde.KGlobalAccel"),
                method,
                body,
            )
            .with_context(|| format!("asking KDE about its shortcuts ({method})"))?;
        Ok(reply.body().deserialize()?)
    }
    /// The keys of an action right now.
    pub fn now(&self, part: &str, action: &str) -> Result<Vec<i32>> {
        let keys: Keys = self.call("shortcutKeys", &(vec![part, action, "", ""],))?;
        Ok(pressed(&keys))
    }
    fn usual(&self, part: &str, action: &str) -> Result<Vec<i32>> {
        let keys: Keys = self.call("defaultShortcutKeys", &(vec![part, action, "", ""],))?;
        Ok(pressed(&keys))
    }
    fn put(&self, part: &str, action: &str, keys: &[i32]) -> Result<()> {
        let mut list: Keys = keys.iter().map(|k| (vec![*k, 0, 0, 0],)).collect();
        if list.is_empty() {
            list.push((vec![0, 0, 0, 0],));
        }
        let _: Keys = self.call(
            "setShortcutKeys",
            &(vec![part, action, "", ""], list, AS_GIVEN),
        )?;
        Ok(())
    }
    /// Give an action its keys. If a resting shell still holds them, that one
    /// lets go first; it takes them again by itself when it starts.
    fn give(&self, part: &str, action: &str, keys: &[i32]) -> Result<bool> {
        let has_all = || -> Result<bool> {
            let now = self.now(part, action)?;
            Ok(keys.iter().all(|k| now.contains(k)))
        };
        // KDE leaves out, without a word, each key somebody else still holds.
        self.put(part, action, keys)?;
        if has_all()? {
            return Ok(true);
        }
        for taker in TAKERS {
            let all: Vec<Vec<String>> = self
                .call("allActionsForComponent", &(vec![taker, "", "", ""],))
                .unwrap_or_default();
            for a in all {
                let (Some(c), Some(n)) = (a.first(), a.get(1)) else {
                    continue;
                };
                if self.now(c, n)?.iter().any(|k| keys.contains(k)) {
                    self.put(c, n, &[])?;
                }
            }
        }
        self.put(part, action, keys)?;
        Ok(!self.now(part, action)?.is_empty())
    }
    /// Who has this key?
    pub fn holder(&self, key: i32) -> Option<String> {
        let parts: Vec<Vec<String>> = self.call("allMainComponents", &()).ok()?;
        for part in parts.iter().filter_map(|p| p.first()) {
            let all: Vec<Vec<String>> = self
                .call(
                    "allActionsForComponent",
                    &(vec![part.as_str(), "", "", ""],),
                )
                .unwrap_or_default();
            for action in all.iter().filter_map(|a| a.get(1)) {
                if self.now(part, action).is_ok_and(|k| k.contains(&key)) {
                    return Some(format!("{part}: {action}"));
                }
            }
        }
        None
    }
}

/// The keys another shell wrote down as taken: part, action, keys.
fn taken(note: &Path) -> Vec<(String, String, Vec<i32>)> {
    let Ok(text) = fs::read(note) else {
        return Vec::new();
    };
    let all: Vec<serde_json::Value> = serde_json::from_slice(&text).unwrap_or_default();
    all.iter()
        .filter_map(|v| {
            let keys: Vec<i32> = v["keys"]
                .as_array()?
                .iter()
                .filter_map(|k| read(k.as_str()?))
                .collect();
            let (part, action) = (v["component"].as_str()?, v["action"].as_str()?);
            (!keys.is_empty() && !part.is_empty()).then(|| (part.into(), action.into(), keys))
        })
        .collect()
}

/// Another shell rests: its keys go back to KDE. Only what has no key now, so
/// nothing you set yourself is touched.
pub fn give_back(note: &Path) -> Result<usize> {
    let k = Keyboard::open()?;
    let mut given = 0;
    for (part, action, keys) in taken(note) {
        // Fewer than it had, and none that you chose yourself since.
        let now = k.now(&part, &action)?;
        if now.len() < keys.len()
            && now.iter().all(|n| keys.contains(n))
            && k.give(&part, &action, &keys)?
        {
            given += 1;
        }
    }
    // Without its note, at least the launcher must open.
    if k.now(LAUNCHER.0, LAUNCHER.1)?.is_empty() {
        let usual = k.usual(LAUNCHER.0, LAUNCHER.1)?;
        if !usual.is_empty() && k.give(LAUNCHER.0, LAUNCHER.1, &usual)? {
            given += 1;
        }
    }
    Ok(given)
}

/// Every key in the list that has none goes back to KDE's own.
pub fn restore(note: &Path) -> Result<usize> {
    let mut given = give_back(note)?;
    let k = Keyboard::open()?;
    for (_, part, action) in LIST {
        if k.now(part, action)?.is_empty() {
            let usual = k.usual(part, action)?;
            if !usual.is_empty() && k.give(part, action, &usual)? {
                given += 1;
            }
        }
    }
    Ok(given)
}

/// For the window and the report: what does what, and what is missing.
pub fn list() -> Result<serde_json::Value> {
    let k = Keyboard::open()?;
    let words = |keys: Vec<i32>| {
        keys.into_iter()
            .filter_map(spell)
            .collect::<Vec<_>>()
            .join("  or  ")
    };
    let mut rows = Vec::new();
    for (name, part, action) in LIST {
        let (now, usual) = (k.now(part, action)?, k.usual(part, action)?);
        if now.is_empty() && usual.is_empty() {
            continue;
        }
        rows.push(serde_json::json!({ "name": name, "missing": now.is_empty(), "keys": words(now), "usual": words(usual) }));
    }
    Ok(rows.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_read_and_spell_the_same() {
        for t in [
            "Meta",
            "Alt+F1",
            "Meta+Shift+T",
            "Print",
            "Meta+Ctrl+Left",
            "Alt+F4",
            "Meta+PgUp",
            "Meta++",
            "Ctrl+Alt+Del",
            "Alt+Space",
        ] {
            assert_eq!(spell(read(t).unwrap()).as_deref(), Some(t));
        }
        assert_eq!(read("Meta"), Some(16_777_250));
        assert_eq!(read("Alt+F1"), Some(150_994_992));
        assert_eq!(read(""), None);
        assert_eq!(read("Hyper+Q"), None);
    }

    #[test]
    fn a_strange_note_is_no_trouble() {
        let f = std::env::temp_dir().join(format!("fresnel-keys-{}.json", std::process::id()));
        fs::write(&f, r#"[{"component":"plasmashell","action":"a","keys":["Meta","Alt+F1"]},{"component":"x"},7,{"component":"kwin","action":"b","keys":[]}]"#).unwrap();
        assert_eq!(
            taken(&f),
            [(
                "plasmashell".into(),
                "a".into(),
                vec![16_777_250, 150_994_992]
            )]
        );
        fs::write(&f, "not json").unwrap();
        assert!(taken(&f).is_empty());
        fs::remove_file(&f).unwrap();
        assert!(taken(&f).is_empty());
    }
}
