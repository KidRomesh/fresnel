//! The settings pane: a small Plasma widget, carried inside this program.
use crate::ini::write_atomic;
use anyhow::Result;
use std::path::Path;

pub const ID: &str = "org.fresnel.pane";

pub fn write(dir: &Path, program: &Path) -> Result<()> {
    // As a QML string: backslashes and quotes need escaping.
    let me = program
        .to_string_lossy()
        .replace('\\', "\\\\")
        .replace('"', "\\\"");
    let main = include_str!("../pane/contents/ui/main.qml").replace("@FRESNEL@", &me);
    write_atomic(
        &dir.join("metadata.json"),
        include_bytes!("../pane/metadata.json"),
    )?;
    write_atomic(
        &dir.join("contents/ui/prism.svg"),
        include_bytes!("../pane/contents/ui/prism.svg"),
    )?;
    write_atomic(&dir.join("contents/ui/main.qml"), main.as_bytes())
}
