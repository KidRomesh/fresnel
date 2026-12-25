//! KDE's own bar for the volume rests while our tray says the number: two
//! answers to one key are one too many. KDE has a switch for just this one,
//! so everything else it shows stays.
use crate::ini::{Ini, write_atomic};
use anyhow::Result;
use std::fs;
use std::path::Path;

const GROUP: &str = "[General]";
pub const KEYS: [&str; 2] = ["VolumeOsd", "MuteOsd"];

/// Rest (`ours`) or come back. True if KDE's file changed. `note` keeps what
/// stood there; whatever you changed yourself since then stays yours.
pub fn rest(file: &Path, note: &Path, ours: bool) -> Result<bool> {
    let mut ini = Ini::load(file)?;
    let before: Option<[Option<String>; 2]> = fs::read(note)
        .ok()
        .and_then(|t| serde_json::from_slice(&t).ok());
    match (ours, before) {
        (true, None) => {
            // The way back first.
            write_atomic(note, &serde_json::to_vec(&KEYS.map(|k| ini.get(GROUP, k)))?)?;
            for k in KEYS {
                ini.set(GROUP, k, "false");
            }
        }
        (false, Some(before)) => {
            for (k, old) in KEYS.iter().zip(before) {
                if ini.get(GROUP, k).as_deref() != Some("false") {
                    continue;
                }
                match old {
                    Some(v) => ini.set(GROUP, k, &v),
                    None => ini.unset(GROUP, k),
                }
            }
            if ini.group_lines(GROUP).is_some_and(|l| l.is_empty()) {
                ini.put_group(GROUP, None);
            }
        }
        _ => return Ok(false),
    }
    if ini.text().trim().is_empty() {
        let _ = fs::remove_file(file);
    } else {
        ini.save(file)?;
    }
    if !ours {
        fs::remove_file(note)?;
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_comes_back_as_it_was() {
        let dir = std::env::temp_dir().join(format!("fresnel-hush-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (f, note) = (dir.join("plasmaparc"), dir.join("note"));
        // Nothing there before, nothing left after.
        assert!(rest(&f, &note, true).unwrap());
        assert!(fs::read_to_string(&f).unwrap().contains("VolumeOsd=false"));
        assert!(!rest(&f, &note, true).unwrap());
        assert!(rest(&f, &note, false).unwrap());
        assert!(!f.exists() && !note.exists());
        // Your own settings are kept, and so is what you change meanwhile.
        let old = "[General]\nVolumeOsd=false\nVolumeStep=2\n";
        fs::write(&f, old).unwrap();
        rest(&f, &note, true).unwrap();
        rest(&f, &note, false).unwrap();
        assert_eq!(fs::read_to_string(&f).unwrap(), old);
        rest(&f, &note, true).unwrap();
        fs::write(&f, "[General]\nMuteOsd=true\nVolumeOsd=false\n").unwrap();
        rest(&f, &note, false).unwrap();
        assert!(fs::read_to_string(&f).unwrap().contains("MuteOsd=true"));
        fs::remove_dir_all(&dir).unwrap();
    }
}
