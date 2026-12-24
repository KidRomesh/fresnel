mod apps;
mod bar;
mod color;
mod deco;
mod ini;
mod palette;
mod pane;
mod plasma;
mod scheme;
mod style;
mod tiling;

use anyhow::{Context, Result, bail};
use ini::{Ini, write_atomic};
use palette::{Mode, Palette};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{Duration, Instant};

const HELP: &str = "\
fresnel: a glass skin for KDE Plasma that follows your wallpaper

  fresnel on                    save your current look, then switch to glass
  fresnel off                   put everything back the way it was
  fresnel toggle                on if off, off if on
  fresnel refresh               read the wallpaper again now
  fresnel status                what is on, and anything that needs attention
  fresnel set mode dark|light
  fresnel set glass 0-100       0 = solid title bars, 100 = almost clear
  fresnel set panels on|off     top islands and dock, or your own taskbar
  fresnel set apps on|off       frost inside Dolphin, Kate and other KDE apps
  fresnel set tiling on|off     windows share the screen (Meta+Shift+T switches it too)
  fresnel set wallpaper FILE    take colours from this picture
  fresnel set wallpaper auto    follow the desktop wallpaper (default)
";

const UNIT: &str = "fresnel.service";
const DECO: &str = "[org.kde.kdecoration2]";
/// Settings in kdeglobals that a colour change touches, besides colour groups.
const GLOBAL_KEYS: [(&str, &str); 8] = [
    ("[General]", "ColorScheme"),
    ("[General]", "ColorSchemeHash"),
    ("[General]", "AccentColor"),
    ("[General]", "LastUsedCustomAccentColor"),
    ("[General]", "accentColorFromWallpaper"),
    ("[General]", "TitlebarIsAccentColored"),
    ("[KDE]", "contrast"),
    ("[KDE]", "frameContrast"),
];

struct Paths {
    config: PathBuf,
    data: PathBuf,
    state: PathBuf,
    cache: PathBuf,
}

impl Paths {
    fn new() -> Result<Self> {
        let home = PathBuf::from(std::env::var_os("HOME").context("HOME is not set")?);
        let xdg = |k: &str, d: &str| {
            std::env::var_os(k)
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .unwrap_or_else(|| home.join(d))
        };
        Ok(Paths {
            config: xdg("XDG_CONFIG_HOME", ".config"),
            data: xdg("XDG_DATA_HOME", ".local/share"),
            state: xdg("XDG_STATE_HOME", ".local/state").join("fresnel"),
            cache: xdg("XDG_CACHE_HOME", ".cache"),
        })
    }
    fn globals(&self) -> PathBuf {
        self.config.join("kdeglobals")
    }
    fn kwin(&self) -> PathBuf {
        self.config.join("kwinrc")
    }
    fn options(&self) -> PathBuf {
        self.config.join("fresnel/config.json")
    }
    fn saved(&self) -> PathBuf {
        self.state.join("before.json")
    }
    fn bar(&self) -> PathBuf {
        self.state.join("bar.json")
    }
    fn applets(&self) -> PathBuf {
        self.config.join("plasma-org.kde.plasma.desktop-appletsrc")
    }
    fn views(&self) -> PathBuf {
        self.config.join("plasmashellrc")
    }
    fn plasmarc(&self) -> PathBuf {
        self.config.join("plasmarc")
    }
    fn tiling(&self) -> PathBuf {
        self.data.join("kwin/scripts").join(tiling::ID)
    }
    fn frost(&self) -> PathBuf {
        self.state.join("apps.json")
    }
    fn kvantum(&self) -> PathBuf {
        self.config.join("Kvantum")
    }
    fn pane(&self) -> PathBuf {
        self.data.join("plasma/plasmoids").join(pane::ID)
    }
    fn style(&self, name: &str) -> PathBuf {
        self.data.join("plasma/desktoptheme").join(name)
    }
    fn active(&self) -> PathBuf {
        self.state.join("active.json")
    }
    fn scheme(&self, slot: &str) -> PathBuf {
        self.data.join(format!("color-schemes/{slot}.colors"))
    }
    fn theme(&self, slot: &str) -> PathBuf {
        self.data.join("aurorae/themes").join(slot)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Options {
    mode: Mode,
    glass: u8,
    panels: bool,
    apps: bool,
    tiling: bool,
    wallpaper: Option<PathBuf>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            mode: Mode::Dark,
            glass: 45,
            panels: true,
            apps: true,
            tiling: false,
            wallpaper: None,
        }
    }
}

/// Your look, exactly as it was before `on`.
#[derive(Serialize, Deserialize)]
struct Before {
    keys: Vec<(String, String, Option<String>)>,
    colours: BTreeMap<String, Vec<String>>,
    decoration: Option<Vec<String>>,
}

#[derive(Serialize, Deserialize, Default, PartialEq, Clone)]
struct Active {
    slot: String,
    wallpaper: PathBuf,
    /// Wallpaper size and date, so a replaced file counts as new.
    stamp: (u64, u64),
}

fn read_json<T: for<'a> Deserialize<'a>>(p: &Path) -> Result<Option<T>> {
    match fs::read(p) {
        Ok(b) => Ok(Some(
            serde_json::from_slice(&b).with_context(|| format!("{} is damaged", p.display()))?,
        )),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn write_json<T: Serialize>(p: &Path, v: &T) -> Result<()> {
    write_atomic(p, &serde_json::to_vec_pretty(v)?)
}

/// How apps were drawn before.
#[derive(Serialize, Deserialize)]
struct AppsBefore {
    widget_style: Option<String>,
    kvantum_theme: Option<String>,
    kvantum_file: bool,
}

fn is_colour_group(g: &str) -> bool {
    g.starts_with("[Colors:") || g.starts_with("[ColorEffects:") || g == "[WM]"
}

impl Before {
    fn capture(p: &Paths) -> Result<Self> {
        let g = Ini::load(&p.globals())?;
        Ok(Before {
            keys: GLOBAL_KEYS
                .iter()
                .map(|&(a, b)| (a.into(), b.into(), g.get(a, b)))
                .collect(),
            colours: g
                .groups()
                .into_iter()
                .filter(|n| is_colour_group(n))
                .filter_map(|n| g.group_lines(&n).map(|l| (n, l)))
                .collect(),
            decoration: Ini::load(&p.kwin())?.group_lines(DECO),
        })
    }

    fn restore_keys(&self, g: &mut Ini) {
        for (group, key, value) in &self.keys {
            match value {
                Some(v) => g.set(group, key, v),
                None => g.unset(group, key),
            }
        }
        // `on` may have created these; don't leave empty shells behind.
        for group in ["[General]", "[KDE]"] {
            if g.group_lines(group).is_some_and(|l| l.is_empty()) {
                g.put_group(group, None);
            }
        }
    }

    fn restore_globals(&self, p: &Paths) -> Result<()> {
        let mut g = Ini::load(&p.globals())?;
        self.restore_keys(&mut g);
        for name in g.groups().into_iter().filter(|n| is_colour_group(n)) {
            if !self.colours.contains_key(&name) {
                g.put_group(&name, None);
            }
        }
        for (name, body) in &self.colours {
            g.put_group(name, Some(body));
        }
        g.save(&p.globals())
    }

    fn restore_frame(&self, p: &Paths) -> Result<()> {
        let mut k = Ini::load(&p.kwin())?;
        k.put_group(DECO, self.decoration.as_deref());
        k.save(&p.kwin())
    }
}

/// Only one fresnel changes settings at a time.
fn lock(p: &Paths) -> Result<fs::File> {
    fs::create_dir_all(&p.state)?;
    let f = fs::File::create(p.state.join("lock"))?;
    f.lock()?;
    Ok(f)
}

fn stamp(f: &Path) -> (u64, u64) {
    fs::metadata(f).map_or((0, 0), |m| {
        let t = m
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs());
        (m.len(), t)
    })
}

const KV: &str = "[General]";
const FROST: [(&str, &str); 2] = [("kvantum", "Fresnel"), ("kvantum-dark", "FresnelDark")];

/// Frost the inside of KDE apps through Kvantum.
///
/// Open apps only reload when the style's *name* changes. Kvantum answers to
/// two names and loads "Fresnel" for one and "FresnelDark" for the other, so
/// writing them in turn makes every open window repaint.
fn frost(p: &Paths, pal: &Palette, glass: u8) -> Result<()> {
    if !plasma::has_kvantum() {
        bail!("Kvantum is missing. Install it with: sudo pacman -S kvantum");
    }
    let chooser = p.kvantum().join("kvantum.kvconfig");
    let mut k = Ini::load(&chooser)?;
    let mut g = Ini::load(&p.globals())?;
    if !p.frost().exists() {
        write_json(
            &p.frost(),
            &AppsBefore {
                widget_style: g.get("[KDE]", "widgetStyle"),
                kvantum_theme: k.get(KV, "theme"),
                kvantum_file: chooser.exists(),
            },
        )?;
    }
    let now = g.get("[KDE]", "widgetStyle");
    let next = usize::from(now.as_deref() == Some(FROST[0].0));
    // Both exist at all times, so an app starting mid-change finds its theme.
    for i in [next, 1 - next] {
        let dir = p.kvantum().join(FROST[i].1);
        if i == next || !dir.exists() {
            apps::write(&dir, FROST[i].1, pal, glass)?;
        }
    }
    k.set(KV, "theme", FROST[0].1);
    k.save(&chooser)?;
    g.set("[KDE]", "widgetStyle", FROST[next].0);
    g.save(&p.globals())?;
    plasma::announce_style()
}

/// Give apps back their old style.
fn thaw(p: &Paths) -> Result<()> {
    let Some(old) = read_json::<AppsBefore>(&p.frost())? else {
        return Ok(());
    };
    let mut g = Ini::load(&p.globals())?;
    match &old.widget_style {
        Some(v) => g.set("[KDE]", "widgetStyle", v),
        None => g.unset("[KDE]", "widgetStyle"),
    }
    if g.group_lines("[KDE]").is_some_and(|l| l.is_empty()) {
        g.put_group("[KDE]", None);
    }
    g.save(&p.globals())?;
    let chooser = p.kvantum().join("kvantum.kvconfig");
    let mut k = Ini::load(&chooser)?;
    match &old.kvantum_theme {
        Some(v) => k.set(KV, "theme", v),
        None => k.unset(KV, "theme"),
    }
    if k.group_lines(KV).is_some_and(|l| l.is_empty()) {
        k.put_group(KV, None);
    }
    if old.kvantum_file || !k.text().trim().is_empty() {
        k.save(&chooser)?;
    } else {
        let _ = fs::remove_file(&chooser);
    }
    let _ = plasma::announce_style();
    std::thread::sleep(Duration::from_millis(400));
    for (_, theme) in FROST {
        let _ = fs::remove_dir_all(p.kvantum().join(theme));
    }
    // Only goes if empty, so a folder of your own stays.
    let _ = fs::remove_dir(p.kvantum());
    fs::remove_file(p.frost())?;
    Ok(())
}

/// Build a skin for the current wallpaper and switch to it.
/// Returns false if nothing changed since last time.
fn apply(p: &Paths, force: bool) -> Result<bool> {
    let engine = plasma::frame_engine()
        .context("KWin's SVG frame engine is missing. Install it with: sudo pacman -S aurorae")?;
    let opt: Options = read_json(&p.options())?.unwrap_or_default();
    let source = match &opt.wallpaper {
        Some(f) => f.clone(),
        None => plasma::wallpaper()?,
    };
    let file = palette::resolve_image(&source, opt.mode)?;
    let last: Active = read_json(&p.active())?.unwrap_or_default();
    let now = stamp(&file);
    if !force && last.wallpaper == file && last.stamp == now {
        return Ok(false);
    }

    let seed = palette::seed_from_file(&file)?;
    let pal = Palette::new(seed, opt.mode);
    let dark = Palette::new(seed, Mode::Dark);
    // KDE ignores a request for the theme it already has, so alternate two names.
    let mut g = Ini::load(&p.globals())?;
    let slot = if g.get("[General]", "ColorScheme").as_deref() == Some("FresnelA") {
        "FresnelB"
    } else {
        "FresnelA"
    };
    write_atomic(
        &p.scheme(slot),
        scheme::colors_file(&pal, &dark, slot).as_bytes(),
    )?;
    deco::write_theme(&p.theme(slot), slot, &pal, opt.glass)?;

    // A personal accent colour would paint over the wallpaper's.
    g.unset("[General]", "AccentColor");
    g.set("[General]", "accentColorFromWallpaper", "false");
    g.save(&p.globals())?;
    plasma::set_scheme(slot)?;

    let mut k = Ini::load(&p.kwin())?;
    k.set(DECO, "library", engine);
    k.set(DECO, "theme", &format!("__aurorae__svg__{slot}"));
    k.set(DECO, "BorderSize", "None");
    k.set(DECO, "BorderSizeAuto", "false");
    k.save(&p.kwin())?;
    plasma::reload_kwin()?;

    if opt.apps {
        // Nice to have: without it, everything else still works.
        if let Err(e) = frost(p, &pal, opt.glass) {
            eprintln!("The inside of apps stays solid: {e:#}");
        }
    }

    write_json(
        &p.active(),
        &Active {
            slot: slot.into(),
            wallpaper: file,
            stamp: now,
        },
    )?;
    Ok(true)
}

/// Undo everything. Works without a desktop too (from a text console).
fn restore(p: &Paths, before: &Before) -> Result<()> {
    tiling_unload(p)?;
    thaw(p)?;
    before.restore_frame(p)?;
    // Let KDE's own tool switch back first so every open app hears about it,
    // then write the saved values so the result is exact.
    let old = before
        .keys
        .iter()
        .find(|k| k.1 == "ColorScheme")
        .and_then(|k| k.2.clone());
    if let Some(name) = old {
        let mut g = Ini::load(&p.globals())?;
        for (group, key, value) in before
            .keys
            .iter()
            .filter(|k| k.1.to_lowercase().contains("accent"))
        {
            match value {
                Some(v) => g.set(group, key, v),
                None => g.unset(group, key),
            }
        }
        g.save(&p.globals())?;
        let _ = plasma::set_scheme(&name);
    }
    before.restore_globals(p)?;
    let live = plasma::reload_kwin().is_ok();
    let _ = plasma::announce_palette();
    if live {
        std::thread::sleep(Duration::from_millis(600));
    } else {
        println!("KWin isn't reachable, so the old title bars return at your next login.");
    }
    for slot in ["FresnelA", "FresnelB"] {
        let _ = fs::remove_file(p.scheme(slot));
        let _ = fs::remove_dir_all(p.theme(slot));
    }
    let _ = fs::remove_file(p.active());
    // Kept, not deleted: a spare copy of your look costs nothing.
    fs::rename(p.saved(), p.state.join("before.last.json"))?;
    Ok(())
}

/// Hand KWin the tiling script, switched on or off.
fn tiling_load(p: &Paths, on: bool) -> Result<()> {
    if p.tiling().exists() && !tiling::is_current(&p.tiling()) {
        // An older version is running: let it put windows back, then go.
        tiling_unload(p)?;
    }
    tiling::write(&p.tiling())?;
    let mut k = Ini::load(&p.kwin())?;
    tiling::load(&mut k, on);
    k.save(&p.kwin())?;
    plasma::reload_kwin()
}

fn tiling_unload(p: &Paths) -> Result<()> {
    if !p.tiling().exists() {
        return Ok(());
    }
    let mut k = Ini::load(&p.kwin())?;
    // Off first, so the script itself can return every window.
    tiling::load(&mut k, false);
    k.save(&p.kwin())?;
    if plasma::reload_kwin().is_ok() {
        std::thread::sleep(Duration::from_millis(900));
        let mut k = Ini::load(&p.kwin())?;
        tiling::unload(&mut k);
        k.save(&p.kwin())?;
        let _ = plasma::reload_kwin();
        std::thread::sleep(Duration::from_millis(600));
    }
    let mut k = Ini::load(&p.kwin())?;
    tiling::clean(&mut k);
    k.save(&p.kwin())?;
    let _ = fs::remove_dir_all(p.tiling());
    Ok(())
}

/// Glass style for panels and pop-ups. Skips the work if it is already right.
fn dress(p: &Paths, opt: &Options) -> Result<()> {
    let name = style::name(opt.mode, opt.glass);
    let old = Ini::load(&p.plasmarc())?.get("[Theme]", "name");
    if old.as_deref() == Some(&name) && p.style(&name).exists() {
        return Ok(());
    }
    style::write(&p.style(&name), &name, opt.mode, opt.glass)?;
    plasma::set_style(&name)?;
    if let Some(o) = old.filter(|o| o.starts_with("fresnel-") && *o != name) {
        let _ = fs::remove_dir_all(p.style(&o));
    }
    Ok(())
}

/// The pane lives in the top-left corner, so KWin's own action there rests.
fn corner_off(p: &Paths) -> Result<()> {
    let Some(mut saved) = read_json::<bar::Saved>(&p.bar())? else {
        return Ok(());
    };
    if saved.corner.is_some() {
        return Ok(());
    }
    let mut k = Ini::load(&p.kwin())?;
    saved.corner = Some(bar::borrow_corner(&mut k));
    write_json(&p.bar(), &saved)?;
    k.save(&p.kwin())?;
    plasma::reload_kwin()
}

/// Swap the taskbar for the islands and dock. Any failure puts it back.
fn bar_on(p: &Paths, opt: &Options) -> Result<()> {
    if let Some(saved) = read_json::<bar::Saved>(&p.bar())? {
        if saved.layout < bar::LAYOUT {
            bar_rearrange(p, saved)?;
        }
        corner_off(p)?;
        return dress(p, opt);
    }
    if !plasma::shell_running() {
        bail!("Plasma's shell isn't running");
    }
    let style = Ini::load(&p.plasmarc())?.get("[Theme]", "name");
    plasma::pause_shell().inspect_err(|_| {
        let _ = plasma::start_shell();
    })?;
    let swap = || -> Result<bar::Saved> {
        let (mut a, mut v) = (Ini::load(&p.applets())?, Ini::load(&p.views())?);
        let mut saved = bar::install(&mut a, &mut v);
        saved.style = style.clone();
        // Plain copies too, in case anyone ever needs to look by hand.
        for (from, to) in [
            (p.applets(), "appletsrc.copy"),
            (p.views(), "plasmashellrc.copy"),
        ] {
            if from.exists() {
                fs::copy(&from, p.state.join(to))?;
            }
        }
        // The way back is on disk before anything changes.
        write_json(&p.bar(), &saved)?;
        a.save(&p.applets())?;
        v.save(&p.views())?;
        Ok(saved)
    };
    let done = swap().and_then(|saved| {
        pane::write(&p.pane(), &std::env::current_exe()?)?;
        corner_off(p)?;
        dress(p, opt)?;
        plasma::start_shell()?;
        plasma::wait_for_panels(&saved.ours)
    });
    if let Err(e) = done {
        if p.bar().exists() {
            bar_off(p).context("and putting the old taskbar back failed; run `fresnel off`")?;
        } else {
            plasma::start_shell()?;
        }
        return Err(e.context("Your old taskbar is back, because the new one didn't start"));
    }
    Ok(())
}

/// Our panels are up but follow an older arrangement: rebuild them in place.
fn bar_rearrange(p: &Paths, mut saved: bar::Saved) -> Result<()> {
    let old_note = fs::read(p.bar())?;
    let live = plasma::shell_running();
    if live {
        plasma::pause_shell().inspect_err(|_| {
            let _ = plasma::start_shell();
        })?;
    }
    let (old_a, old_v) = (Ini::load(&p.applets())?, Ini::load(&p.views())?);
    let swap = |saved: &mut bar::Saved| -> Result<()> {
        let (mut a, mut v) = (old_a.clone(), old_v.clone());
        bar::rearrange(&mut a, &mut v, saved);
        pane::write(&p.pane(), &std::env::current_exe()?)?;
        a.save(&p.applets())?;
        v.save(&p.views())?;
        write_json(&p.bar(), saved)?;
        if live {
            plasma::start_shell()?;
            plasma::wait_for_panels(&saved.ours)?;
        }
        Ok(())
    };
    if let Err(e) = swap(&mut saved) {
        if live {
            let _ = plasma::pause_shell();
        }
        old_a.save(&p.applets())?;
        old_v.save(&p.views())?;
        write_atomic(&p.bar(), &old_note)?;
        if live {
            plasma::start_shell()?;
        }
        return Err(e.context("The new arrangement didn't start, so the previous one is back"));
    }
    Ok(())
}

/// Bring the old taskbar back. Works from a text console too.
fn bar_off(p: &Paths) -> Result<()> {
    let Some(saved) = read_json::<bar::Saved>(&p.bar())? else {
        return Ok(());
    };
    let live = plasma::shell_running();
    if live {
        plasma::pause_shell()?;
    }
    let put_back = (|| -> Result<()> {
        let (mut a, mut v) = (Ini::load(&p.applets())?, Ini::load(&p.views())?);
        bar::remove(&mut a, &mut v, &saved);
        a.save(&p.applets())?;
        v.save(&p.views())?;
        let ours = Ini::load(&p.plasmarc())?
            .get("[Theme]", "name")
            .filter(|n| n.starts_with("fresnel-"));
        if let Some(ours) = ours {
            let _ = plasma::set_style(saved.style.as_deref().unwrap_or("default"));
            let mut t = Ini::load(&p.plasmarc())?;
            match &saved.style {
                Some(s) => t.set("[Theme]", "name", s),
                None => t.unset("[Theme]", "name"),
            }
            if t.group_lines("[Theme]").is_some_and(|l| l.is_empty()) {
                t.put_group("[Theme]", None);
            }
            t.save(&p.plasmarc())?;
            let _ = fs::remove_dir_all(p.style(&ours));
        }
        if let Some(corner) = &saved.corner {
            let mut k = Ini::load(&p.kwin())?;
            bar::return_corner(&mut k, corner);
            k.save(&p.kwin())?;
            let _ = plasma::reload_kwin();
        }
        let _ = fs::remove_dir_all(p.pane());
        fs::rename(p.bar(), p.state.join("bar.last.json"))?;
        Ok(())
    })();
    if live {
        plasma::start_shell()?;
    }
    put_back
}

fn systemctl(args: &[&str]) -> Result<()> {
    let mut c = Command::new("systemctl");
    c.arg("--user").args(args);
    plasma::run(c, Duration::from_secs(10))
}

fn on(p: &Paths) -> Result<()> {
    {
        let _l = lock(p)?;
        let fresh = !p.saved().exists();
        if fresh {
            write_json(&p.saved(), &Before::capture(p)?)?;
        }
        if let Err(e) = apply(p, true) {
            if fresh {
                let before: Before = read_json(&p.saved())?.context("saved look vanished")?;
                restore(p, &before).context("and undoing it failed too; run `fresnel off`")?;
                return Err(e.context("Couldn't switch on. Your old look is back"));
            }
            return Err(e);
        }
    }
    let opt: Options = read_json(&p.options())?.unwrap_or_default();
    if opt.panels {
        let _l = lock(p)?;
        if let Err(e) = bar_on(p, &opt) {
            println!("The title bars and colours are on, but not the top bar and dock.\n  {e:#}");
        }
    }
    {
        let _l = lock(p)?;
        if let Err(e) = tiling_load(p, opt.tiling) {
            println!("Tiling isn't available: {e:#}");
        }
    }
    let exe = std::env::current_exe()?;
    let unit = format!(
        "[Unit]\nDescription=Fresnel: follow the wallpaper\nPartOf=graphical-session.target\nAfter=plasma-plasmashell.service\n\n\
         [Service]\nExecStart=\"{}\" watch\nRestart=on-failure\nRestartSec=5\n\n[Install]\nWantedBy=graphical-session.target\n",
        exe.display()
    );
    write_atomic(&p.config.join("systemd/user").join(UNIT), unit.as_bytes())?;
    let follow = systemctl(&["daemon-reload"])
        .and_then(|()| systemctl(&["enable", UNIT]).and_then(|()| systemctl(&["restart", UNIT])));
    match follow {
        Ok(()) => println!("Glass is on, and it will follow your wallpaper."),
        Err(e) => println!(
            "Glass is on, but it can't follow wallpaper changes by itself ({e:#}).\nRun `fresnel refresh` after changing it."
        ),
    }
    Ok(())
}

fn off(p: &Paths) -> Result<()> {
    let _ = systemctl(&["disable", "--now", UNIT]);
    let _l = lock(p)?;
    let Some(before) = read_json::<Before>(&p.saved())? else {
        println!("Already off.");
        return Ok(());
    };
    bar_off(p).context("bringing the old taskbar back")?;
    restore(p, &before)?;
    let _ = fs::remove_file(p.config.join("systemd/user").join(UNIT));
    println!("Glass is off. Your old look is back.");
    Ok(())
}

fn refresh(p: &Paths) -> Result<()> {
    let _l = lock(p)?;
    if !p.saved().exists() {
        bail!("glass is off; run `fresnel on` first");
    }
    if p.bar().exists() {
        dress(p, &read_json(&p.options())?.unwrap_or_default())?;
    }
    apply(p, true).map(|_| println!("Colours refreshed."))
}

/// What the tiling shortcut calls, so it uses the same switch as the pane.
struct Remote;

#[zbus::interface(name = "org.fresnel.Fresnel")]
impl Remote {
    fn toggle_tiling(&self) {
        let Ok(me) = std::env::current_exe() else {
            return;
        };
        std::thread::spawn(move || {
            let _ = Command::new(me).args(["set", "tiling", "toggle"]).status();
        });
    }
}

fn listen() -> Result<zbus::blocking::Connection> {
    Ok(zbus::blocking::connection::Builder::session()?
        .name("org.fresnel.Fresnel")?
        .serve_at("/org/fresnel/Fresnel", Remote)?
        .build()?)
}

/// Are the live colours still the ones we put there? Another tool (skwd has its
/// own KDE colours) may have painted over them.
fn colours_are_ours(p: &Paths) -> Result<bool> {
    let live = Ini::load(&p.globals())?;
    let Some(name) = live
        .get("[General]", "ColorScheme")
        .filter(|n| n.starts_with("Fresnel"))
    else {
        return Ok(false);
    };
    let ours = Ini::load(&p.scheme(&name))?;
    Ok(live.get("[General]", "AccentColor").is_none()
        && ["[Colors:Window]", "[Colors:View]", "[Colors:Header]"]
            .iter()
            .all(|g| {
                live.get(g, "BackgroundNormal") == ours.get(g, "BackgroundNormal")
                    && live.get(g, "DecorationFocus") == ours.get(g, "DecorationFocus")
            }))
}

/// How long after a new wallpaper (or login) to guard our colours, and how
/// often to repaint in that time. Later changes are yours, so they stay.
const GUARD: Duration = Duration::from_secs(60);
const REPAIRS: u8 = 3;

/// Sleeps until Plasma or skwd writes down a new wallpaper. No polling.
fn watch(p: &Paths) -> Result<()> {
    use inotify::{Inotify, WatchMask};
    let _remote = listen().inspect_err(|e| eprintln!("the tiling shortcut won't work: {e:#}"));
    let mut ino = Inotify::init()?;
    let mask = WatchMask::CLOSE_WRITE | WatchMask::MOVED_TO;
    ino.watches()
        .add(&p.config, mask)
        .context("watching the config folder")?;
    let _ = ino.watches().add(p.cache.join("skwd-wall"), mask);
    let mut buf = [0u8; 8192];
    let mut tries = 0;
    let mut guard_until = Instant::now() + GUARD;
    let mut repairs = 0;
    loop {
        {
            let _l = lock(p)?;
            if !p.saved().exists() {
                return Ok(());
            }
            match apply(p, false) {
                Ok(changed) => {
                    tries = 0;
                    if changed {
                        println!("new wallpaper, new colours");
                        guard_until = Instant::now() + GUARD;
                        repairs = 0;
                    } else if Instant::now() < guard_until
                        && repairs < REPAIRS
                        && !colours_are_ours(p)?
                    {
                        repairs += 1;
                        println!("something else changed the colours, putting ours back");
                        if let Err(e) = apply(p, true) {
                            eprintln!("couldn't put them back: {e:#}");
                        }
                    }
                }
                // Right after login Plasma may not answer yet.
                Err(e) => {
                    tries += 1;
                    eprintln!("keeping the current colours: {e:#}");
                }
            }
        }
        if (1..=5).contains(&tries) {
            std::thread::sleep(Duration::from_secs(4));
            continue;
        }
        loop {
            let hit = ino.read_events_blocking(&mut buf)?.any(|e| {
                e.name.is_some_and(|n| {
                    n == "plasma-org.kde.plasma.desktop-appletsrc"
                        || n == "outputs.json"
                        || n == "kdeglobals"
                })
            });
            if hit {
                break;
            }
        }
        // Let the wallpaper settle, and let other tools finish first.
        std::thread::sleep(Duration::from_millis(1200));
    }
}

fn status(p: &Paths) -> Result<()> {
    let is_on = p.saved().exists();
    println!("Glass: {}", if is_on { "on" } else { "off" });
    let opt: Options = read_json(&p.options())?.unwrap_or_default();
    println!(
        "Mode: {}, glass {}%",
        if opt.mode == Mode::Dark {
            "dark"
        } else {
            "light"
        },
        opt.glass
    );
    if is_on {
        println!(
            "Top bar and dock: {}",
            if p.bar().exists() { "on" } else { "off" }
        );
    }
    println!("Tiling: {}", if opt.tiling { "on" } else { "off" });
    println!(
        "Inside of apps: {}",
        match (p.frost().exists(), plasma::has_kvantum()) {
            (true, _) => "frosted",
            (false, true) => "solid",
            (false, false) => "solid (for frost: sudo pacman -S kvantum)",
        }
    );
    if let Some(a) = read_json::<Active>(&p.active())? {
        println!("Colours from: {}", a.wallpaper.display());
    }
    match plasma::frame_engine() {
        Some(e) => println!("Frame engine: {e}"),
        None => println!("! KWin's SVG frame engine is missing: sudo pacman -S aurorae"),
    }
    match (&opt.wallpaper, plasma::wallpaper()) {
        (Some(f), _) => println!("Fixed picture: {}", f.display()),
        (None, Ok(w)) => println!("Wallpaper now: {}", w.display()),
        (None, Err(e)) => {
            println!("! Can't read the wallpaper: {e:#}\n  Use: fresnel set wallpaper FILE")
        }
    }
    if Ini::load(&p.kwin())?
        .get("[Plugins]", "blurEnabled")
        .as_deref()
        == Some("false")
    {
        println!("! Blur is off: System Settings > Desktop Effects > Blur");
    }
    if is_on && systemctl(&["is-active", UNIT]).is_err() {
        println!("! Not following wallpaper changes. Run: fresnel on");
    }
    Ok(())
}

/// For the pane: the current settings as JSON.
fn state(p: &Paths) -> Result<()> {
    let opt: Options = read_json(&p.options())?.unwrap_or_default();
    let active: Active = read_json(&p.active())?.unwrap_or_default();
    println!(
        "{}",
        serde_json::json!({
            "on": p.saved().exists(),
            "mode": opt.mode,
            "glass": opt.glass,
            "apps": p.frost().exists(),
            "tiling": opt.tiling,
            "wallpaper": opt.wallpaper.unwrap_or_default(),
            "source": active.wallpaper,
        })
    );
    Ok(())
}

/// Commands that restart Plasma's shell must not be the shell's own children,
/// or systemd stops them halfway along with it. The pane's commands are, so
/// hand those over to systemd to run on their own.
fn step_outside(args: &[String]) -> Result<bool> {
    let restarts = matches!(
        args.first().map(String::as_str),
        Some("on" | "off" | "toggle")
    ) || args.get(1).is_some_and(|a| a == "panels");
    let inside = fs::read_to_string("/proc/self/cgroup")
        .is_ok_and(|c| c.contains("plasma-plasmashell.service"))
        || std::env::var_os("FRESNEL_TEST_INSIDE").is_some();
    if !restarts || !inside {
        return Ok(false);
    }
    let mut c = Command::new("systemd-run");
    c.args(["--user", "--collect", "--quiet", "--"])
        .arg(std::env::current_exe()?)
        .args(args);
    plasma::run(c, Duration::from_secs(10)).context("handing over to systemd")?;
    Ok(true)
}

fn set(p: &Paths, key: &str, value: &str) -> Result<()> {
    let mut o: Options = read_json(&p.options())?.unwrap_or_default();
    match (key, value) {
        ("mode", "dark") => o.mode = Mode::Dark,
        ("mode", "light") => o.mode = Mode::Light,
        ("glass", v) => {
            o.glass = v
                .trim_end_matches('%')
                .parse()
                .ok()
                .filter(|n| *n <= 100)
                .context("glass is a number from 0 to 100")?
        }
        ("panels", "on" | "off") => {
            o.panels = value == "on";
            write_json(&p.options(), &o)?;
            if p.saved().exists() {
                let _l = lock(p)?;
                return if o.panels { bar_on(p, &o) } else { bar_off(p) };
            }
        }
        ("apps", "on" | "off") => {
            o.apps = value == "on";
            write_json(&p.options(), &o)?;
            if p.saved().exists() && !o.apps {
                let _l = lock(p)?;
                return thaw(p);
            }
            if o.apps && !plasma::has_kvantum() {
                bail!("Kvantum is missing. Install it with: sudo pacman -S kvantum");
            }
        }
        ("tiling", "on" | "off" | "toggle") => {
            o.tiling = if value == "toggle" {
                !o.tiling
            } else {
                value == "on"
            };
            write_json(&p.options(), &o)?;
            if p.saved().exists() {
                let _l = lock(p)?;
                return tiling_load(p, o.tiling);
            }
        }
        ("wallpaper", "auto") => o.wallpaper = None,
        ("wallpaper", v) => {
            let f = fs::canonicalize(v).with_context(|| format!("no file at {v}"))?;
            palette::seed_from_file(&palette::resolve_image(&f, o.mode)?)?;
            o.wallpaper = Some(f);
        }
        _ => bail!("I don't know that setting\n\n{HELP}"),
    }
    write_json(&p.options(), &o)?;
    if p.saved().exists() {
        refresh(p)
    } else {
        println!("Saved. It applies when you run `fresnel on`.");
        Ok(())
    }
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    if matches!(a[..], [] | ["help" | "-h" | "--help"]) {
        print!("{HELP}");
        return Ok(());
    }
    if step_outside(&args)? {
        return Ok(());
    }
    let p = Paths::new()?;
    match a[..] {
        ["on"] => on(&p),
        ["off"] => off(&p),
        ["toggle"] => {
            if p.saved().exists() {
                off(&p)
            } else {
                on(&p)
            }
        }
        ["refresh"] => refresh(&p),
        ["status"] => status(&p),
        ["state"] => state(&p),
        ["watch"] => watch(&p),
        ["set", k, v] => set(&p, k, v),
        // Draws the skin into a folder without touching the desktop.
        ["render", wall, mode, dir] => {
            let mode = if mode == "light" {
                Mode::Light
            } else {
                Mode::Dark
            };
            let s = palette::seed_from_file(Path::new(wall))?;
            let pal = Palette::new(s, mode);
            let dir = Path::new(dir);
            write_atomic(
                &dir.join("Fresnel.colors"),
                scheme::colors_file(&pal, &Palette::new(s, Mode::Dark), "Fresnel").as_bytes(),
            )?;
            let glass = Options::default().glass;
            style::write(&dir.join("style"), &style::name(mode, glass), mode, glass)?;
            apps::write(&dir.join("kv/Fresnel"), "Fresnel", &pal, glass)?;
            deco::write_theme(&dir.join("Fresnel"), "Fresnel", &pal, glass)
        }
        _ => bail!("I don't know that command\n\n{HELP}"),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("fresnel: {e:#}");
            ExitCode::FAILURE
        }
    }
}
