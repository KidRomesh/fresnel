//! A tray icon that works in any taskbar. Used while our own top bar is away,
//! because it leaves nothing behind in your taskbar's settings.
use anyhow::{Context, Result};
use std::collections::HashMap;
use std::process::Command;
use zbus::blocking::{Connection, connection};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, StructureBuilder, Value};

const ITEM: &str = "/StatusNotifierItem";
const MENU: &str = "/StatusNotifierItem/menu";
const WATCHER: &str = "org.kde.StatusNotifierWatcher";

/// (number, words, icon, command)
const ENTRIES: [(i32, &str, &str, &[&str]); 7] = [
    (
        1,
        "Wallpapers",
        "preferences-desktop-wallpaper",
        &["app", "wallpapers"],
    ),
    (2, "Look", "preferences-desktop-color", &["app", "look"]),
    (4, "Panels", "panel-fit-width", &["app", "panels"]),
    (
        5,
        "Widgets",
        "preferences-desktop-plasma",
        &["app", "widgets"],
    ),
    (6, "Scenes", "view-list-icons", &["app", "scenes"]),
    (7, "Help", "help-about", &["app", "help"]),
    (3, "Quit Fresnel", "application-exit", &["quit"]),
];

fn start(args: &'static [&'static str]) {
    if let Ok(me) = crate::program() {
        std::thread::spawn(move || {
            let _ = Command::new(me).args(args).status();
        });
    }
}

struct Item;

#[zbus::interface(name = "org.kde.StatusNotifierItem")]
impl Item {
    fn activate(&self, _x: i32, _y: i32) {
        start(&["app"]);
    }
    fn secondary_activate(&self, _x: i32, _y: i32) {
        start(&["app"]);
    }
    fn context_menu(&self, _x: i32, _y: i32) {}
    fn scroll(&self, _delta: i32, _orientation: &str) {}
    #[zbus(property)]
    fn category(&self) -> &str {
        "ApplicationStatus"
    }
    #[zbus(property)]
    fn id(&self) -> &str {
        "fresnel"
    }
    #[zbus(property)]
    fn title(&self) -> &str {
        "Fresnel"
    }
    #[zbus(property)]
    fn status(&self) -> &str {
        "Active"
    }
    #[zbus(property)]
    fn window_id(&self) -> i32 {
        0
    }
    #[zbus(property)]
    fn icon_name(&self) -> &str {
        "fresnel"
    }
    #[zbus(property)]
    fn item_is_menu(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn menu(&self) -> OwnedObjectPath {
        OwnedObjectPath::try_from(MENU).expect("a fixed, valid path")
    }
}

struct Menu;

type Props = HashMap<String, OwnedValue>;
type Node = (i32, Props, Vec<OwnedValue>);

fn owned(v: Value<'_>) -> OwnedValue {
    v.try_to_owned().expect("plain values hold no file handles")
}

fn props(id: i32) -> Props {
    match ENTRIES.iter().find(|e| e.0 == id) {
        Some((_, label, icon, _)) => HashMap::from([
            ("label".into(), owned(Value::from(*label))),
            ("icon-name".into(), owned(Value::from(*icon))),
        ]),
        None => HashMap::from([("children-display".into(), owned(Value::from("submenu")))]),
    }
}

#[zbus::interface(name = "com.canonical.dbusmenu")]
impl Menu {
    fn get_layout(&self, parent: i32, _depth: i32, _names: Vec<String>) -> (u32, Node) {
        let children = if parent == 0 {
            ENTRIES
                .iter()
                .map(|e| {
                    let node = StructureBuilder::new()
                        .add_field(e.0)
                        .add_field(props(e.0))
                        .add_field(Vec::<OwnedValue>::new())
                        .build()
                        .expect("three fields");
                    owned(Value::from(node))
                })
                .collect()
        } else {
            Vec::new()
        };
        (1, (parent, props(parent), children))
    }
    fn get_group_properties(&self, ids: Vec<i32>, _names: Vec<String>) -> Vec<(i32, Props)> {
        ids.into_iter().map(|i| (i, props(i))).collect()
    }
    fn event(&self, id: i32, kind: &str, _data: Value<'_>, _time: u32) {
        if kind == "clicked"
            && let Some(e) = ENTRIES.iter().find(|e| e.0 == id)
        {
            start(e.3);
        }
    }
    fn about_to_show(&self, _id: i32) -> bool {
        false
    }
    #[zbus(property)]
    fn version(&self) -> u32 {
        3
    }
    #[zbus(property)]
    fn status(&self) -> &str {
        "normal"
    }
}

/// Show the icon for as long as this program runs.
pub fn show() -> Result<()> {
    let name = format!("org.kde.StatusNotifierItem-{}-1", std::process::id());
    let c = connection::Builder::session()?
        .name(name.as_str())?
        .serve_at(ITEM, Item)?
        .serve_at(MENU, Menu)?
        .build()
        .context("putting the icon in the tray")?;
    let dbus = zbus::blocking::fdo::DBusProxy::new(&c)?;
    let mut changes = dbus.receive_name_owner_changed_with_args(&[(0, WATCHER)])?;
    // At login the tray may come later than we do, so also listen for it.
    let _ = register(&c, &name);
    while let Some(change) = changes.next() {
        if change.args()?.new_owner().is_some() {
            let _ = register(&c, &name);
        }
    }
    Ok(())
}

fn register(c: &Connection, name: &str) -> Result<()> {
    c.call_method(
        Some(WATCHER),
        "/StatusNotifierWatcher",
        Some(WATCHER),
        "RegisterStatusNotifierItem",
        &(name,),
    )?;
    Ok(())
}
