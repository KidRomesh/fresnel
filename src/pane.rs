//! The settings pane: a small Plasma widget, carried inside this program.
use crate::ini::write_atomic;
use anyhow::Result;
use std::path::Path;

pub const ID: &str = "org.fresnel.pane";

/// The Fresnel window, as a file KDE's QML runner can open.
pub fn write_app(file: &Path, program: &Path) -> Result<()> {
    let me = quoted(program);
    write_atomic(
        file,
        include_str!("../app/Main.qml")
            .replace("@FRESNEL@", &me)
            .as_bytes(),
    )
}

/// As a QML string: backslashes and quotes need escaping.
fn quoted(program: &Path) -> String {
    program
        .to_string_lossy()
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
}

pub fn write(dir: &Path, program: &Path) -> Result<()> {
    let me = quoted(program);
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
