//! Top islands and dock, built from Plasma's own panels.
//!
//! Plasma keeps panels in two files and only reads them when its shell starts.
//! So: pause the shell, lift the old panels out (saved word for word), write
//! ours in, start the shell again. `off` does the same in reverse.
use crate::ini::Ini;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Goes up when the arrangement below changes; `fresnel on` then rebuilds it.
pub const LAYOUT: u32 = 5;

type Group = (String, Vec<String>);

#[derive(Serialize, Deserialize, Default, Debug)]
pub struct Saved {
    /// Plasma style (popups, panels) before we came along.
    pub style: Option<String>,
    /// The old panels, from appletsrc.
    pub panels: Vec<Group>,
    /// Their position and size, from plasmashellrc.
    pub views: Vec<Group>,
    /// The panels we made.
    pub ours: Vec<u32>,
    /// Which arrangement they follow.
    #[serde(default)]
    pub layout: u32,
    /// KWin's top-left corner actions, which the pane borrows: (group, key, value).
    #[serde(default)]
    pub corner: Option<Vec<(String, String, Option<String>)>>,
}

fn part(group: &str, n: usize) -> Option<&str> {
    group
        .strip_prefix('[')?
        .strip_suffix(']')?
        .split("][")
        .nth(n)
}

fn container(id: impl std::fmt::Display) -> String {
    format!("[Containments][{id}]")
}

/// Is `group` this one, or nested inside it?
fn within(group: &str, root: &str) -> bool {
    group
        .strip_prefix(root)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('['))
}

fn lift(ini: &mut Ini, wanted: impl Fn(&str) -> bool) -> Vec<Group> {
    let names: Vec<String> = ini.groups().into_iter().filter(|g| wanted(g)).collect();
    names
        .into_iter()
        .filter_map(|n| {
            let body = ini.group_lines(&n)?;
            ini.put_group(&n, None);
            Some((n, body))
        })
        .collect()
}

fn view_id(group: &str) -> Option<u32> {
    (part(group, 0)? == "PlasmaViews")
        .then(|| part(group, 1)?.strip_prefix("Panel ")?.parse().ok())?
}

/// Every panel, plus the separate tray containers older setups have.
fn panel_ids(ini: &Ini) -> BTreeSet<String> {
    let mut ids: BTreeSet<String> = ini
        .groups()
        .iter()
        .filter(|g| part(g, 0) == Some("Containments") && part(g, 2).is_none())
        // 3..=6 are the four screen edges.
        .filter(|g| {
            ini.get(g, "location")
                .and_then(|v| v.trim().parse::<u8>().ok())
                .is_some_and(|l| (3..=6).contains(&l))
        })
        .filter_map(|g| part(g, 1).map(str::to_owned))
        .collect();
    let trays: Vec<String> = ini
        .groups()
        .iter()
        .filter(|g| ids.iter().any(|i| within(g, &container(i))))
        .filter_map(|g| ini.get(g, "SystrayContainmentId"))
        .collect();
    ids.extend(trays);
    ids
}

fn highest_id(ini: &Ini) -> u32 {
    ini.groups()
        .iter()
        .flat_map(|g| {
            g.trim_matches(['[', ']'])
                .split("][")
                .filter_map(|p| p.parse().ok())
                .collect::<Vec<u32>>()
        })
        .max()
        .unwrap_or(0)
}

struct Island {
    edge: u8,
    align: u8,
    height: u32,
    /// 0 always visible, 1 hidden until you touch the edge, 2 steps aside for windows.
    hide: u8,
    widgets: Vec<Widget>,
}

struct Widget {
    plugin: &'static str,
    /// Old widgets whose settings carry over.
    from: &'static [&'static str],
    /// (settings page, key, value) set on top.
    set: &'static [(&'static str, &'static str, &'static str)],
}

const KICKOFF: &str = "org.kde.plasma.kickoff";
const CLOCK: &str = "org.kde.plasma.digitalclock";
const WEATHER: &str = "org.kde.plasma.weather";
const TRAY: &str = "org.kde.plasma.systemtray";
const TASKS: &str = "org.kde.plasma.icontasks";
const PANE: &str = crate::pane::ID;
const MINIMIZE: &str = "org.kde.plasma.minimizeall";

/// Stock pieces the new layout replaces. Anything else in the old taskbar is
/// something you added yourself, so it moves to the right island.
const REPLACED: [&str; 14] = [
    PANE,
    KICKOFF,
    "org.kde.plasma.kicker",
    "org.kde.plasma.kickerdash",
    CLOCK,
    WEATHER,
    TRAY,
    TASKS,
    "org.kde.plasma.taskmanager",
    MINIMIZE,
    "org.kde.plasma.showdesktop",
    "org.kde.plasma.pager",
    "org.kde.plasma.marginsseparator",
    "org.kde.plasma.panelspacer",
];

const LEFT: u8 = 1;
const RIGHT: u8 = 2;
const CENTRE: u8 = 132;

fn islands() -> [Island; 4] {
    let widget = |plugin, from, set| Widget { plugin, from, set };
    [
        Island {
            edge: 3,
            align: CENTRE,
            height: 36,
            hide: 0,
            widgets: vec![
                // Reads like: 7:07 AM Thu 24 Dec
                widget(
                    CLOCK,
                    &[CLOCK],
                    &[
                        ("Appearance", "showDate", "true"),
                        ("Appearance", "dateDisplayFormat", "BesideTime"),
                        ("Appearance", "dateFormat", "custom"),
                        ("Appearance", "customDateFormat", "ddd d MMM"),
                        ("Appearance", "use24hFormat", "0"),
                    ],
                ),
                widget(WEATHER, &[WEATHER], &[]),
            ],
        },
        Island {
            edge: 3,
            align: RIGHT,
            height: 36,
            hide: 0,
            widgets: vec![widget(TRAY, &[TRAY], &[])],
        },
        Island {
            edge: 4,
            align: CENTRE,
            height: 54,
            hide: 2,
            widgets: vec![
                widget(KICKOFF, &[KICKOFF], &[]),
                widget(
                    TASKS,
                    &[TASKS, "org.kde.plasma.taskmanager"],
                    &[("General", "fill", "false")],
                ),
            ],
        },
        // The Fresnel pane, tucked into the top-left corner.
        Island {
            edge: 3,
            align: LEFT,
            height: 36,
            hide: 1,
            widgets: vec![widget(PANE, &[PANE], &[])],
        },
    ]
}

/// Copy a widget with all its settings to a new home.
fn transplant(ini: &mut Ini, old: &[Group], from: &str, to: &str, plugin: &str) {
    for (name, body) in old.iter().filter(|(n, _)| within(n, from)) {
        let body: Vec<String> = body
            .iter()
            .filter(|l| !l.starts_with("SystrayContainmentId"))
            .cloned()
            .collect();
        ini.put_group(&format!("{to}{}", &name[from.len()..]), Some(&body));
    }
    ini.set(to, "plugin", plugin);
}

/// Swap the old panels for ours. Both files must be at rest (shell paused).
pub fn install(applets: &mut Ini, views: &mut Ini) -> Saved {
    let ids = panel_ids(applets);
    build(applets, views, ids, 0)
}

/// Move our own panels to the current arrangement, keeping their settings.
pub fn rearrange(applets: &mut Ini, views: &mut Ini, saved: &mut Saved) {
    let ids = saved.ours.iter().map(u32::to_string).collect();
    // Stay clear of the numbers the saved old taskbar will want back.
    let old = Ini::parse(
        &saved
            .panels
            .iter()
            .map(|(n, _)| format!("{n}\n"))
            .collect::<String>(),
    );
    let new = build(applets, views, ids, highest_id(&old));
    saved.ours = new.ours;
    saved.layout = LAYOUT;
}

fn build(applets: &mut Ini, views: &mut Ini, ids: BTreeSet<String>, floor: u32) -> Saved {
    // Fresh numbers above everything ever used here, so nothing you add while
    // glass is on can clash with the old panels when they come back.
    let mut next = highest_id(applets).max(floor).max(
        views
            .groups()
            .iter()
            .filter_map(|g| view_id(g))
            .max()
            .unwrap_or(0),
    ) + 100;
    let roots: Vec<String> = ids.iter().map(container).collect();
    let mut saved = Saved {
        panels: lift(applets, |g| roots.iter().any(|r| within(g, r))),
        views: lift(views, |g| {
            view_id(g).is_some_and(|i| ids.contains(&i.to_string()))
        }),
        layout: LAYOUT,
        ..Default::default()
    };
    let old = &saved.panels;
    // (where it lives, what it is) for each widget in the old panels.
    let widgets: Vec<(String, String)> = old
        .iter()
        .filter(|(n, _)| part(n, 2) == Some("Applets") && part(n, 4).is_none())
        .filter_map(|(n, b)| {
            b.iter()
                .find_map(|l| l.strip_prefix("plugin="))
                .map(|p| (n.clone(), p.to_owned()))
        })
        .collect();

    let mut take = || {
        next += 1;
        next
    };
    for (i, island) in islands().into_iter().enumerate() {
        let id = take();
        saved.ours.push(id);
        let root = container(id);
        for (k, v) in [
            ("activityId", String::new()),
            ("formfactor", "2".into()),
            ("immutability", "1".into()),
            ("lastScreen", "0".into()),
            ("location", island.edge.to_string()),
            ("plugin", "org.kde.panel".into()),
            ("wallpaperplugin", "org.kde.image".into()),
        ] {
            applets.set(&root, k, &v);
        }
        let mut order = Vec::new();
        if i == 1 {
            for (home, plugin) in widgets.iter().filter(|(h, p)| {
                // Only real panels; a tray's own innards move with the tray.
                !REPLACED.contains(&p.as_str())
                    && old.iter().any(|(n, b)| {
                        *n == container(part(h, 1).unwrap_or(""))
                            && b.iter().any(|l| l == "plugin=org.kde.panel")
                    })
            }) {
                let w = take();
                transplant(applets, old, home, &format!("{root}[Applets][{w}]"), plugin);
                order.push(w.to_string());
            }
        }
        for widget in &island.widgets {
            let w = take();
            let home = format!("{root}[Applets][{w}]");
            applets.set(&home, "immutability", "1");
            match widgets
                .iter()
                .find(|(_, p)| widget.from.contains(&p.as_str()))
            {
                Some((from, _)) => transplant(applets, old, from, &home, widget.plugin),
                None => applets.set(&home, "plugin", widget.plugin),
            }
            for (page, k, v) in widget.set {
                applets.set(&format!("{home}[Configuration][{page}]"), k, v);
            }
            order.push(w.to_string());
        }
        applets.set(&format!("{root}[General]"), "AppletOrder", &order.join(";"));

        let view = format!("[PlasmaViews][Panel {id}]");
        for (k, v) in [
            ("alignment", island.align),
            ("floating", 1),
            ("panelLengthMode", 1),
            ("panelOpacity", 2),
            ("panelVisibility", island.hide),
        ] {
            views.set(&view, k, &v.to_string());
        }
        views.set(
            &format!("{view}[Defaults]"),
            "thickness",
            &island.height.to_string(),
        );
    }
    saved
}

/// Free the top-left corner, remembering what it did.
pub fn borrow_corner(kwin: &mut Ini) -> Vec<(String, String, Option<String>)> {
    const OVERVIEW: &str = "[Effect-overview]";
    const EDGES: &str = "[ElectricBorders]";
    let old = [
        (OVERVIEW, "BorderActivate"),
        (OVERVIEW, "GridBorderActivate"),
        (EDGES, "TopLeft"),
    ]
    .map(|(g, k)| (g.to_owned(), k.to_owned(), kwin.get(g, k)));
    // 7 is KWin's number for top left, 9 for no edge. Other corners stay.
    let without = |v: &str| {
        let keep: Vec<&str> = v
            .split(',')
            .map(str::trim)
            .filter(|n| *n != "7" && !n.is_empty())
            .collect();
        if keep.is_empty() {
            "9".to_owned()
        } else {
            keep.join(",")
        }
    };
    kwin.set(
        OVERVIEW,
        "BorderActivate",
        &without(old[0].2.as_deref().unwrap_or("7")),
    );
    if let Some(v) = &old[1].2 {
        kwin.set(OVERVIEW, "GridBorderActivate", &without(v));
    }
    kwin.set(EDGES, "TopLeft", "None");
    old.to_vec()
}

pub fn return_corner(kwin: &mut Ini, old: &[(String, String, Option<String>)]) {
    for (g, k, v) in old {
        match v {
            Some(v) => kwin.set(g, k, v),
            None => kwin.unset(g, k),
        }
        if kwin.group_lines(g).is_some_and(|l| l.is_empty()) {
            kwin.put_group(g, None);
        }
    }
}

/// Take our panels out and put the old ones back, leaving everything else be.
pub fn remove(applets: &mut Ini, views: &mut Ini, saved: &Saved) {
    let ours: Vec<String> = saved.ours.iter().map(container).collect();
    lift(applets, |g| ours.iter().any(|r| within(g, r)));
    lift(views, |g| {
        view_id(g).is_some_and(|i| saved.ours.contains(&i))
    });
    for (ini, groups) in [(applets, &saved.panels), (views, &saved.views)] {
        for (name, body) in groups {
            ini.put_group(name, Some(body));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    const APPLETS: &str = "[ActionPlugins][0]\nRightButton;NoModifier=org.kde.contextmenu\n\n\
[Containments][1]\nlastScreen=0\nlocation=0\nplugin=org.kde.plasma.folder\nwallpaperplugin=org.kde.image\n\n\
[Containments][1][Applets][30]\nplugin=raaga\n\n\
[Containments][1][Wallpaper][org.kde.image][General]\nImage=/a.png\n\n\
[Containments][2]\nformfactor=2\nlastScreen=0\nlocation=4\nplugin=org.kde.panel\n\n\
[Containments][2][Applets][3]\nplugin=org.kde.plasma.kickoff\n\n\
[Containments][2][Applets][3][Configuration][General]\nicon=arch\n\n\
[Containments][2][Applets][5]\nplugin=org.kde.plasma.icontasks\n\n\
[Containments][2][Applets][5][Configuration][General]\nlaunchers=applications:brave.desktop,applications:steam.desktop\n\n\
[Containments][2][Applets][7]\nplugin=org.kde.plasma.systemtray\n\n\
[Containments][2][Applets][7][Applets][11]\nplugin=org.kde.plasma.volume\n\n\
[Containments][2][Applets][7][General]\nhiddenItems=klipper\n\n\
[Containments][2][Applets][9]\nplugin=com.me.netspeed\n\n\
[Containments][2][General]\nAppletOrder=3;5;7;9\n\n\
[Containments][20]\nlocation=0\nplugin=org.kde.plasma.folder\n\n[ScreenMapping]\nitemsOnDisabledScreens=\n";
    const VIEWS: &str = "[PlasmaViews][Panel 2]\nfloating=1\n\n[PlasmaViews][Panel 2][Defaults]\nthickness=44\n\n[Updates]\nperformed=x\n";

    fn map(i: &Ini) -> BTreeMap<String, Vec<String>> {
        i.groups()
            .into_iter()
            .map(|g| {
                let l = i.group_lines(&g).unwrap();
                (g, l)
            })
            .collect()
    }

    #[test]
    fn round_trip_is_exact() {
        let (mut a, mut v) = (Ini::parse(APPLETS), Ini::parse(VIEWS));
        let s = install(&mut a, &mut v);
        assert_eq!(s.ours.len(), 4);
        assert!(a.group_lines("[Containments][2]").is_none());
        assert_eq!(
            a.get(
                "[Containments][1][Wallpaper][org.kde.image][General]",
                "Image"
            )
            .as_deref(),
            Some("/a.png")
        );
        remove(&mut a, &mut v, &s);
        assert_eq!(map(&a), map(&Ini::parse(APPLETS)));
        assert_eq!(map(&v), map(&Ini::parse(VIEWS)));
    }

    #[test]
    fn settings_move_with_you() {
        let (mut a, mut v) = (Ini::parse(APPLETS), Ini::parse(VIEWS));
        let s = install(&mut a, &mut v);
        let t = a.text();
        assert_eq!(
            t.matches("launchers=applications:brave.desktop,applications:steam.desktop")
                .count(),
            1
        );
        assert_eq!(t.matches("icon=arch").count(), 1);
        assert_eq!(t.matches("hiddenItems=klipper").count(), 1);
        assert_eq!(t.matches("plugin=com.me.netspeed").count(), 1);
        assert!(s.ours.iter().all(|i| *i > 100));
        // Every island lists exactly the widgets it holds.
        for id in s.ours {
            let root = container(id);
            let mut want: Vec<String> = a
                .groups()
                .iter()
                .filter(|g| {
                    within(g, &root) && part(g, 2) == Some("Applets") && part(g, 4).is_none()
                })
                .map(|g| part(g, 3).unwrap().to_owned())
                .collect();
            let mut got: Vec<String> = a
                .get(&format!("{root}[General]"), "AppletOrder")
                .unwrap()
                .split(';')
                .map(str::to_owned)
                .collect();
            want.sort();
            got.sort();
            assert_eq!(want, got);
        }
    }

    #[test]
    fn rearranging_keeps_new_settings_and_the_way_back() {
        let (mut a, mut v) = (Ini::parse(APPLETS), Ini::parse(VIEWS));
        let mut s = install(&mut a, &mut v);
        let weather = a
            .groups()
            .into_iter()
            .find(|g| a.get(g, "plugin").as_deref() == Some(WEATHER))
            .unwrap();
        a.set(
            &format!("{weather}[Configuration][WeatherStation]"),
            "placeDisplayName",
            "Chennai",
        );
        a.set("[Containments][950]", "location", "5");
        a.set("[Containments][950]", "plugin", "org.kde.panel");
        let before = s.ours.clone();
        rearrange(&mut a, &mut v, &mut s);
        assert!(s.ours.iter().all(|i| !before.contains(i)));
        assert_eq!(a.text().matches("placeDisplayName=Chennai").count(), 1);
        assert!(
            a.group_lines("[Containments][950]").is_some(),
            "a panel you added yourself stays"
        );
        a.put_group("[Containments][950]", None);
        remove(&mut a, &mut v, &s);
        assert_eq!(map(&a), map(&Ini::parse(APPLETS)));
        assert_eq!(map(&v), map(&Ini::parse(VIEWS)));
    }

    #[test]
    fn corner_is_only_borrowed() {
        for text in [
            "[Windows]\nx=1\n",
            "[Effect-overview]\nBorderActivate=7,1\n\n[ElectricBorders]\nTopLeft=ShowDesktop\nTopRight=None\n",
        ] {
            let mut k = Ini::parse(text);
            let old = borrow_corner(&mut k);
            let left = k.get("[Effect-overview]", "BorderActivate").unwrap();
            assert!(!left.split(',').any(|n| n == "7") && !left.is_empty());
            return_corner(&mut k, &old);
            assert_eq!(k.text(), text);
        }
    }

    #[test]
    fn widgets_added_meanwhile_survive() {
        let (mut a, mut v) = (Ini::parse(APPLETS), Ini::parse(VIEWS));
        let s = install(&mut a, &mut v);
        a.set("[Containments][1][Applets][900]", "plugin", "new");
        remove(&mut a, &mut v, &s);
        assert!(a.group_lines("[Containments][1][Applets][900]").is_some());
    }

    #[test]
    fn separate_tray_is_saved_too() {
        let old = "[Containments][2]\nlocation=4\nplugin=org.kde.panel\n\n[Containments][2][Applets][7]\nplugin=org.kde.plasma.systemtray\n\n\
[Containments][2][Applets][7][Configuration]\nSystrayContainmentId=8\n\n[Containments][8]\nlocation=0\nplugin=org.kde.plasma.private.systemtray\n";
        let (mut a, mut v) = (Ini::parse(old), Ini::default());
        let s = install(&mut a, &mut v);
        assert!(
            a.group_lines("[Containments][8]").is_none()
                && !a.text().contains("SystrayContainmentId")
        );
        remove(&mut a, &mut v, &s);
        assert_eq!(map(&a), map(&Ini::parse(old)));
    }
}
