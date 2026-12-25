//! Top islands and dock, built from Plasma's own panels.
//!
//! Plasma keeps panels in two files and only reads them when its shell starts.
//! So: pause the shell, lift the old panels out (saved word for word), write
//! ours in, start the shell again. `off` does the same in reverse.
use crate::ini::Ini;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Goes up when the arrangement below changes; `fresnel on` then rebuilds it.
pub const LAYOUT: u32 = 10;

type Group = (String, Vec<String>);

/// Ready-made ways to place everything.
#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    /// Clock on top, tray and dock hidden until you reach for them.
    #[default]
    Islands,
    /// One bar along the bottom, always there.
    Classic,
    /// A dock on the left and a slim bar on top.
    Side,
    /// Everything hidden until you reach for it.
    Focus,
}

impl Layout {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "islands" => Layout::Islands,
            "classic" => Layout::Classic,
            "side" => Layout::Side,
            "focus" => Layout::Focus,
            _ => return None,
        })
    }
    pub fn name(self) -> &'static str {
        match self {
            Layout::Islands => "islands",
            Layout::Classic => "classic",
            Layout::Side => "side",
            Layout::Focus => "focus",
        }
    }
}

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
    /// KWin's top-left corner actions, which the pane borrowed before layout 7: (group, key, value).
    #[serde(default)]
    pub corner: Option<Vec<(String, String, Option<String>)>>,
    /// What the panels looked like when we made them, to notice your changes.
    #[serde(default)]
    pub shape: String,
    /// Which of the ready-made layouts this is.
    #[serde(default)]
    pub arrangement: Layout,
    /// The Fresnel version whose tray widget is loaded.
    #[serde(default)]
    pub version: String,
}

/// Your Fresnel panels, put away while glass is off.
#[derive(Serialize, Deserialize, Default, Debug)]
pub struct Mine {
    pub layout: u32,
    pub shape: String,
    pub panels: Vec<Group>,
    pub views: Vec<Group>,
}

/// Panels in a nutshell: edge, hiding and widgets, in no particular order.
fn shape(applets: &Ini, views: &Ini, ids: &BTreeSet<String>) -> String {
    let mut all: Vec<String> = ids
        .iter()
        .filter(|i| applets.get(&container(i), "plugin").as_deref() == Some("org.kde.panel"))
        .map(|i| {
            let root = container(i);
            let mut w: Vec<String> = applets
                .groups()
                .iter()
                .filter(|g| {
                    within(g, &root) && part(g, 2) == Some("Applets") && part(g, 4).is_none()
                })
                .filter_map(|g| applets.get(g, "plugin"))
                .collect();
            w.sort();
            format!(
                "{} {} {}",
                applets.get(&root, "location").unwrap_or_default(),
                views
                    .get(&format!("[PlasmaViews][Panel {i}]"), "panelVisibility")
                    .unwrap_or_else(|| "0".into()),
                w.join(" ")
            )
        })
        .collect();
    all.sort();
    all.join("; ")
}

/// The shape of a fresh, untouched arrangement.
pub fn plain_shape(dash: bool, layout: Layout) -> String {
    let (mut a, mut v) = (Ini::default(), Ini::default());
    build(&mut a, &mut v, BTreeSet::new(), 0, dash, layout).shape
}

/// Every number a panel or widget in these groups goes by.
fn numbers<'a>(names: impl Iterator<Item = &'a String>) -> BTreeSet<u32> {
    names
        .filter(|n| part(n, 0) == Some("Containments"))
        .flat_map(|n| [part(n, 1), part(n, 3), part(n, 5)])
        .flatten()
        .filter_map(|n| n.parse().ok())
        .collect()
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
    /// 0 always visible, 1 hidden until you touch the edge, 2 steps aside for windows (not used now).
    hide: u8,
    /// As long as the edge, or only as long as its widgets.
    fill: bool,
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
/// KDE's full-screen launcher, from the kdeplasma-addons package.
pub const DASH: &str = "org.kde.plasma.kickerdash";
const LAUNCHERS: [&str; 3] = [DASH, KICKOFF, "org.kde.plasma.kicker"];
const SPACER: &str = "org.kde.plasma.panelspacer";
const CLOCK: &str = crate::pane::CLOCK;
/// The one it takes the place of, and the settings of.
const KDE_CLOCK: &str = "org.kde.plasma.digitalclock";
const WEATHER: &str = "org.kde.plasma.weather";
const TRAY: &str = "org.kde.plasma.systemtray";
const ICONS: &str = crate::pane::ICONS;
const TASKS: &str = "org.kde.plasma.icontasks";
const PANE: &str = crate::pane::ID;
const MINIMIZE: &str = "org.kde.plasma.minimizeall";

/// Stock pieces the new layout replaces. Anything else in the old taskbar is
/// something you added yourself, so it moves to the right island.
const REPLACED: [&str; 16] = [
    PANE,
    ICONS,
    KICKOFF,
    "org.kde.plasma.kicker",
    DASH,
    CLOCK,
    KDE_CLOCK,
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

const RIGHT: u8 = 2;
const CENTRE: u8 = 132;

fn islands(dash: bool, layout: Layout) -> Vec<Island> {
    let widget = |plugin, from, set| Widget { plugin, from, set };
    // Reads like: 7:07 AM Thu 24 Dec
    let clock = || {
        widget(
            CLOCK,
            &[CLOCK, KDE_CLOCK],
            &[
                ("Appearance", "showDate", "true"),
                ("Appearance", "dateDisplayFormat", "BesideTime"),
                ("Appearance", "dateFormat", "custom"),
                ("Appearance", "customDateFormat", "ddd d MMM"),
                ("Appearance", "use24hFormat", "0"),
                // KDE's weather widget sat beside it and brought an empty
                // margin; the clock draws the cloud itself now.
                ("Appearance", "showWeather", "true"),
            ],
        )
    };
    let tray = || widget(TRAY, &[TRAY], &[]);
    // Ours stand at the end, where they keep their place whatever apps come
    // and go in KDE's.
    let icons = || widget(ICONS, &[ICONS], &[]);
    let spacer = || widget(SPACER, &[], &[]);
    // The dashboard follows our colours instead of plain black.
    let launcher = || {
        if dash {
            widget(DASH, &[DASH], &[("General", "forceDarkMode", "false")])
        } else {
            widget(KICKOFF, &[KICKOFF], &[])
        }
    };
    let tasks = |set| widget(TASKS, &[TASKS, "org.kde.plasma.taskmanager"], set);
    let island = |edge, align, height, hide, widgets| Island {
        edge,
        align,
        height,
        hide,
        fill: false,
        widgets,
    };
    const SNUG: &[(&str, &str, &str)] = &[("General", "fill", "false")];
    const WIDE: &[(&str, &str, &str)] = &[("General", "fill", "true")];
    match layout {
        Layout::Islands | Layout::Focus => {
            let hide = u8::from(layout == Layout::Focus);
            vec![
                island(3, CENTRE, 36, hide, vec![clock()]),
                island(3, RIGHT, 36, 1, vec![tray(), icons()]),
                island(4, CENTRE, 54, 1, vec![launcher(), tasks(SNUG)]),
            ]
        }
        Layout::Classic => vec![Island {
            fill: true,
            ..island(
                4,
                CENTRE,
                46,
                0,
                vec![launcher(), tasks(WIDE), tray(), icons(), clock()],
            )
        }],
        Layout::Side => vec![
            Island {
                fill: true,
                ..island(
                    3,
                    CENTRE,
                    32,
                    0,
                    vec![spacer(), clock(), spacer(), tray(), icons()],
                )
            },
            island(5, CENTRE, 54, 0, vec![launcher(), tasks(SNUG)]),
        ],
    }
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
/// `mine` is your own arrangement from last time, if there was one.
pub fn install(
    applets: &mut Ini,
    views: &mut Ini,
    dash: bool,
    mine: Option<Mine>,
    layout: Layout,
) -> Saved {
    let ids = panel_ids(applets);
    if let Some(saved) = unpack(applets, views, &ids, mine, layout) {
        return saved;
    }
    build(applets, views, ids, 0, dash, layout)
}

/// Put your own arrangement from last time back in place of these panels.
fn unpack(
    applets: &mut Ini,
    views: &mut Ini,
    ids: &BTreeSet<String>,
    mine: Option<Mine>,
    layout: Layout,
) -> Option<Saved> {
    // An untouched arrangement of an older version makes room for the new one.
    let mine = mine
        .filter(|m| !m.panels.is_empty())
        .filter(|m| m.layout == LAYOUT || !m.is_plain())?;
    // These panels leave as those arrive, so only what stays can clash.
    let roots: Vec<String> = ids.iter().map(container).collect();
    let theirs: Vec<String> = applets
        .groups()
        .into_iter()
        .filter(|g| !roots.iter().any(|r| within(g, r)))
        .collect();
    if !numbers(theirs.iter()).is_disjoint(&numbers(mine.panels.iter().map(|g| &g.0))) {
        return None;
    }
    let mut saved = away(applets, views, ids);
    for (ini, groups) in [(&mut *applets, &mine.panels), (views, &mine.views)] {
        for (name, body) in groups {
            ini.put_group(name, Some(body));
        }
    }
    saved.ours = mine.ours();
    catch_up(applets, mine.layout, &saved.ours);
    saved.layout = LAYOUT;
    saved.shape = mine.shape;
    saved.arrangement = layout;
    Some(saved)
}

/// Change to another layout. What was there comes out, to be kept for when you
/// change back. The saved old desktop in `saved` isn't touched.
pub fn switch(
    applets: &mut Ini,
    views: &mut Ini,
    saved: &mut Saved,
    dash: bool,
    layout: Layout,
    mine: Option<Mine>,
) -> Mine {
    let ids = panel_ids(applets);
    let floor = highest_id(&heads(&saved.panels));
    let new = match unpack(applets, views, &ids, mine, layout) {
        Some(new) => {
            // Apps you pinned meanwhile come along.
            pins(applets, &new);
            new
        }
        None => build(applets, views, ids, floor, dash, layout),
    };
    let old = Mine {
        layout: saved.layout,
        shape: std::mem::take(&mut saved.shape),
        panels: new.panels,
        views: new.views,
    };
    saved.ours = new.ours;
    saved.shape = new.shape;
    saved.layout = LAYOUT;
    saved.arrangement = layout;
    old
}

fn heads(groups: &[Group]) -> Ini {
    Ini::parse(
        &groups
            .iter()
            .map(|(n, _)| format!("{n}\n"))
            .collect::<String>(),
    )
}

/// What you pinned and which tray icons you chose go with you, from the panels
/// just taken out to the ones now in place.
fn pins(applets: &mut Ini, taken: &Saved) {
    for (plugin, key) in [
        (TASKS, "launchers"),
        (TRAY, "extraItems"),
        (TRAY, "hiddenItems"),
        (TRAY, "shownItems"),
        (ICONS, "off"),
    ] {
        let line = format!("plugin={plugin}");
        let chosen = taken
            .panels
            .iter()
            .filter(|(_, b)| b.contains(&line))
            .find_map(|(home, _)| {
                let page = format!("{home}[Configuration][General]");
                let old = format!("{home}[General]");
                let (_, body) = taken.panels.iter().find(|(n, _)| *n == page || *n == old)?;
                body.iter()
                    .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
            });
        let Some(chosen) = chosen else { continue };
        for g in find(applets, plugin) {
            let page = format!("{g}[Configuration][General]");
            let old = format!("{g}[General]");
            let page = if applets.group_lines(&old).is_some() {
                old
            } else {
                page
            };
            applets.set(&page, key, chosen);
        }
    }
}

impl Mine {
    fn ini(&self) -> (Ini, Ini) {
        let (mut a, mut v) = (Ini::default(), Ini::default());
        for (n, b) in &self.panels {
            a.put_group(n, Some(b));
        }
        for (n, b) in &self.views {
            v.put_group(n, Some(b));
        }
        (a, v)
    }
    /// Just as we made it?
    fn is_plain(&self) -> bool {
        let (a, v) = self.ini();
        shape(&a, &v, &panel_ids(&a)) == self.shape
    }
    fn ours(&self) -> Vec<u32> {
        self.panels
            .iter()
            .filter(|(n, b)| part(n, 2).is_none() && b.iter().any(|l| l == "plugin=org.kde.panel"))
            .filter_map(|(n, _)| part(n, 1)?.parse().ok())
            .collect()
    }
}

/// Lift these panels out of both files.
fn away(applets: &mut Ini, views: &mut Ini, ids: &BTreeSet<String>) -> Saved {
    let roots: Vec<String> = ids.iter().map(container).collect();
    Saved {
        panels: lift(applets, |g| roots.iter().any(|r| within(g, r))),
        views: lift(views, |g| {
            view_id(g).is_some_and(|i| ids.contains(&i.to_string()))
        }),
        layout: LAYOUT,
        ..Default::default()
    }
}

/// Our panels, minus any you have removed since.
pub fn still_there(applets: &Ini, ours: &[u32]) -> Vec<u32> {
    let live = |i: &&u32| applets.group_lines(&container(i)).is_some();
    ours.iter().filter(live).copied().collect()
}

/// Move our own panels to the current arrangement, keeping their settings.
pub fn rearrange(applets: &mut Ini, views: &mut Ini, saved: &mut Saved, dash: bool) {
    dim(applets);
    let ids: BTreeSet<String> = saved.ours.iter().map(u32::to_string).collect();
    if !saved.shape.is_empty() && shape(applets, views, &ids) != saved.shape {
        // You made it your own, so an update leaves it alone.
        catch_up(applets, saved.layout, &saved.ours);
        saved.layout = LAYOUT;
        return;
    }
    // Stay clear of the numbers the saved old taskbar will want back.
    let floor = highest_id(&heads(&saved.panels));
    let new = build(applets, views, ids, floor, dash, saved.arrangement);
    saved.ours = new.ours;
    saved.shape = new.shape;
    saved.layout = LAYOUT;
}

fn build(
    applets: &mut Ini,
    views: &mut Ini,
    ids: BTreeSet<String>,
    floor: u32,
    dash: bool,
    layout: Layout,
) -> Saved {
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
    let mut saved = away(applets, views, &ids);
    saved.arrangement = layout;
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
    for island in islands(dash, layout) {
        let id = take();
        saved.ours.push(id);
        let root = container(id);
        for (k, v) in [
            ("activityId", String::new()),
            ("formfactor", if island.edge > 4 { "3" } else { "2" }.into()),
            ("immutability", "1".into()),
            ("lastScreen", "0".into()),
            ("location", island.edge.to_string()),
            ("plugin", "org.kde.panel".into()),
            ("wallpaperplugin", "org.kde.image".into()),
        ] {
            applets.set(&root, k, &v);
        }
        let mut order = Vec::new();
        // Widgets of your own that we don't know go next to the tray.
        let extras = island.widgets.iter().any(|w| w.plugin == TRAY);
        let mut own = Vec::new();
        if extras {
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
                own.push(w.to_string());
            }
        }
        let mut off = Vec::new();
        for widget in &island.widgets {
            if widget.plugin == TRAY {
                order.append(&mut own);
            }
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
            if LAUNCHERS.contains(&widget.plugin) {
                // A new kind of launcher starts fresh, but keeps your icon.
                let page = format!("{home}[Configuration][General]");
                let icon = widgets
                    .iter()
                    .filter(|(_, p)| LAUNCHERS.contains(&p.as_str()))
                    .find_map(|(h, _)| {
                        let page = format!("{h}[Configuration][General]");
                        let (_, body) = old.iter().find(|(n, _)| *n == page)?;
                        body.iter().find_map(|l| l.strip_prefix("icon="))
                    });
                if let Some(icon) = icon {
                    applets.set(&page, "icon", icon);
                }
            }
            if widget.plugin == TRAY {
                off = thin(applets, &home);
            }
            if widget.plugin == ICONS && !off.is_empty() {
                let page = format!("{home}[Configuration][General]");
                applets.set(&page, "off", &off.join(","));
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
            ("panelLengthMode", u8::from(!island.fill)),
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
    let made = saved.ours.iter().map(u32::to_string).collect();
    saved.shape = shape(applets, views, &made);
    saved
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

/// Are the panels just as we made them?
pub fn untouched(applets: &Ini, views: &Ini, saved: &Saved) -> bool {
    let (mut a, mut v) = (applets.clone(), views.clone());
    strip(&mut a, &mut v);
    saved.layout == LAYOUT && shape(&a, &v, &panel_ids(&a)) == saved.shape
}

/// Every widget of this kind, in panels and on desktops.
fn find(ini: &Ini, id: &str) -> Vec<String> {
    ini.groups()
        .into_iter()
        .filter(|g| part(g, 2) == Some("Applets") && part(g, 4).is_none())
        .filter(|g| ini.get(g, "plugin").as_deref() == Some(id))
        .collect()
}

/// In panels you arranged yourself, only the clock changes: same place, same
/// settings, ours. The weather we had put beside it is part of it now.
fn wind(applets: &mut Ini, ids: &BTreeSet<String>) {
    for g in find(applets, KDE_CLOCK) {
        if part(&g, 1).is_some_and(|i| ids.contains(i)) {
            applets.set(&g, "plugin", CLOCK);
        }
    }
    for g in find(applets, CLOCK) {
        let home = part(&g, 1).unwrap_or_default().to_owned();
        if !ids.contains(&home) {
            continue;
        }
        for w in find(applets, WEATHER) {
            if part(&w, 1) == Some(&home) {
                pluck(applets, &w);
                let page = format!("{g}[Configuration][Appearance]");
                applets.set(&page, "showWeather", "true");
            }
        }
    }
}

/// What an arrangement of your own gets from newer versions.
fn catch_up(applets: &mut Ini, from: u32, ours: &[u32]) {
    let ids = ours.iter().map(u32::to_string).collect();
    if from < 9 {
        wind(applets, &ids);
    }
    if from < 10 {
        join(applets, &ids);
    }
}

/// Put our icons beside the tray, wherever you have it.
fn join(applets: &mut Ini, ids: &BTreeSet<String>) {
    for tray in find(applets, TRAY) {
        let home = part(&tray, 1).unwrap_or_default().to_owned();
        let there = |g: &String| part(g, 1) == Some(&home);
        if !ids.contains(&home) || find(applets, ICONS).iter().any(there) {
            continue;
        }
        let id = (highest_id(applets) + 1).to_string();
        let root = container(&home);
        let new = format!("{root}[Applets][{id}]");
        applets.set(&new, "immutability", "1");
        applets.set(&new, "plugin", ICONS);
        let off = thin(applets, &tray);
        if !off.is_empty() {
            let page = format!("{new}[Configuration][General]");
            applets.set(&page, "off", &off.join(","));
        }
        let page = format!("{root}[General]");
        if let Some(order) = applets.get(&page, "AppletOrder") {
            let order: Vec<&str> = order
                .split(';')
                .flat_map(|i| match part(&tray, 3) == Some(i) {
                    true => vec![i, &id],
                    false => vec![i],
                })
                .collect();
            applets.set(&page, "AppletOrder", &order.join(";"));
        }
    }
}

/// KDE's tray without what ours show. Returns the ones you had tucked away
/// there, so that they stay away.
fn thin(applets: &mut Ini, tray: &str) -> Vec<&'static str> {
    use crate::pane::{BELL, SEVEN};
    let own = format!("{tray}[General]");
    let page = format!("{tray}[Configuration][General]");
    let page = match applets.group_lines(&page).is_some() && applets.group_lines(&own).is_none() {
        true => page,
        false => own,
    };
    let list = |ini: &Ini, key: &str| -> Vec<String> {
        let all = ini.get(&page, key).unwrap_or_default();
        let some = all.split(',').filter(|i| !i.is_empty());
        some.map(str::to_owned).collect()
    };
    let gone = |i: &str| i != BELL && SEVEN.iter().any(|s| s.2 == i);
    let (extra, hidden) = (list(applets, "extraItems"), list(applets, "hiddenItems"));
    // A tray we thinned before says nothing about what you want to see.
    let theirs = extra.iter().any(|i| gone(i));
    let off = SEVEN
        .iter()
        .filter(|s| theirs && hidden.iter().any(|h| h == s.2))
        .map(|s| s.0)
        .collect();
    let keep = |all: Vec<String>| -> Vec<String> {
        all.into_iter().filter(|i| !gone(i) && i != BELL).collect()
    };
    if !extra.is_empty() {
        let mut extra = keep(extra);
        extra.push(BELL.into());
        applets.set(&page, "extraItems", &extra.join(","));
    }
    // Behind the arrow, because without it there would be no pop-ups.
    let mut hidden = keep(hidden);
    hidden.push(BELL.into());
    applets.set(&page, "hiddenItems", &hidden.join(","));
    let shown = keep(list(applets, "shownItems"));
    if applets.get(&page, "shownItems").is_some() {
        applets.set(&page, "shownItems", &shown.join(","));
    }
    // KDE adds whatever it doesn't know yet, so it has to know them.
    let mut known = list(applets, "knownItems");
    for s in SEVEN.iter().filter(|s| s.2 != BELL) {
        if !known.iter().any(|k| k == s.2) {
            known.push(s.2.into());
        }
    }
    applets.set(&page, "knownItems", &known.join(","));
    let inside: Vec<String> = applets
        .groups()
        .into_iter()
        .filter(|g| within(g, tray) && part(g, 4) == Some("Applets") && part(g, 6).is_none())
        .filter(|g| applets.get(g, "plugin").is_some_and(|p| gone(&p)))
        .collect();
    for g in inside {
        lift(applets, |n| within(n, &g));
    }
    off
}

/// Take one widget out of its panel.
fn pluck(applets: &mut Ini, g: &str) {
    lift(applets, |n| within(n, g));
    let page = format!(
        "{}[General]",
        g.split("[Applets]").next().unwrap_or_default()
    );
    if let (Some(order), Some(id)) = (applets.get(&page, "AppletOrder"), part(g, 3)) {
        let kept: Vec<&str> = order.split(';').filter(|i| *i != id).collect();
        applets.set(&page, "AppletOrder", &kept.join(";"));
    }
}

/// Take the glow out of every panel.
fn dim(applets: &mut Ini) {
    for g in find(applets, crate::pane::GLOW) {
        pluck(applets, &g);
    }
}

/// Take our own widgets out: they come and go by themselves and belong to
/// neither desktop's notes.
pub fn strip(applets: &mut Ini, views: &mut Ini) {
    for g in find(applets, crate::pane::VITALS) {
        let ids = BTreeSet::from([part(&g, 1).unwrap_or_default().to_owned()]);
        away(applets, views, &ids);
    }
    dim(applets);
    let notes: Vec<String> = crate::pane::DESKTOP
        .iter()
        .flat_map(|w| find(applets, w))
        .collect();
    for g in notes {
        lift(applets, |n| within(n, &g));
        // The desktop also keeps a list of places: `Applet-30:x,y,w,h,0;`
        let mark = format!("Applet-{}:", part(&g, 3).unwrap_or_default());
        let root = container(part(&g, 1).unwrap_or_default());
        for page in applets.groups() {
            if !within(&page, &root) {
                continue;
            }
            for line in applets.group_lines(&page).unwrap_or_default() {
                let Some((key, places)) = line.split_once('=') else {
                    continue;
                };
                if key.starts_with("ItemGeometries") && places.contains(&mark) {
                    let kept: Vec<&str> = places
                        .split(';')
                        .filter(|p| !p.is_empty() && !p.starts_with(&mark))
                        .collect();
                    if kept.is_empty() {
                        applets.unset(&page, key);
                        if applets.group_lines(&page).is_some_and(|l| l.is_empty()) {
                            applets.put_group(&page, None);
                        }
                    } else {
                        applets.set(&page, key, &format!("{};", kept.join(";")));
                    }
                }
            }
        }
    }
}

/// Put the old panels back. Everything you had while glass was on, panels you
/// added included, comes out as `Mine` for next time.
pub fn remove(applets: &mut Ini, views: &mut Ini, saved: &Saved) -> Mine {
    let mut ids = panel_ids(applets);
    ids.extend(saved.ours.iter().map(u32::to_string));
    let out = away(applets, views, &ids);
    for (ini, groups) in [(applets, &saved.panels), (views, &saved.views)] {
        for (name, body) in groups {
            ini.put_group(name, Some(body));
        }
    }
    Mine {
        layout: saved.layout,
        shape: saved.shape.clone(),
        panels: out.panels,
        views: out.views,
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
        let s = install(&mut a, &mut v, true, None, Layout::Islands);
        assert_eq!(s.ours.len(), 3);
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
        let s = install(&mut a, &mut v, true, None, Layout::Islands);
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
        let mut s = install(&mut a, &mut v, true, None, Layout::Islands);
        let clock = find(&a, CLOCK)[0].clone();
        a.set(
            &format!("{clock}[Configuration][Appearance]"),
            "fontFamily",
            "Mono",
        );
        a.set("[Containments][950]", "location", "5");
        a.set("[Containments][950]", "plugin", "org.kde.panel");
        let before = s.ours.clone();
        rearrange(&mut a, &mut v, &mut s, true);
        assert!(s.ours.iter().all(|i| !before.contains(i)));
        assert_eq!(a.text().matches("fontFamily=Mono").count(), 1);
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
    fn older_versions_give_the_corner_back() {
        let mut k = Ini::parse(
            "[Effect-overview]
BorderActivate=9

[ElectricBorders]
TopLeft=None
TopRight=None
",
        );
        let row = |g: &str, k: &str, v: Option<&str>| (g.into(), k.into(), v.map(str::to_owned));
        let old = [
            row("[Effect-overview]", "BorderActivate", None),
            row("[ElectricBorders]", "TopLeft", Some("ShowDesktop")),
        ];
        return_corner(&mut k, &old);
        assert_eq!(
            k.text(),
            "[ElectricBorders]
TopLeft=ShowDesktop
TopRight=None
"
        );
    }

    #[test]
    fn widgets_added_meanwhile_survive() {
        let (mut a, mut v) = (Ini::parse(APPLETS), Ini::parse(VIEWS));
        let s = install(&mut a, &mut v, true, None, Layout::Islands);
        a.set("[Containments][1][Applets][900]", "plugin", "new");
        remove(&mut a, &mut v, &s);
        assert!(a.group_lines("[Containments][1][Applets][900]").is_some());
    }

    #[test]
    fn separate_tray_is_saved_too() {
        let old = "[Containments][2]\nlocation=4\nplugin=org.kde.panel\n\n[Containments][2][Applets][7]\nplugin=org.kde.plasma.systemtray\n\n\
[Containments][2][Applets][7][Configuration]\nSystrayContainmentId=8\n\n[Containments][8]\nlocation=0\nplugin=org.kde.plasma.private.systemtray\n";
        let (mut a, mut v) = (Ini::parse(old), Ini::default());
        let s = install(&mut a, &mut v, true, None, Layout::Islands);
        assert!(
            a.group_lines("[Containments][8]").is_none()
                && !a.text().contains("SystrayContainmentId")
        );
        remove(&mut a, &mut v, &s);
        assert_eq!(map(&a), map(&Ini::parse(old)));
    }

    #[test]
    fn your_panels_come_back_next_time() {
        let (mut a, mut v) = (Ini::parse(APPLETS), Ini::parse(VIEWS));
        let s = install(&mut a, &mut v, true, None, Layout::Islands);
        assert_eq!(s.shape.matches(';').count(), 2);
        a.set("[Containments][950]", "location", "5");
        a.set("[Containments][950]", "plugin", "org.kde.panel");
        a.set("[Containments][950][Applets][951]", "plugin", "my.notes");
        v.set("[PlasmaViews][Panel 950]", "floating", "1");
        let with = (map(&a), map(&v));
        let mine = remove(&mut a, &mut v, &s);
        assert_eq!(
            map(&a),
            map(&Ini::parse(APPLETS)),
            "nothing leaks into the old desktop"
        );
        assert_eq!(map(&v), map(&Ini::parse(VIEWS)));
        assert!(!mine.is_plain());
        let mut s = install(&mut a, &mut v, true, Some(mine), Layout::Islands);
        assert_eq!((map(&a), map(&v)), with);
        assert_eq!(s.ours.len(), 4);
        // An update respects it.
        s.layout -= 1;
        rearrange(&mut a, &mut v, &mut s, true);
        assert_eq!((map(&a), map(&v)), with);
        assert_eq!(s.layout, LAYOUT);
        remove(&mut a, &mut v, &s);
        assert_eq!(map(&a), map(&Ini::parse(APPLETS)));
    }

    #[test]
    fn everyone_gets_the_new_clock() {
        let old = APPLETS.replace(
            "[Containments][2][General]",
            "[Containments][2][Applets][10]\nplugin=org.kde.plasma.digitalclock\n\n\
[Containments][2][Applets][10][Configuration][Appearance]\nuse24hFormat=2\nenabledCalendarPlugins=holidaysevents\n\n[Containments][2][General]",
        );
        let (mut a, mut v) = (Ini::parse(&old), Ini::parse(VIEWS));
        let mut s = install(&mut a, &mut v, true, None, Layout::Classic);
        assert!(!a.text().contains(KDE_CLOCK));
        assert!(a.text().contains("enabledCalendarPlugins=holidaysevents"));
        // As 1.5 left it, with a widget of your own in it.
        let home = find(&a, CLOCK)[0].clone();
        a.set(&home, "plugin", KDE_CLOCK);
        let beside = format!("{}[Applets][940]", container(s.ours[0]));
        a.set(&beside, "plugin", WEATHER);
        a.set(
            &format!("{}[Applets][950]", container(s.ours[0])),
            "plugin",
            "my.notes",
        );
        s.layout = 7;
        let ours = s.ours.clone();
        rearrange(&mut a, &mut v, &mut s, true);
        assert_eq!(s.ours, ours, "your arrangement stays");
        assert_eq!(a.get(&home, "plugin").as_deref(), Some(CLOCK));
        assert!(a.text().contains("my.notes"));
        assert!(!a.text().contains(WEATHER) && a.text().contains("showWeather=true"));
        // The same for one that was put away.
        a.set(&home, "plugin", KDE_CLOCK);
        let mut mine = remove(&mut a, &mut v, &s);
        assert_eq!(
            map(&a),
            map(&Ini::parse(&old)),
            "your own desktop keeps KDE's"
        );
        mine.layout = 7;
        install(&mut a, &mut v, true, Some(mine), Layout::Classic);
        assert_eq!(a.get(&home, "plugin").as_deref(), Some(CLOCK));
    }

    #[test]
    fn our_icons_take_over_and_leave() {
        let old = APPLETS.replace(
            "hiddenItems=klipper",
            "extraItems=org.kde.plasma.volume,org.kde.plasma.notifications,org.kde.kdeconnect,org.kde.plasma.bluetooth\n\
hiddenItems=klipper,org.kde.plasma.bluetooth\nknownItems=org.kde.plasma.volume",
        );
        for layout in [
            Layout::Islands,
            Layout::Classic,
            Layout::Side,
            Layout::Focus,
        ] {
            let (mut a, mut v) = (Ini::parse(&old), Ini::parse(VIEWS));
            let mut s = install(&mut a, &mut v, true, None, layout);
            let look = |a: &Ini| {
                let (tray, ours) = (find(a, TRAY)[0].clone(), find(a, ICONS)[0].clone());
                assert_eq!(part(&tray, 1), part(&ours, 1), "side by side");
                let of = |k| a.get(&format!("{tray}[General]"), k).unwrap_or_default();
                assert_eq!(
                    of("extraItems"),
                    "org.kde.kdeconnect,org.kde.plasma.notifications"
                );
                assert_eq!(of("hiddenItems"), "klipper,org.kde.plasma.notifications");
                for (_, _, kde) in crate::pane::SEVEN {
                    assert!(kde == crate::pane::BELL || of("knownItems").contains(kde));
                }
                assert!(!a.text().contains("plugin=org.kde.plasma.volume"));
                assert_eq!(
                    a.get(&format!("{ours}[Configuration][General]"), "off")
                        .as_deref(),
                    Some("Bluetooth"),
                    "what you tucked away stays away"
                );
            };
            look(&a);
            // What you choose in ours goes along to other layouts.
            for to in [Layout::Side, Layout::Classic, layout] {
                switch(&mut a, &mut v, &mut s, true, to, None);
                look(&a);
            }
            remove(&mut a, &mut v, &s);
            assert_eq!(map(&a), map(&Ini::parse(&old)));
        }
    }

    #[test]
    fn your_own_arrangement_gets_our_icons() {
        let (mut a, mut v) = (Ini::parse(APPLETS), Ini::parse(VIEWS));
        let mut s = install(&mut a, &mut v, true, None, Layout::Classic);
        // As the first 2.0 builds left it, with something of your own.
        let ours = find(&a, ICONS)[0].clone();
        pluck(&mut a, &ours);
        let root = container(s.ours[0]);
        a.set(&format!("{root}[Applets][950]"), "plugin", "my.notes");
        let page = format!("{root}[General]");
        let order = a.get(&page, "AppletOrder").unwrap();
        a.set(&page, "AppletOrder", &format!("950;{order}"));
        s.layout = 9;
        rearrange(&mut a, &mut v, &mut s, true);
        assert!(a.text().contains("my.notes"));
        let (tray, new) = (find(&a, TRAY)[0].clone(), find(&a, ICONS));
        assert_eq!(new.len(), 1);
        let order = a.get(&page, "AppletOrder").unwrap();
        let pair = format!("{};{}", part(&tray, 3).unwrap(), part(&new[0], 3).unwrap());
        assert!(
            order.starts_with("950;") && order.contains(&pair),
            "{order}"
        );
        // Once is enough.
        let text = a.text();
        s.layout = 9;
        rearrange(&mut a, &mut v, &mut s, true);
        assert_eq!(a.text(), text);
    }

    #[test]
    fn plain_panels_follow_updates() {
        let (mut a, mut v) = (Ini::default(), Ini::default());
        let s = install(&mut a, &mut v, true, None, Layout::Islands);
        assert_eq!(s.shape, plain_shape(true, Layout::Islands));
        let mut mine = remove(&mut a, &mut v, &s);
        assert!(mine.is_plain() && !mine.panels.is_empty());
        mine.layout = 1;
        a.set("[Containments][101]", "plugin", "taken");
        assert_eq!(
            install(&mut a, &mut v, true, Some(mine), Layout::Islands)
                .ours
                .len(),
            3
        );
    }

    #[test]
    fn our_widgets_leave_no_trace() {
        let (mut a, mut v) = (Ini::parse(APPLETS), Ini::parse(VIEWS));
        a.set(
            "[Containments][1][General]",
            "ItemGeometries-1x1",
            "Applet-30:1,2,3,4,0;",
        );
        let clean = (map(&a), map(&v));
        a.set(
            "[Containments][1][General]",
            "ItemGeometries-1x1",
            "Applet-30:1,2,3,4,0;Applet-901:5,6,7,8,0;",
        );
        a.set(
            "[Containments][1][Applets][901]",
            "plugin",
            crate::pane::NOTE,
        );
        a.set("[Containments][1][Applets][901][Configuration]", "x", "1");
        a.set("[Containments][902]", "plugin", "org.kde.panel");
        a.set("[Containments][902]", "location", "6");
        a.set(
            "[Containments][902][Applets][903]",
            "plugin",
            crate::pane::VITALS,
        );
        v.set("[PlasmaViews][Panel 902]", "panelVisibility", "1");
        v.set("[PlasmaViews][Panel 902][Defaults]", "thickness", "188");
        strip(&mut a, &mut v);
        assert_eq!((map(&a), map(&v)), clean);
    }

    #[test]
    fn layouts_switch_there_and_back() {
        let (mut a, mut v) = (Ini::parse(APPLETS), Ini::parse(VIEWS));
        let mut s = install(&mut a, &mut v, true, None, Layout::Islands);
        let islands = (map(&a), map(&v));
        let mut kept = switch(&mut a, &mut v, &mut s, true, Layout::Classic, None);
        assert_eq!((s.ours.len(), s.arrangement), (1, Layout::Classic));
        assert!(!s.panels.is_empty(), "the old desktop stays saved");
        let bar = container(s.ours[0]);
        assert_eq!(a.get(&bar, "location").as_deref(), Some("4"));
        assert_eq!(
            v.get(
                &format!("[PlasmaViews][Panel {}]", s.ours[0]),
                "panelLengthMode"
            )
            .as_deref(),
            Some("0")
        );
        for (layout, panels) in [(Layout::Side, 2), (Layout::Focus, 3), (Layout::Classic, 1)] {
            switch(&mut a, &mut v, &mut s, true, layout, None);
            assert_eq!(s.ours.len(), panels, "{layout:?}");
            // Your pins and your own widget come along every time.
            assert!(a.text().contains("brave.desktop"), "{layout:?}");
            assert!(a.text().contains("com.me.netspeed"), "{layout:?}");
        }
        assert!(kept.is_plain());
        kept = switch(&mut a, &mut v, &mut s, true, Layout::Islands, Some(kept));
        assert!(!kept.panels.is_empty());
        assert_eq!((map(&a), map(&v)), islands);
        remove(&mut a, &mut v, &s);
        assert_eq!(map(&a), map(&Ini::parse(APPLETS)));
        assert_eq!(map(&v), map(&Ini::parse(VIEWS)));
    }
}
