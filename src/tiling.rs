//! Optional tiling: a small KWin script, carried inside this program.
//! KWin loads it with the glass; its own switch decides if it does anything.
use crate::ini::{Ini, write_atomic};
use anyhow::Result;
use std::path::Path;

pub const ID: &str = "fresnel-tiling";
const PLUGINS: &str = "[Plugins]";
const LOADED: &str = "fresnel-tilingEnabled";
const SETTINGS: &str = "[Script-fresnel-tiling]";
const CODE: &str = include_str!("../tiling/contents/code/main.js");

pub fn is_current(dir: &Path) -> bool {
    std::fs::read_to_string(dir.join("contents/code/main.js")).is_ok_and(|c| c == CODE)
}

pub fn write(dir: &Path) -> Result<()> {
    write_atomic(
        &dir.join("metadata.json"),
        include_bytes!("../tiling/metadata.json"),
    )?;
    write_atomic(&dir.join("contents/code/main.js"), CODE.as_bytes())
}

pub fn load(kwin: &mut Ini, on: bool) {
    kwin.set(PLUGINS, LOADED, "true");
    kwin.set(SETTINGS, "On", if on { "true" } else { "false" });
}

pub fn unload(kwin: &mut Ini) {
    kwin.set(PLUGINS, LOADED, "false");
}

/// Leave no trace in kwinrc.
pub fn clean(kwin: &mut Ini) {
    kwin.unset(PLUGINS, LOADED);
    kwin.put_group(SETTINGS, None);
    if kwin.group_lines(PLUGINS).is_some_and(|l| l.is_empty()) {
        kwin.put_group(PLUGINS, None);
    }
}
