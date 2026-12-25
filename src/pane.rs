//! The settings pane: a small Plasma widget, carried inside this program.
use crate::ini::write_atomic;
use anyhow::Result;
use std::path::Path;

pub const ID: &str = "org.fresnel.pane";
/// The glass, compiled from app/glass.frag.
const GLASS: &[u8] = include_bytes!("../app/glass.frag.qsb");

/// The Fresnel window, as a file KDE's QML runner can open.
pub fn write_app(file: &Path, program: &Path, page: &str) -> Result<()> {
    let me = quoted(program);
    write_atomic(&file.with_file_name("glass.frag.qsb"), GLASS)?;
    write_atomic(
        file,
        include_str!("../app/Main.qml")
            .replace("@FRESNEL@", &me)
            .replace("@PAGE@", page)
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

pub const VITALS: &str = "org.fresnel.vitals";
pub const NOTE: &str = "org.fresnel.note";
pub const SKY: &str = "org.fresnel.sky";
pub const WEATHER: &str = "org.fresnel.weather";
pub const GLOW: &str = "org.fresnel.glow";
/// The clock in our panels, with the dashboard behind it.
pub const CLOCK: &str = "org.fresnel.clock";
/// Wi-Fi, sound and the rest, beside KDE's tray, each with its own list.
pub const ICONS: &str = "org.fresnel.icons";
/// The seven: our name, the one people read, and the KDE widget it stands for.
pub const SEVEN: [(&str, &str, &str); 7] = [
    ("Wifi", "Wi-Fi", "org.kde.plasma.networkmanagement"),
    ("Bluetooth", "Bluetooth", "org.kde.plasma.bluetooth"),
    ("Sound", "Sound", "org.kde.plasma.volume"),
    ("Brightness", "Brightness", "org.kde.plasma.brightness"),
    ("Battery", "Battery", "org.kde.plasma.battery"),
    ("Clipboard", "Clipboard", "org.kde.plasma.clipboard"),
    ("Notifications", "Notifications", BELL),
];
/// This one stays in KDE's tray, out of sight: it draws the pop-ups.
pub const BELL: &str = "org.kde.plasma.notifications";
/// The ones that sit on the desktop.
pub const DESKTOP: [&str; 3] = [NOTE, WEATHER, SKY];
pub const WIDGETS: [&str; 5] = [VITALS, NOTE, WEATHER, SKY, GLOW];

fn metadata(id: &str, name: &str, about: &str) -> serde_json::Value {
    serde_json::json!({
        "KPackageStructure": "Plasma/Applet",
        "KPlugin": {
            "Authors": [{ "Name": "Romi" }],
            "Category": "Utilities",
            "Description": about,
            "Icon": "fresnel",
            "Id": id,
            "License": "MIT",
            "Name": format!("Fresnel {name}"),
            "Version": env!("CARGO_PKG_VERSION"),
        },
        "X-Plasma-API-Minimum-Version": "6.0",
    })
}

/// The clock and its dashboard.
pub fn write_clock(dir: &Path, program: &Path) -> Result<()> {
    let meta = metadata(CLOCK, "Clock", "The time, and the day behind it");
    write_atomic(
        &dir.join("metadata.json"),
        &serde_json::to_vec_pretty(&meta)?,
    )?;
    let me = quoted(program);
    for (file, text) in [
        ("config/main.xml", include_str!("../widgets/clock/main.xml")),
        ("ui/main.qml", include_str!("../widgets/clock/main.qml")),
        ("ui/Board.qml", include_str!("../widgets/clock/Board.qml")),
        ("ui/Month.qml", include_str!("../widgets/clock/Month.qml")),
        ("ui/Music.qml", include_str!("../widgets/clock/Music.qml")),
        ("ui/Diary.qml", include_str!("../widgets/clock/Diary.qml")),
        (
            "ui/Teller.qml",
            include_str!("../widgets/shared/Teller.qml"),
        ),
    ] {
        let text = text.replace("@FRESNEL@", &me);
        write_atomic(&dir.join("contents").join(file), text.as_bytes())?;
    }
    Ok(())
}

/// The seven icons, with everything they hang below the panel.
pub fn write_icons(dir: &Path) -> Result<()> {
    let meta = metadata(ICONS, "Icons", "Wi-Fi, sound, battery and the rest");
    write_atomic(
        &dir.join("metadata.json"),
        &serde_json::to_vec_pretty(&meta)?,
    )?;
    for (file, text) in ICON_FILES {
        write_atomic(&dir.join("contents").join(file), text.as_bytes())?;
    }
    Ok(())
}

const ICON_FILES: &[(&str, &str)] = &[
    ("config/main.xml", include_str!("../widgets/tray/main.xml")),
    (
        "ui/Battery.qml",
        include_str!("../widgets/tray/Battery.qml"),
    ),
    (
        "ui/Bluetooth.qml",
        include_str!("../widgets/tray/Bluetooth.qml"),
    ),
    (
        "ui/Brightness.qml",
        include_str!("../widgets/tray/Brightness.qml"),
    ),
    (
        "ui/Clipboard.qml",
        include_str!("../widgets/tray/Clipboard.qml"),
    ),
    ("ui/Code.qml", include_str!("../widgets/tray/Code.qml")),
    ("ui/Ears.qml", include_str!("../widgets/tray/Ears.qml")),
    ("ui/Entry.qml", include_str!("../widgets/tray/Entry.qml")),
    ("ui/Fact.qml", include_str!("../widgets/tray/Fact.qml")),
    ("ui/Field.qml", include_str!("../widgets/tray/Field.qml")),
    ("ui/Figure.qml", include_str!("../widgets/tray/Figure.qml")),
    ("ui/Flip.qml", include_str!("../widgets/tray/Flip.qml")),
    ("ui/Fold.qml", include_str!("../widgets/tray/Fold.qml")),
    ("ui/Keep.qml", include_str!("../widgets/tray/Keep.qml")),
    (
        "ui/Notifications.qml",
        include_str!("../widgets/tray/Notifications.qml"),
    ),
    ("ui/Rule.qml", include_str!("../widgets/tray/Rule.qml")),
    ("ui/Sheet.qml", include_str!("../widgets/tray/Sheet.qml")),
    ("ui/Slide.qml", include_str!("../widgets/tray/Slide.qml")),
    ("ui/Sound.qml", include_str!("../widgets/tray/Sound.qml")),
    ("ui/Spot.qml", include_str!("../widgets/tray/Spot.qml")),
    ("ui/Sure.qml", include_str!("../widgets/tray/Sure.qml")),
    ("ui/Wifi.qml", include_str!("../widgets/tray/Wifi.qml")),
    ("ui/main.qml", include_str!("../widgets/tray/main.qml")),
    (
        "ui/icons/fresnel-battery-0-plug.svg",
        include_str!("../widgets/tray/icons/fresnel-battery-0-plug.svg"),
    ),
    (
        "ui/icons/fresnel-battery-0.svg",
        include_str!("../widgets/tray/icons/fresnel-battery-0.svg"),
    ),
    (
        "ui/icons/fresnel-battery-1-plug.svg",
        include_str!("../widgets/tray/icons/fresnel-battery-1-plug.svg"),
    ),
    (
        "ui/icons/fresnel-battery-1.svg",
        include_str!("../widgets/tray/icons/fresnel-battery-1.svg"),
    ),
    (
        "ui/icons/fresnel-battery-10-plug.svg",
        include_str!("../widgets/tray/icons/fresnel-battery-10-plug.svg"),
    ),
    (
        "ui/icons/fresnel-battery-10.svg",
        include_str!("../widgets/tray/icons/fresnel-battery-10.svg"),
    ),
    (
        "ui/icons/fresnel-battery-2-plug.svg",
        include_str!("../widgets/tray/icons/fresnel-battery-2-plug.svg"),
    ),
    (
        "ui/icons/fresnel-battery-2.svg",
        include_str!("../widgets/tray/icons/fresnel-battery-2.svg"),
    ),
    (
        "ui/icons/fresnel-battery-3-plug.svg",
        include_str!("../widgets/tray/icons/fresnel-battery-3-plug.svg"),
    ),
    (
        "ui/icons/fresnel-battery-3.svg",
        include_str!("../widgets/tray/icons/fresnel-battery-3.svg"),
    ),
    (
        "ui/icons/fresnel-battery-4-plug.svg",
        include_str!("../widgets/tray/icons/fresnel-battery-4-plug.svg"),
    ),
    (
        "ui/icons/fresnel-battery-4.svg",
        include_str!("../widgets/tray/icons/fresnel-battery-4.svg"),
    ),
    (
        "ui/icons/fresnel-battery-5-plug.svg",
        include_str!("../widgets/tray/icons/fresnel-battery-5-plug.svg"),
    ),
    (
        "ui/icons/fresnel-battery-5.svg",
        include_str!("../widgets/tray/icons/fresnel-battery-5.svg"),
    ),
    (
        "ui/icons/fresnel-battery-6-plug.svg",
        include_str!("../widgets/tray/icons/fresnel-battery-6-plug.svg"),
    ),
    (
        "ui/icons/fresnel-battery-6.svg",
        include_str!("../widgets/tray/icons/fresnel-battery-6.svg"),
    ),
    (
        "ui/icons/fresnel-battery-7-plug.svg",
        include_str!("../widgets/tray/icons/fresnel-battery-7-plug.svg"),
    ),
    (
        "ui/icons/fresnel-battery-7.svg",
        include_str!("../widgets/tray/icons/fresnel-battery-7.svg"),
    ),
    (
        "ui/icons/fresnel-battery-8-plug.svg",
        include_str!("../widgets/tray/icons/fresnel-battery-8-plug.svg"),
    ),
    (
        "ui/icons/fresnel-battery-8.svg",
        include_str!("../widgets/tray/icons/fresnel-battery-8.svg"),
    ),
    (
        "ui/icons/fresnel-battery-9-plug.svg",
        include_str!("../widgets/tray/icons/fresnel-battery-9-plug.svg"),
    ),
    (
        "ui/icons/fresnel-battery-9.svg",
        include_str!("../widgets/tray/icons/fresnel-battery-9.svg"),
    ),
    (
        "ui/icons/fresnel-bell-new.svg",
        include_str!("../widgets/tray/icons/fresnel-bell-new.svg"),
    ),
    (
        "ui/icons/fresnel-bell-off.svg",
        include_str!("../widgets/tray/icons/fresnel-bell-off.svg"),
    ),
    (
        "ui/icons/fresnel-bell.svg",
        include_str!("../widgets/tray/icons/fresnel-bell.svg"),
    ),
    (
        "ui/icons/fresnel-blue-off.svg",
        include_str!("../widgets/tray/icons/fresnel-blue-off.svg"),
    ),
    (
        "ui/icons/fresnel-blue-on.svg",
        include_str!("../widgets/tray/icons/fresnel-blue-on.svg"),
    ),
    (
        "ui/icons/fresnel-blue.svg",
        include_str!("../widgets/tray/icons/fresnel-blue.svg"),
    ),
    (
        "ui/icons/fresnel-copied.svg",
        include_str!("../widgets/tray/icons/fresnel-copied.svg"),
    ),
    (
        "ui/icons/fresnel-light-high.svg",
        include_str!("../widgets/tray/icons/fresnel-light-high.svg"),
    ),
    (
        "ui/icons/fresnel-light-low.svg",
        include_str!("../widgets/tray/icons/fresnel-light-low.svg"),
    ),
    (
        "ui/icons/fresnel-sound-0.svg",
        include_str!("../widgets/tray/icons/fresnel-sound-0.svg"),
    ),
    (
        "ui/icons/fresnel-sound-1.svg",
        include_str!("../widgets/tray/icons/fresnel-sound-1.svg"),
    ),
    (
        "ui/icons/fresnel-sound-2.svg",
        include_str!("../widgets/tray/icons/fresnel-sound-2.svg"),
    ),
    (
        "ui/icons/fresnel-sound-off.svg",
        include_str!("../widgets/tray/icons/fresnel-sound-off.svg"),
    ),
    (
        "ui/icons/fresnel-vpn.svg",
        include_str!("../widgets/tray/icons/fresnel-vpn.svg"),
    ),
    (
        "ui/icons/fresnel-wifi-0.svg",
        include_str!("../widgets/tray/icons/fresnel-wifi-0.svg"),
    ),
    (
        "ui/icons/fresnel-wifi-1.svg",
        include_str!("../widgets/tray/icons/fresnel-wifi-1.svg"),
    ),
    (
        "ui/icons/fresnel-wifi-2.svg",
        include_str!("../widgets/tray/icons/fresnel-wifi-2.svg"),
    ),
    (
        "ui/icons/fresnel-wifi-3.svg",
        include_str!("../widgets/tray/icons/fresnel-wifi-3.svg"),
    ),
    (
        "ui/icons/fresnel-wifi-lost.svg",
        include_str!("../widgets/tray/icons/fresnel-wifi-lost.svg"),
    ),
    (
        "ui/icons/fresnel-wifi-off.svg",
        include_str!("../widgets/tray/icons/fresnel-wifi-off.svg"),
    ),
    (
        "ui/icons/fresnel-wired.svg",
        include_str!("../widgets/tray/icons/fresnel-wired.svg"),
    ),
];

/// Put one of our widgets where Plasma looks for them.
pub fn write_widget(dir: &Path, id: &str, program: &Path) -> Result<()> {
    let (name, about, main) = match id {
        VITALS => (
            "Vitals",
            "The machine at a glance",
            include_str!("../widgets/vitals.qml"),
        ),
        NOTE => (
            "Note",
            "A frosted sticky note",
            include_str!("../widgets/note.qml"),
        ),
        WEATHER => (
            "Weather",
            "Today and the days after",
            include_str!("../widgets/weather.qml"),
        ),
        SKY => (
            "Sky",
            "Sunrise, sunset and the moon",
            include_str!("../widgets/sky.qml"),
        ),
        _ => (
            "Glow",
            "A soft light in the panel, under the cursor",
            include_str!("../widgets/glow.qml"),
        ),
    };
    let meta = metadata(id, name, about);
    write_atomic(
        &dir.join("metadata.json"),
        &serde_json::to_vec_pretty(&meta)?,
    )?;
    let main = main.replace("@FRESNEL@", &quoted(program));
    for (file, text) in [
        (
            "config/main.xml",
            include_str!("../widgets/shared/main.xml"),
        ),
        ("ui/Frost.qml", include_str!("../widgets/shared/Frost.qml")),
        ("ui/Watch.qml", include_str!("../widgets/shared/Watch.qml")),
        (
            "ui/Teller.qml",
            include_str!("../widgets/shared/Teller.qml"),
        ),
        ("ui/main.qml", &main),
    ] {
        write_atomic(&dir.join("contents").join(file), text.as_bytes())?;
    }
    write_atomic(&dir.join("contents/ui/glass.frag.qsb"), GLASS)
}

pub fn write(dir: &Path, program: &Path) -> Result<()> {
    let me = quoted(program);
    let main = include_str!("../pane/contents/ui/main.qml").replace("@FRESNEL@", &me);
    write_atomic(
        &dir.join("metadata.json"),
        include_bytes!("../pane/metadata.json"),
    )?;
    for (name, svg) in [
        ("prism", include_str!("../pane/contents/ui/prism.svg")),
        (
            "wallpapers",
            include_str!("../pane/contents/ui/wallpapers.svg"),
        ),
        ("look", include_str!("../pane/contents/ui/look.svg")),
        ("panels", include_str!("../pane/contents/ui/panels.svg")),
        ("widgets", include_str!("../pane/contents/ui/widgets.svg")),
        ("scenes", include_str!("../pane/contents/ui/scenes.svg")),
        ("help", include_str!("../pane/contents/ui/help.svg")),
        ("quit", include_str!("../pane/contents/ui/quit.svg")),
    ] {
        write_atomic(
            &dir.join("contents/ui").join(name).with_extension("svg"),
            svg.as_bytes(),
        )?;
    }
    write_atomic(&dir.join("contents/ui/main.qml"), main.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_file_is_left_out() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("widgets/tray");
        for (dir, at) in [("", "ui"), ("icons", "ui/icons")] {
            for f in std::fs::read_dir(root.join(dir)).unwrap() {
                let f = f.unwrap().path();
                let name = f.file_name().unwrap().to_str().unwrap();
                if name.ends_with(".qml") || name.ends_with(".svg") {
                    let want = format!("{at}/{name}");
                    assert!(ICON_FILES.iter().any(|(n, _)| *n == want), "{want}");
                }
            }
        }
        for (file, ..) in SEVEN {
            assert!(root.join(format!("{file}.qml")).exists(), "{file}");
        }
    }
}
