mod apps;
mod bar;
mod color;
mod deco;
mod hush;
mod ini;
mod keys;
mod notices;
mod palette;
mod pane;
mod panels;
mod plasma;
mod report;
mod rivals;
mod scene;
mod scheme;
mod sky;
mod style;
mod tiling;
mod tray;
mod undo;
mod vitals;
mod walls;
mod weather;

use anyhow::{Context, Result, bail};
use bar::Layout;
use ini::{Ini, write_atomic};
use palette::{Mode, Palette};
use scene::Scene;
use serde::{Deserialize, Serialize};
use sky::Place;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{Duration, Instant};
use walls::{Library, Wall, stamp};

const HELP: &str = "\
fresnel: a glass shell for KDE Plasma that follows your wallpaper

  fresnel on                    save your current look, then switch to glass
  fresnel on --take-over        the same, and let another shell rest meanwhile
  fresnel rest, fresnel wake    let another shell rest, or bring it back beside Fresnel
  fresnel off                   put everything back the way it was
  fresnel quit                  the same, and close the Fresnel window
  fresnel app [PAGE]            open the window: wallpapers, look, panels, widgets, scenes
  fresnel toggle                on if off, off if on
  fresnel refresh               read the wallpaper again now
  fresnel status                what is on, and anything that needs attention

  fresnel wall set NAME         hang a wallpaper; its colours come along
  fresnel wall next|previous|random
  fresnel wall list             every wallpaper in the library
  fresnel wall favourite NAME   mark it, or take the mark off
  fresnel wall scan             look for new pictures now
  fresnel wall defaults on|off  show Fresnel's own wallpapers too
  fresnel wall folder DIR       use another folder (default ~/Pictures/Wallpapers)

  fresnel scene NAME            work, gaming or night; `yours` goes back
  fresnel scene NAME save       that scene becomes what you have now
  fresnel scene NAME reset      that scene is as Fresnel made it again

  fresnel undo                  take the last change back (twenty steps)

  fresnel set mode dark|light
  fresnel set glass 0-100       0 = solid title bars, 100 = almost clear
  fresnel set apps on|off       frost inside Dolphin, Kate and other KDE apps
  fresnel set glow on|off       light in the panels that follows the cursor
  fresnel set daylight on|off   light by day, dark by night
  fresnel set day-wallpaper FILE|none, set night-wallpaper FILE|none
  fresnel set wallpaper FILE    take colours from this picture (`auto`: the desktop's)

  fresnel set panels on|off     Fresnel's panels, or your own taskbar
  fresnel set layout NAME       islands, classic, side or focus
  fresnel panels                list the panels and the tray's icons
  fresnel panels N size 24-120  how thick panel N is
  fresnel panels N hide never|always|dodge
  fresnel tray ICON show|tuck   beside the clock, or behind the tray's arrow
  fresnel set tiling on|off     windows share the screen (Meta+Shift+T switches it too)

  fresnel set vitals|note|sky|weather on|off
  fresnel set vitals-side left|right
  fresnel set vitals-hide graphics,memory,fan,battery   (or none)
  fresnel set note-size small|medium|large
  fresnel set forecast on|off   the weather in the clock's dashboard
  fresnel set sky-motion on|off
  fresnel set sky-picture FILE  a GIF or picture beside the moon (or none)
  fresnel set unit c|f
  fresnel keys                  keyboard shortcuts, and which are missing
  fresnel keys restore          give KDE back the missing ones
  fresnel report                something's wrong? writes ~/fresnel-report.txt
  fresnel place NAME            where you are, for the sun and the weather (or auto)
";

const UNIT: &str = "fresnel.service";
const SKWD: &str = "skwd-daemon.service";
const VERSION: &str = env!("CARGO_PKG_VERSION");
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
    home: PathBuf,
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
            home: home.clone(),
        })
    }
    /// The desktop's Pictures folder, which may have a name in your language.
    fn pictures(&self) -> PathBuf {
        fs::read_to_string(self.config.join("user-dirs.dirs"))
            .ok()
            .and_then(|t| {
                let v = t
                    .lines()
                    .find_map(|l| l.strip_prefix("XDG_PICTURES_DIR="))?
                    .trim()
                    .trim_matches('"')
                    .to_owned();
                Some(match v.strip_prefix("$HOME") {
                    Some(rest) => self.home.join(rest.trim_start_matches('/')),
                    None => PathBuf::from(v),
                })
            })
            .unwrap_or_else(|| self.home.join("Pictures"))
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
    /// Your Fresnel panels while glass is off.
    fn mine(&self) -> PathBuf {
        self.state.join("mine.json")
    }
    /// The wallpaper you last had with Fresnel.
    fn last_wall(&self) -> PathBuf {
        self.state.join("wall.json")
    }
    /// The other shells that rest while Fresnel is on.
    fn rested(&self) -> PathBuf {
        self.state.join("rested.json")
    }
    /// There while skwd is paused by 1.3.0 or older.
    fn skwd(&self) -> PathBuf {
        self.state.join("skwd-paused")
    }
    /// The same for each layout; the first one had the plain name.
    fn mine_of(&self, layout: Layout) -> PathBuf {
        match layout {
            Layout::Islands => self.mine(),
            l => self.state.join(format!("mine-{}.json", l.name())),
        }
    }
    /// Where the widgets on the desktop sat when they were last put away.
    /// Each layout has its own, since each leaves other room.
    fn places(&self) -> PathBuf {
        self.state.join("widget-places.json")
    }
    /// Whether day or night was dressed last.
    fn daylight(&self) -> PathBuf {
        self.state.join("daylight.json")
    }
    fn weather(&self) -> PathBuf {
        self.cache.join("fresnel/weather.json")
    }
    /// The follower's own copy of this program, so it can still put your
    /// desktop back when Fresnel is uninstalled while on.
    fn keeper(&self) -> PathBuf {
        self.state.join("keeper")
    }
    fn note(&self) -> PathBuf {
        self.data.join("fresnel/note.txt")
    }
    fn widget(&self, id: &str) -> PathBuf {
        self.data.join("plasma/plasmoids").join(id)
    }
    fn app_socket(&self) -> PathBuf {
        self.state.join("app.sock")
    }
    fn app_lock(&self) -> PathBuf {
        self.state.join("app.lock")
    }
    fn applets(&self) -> PathBuf {
        self.config.join("plasma-org.kde.plasma.desktop-appletsrc")
    }
    fn views(&self) -> PathBuf {
        self.config.join("plasmashellrc")
    }
    fn notifications(&self) -> PathBuf {
        self.config.join("plasmanotifyrc")
    }
    /// Where notifications popped up before we moved them.
    fn notices(&self) -> PathBuf {
        self.state.join("notices.json")
    }
    /// What you had before the welcome, while it is open.
    fn greeting(&self) -> PathBuf {
        self.state.join("welcome.json")
    }
    /// Panels put away by a clean slate, for undo.
    fn attic(&self) -> PathBuf {
        self.state.join("before-welcome")
    }
    /// What can be taken back, oldest first.
    fn history(&self) -> PathBuf {
        self.state.join("undo.json")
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

/// Goes up when there is something new to greet everybody with.
const WELCOME: u8 = 2;

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
struct Options {
    mode: Mode,
    glass: u8,
    panels: bool,
    apps: bool,
    tiling: bool,
    wallpaper: Option<PathBuf>,
    /// Where the wallpaper library lives.
    walls: Option<PathBuf>,
    /// Fresnel's own wallpapers, next to yours.
    default_walls: bool,
    vitals: bool,
    note: bool,
    sky: bool,
    /// Nothing on the sky moves.
    sky_still: bool,
    /// Yours, beside the moon.
    sky_picture: Option<PathBuf>,
    weather: bool,
    /// The dashboard may ask for the weather, without a card on the desktop.
    forecast: bool,
    layout: Layout,
    /// The light in the panels that follows the cursor.
    glow: bool,
    vitals_left: bool,
    vitals_hide: Vec<String>,
    /// In pixels.
    note_size: u8,
    place: Option<Place>,
    fahrenheit: bool,
    favourites: Vec<PathBuf>,
    /// Light by day, dark by night.
    daylight: bool,
    day_wall: Option<PathBuf>,
    night_wall: Option<PathBuf>,
    /// The scene you are in, and what you had before it.
    scene: Option<String>,
    yours: Option<Scene>,
    /// Your own versions of the scenes.
    scenes: BTreeMap<String, Scene>,
    /// The welcome you have seen.
    welcomed: u8,
}

impl Options {
    /// Where you are, and whether that is only a guess from the time zone.
    fn here(&self) -> (Place, bool) {
        match &self.place {
            Some(p) => (p.clone(), false),
            None => {
                let far = || Place {
                    name: "Greenwich".into(),
                    lat: 51.48,
                    lon: 0.0,
                };
                (sky::guess(Path::new("/")).unwrap_or_else(far), true)
            }
        }
    }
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
            walls: None,
            default_walls: true,
            // Out of sight until you reach for it.
            vitals: true,
            note: false,
            sky: false,
            sky_still: false,
            sky_picture: None,
            weather: false,
            forecast: false,
            layout: Layout::Islands,
            glow: true,
            vitals_left: false,
            vitals_hide: Vec::new(),
            note_size: 15,
            place: None,
            fahrenheit: false,
            favourites: Vec::new(),
            daylight: false,
            day_wall: None,
            night_wall: None,
            scene: None,
            yours: None,
            scenes: BTreeMap::new(),
            welcomed: 0,
        }
    }
}

/// Your look, exactly as it was before `on`. Empty means KDE's own defaults.
#[derive(Serialize, Deserialize, Default)]
struct Before {
    keys: Vec<(String, String, Option<String>)>,
    colours: BTreeMap<String, Vec<String>>,
    decoration: Option<Vec<String>>,
    /// Added in 0.9; older saves go without.
    #[serde(default)]
    walls: Option<Vec<plasma::Hung>>,
}

#[derive(Serialize, Deserialize, Default, PartialEq, Clone)]
struct Active {
    slot: String,
    wallpaper: PathBuf,
    /// Wallpaper size and date, so a replaced file counts as new.
    stamp: (u64, u64),
    /// The clearest glass on which text still reads over it.
    #[serde(default = "thick")]
    clearest: f32,
}

fn thick() -> f32 {
    0.7
}

/// The program everything should call: what you installed, not the follower's copy.
fn program() -> Result<PathBuf> {
    match std::env::var_os("FRESNEL_PROGRAM") {
        Some(p) => Ok(p.into()),
        None => std::env::current_exe().context("where is this program?"),
    }
}

/// What the widgets were written by. They call the program by its full path,
/// so a move counts as a change too.
fn mark() -> Result<String> {
    // Two builds can carry the same number while a version is being tested.
    let me = program()?;
    let (size, date) = stamp(&me);
    Ok(format!("{VERSION} {size} {date} {}", me.display()))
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

/// The way back is too important for one copy.
fn write_twice<T: Serialize>(p: &Path, v: &T) -> Result<()> {
    write_json(&spare(p), v)?;
    write_json(p, v)
}

fn spare(p: &Path) -> PathBuf {
    p.with_extension("copy.json")
}

fn read_either<T: for<'a> Deserialize<'a>>(p: &Path) -> Option<T> {
    read_json(p)
        .ok()
        .flatten()
        .or_else(|| read_json(&spare(p)).ok().flatten())
}

/// How apps were drawn before.
#[derive(Serialize, Deserialize, Default)]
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
            walls: plasma::hung().ok(),
        })
    }

    /// No note at all: every colour setting goes, and KDE uses its own.
    fn kde_defaults() -> Self {
        Before {
            keys: GLOBAL_KEYS
                .iter()
                .map(|&(a, b)| (a.into(), b.into(), None))
                .collect(),
            ..Default::default()
        }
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

const KV: &str = "[General]";
const FROST: [(&str, &str); 2] = [("kvantum", "Fresnel"), ("kvantum-dark", "FresnelDark")];

/// Frost the inside of KDE apps through Kvantum.
///
/// Open apps only reload when the style's *name* changes. Kvantum answers to
/// two names and loads "Fresnel" for one and "FresnelDark" for the other, so
/// writing them in turn makes every open window repaint.
fn frost(p: &Paths, pal: &Palette, body: f32) -> Result<()> {
    if !plasma::has_kvantum() {
        bail!(
            "Kvantum is missing. Install it with: {}",
            plasma::install_with("kvantum", "kvantum")
        );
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
            apps::write(&dir, FROST[i].1, pal, body)?;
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
    if !p.frost().exists() {
        return Ok(());
    }
    // If the note is damaged, KDE's own style is the safe answer.
    let old: AppsBefore = read_json(&p.frost()).ok().flatten().unwrap_or_default();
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

/// See `palette::clearest`. From the small copy when the library has one.
fn clearest(p: &Paths, opt: &Options, file: &Path, pal: &Palette) -> f32 {
    let thumb = library(p, opt)
        .walls()
        .iter()
        .find(|w| w.path == file)
        .map(|w| w.thumb.clone());
    thumb
        .and_then(|t| image::open(t).ok())
        .or_else(|| image::open(file).ok())
        .map_or_else(thick, |i| palette::clearest(pal, &palette::patches(&i)))
}

/// Build a skin for the current wallpaper and switch to it.
/// Returns false if nothing changed since last time.
fn apply(p: &Paths, force: bool) -> Result<bool> {
    apply_wall(p, force, None)
}

/// With `pick`, also hang that picture, at the moment the colours change.
fn apply_wall(p: &Paths, force: bool, pick: Option<&Wall>) -> Result<bool> {
    let engine = plasma::frame_engine().with_context(|| {
        format!(
            "KWin's SVG frame engine is missing. Install it with: {}",
            plasma::install_with("aurorae", "aurorae")
        )
    })?;
    let opt: Options = read_json(&p.options())?.unwrap_or_default();
    let source = match (pick, &opt.wallpaper) {
        (Some(w), _) => w.path.clone(),
        (None, Some(f)) => f.clone(),
        (None, None) => plasma::wallpaper()?,
    };
    let file = palette::resolve_image(&source, opt.mode)?;
    let last: Active = read_json(&p.active())?.unwrap_or_default();
    let now = stamp(&file);
    if !force && last.wallpaper == file && last.stamp == now {
        return Ok(false);
    }

    let seed = match pick {
        Some(w) => w.seed,
        // Already in the library? Then its colours are known.
        None => match library(p, &opt)
            .walls()
            .iter()
            .find(|w| w.path == file && w.stamp == now)
        {
            Some(w) => w.seed,
            None => palette::seed_from_file(&file)?,
        },
    };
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
    let clearest = clearest(p, &opt, &file, &pal);
    let body = palette::solid(opt.glass, clearest);
    deco::write_theme(&p.theme(slot), slot, &pal, body)?;

    // A personal accent colour would paint over the wallpaper's.
    g.unset("[General]", "AccentColor");
    g.set("[General]", "accentColorFromWallpaper", "false");
    g.save(&p.globals())?;
    if let Some(w) = pick {
        plasma::hang(&w.path)?;
    }
    plasma::set_scheme(slot)?;
    let active = Active {
        slot: slot.into(),
        wallpaper: file,
        stamp: now,
        clearest,
    };
    if p.bar().exists() {
        dress(p, &opt, &active)?;
    }

    let mut k = Ini::load(&p.kwin())?;
    k.set(DECO, "library", engine);
    k.set(DECO, "theme", &format!("__aurorae__svg__{slot}"));
    k.set(DECO, "BorderSize", "None");
    k.set(DECO, "BorderSizeAuto", "false");
    k.save(&p.kwin())?;
    plasma::reload_kwin()?;

    if opt.apps {
        // Nice to have: without it, everything else still works.
        if let Err(e) = frost(p, &pal, body) {
            eprintln!("The inside of apps stays solid: {e:#}");
        }
    }

    write_json(&p.active(), &active)?;
    Ok(true)
}

/// Open the window, or bring it forward if it is open.
/// KDE already ships the program that runs QML.
fn app(p: &Paths, page: &str) -> Result<()> {
    use std::io::{Seek, Write};
    fs::create_dir_all(&p.state)?;
    let mut lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(p.app_lock())?;
    if lock.try_lock().is_err() {
        if !page.is_empty() {
            use std::os::unix::net::UnixStream;
            if let Ok(mut s) = UnixStream::connect(p.app_socket()) {
                let _ = s.write_all(page.as_bytes());
            }
        }
        return plasma::raise_app(&p.cache.join("fresnel/raise.js"));
    }
    let file = p.cache.join("fresnel/app/Main.qml");
    let first = if page.is_empty() { "wallpapers" } else { page };
    pane::write_app(&file, &program()?, first)?;
    let mut tried = String::new();
    for runner in [
        "qml6",
        "qml-qt6",
        "/usr/lib/qt6/bin/qml",
        "/usr/lib64/qt6/bin/qml",
    ] {
        let child = Command::new(runner)
            .args(["--apptype", "widget"])
            .arg(&file)
            .env("QT_QUICK_CONTROLS_STYLE", "Basic")
            // Qt's runner hands KWin its own badge, which then beats the prism
            // from our desktop file. Without this it has no way to.
            .env(
                "QT_WAYLAND_DISABLED_INTERFACES",
                "xdg_toplevel_icon_manager_v1",
            )
            .spawn();
        match child {
            Ok(mut c) => {
                lock.set_len(0)?;
                lock.rewind()?;
                write!(lock, "{}", c.id())?;
                c.wait()?;
                return Ok(());
            }
            Err(e) => tried = format!("{runner}: {e}"),
        }
    }
    bail!(
        "can't open the window ({tried}). Install it with: {}",
        plasma::install_with("qt6-declarative", "qt6-qtdeclarative-devel")
    )
}

fn await_page(p: &Paths) -> Result<()> {
    use std::io::Read;
    use std::os::unix::net::UnixListener;
    let _ = fs::remove_file(p.app_socket());
    let l = UnixListener::bind(p.app_socket())?;
    let mut page = String::new();
    l.accept()?.0.take(20).read_to_string(&mut page)?;
    println!("{page}");
    Ok(())
}

fn quit(p: &Paths) -> Result<()> {
    off(p)?;
    close_window(p);
    Ok(())
}

/// Close the Fresnel window, if one is open.
fn close_window(p: &Paths) {
    // Only a window that is really open holds the lock.
    let open = || fs::File::open(p.app_lock()).is_ok_and(|f| f.try_lock().is_err());
    if open()
        && let Ok(pid) = fs::read_to_string(p.app_lock())
        && pid.parse::<u32>().is_ok_and(|n| n > 1)
    {
        let _ = Command::new("kill").arg(&pid).status();
        // Whoever opens the next one finds the way free.
        for _ in 0..40 {
            if !open() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

fn library(p: &Paths, opt: &Options) -> Library {
    let folder = opt
        .walls
        .clone()
        .unwrap_or_else(|| p.pictures().join("Wallpapers"));
    // Installed by hand they live in your home, by a package in /usr/share.
    let own = std::iter::once(p.data.clone())
        .chain(
            std::env::var("XDG_DATA_DIRS")
                .ok()
                .filter(|d| !d.is_empty())
                .unwrap_or_else(|| "/usr/local/share:/usr/share".into())
                .split(':')
                .map(PathBuf::from),
        )
        .map(|d| d.join("fresnel/wallpapers"))
        .find(|d| d.is_dir());
    Library::new(folder, p.cache.join("fresnel")).with_own(own, opt.default_walls)
}

/// Everything about the wallpaper library.
fn wall(p: &Paths, args: &[&str]) -> Result<()> {
    let mut opt: Options = read_json(&p.options())?.unwrap_or_default();
    let lib = library(p, &opt);
    let now = || plasma::wallpaper().ok();
    if lib.walls().is_empty() && !matches!(args, ["scan" | "folder" | "defaults", ..]) {
        lib.scan()?;
    }
    let pick = match args {
        ["scan"] => {
            let t = Instant::now();
            let r = lib.scan()?;
            println!(
                "{} wallpapers in {}: {} new, {} gone ({:.1}s)",
                r.total,
                lib.folder.display(),
                r.added,
                r.removed,
                t.elapsed().as_secs_f32()
            );
            for f in r.unreadable {
                println!("! can't read {}", f.display());
            }
            return Ok(());
        }
        ["list"] => {
            let now = now();
            for w in lib.walls() {
                let mark = if Some(&w.path) == now.as_ref() {
                    "*"
                } else {
                    " "
                };
                let own = Path::new(w.path.file_name().unwrap_or_default());
                let shown = w.path.strip_prefix(&lib.folder).unwrap_or(own);
                println!("{mark} {:>4}x{:<4}  {}", w.width, w.height, shown.display());
            }
            return Ok(());
        }
        // For the picker: everything it needs in one go.
        ["list", "--json"] => {
            let walls: Vec<_> = lib
                .walls()
                .iter()
                .map(|w| {
                    let c = Palette::new(w.seed, opt.mode);
                    serde_json::json!({
                        "path": w.path, "thumb": w.thumb, "width": w.width, "height": w.height,
                        "favourite": opt.favourites.contains(&w.path), "hue": w.seed.hue, "grey": w.seed.chroma <= 0.025, "accent": c.accent.hex(), "on_accent": c.on_accent.hex(), "text": c.text.hex(), "window": c.window.hex(),
                    })
                })
                .collect();
            println!(
                "{}",
                serde_json::json!({
                    "folder": lib.folder, "current": now(), "walls": walls,
                    "defaults": opt.default_walls, "has_defaults": lib.has_own(),
                })
            );
            return Ok(());
        }
        ["defaults", v @ ("on" | "off")] => {
            opt.default_walls = *v == "on";
            write_json(&p.options(), &opt)?;
            let lib = library(p, &opt);
            if opt.default_walls && !lib.has_own() {
                bail!("Fresnel's wallpapers aren't installed. Run install.sh again");
            }
            // A missing folder of your own is no reason to fail.
            let _ = lib.scan();
            println!("{} wallpapers", lib.walls().len());
            return Ok(());
        }
        ["favourite", what] => {
            let w = lib.find(what)?;
            let before = opt.favourites.len();
            opt.favourites.retain(|f| *f != w.path);
            if opt.favourites.len() == before {
                opt.favourites.push(w.path);
            }
            return write_json(&p.options(), &opt);
        }
        ["folder"] => {
            println!("{}", lib.folder.display());
            return Ok(());
        }
        ["folder", dir] => {
            let dir = fs::canonicalize(dir).with_context(|| format!("no folder at {dir}"))?;
            opt.walls = Some(dir);
            let r = library(p, &opt).scan()?;
            write_json(&p.options(), &opt)?;
            println!("{} wallpapers found", r.total);
            if p.saved().exists() {
                // The follower watches the old folder until it starts again.
                let _ = systemctl(&["restart", UNIT]);
            }
            return Ok(());
        }
        ["set", what] => lib.find(what)?,
        ["next"] => lib.neighbour(now().as_deref(), 1)?,
        ["previous"] => lib.neighbour(now().as_deref(), -1)?,
        ["random"] => lib.surprise(now().as_deref())?,
        _ => bail!("I don't know that wallpaper command. `fresnel help` lists them"),
    };
    let _l = lock(p)?;
    if p.saved().exists() {
        if opt.wallpaper.take().is_some() {
            // Choosing a wallpaper means its colours too, not a fixed picture's.
            write_json(&p.options(), &opt)?;
        }
        apply_wall(p, true, Some(&pick))?;
    } else {
        plasma::hang(&pick.path)?;
    }
    println!(
        "{}",
        pick.path.file_name().unwrap_or_default().to_string_lossy()
    );
    Ok(())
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
    let _ = fs::rename(p.saved(), p.state.join("before.last.json"));
    let _ = fs::remove_file(spare(&p.saved()));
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
///
/// It carries its own copy of the colours, so nothing else that writes KDE's
/// settings can repaint the panels. Plasma reads that copy only when the name
/// changes, so the colours are part of the name.
fn dress(p: &Paths, opt: &Options, active: &Active) -> Result<()> {
    let colours = fs::read(p.scheme(&active.slot)).unwrap_or_default();
    let body = palette::solid(
        opt.glass,
        if active.clearest > 0.0 {
            active.clearest
        } else {
            thick()
        },
    );
    let name = style::name(opt.mode, body, &colours);
    let old = Ini::load(&p.plasmarc())?.get("[Theme]", "name");
    if old.as_deref() == Some(&name) && p.style(&name).exists() {
        return Ok(());
    }
    style::write(&p.style(&name), &name, opt.mode, body)?;
    if !colours.is_empty() {
        write_atomic(&p.style(&name).join("colors"), &colours)?;
    }
    plasma::set_style(&name)?;
    if let Some(o) = old.filter(|o| o.starts_with("fresnel-") && *o != name) {
        let _ = fs::remove_dir_all(p.style(&o));
    }
    Ok(())
}

/// Keep notifications on the screen. Our panels may be up without this, so
/// trouble is only told.
fn aim_notices(p: &Paths, ours: bool) {
    let done = || -> Result<()> {
        let want = if ours {
            notices::corner(&Ini::load(&p.applets())?, &Ini::load(&p.views())?)
        } else {
            None
        };
        if notices::aim(&p.notifications(), &p.notices(), want)? {
            let _ = plasma::announce_notices();
        }
        Ok(())
    };
    if let Err(e) = done() {
        eprintln!("! placing the notifications: {e:#}");
    }
}

/// Swap the taskbar for the islands and dock. Any failure puts it back.
fn bar_on(p: &Paths, opt: &Options) -> Result<()> {
    if let Some(saved) = read_json::<bar::Saved>(&p.bar())? {
        if saved.layout < bar::LAYOUT || saved.version != mark()? {
            bar_rearrange(p, saved, None)?;
        }
        bar_move(p, opt.layout)?;
        aim_notices(p, true);
        instead(p, true);
        let active: Active = read_json(&p.active())?.unwrap_or_default();
        return dress(p, opt, &active);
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
        bar::strip(&mut a, &mut v);
        let mine = read_json(&p.mine_of(opt.layout)).ok().flatten();
        let dash = plasma::has_widget(bar::DASH);
        let mut saved = bar::install(&mut a, &mut v, dash, mine, opt.layout);
        saved.version = mark()?;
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
        write_twice(&p.bar(), &saved)?;
        a.save(&p.applets())?;
        v.save(&p.views())?;
        Ok(saved)
    };
    let done = swap().and_then(|saved| {
        pane::write(&p.pane(), &program()?)?;
        pane::write_clock(&p.widget(pane::CLOCK), &program()?)?;
        pane::write_icons(&p.widget(pane::ICONS))?;
        let active: Active = read_json(&p.active())?.unwrap_or_default();
        dress(p, opt, &active)?;
        aim_notices(p, true);
        plasma::start_shell()?;
        plasma::wait_for_panels(&saved.ours)
    });
    if let Err(e) = done {
        if p.bar().exists() {
            bar_off(p).context("and putting the old taskbar back failed; run `fresnel off`")?;
            // Whatever didn't start shouldn't be tried again next time.
            let _ = fs::remove_file(p.mine_of(opt.layout));
        } else {
            plasma::start_shell()?;
        }
        return Err(e.context("Your old taskbar is back, because the new one didn't start"));
    }
    instead(p, true);
    Ok(())
}

/// What our icons do instead of KDE while they are up.
fn instead(p: &Paths, ours: bool) {
    clip_key(p, ours);
    volume_bar(p, ours);
}

/// One answer to the volume keys: ours in the tray, or KDE's bar.
fn volume_bar(p: &Paths, ours: bool) {
    let note = p.state.join("volume.json");
    let ours = ours && panels::shown("Sound");
    match hush::rest(&p.config.join("plasmaparc"), &note, ours) {
        Ok(true) => {
            let _ = plasma::announce("/plasmaparc", "General", &hush::KEYS);
        }
        Ok(false) => {}
        Err(e) => eprintln!("! KDE's volume bar: {e:#}"),
    }
}

/// Meta+V opens our clipboard list while there is one, and KDE's otherwise.
fn clip_key(p: &Paths, ours: bool) {
    let note = p.state.join("clip.json");
    let done = if ours && panels::shown("Clipboard") {
        keys::borrow_clip(&note)
    } else {
        keys::return_clip(&note, Some(&p.config.join("kglobalshortcutsrc")))
    };
    if let Err(e) = done {
        eprintln!("The clipboard's shortcut stays with KDE: {e:#}");
    }
}

/// Put our widgets out, or with `show` off take them away for now.
fn widgets(p: &Paths, opt: &Options, show: bool) -> Result<()> {
    let wanted = |id: &str| {
        show && match id {
            pane::VITALS => opt.vitals,
            pane::NOTE => opt.note,
            pane::WEATHER => opt.weather,
            pane::SKY => opt.sky,
            // Your own taskbar stays as it is.
            _ => opt.glow && p.bar().exists(),
        }
    };
    let exe = program()?;
    for id in pane::WIDGETS.into_iter().filter(|id| wanted(id)) {
        pane::write_widget(&p.widget(id), id, &exe)?;
    }
    let layout = read_json::<bar::Saved>(&p.bar())
        .ok()
        .flatten()
        .map_or("own", |b| b.arrangement.name());
    let mut all: BTreeMap<String, BTreeMap<String, plasma::Place>> =
        read_json(&p.places()).ok().flatten().unwrap_or_default();
    let mut places = all.get(layout).cloned().unwrap_or_default();
    // New to this layout: start from where it sits in the last one.
    for (id, at) in all.get("last").into_iter().flatten() {
        places.entry(id.clone()).or_insert(*at);
    }
    let was = plasma::widgets(&plasma::Wanted {
        vitals: wanted(pane::VITALS).then_some(if opt.vitals_left { "left" } else { "right" }),
        desk: [
            (pane::NOTE, [48, 60, 280, 220]),
            (pane::WEATHER, [48, 300, 280, 200]),
            (pane::SKY, [48, 520, 280, 200]),
        ]
        .into_iter()
        .map(|(id, home)| {
            let at = places.get(id).copied().unwrap_or(home);
            (id, wanted(id).then_some(at))
        })
        .collect(),
        glow: wanted(pane::GLOW),
        tick: (std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis())
            % 2_000_000_000) as u32,
    })?;
    if !was.is_empty() {
        places.extend(was);
        all.insert(layout.into(), places.clone());
        all.insert("last".into(), places);
        write_json(&p.places(), &all)?;
    }
    for id in pane::WIDGETS.into_iter().filter(|id| !wanted(id)) {
        let _ = fs::remove_dir_all(p.widget(id));
    }
    Ok(())
}

/// The sticky note's words.
fn note(p: &Paths, args: &[&str]) -> Result<()> {
    match args {
        [] => {
            match fs::read_to_string(p.note()) {
                Ok(t) => print!("{t}"),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(e).context("reading the note"),
            }
            Ok(())
        }
        ["save", words] => write_atomic(&p.note(), words.as_bytes()),
        _ => bail!("Use: fresnel note, or fresnel note save WORDS"),
    }
}

/// Up to layout 6 the pane sat in the top-left corner and KWin's action there rested.
fn corner_back(p: &Paths, saved: &bar::Saved) -> Result<()> {
    if let Some(corner) = &saved.corner {
        let mut k = Ini::load(&p.kwin())?;
        bar::return_corner(&mut k, corner);
        k.save(&p.kwin())?;
        let _ = plasma::reload_kwin();
    }
    Ok(())
}

/// Change to another layout, if our panels are up in a different one.
fn bar_move(p: &Paths, to: Layout) -> Result<()> {
    match read_json::<bar::Saved>(&p.bar())? {
        Some(saved) if saved.arrangement != to => bar_rearrange(p, saved, Some(to)),
        _ => Ok(()),
    }
}

/// Our panels are up but follow an older arrangement, or should go to another
/// layout: do it in place.
fn bar_rearrange(p: &Paths, mut saved: bar::Saved, to: Option<Layout>) -> Result<()> {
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
        let dash = plasma::has_widget(bar::DASH);
        if let Some(to) = to {
            bar::strip(&mut a, &mut v);
            let mine = read_json(&p.mine_of(to)).ok().flatten();
            let from = saved.arrangement;
            let old = bar::switch(&mut a, &mut v, saved, dash, to, mine);
            write_json(&p.mine_of(from), &old)?;
        } else if saved.layout < bar::LAYOUT {
            bar::rearrange(&mut a, &mut v, saved, dash);
        } else if saved.shape.is_empty() {
            saved.shape = bar::plain_shape(dash, saved.arrangement);
        }
        saved.version = mark()?;
        let exe = program()?;
        pane::write(&p.pane(), &exe)?;
        pane::write_clock(&p.widget(pane::CLOCK), &exe)?;
        pane::write_icons(&p.widget(pane::ICONS))?;
        for id in pane::WIDGETS {
            if p.widget(id).exists() {
                pane::write_widget(&p.widget(id), id, &exe)?;
            }
        }
        a.save(&p.applets())?;
        v.save(&p.views())?;
        write_twice(&p.bar(), saved)?;
        aim_notices(p, true);
        if live {
            plasma::start_shell()?;
            plasma::wait_for_panels(&bar::still_there(&Ini::load(&p.applets())?, &saved.ours))?;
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
        aim_notices(p, true);
        if let Some(to) = to {
            // Whatever didn't start shouldn't be tried again next time.
            let _ = fs::remove_file(p.mine_of(to));
        }
        if live {
            plasma::start_shell()?;
        }
        return Err(e.context("The new arrangement didn't start, so the previous one is back"));
    }
    corner_back(p, &saved)?;
    saved.corner = None;
    write_twice(&p.bar(), &saved)?;
    if live {
        instead(p, true);
    }
    Ok(())
}

/// Bring the old taskbar back. Works from a text console too.
fn bar_off(p: &Paths) -> Result<()> {
    aim_notices(p, false);
    instead(p, false);
    if !p.bar().exists() && !spare(&p.bar()).exists() {
        return Ok(());
    }
    let Some(saved) = read_either::<bar::Saved>(&p.bar()) else {
        return standard_bar(p);
    };
    let live = plasma::shell_running();
    if live {
        plasma::pause_shell()?;
        let _ = keys::sweep(&[]);
    }
    let put_back = (|| -> Result<()> {
        let (mut a, mut v) = (Ini::load(&p.applets())?, Ini::load(&p.views())?);
        bar::strip(&mut a, &mut v);
        let mine = bar::remove(&mut a, &mut v, &saved);
        write_json(&p.mine_of(saved.arrangement), &mine)?;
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
        corner_back(p, &saved)?;
        let _ = fs::remove_dir_all(p.pane());
        let _ = fs::remove_dir_all(p.widget(pane::CLOCK));
        let _ = fs::remove_dir_all(p.widget(pane::ICONS));
        let _ = fs::rename(p.bar(), p.state.join("bar.last.json"));
        let _ = fs::remove_file(spare(&p.bar()));
        Ok(())
    })();
    if live {
        plasma::start_shell()?;
    }
    put_back
}

/// The note about the old taskbar is lost: give KDE's standard one.
fn standard_bar(p: &Paths) -> Result<()> {
    plasma::standard_panel()?;
    let _ = plasma::set_style("default");
    let mut t = Ini::load(&p.plasmarc())?;
    if let Some(ours) = t
        .get("[Theme]", "name")
        .filter(|n| n.starts_with("fresnel-"))
    {
        let _ = fs::remove_dir_all(p.style(&ours));
    }
    t.unset("[Theme]", "name");
    if t.group_lines("[Theme]").is_some_and(|l| l.is_empty()) {
        t.put_group("[Theme]", None);
    }
    t.save(&p.plasmarc())?;
    let _ = fs::remove_dir_all(p.pane());
    let _ = fs::remove_dir_all(p.widget(pane::CLOCK));
    let _ = fs::remove_dir_all(p.widget(pane::ICONS));
    let _ = fs::remove_file(p.bar());
    let _ = fs::remove_file(spare(&p.bar()));
    Ok(())
}

fn systemctl(args: &[&str]) -> Result<()> {
    let mut c = Command::new("systemctl");
    c.arg("--user").args(args);
    plasma::run(c, Duration::from_secs(10))
}

/// Two shells on one desktop is one too many. Ask first, then let the other rest.
fn take_over(p: &Paths, agreed: bool) -> Result<()> {
    use std::io::{IsTerminal, Write};
    let _l = lock(p)?;
    let mut found = rivals::find(&p.views());
    if found.is_empty() {
        return Ok(());
    }
    let names = found.names().join(" and ");
    let are = if found.names().len() > 1 { "are" } else { "is" };
    if !agreed {
        if !std::io::stdin().is_terminal() {
            bail!("{names} {are} running. Open Fresnel to let it take over");
        }
        print!(
            "{names} {are} running. While Fresnel is on, the other shell rests and Fresnel has\n\
             your panels, colours and wallpaper. The other shell's settings aren't changed,\n\
             and it comes back with `fresnel off`. Go on? [y/N] "
        );
        std::io::stdout().flush()?;
        let mut said = String::new();
        std::io::stdin().read_line(&mut said)?;
        if !matches!(said.trim().to_lowercase().as_str(), "y" | "yes") {
            bail!("nothing was changed");
        }
    }
    if let Some(old) = read_either::<rivals::Rested>(&p.rested()) {
        found.merge(old);
    }
    let done = rivals::rest(&mut found, &p.views(), |r| write_twice(&p.rested(), r));
    done.with_context(|| format!("{names} couldn't be put to rest"))
}

/// Paused by 1.3.0 or older, which noted it in its own way.
fn wake_skwd(p: &Paths) {
    if p.skwd().exists() {
        let _ = systemctl(&["enable", "--now", SKWD]);
        let _ = fs::remove_file(p.skwd());
    }
}

/// Bring the others back while Fresnel stays on.
fn wake_beside(p: &Paths) -> Result<()> {
    let _l = lock(p)?;
    if read_either::<rivals::Rested>(&p.rested()).is_some_and(|r| !r.may_wake()) {
        bail!("that one needs the whole desktop. Switch Fresnel off to bring it back");
    }
    wake_skwd(p);
    wake(p)
}

/// Fresnel goes, the others come back.
fn wake(p: &Paths) -> Result<()> {
    let Some(rested) = read_either::<rivals::Rested>(&p.rested()) else {
        return Ok(());
    };
    rivals::bring_back(&rested, &p.views())?;
    println!("Back again: {}.", rested.names().join(" and "));
    let _ = fs::remove_file(p.rested());
    let _ = fs::remove_file(spare(&p.rested()));
    Ok(())
}

fn on(p: &Paths, agreed: bool) -> Result<()> {
    if p.saved().exists() || spare(&p.saved()).exists() {
        let done = switch_on(p);
        free_keys(p);
        return done;
    }
    if let Ok(d) = std::env::var("XDG_CURRENT_DESKTOP")
        && !d.is_empty()
        && !d.to_uppercase().contains("KDE")
    {
        bail!("Fresnel needs KDE Plasma, and this session is {d}. Log in to Plasma and try again");
    }
    let done = take_over(p, agreed).and_then(|()| switch_on(p));
    if done.is_err() && !p.saved().exists() {
        wake(p)?;
    } else {
        free_keys(p);
    }
    done
}

fn switch_on(p: &Paths) -> Result<()> {
    let fresh_start;
    {
        let _l = lock(p)?;
        let saved = read_either::<Before>(&p.saved());
        let fresh = saved.is_none() && !wearing(p)?;
        fresh_start = fresh;
        match saved {
            None if fresh => write_twice(&p.saved(), &Before::capture(p)?)?,
            // The old look is lost, so going back means KDE's defaults.
            None => write_twice(&p.saved(), &Before::kde_defaults())?,
            // Saves from before 0.9 don't know the wallpaper yet.
            Some(mut b) if b.walls.is_none() => {
                b.walls = plasma::hung().ok();
                write_twice(&p.saved(), &b)?;
            }
            Some(b) => write_twice(&p.saved(), &b)?,
        }
        let mut opt: Options = read_json(&p.options())?.unwrap_or_default();
        // Coming back: the wallpaper you last had with Fresnel.
        let last = fresh
            .then(|| read_json::<PathBuf>(&p.last_wall()).ok().flatten())
            .flatten()
            .filter(|_| opt.wallpaper.take().is_none())
            .and_then(|w| library(p, &opt).find(&w.to_string_lossy()).ok())
            // The very first time: something nice to start with.
            .or_else(|| {
                if !fresh || p.last_wall().exists() || opt.wallpaper.is_some() {
                    return None;
                }
                let lib = library(p, &opt);
                lib.scan().ok()?;
                lib.welcome()
            })
            // The picture on the desktop is gone, but we know one by that name.
            .or_else(|| {
                let hangs = plasma::wallpaper().ok().filter(|w| !w.exists())?;
                let lib = library(p, &opt);
                lib.scan().ok()?;
                lib.find(&hangs.to_string_lossy()).ok()
            });
        if let Err(e) = apply_wall(p, true, last.as_ref()) {
            if fresh {
                let before: Before = read_json(&p.saved())?.context("saved look vanished")?;
                restore(p, &before).context("and undoing it failed too; run `fresnel off`")?;
                return Err(e.context("Couldn't switch on. Your old look is back"));
            }
            return Err(e);
        }
    }
    let opt: Options = read_json(&p.options())?.unwrap_or_default();
    // A window from before an update knows neither the new panels nor the new
    // buttons.
    let older = match read_json::<bar::Saved>(&p.bar()).ok().flatten() {
        Some(saved) => saved.version != mark()?,
        None => false,
    };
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
        if let Err(e) = widgets(p, &opt, true) {
            println!("The widgets aren't available: {e:#}");
        }
    }
    let exe = program()?;
    let keeper = p.keeper();
    // Beside it first: a running program can't be written over.
    let new = keeper.with_extension("new");
    fs::copy(std::env::current_exe()?, &new).context("copying the program")?;
    fs::rename(&new, &keeper)?;
    let unit = format!(
        "[Unit]\nDescription=Fresnel: follow the wallpaper\nPartOf=graphical-session.target\nAfter=plasma-plasmashell.service\n\n\
         [Service]\nEnvironment=\"FRESNEL_PROGRAM={}\"\nExecStart=\"{}\" watch\nRestart=on-failure\nRestartSec=5\n\n[Install]\nWantedBy=graphical-session.target\n",
        exe.display(),
        keeper.display()
    );
    write_atomic(&p.config.join("systemd/user").join(UNIT), unit.as_bytes())?;
    let follow = systemctl(&["daemon-reload"])
        .and_then(|()| systemctl(&["enable", UNIT]).and_then(|()| systemctl(&["restart", UNIT])));
    if older {
        close_window(p);
    }
    let news = p.state.join("news");
    if !fresh_start
        && opt.welcomed < WELCOME
        && fs::read_to_string(&news).unwrap_or_default() != WELCOME.to_string()
    {
        // Once, for people whose update came through pacman.
        let _ = write_atomic(&news, WELCOME.to_string().as_bytes());
        let _ = plasma::notify("Fresnel 2.0 is here", "Open Fresnel to see what's new.");
    }
    match follow {
        Ok(()) => println!("Glass is on, and it will follow your wallpaper."),
        Err(e) => println!(
            "Glass is on, but it can't follow wallpaper changes by itself ({e:#}).\nRun `fresnel refresh` after changing it."
        ),
    }
    Ok(())
}

/// Is any part of our look on this desktop?
fn wearing(p: &Paths) -> Result<bool> {
    Ok(p.bar().exists() || clothed(p)?)
}

/// The one command that must always work: a step that fails is noted, and the
/// rest still happens.
fn off(p: &Paths) -> Result<()> {
    let _ = systemctl(&["disable", "--now", UNIT]);
    let _l = lock_soon(p)?;
    let mut trouble: Option<anyhow::Error> = None;
    let mut keep = |done: Result<()>, what: &'static str| {
        if let Err(e) = done {
            let e = e.context(what);
            eprintln!("! {e:#}");
            trouble.get_or_insert(e);
        }
    };
    let saved = read_either::<Before>(&p.saved());
    let ours = saved.is_some() || p.saved().exists() || clothed(p).unwrap_or(true);
    if !ours && !p.bar().exists() {
        println!("Already off.");
        return wake(p);
    }
    let lost = saved.is_none();
    if let Ok(w) = plasma::wallpaper() {
        let _ = write_json(&p.last_wall(), &w);
    }
    let opt: Options = read_json(&p.options()).ok().flatten().unwrap_or_default();
    if widgets(p, &opt, false).is_err() && !plasma::shell_running() {
        // No shell to ask (text console): its files are the place.
        keep(strip_file(p), "taking our widgets out");
    }
    if let Some(walls) = saved.as_ref().and_then(|b| b.walls.as_ref())
        && plasma::rehang(walls).is_err()
    {
        keep(rehang_file(p, walls), "hanging your old wallpaper");
    }
    keep(bar_off(p), "bringing the old taskbar back");
    // After a half-finished try only the taskbar may be left to do.
    if ours {
        let before = saved.unwrap_or_else(Before::kde_defaults);
        keep(restore(p, &before), "bringing your old colours back");
    }
    let _ = fs::remove_file(p.config.join("systemd/user").join(UNIT));
    let _ = fs::remove_file(p.keeper());
    let _ = fs::remove_file(p.daylight());
    // Another day, another start: undo reaches back to `on`, not further.
    let _ = fs::remove_file(p.history());
    let _ = fs::remove_file(p.greeting());
    let _ = fs::remove_dir_all(p.attic());
    wake_skwd(p);
    keep(wake(p), "waking the other shell");
    if let Some(e) = trouble {
        return Err(
            e.context("most of it is off, but not all. Run this once more, or log out and in")
        );
    }
    println!(
        "Glass is off. {}",
        if lost && ours {
            "The note about your old look was lost, so KDE's own look is on."
        } else {
            "Your old look is back."
        }
    );
    Ok(())
}

fn strip_file(p: &Paths) -> Result<()> {
    let (mut a, mut v) = (Ini::load(&p.applets())?, Ini::load(&p.views())?);
    bar::strip(&mut a, &mut v);
    a.save(&p.applets())?;
    v.save(&p.views())
}

/// Like `lock`, but something that hangs can't keep you from switching off.
fn lock_soon(p: &Paths) -> Result<fs::File> {
    fs::create_dir_all(&p.state)?;
    let f = fs::File::create(p.state.join("lock"))?;
    for _ in 0..200 {
        if f.try_lock().is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(f)
}

/// Are the colours or the title bars ours?
fn clothed(p: &Paths) -> Result<bool> {
    let ours = |v: Option<String>| v.is_some_and(|v| v.to_lowercase().contains("fresnel"));
    Ok(
        ours(Ini::load(&p.globals())?.get("[General]", "ColorScheme"))
            || ours(Ini::load(&p.kwin())?.get(DECO, "theme")),
    )
}

/// What another shell wrote down when it took keys from KDE.
fn taken_keys(p: &Paths) -> PathBuf {
    p.config.join("caelestia/stolen-shortcuts.json")
}

/// The other shell rests, so its keys go back to KDE.
fn free_keys(p: &Paths) {
    if p.rested().exists() {
        match keys::give_back(&taken_keys(p)) {
            Ok(0) => {}
            Ok(n) => println!("{n} keyboard shortcuts are KDE's again."),
            Err(e) => eprintln!("the other shell may still hold some keys: {e:#}"),
        }
    }
}

/// Keyboard shortcuts: see them, or give KDE back what is missing.
fn shortcuts(p: &Paths, args: &[&str]) -> Result<()> {
    match args {
        [] => {
            for r in keys::list()?.as_array().into_iter().flatten() {
                let s = |k: &str| r[k].as_str().unwrap_or_default().to_owned();
                println!(
                    "{:<26} {}",
                    s("name"),
                    if r["missing"] == true {
                        format!("no key (usually {})", s("usual"))
                    } else {
                        s("keys")
                    }
                );
            }
        }
        ["--json"] => println!("{}", keys::list()?),
        ["restore"] => println!("{} given back.", keys::restore(&taken_keys(p))?),
        _ => bail!("Use: fresnel keys, or fresnel keys restore"),
    }
    Ok(())
}

/// One file with everything we would ask for. See `report`.
fn tell(p: &Paths, json: bool) -> Result<()> {
    let opt: Options = read_json(&p.options()).ok().flatten().unwrap_or_default();
    let active: Active = read_json(&p.active()).ok().flatten().unwrap_or_default();
    let on = p.saved().exists();
    let here = opt.here();
    let mut hide = vec![here.0.name.clone()];
    for f in [
        Some(&active.wallpaper),
        opt.wallpaper.as_ref(),
        opt.walls.as_ref(),
        opt.sky_picture.as_ref(),
        opt.day_wall.as_ref(),
        opt.night_wall.as_ref(),
    ]
    .into_iter()
    .flatten()
    {
        hide.extend(f.file_name().map(|n| n.to_string_lossy().into_owned()));
        hide.extend(f.file_stem().map(|n| n.to_string_lossy().into_owned()));
    }
    let a = report::About {
        home: &p.home,
        on,
        applets: p.applets(),
        kwin: p.kwin(),
        way_back: read_either::<Before>(&p.saved()).is_some(),
        tiling: opt.tiling,
        follower: systemctl(&["is-active", UNIT]).is_ok(),
        rested: read_either(&p.rested()),
        running: rivals::find(&p.views()).names(),
        settings: format!(
            "On: {on}. Panels: {}, layout {}. Scene: {}.\n\
             Mode: {:?}, glass {}%, clearest {:.2}, follows the sun: {}.\n\
             Frost in apps: {}, tiling: {}, glow: {}.\n\
             Widgets: vitals {}, weather {}, sky {} (still {}, picture {}), note {}.\n\
             Style: {}. Picture: {} of {}.\nProgram: {}",
            p.bar().exists(),
            serde_json::to_string(&opt.layout)?,
            opt.scene.as_deref().unwrap_or("none"),
            opt.mode,
            opt.glass,
            active.clearest,
            opt.daylight,
            p.frost().exists(),
            opt.tiling,
            opt.glow,
            opt.vitals,
            opt.weather,
            opt.sky,
            opt.sky_still,
            opt.sky_picture.is_some(),
            opt.note,
            Ini::load(&p.plasmarc())
                .ok()
                .and_then(|i| i.get("[Theme]", "name"))
                .unwrap_or_default(),
            active
                .wallpaper
                .extension()
                .map(|e| e.to_string_lossy().into_owned())
                .unwrap_or_default(),
            library(p, &opt).walls().len(),
            program()?.display(),
        ),
        hide,
    };
    let checks = report::checks(&a);
    let file = p.home.join("fresnel-report.txt");
    write_atomic(&file, report::write(&a, &checks).as_bytes())?;
    if json {
        let bad: Vec<_> = checks
            .iter()
            .filter(|c| !c.ok)
            .map(|c| serde_json::json!({ "what": c.what, "cure": c.cure }))
            .collect();
        println!(
            "{}",
            serde_json::json!({ "file": file, "count": checks.len(), "bad": bad })
        );
        return Ok(());
    }
    for c in &checks {
        println!("{} {}", if c.ok { "✓" } else { "✗" }, c.what);
        if !c.cure.is_empty() {
            println!("    {}", c.cure);
        }
    }
    println!(
        "\nEverything is in ~/fresnel-report.txt. It stays on your computer: read it, then share it if you like."
    );
    Ok(())
}

/// Without a running shell (text console), its file is the place.
fn rehang_file(p: &Paths, walls: &[plasma::Hung]) -> Result<()> {
    if plasma::shell_running() {
        return Ok(());
    }
    let mut a = Ini::load(&p.applets())?;
    for w in walls {
        let root = format!("[Containments][{}]", w.id);
        if a.group_lines(&root).is_none() {
            continue;
        }
        a.set(&root, "wallpaperplugin", &w.plugin);
        let page = format!("{root}[Wallpaper][org.kde.image][General]");
        if w.image.is_empty() {
            a.unset(&page, "Image");
        } else {
            a.set(&page, "Image", &w.image);
        }
    }
    a.save(&p.applets())
}

fn refresh(p: &Paths) -> Result<()> {
    let _l = lock(p)?;
    if !p.saved().exists() {
        bail!("glass is off; run `fresnel on` first");
    }
    apply(p, true).map(|_| println!("Colours refreshed."))
}

/// What the tiling shortcut calls, so it uses the same switch as the pane.
struct Remote;

#[zbus::interface(name = "org.fresnel.Fresnel")]
impl Remote {
    fn toggle_tiling(&self) {
        let Ok(me) = program() else {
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

/// Keeps the library fresh: reads new pictures shortly after they arrive.
fn tend_library(lib: &Library) -> Result<()> {
    use inotify::{Inotify, WatchMask};
    let mask = WatchMask::CLOSE_WRITE
        | WatchMask::MOVED_TO
        | WatchMask::MOVED_FROM
        | WatchMask::DELETE
        | WatchMask::CREATE;
    let mut buf = [0u8; 8192];
    loop {
        // Watched afresh each time, so new folders are covered too.
        let mut ino = Inotify::init()?;
        ino.watches().add(&lib.folder, mask)?;
        let mut dirs = vec![(lib.folder.clone(), 4u8)];
        while let Some((d, depth)) = dirs.pop() {
            for e in fs::read_dir(&d).into_iter().flatten().flatten() {
                if depth > 0
                    && e.path().is_dir()
                    && !e.file_name().to_string_lossy().starts_with('.')
                {
                    let _ = ino.watches().add(e.path(), mask);
                    dirs.push((e.path(), depth - 1));
                }
            }
        }
        let r = lib.scan()?;
        if r.added + r.removed > 0 {
            println!(
                "wallpaper library: {} pictures, {} new, {} gone",
                r.total, r.added, r.removed
            );
        }
        ino.read_events_blocking(&mut buf)?.for_each(drop);
        // A download or a copied folder arrives in pieces.
        std::thread::sleep(Duration::from_secs(2));
    }
}

/// The first login after a Plasma update: if no panel shows up at all, don't
/// leave you with an empty screen.
fn check_login(note: &Path) {
    let Ok(out) = Command::new("plasmashell").arg("--version").output() else {
        return;
    };
    let version = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    let last = fs::read_to_string(note).unwrap_or_default();
    if version.is_empty() || version == last {
        return;
    }
    let (rounds, pause) = match std::env::var_os("FRESNEL_TEST_FAST") {
        Some(_) => (4, 500),
        None => (40, 3000),
    };
    for _ in 0..rounds {
        if plasma::panel_count().is_ok_and(|n| n > 0) {
            let _ = write_atomic(note, version.as_bytes());
            return;
        }
        std::thread::sleep(Duration::from_millis(pause));
    }
    if last.is_empty() {
        return;
    }
    eprintln!("no panels after the update to {version}, going back to the old look");
    let off = match step_outside(&["off".to_owned()]) {
        Ok(false) => std::env::current_exe()
            .and_then(|me| Command::new(me).arg("off").status())
            .is_ok_and(|s| s.success()),
        done => done.is_ok(),
    };
    if off {
        let _ = plasma::notify(
            "Your old desktop is back",
            "Fresnel's panels didn't start after a Plasma update, so it switched itself off.",
        );
    }
}

/// An update replaces the program, and the panels should follow. Removing it
/// should give the old desktop back. Sleeps until something changes.
fn tend_program(me: &Path) -> Result<()> {
    use inotify::{Inotify, WatchMask};
    let print = || fs::metadata(me).ok().map(|m| (m.len(), m.modified().ok()));
    let name = me.file_name().context("no program name")?.to_owned();
    let first = print();
    let mut buf = [0u8; 8192];
    let mut ino = Inotify::init()?;
    if let Some(dir) = me.parent().filter(|d| d.is_dir()) {
        let mask = WatchMask::CLOSE_WRITE
            | WatchMask::MOVED_TO
            | WatchMask::MOVED_FROM
            | WatchMask::DELETE;
        ino.watches().add(dir, mask)?;
    }
    let patience = match std::env::var_os("FRESNEL_TEST_FAST") {
        Some(_) => 1,
        None => 6,
    };
    loop {
        if print() != first {
            // Half an update looks like a removal, so look twice.
            let mut seen = print();
            loop {
                std::thread::sleep(Duration::from_secs(patience));
                let now = print();
                if now == seen {
                    break;
                }
                seen = now;
            }
            let what = if seen.is_some() { "on" } else { "off" };
            println!("the program changed, running {what}");
            if !step_outside(&[what.to_owned()])? {
                bail!("not running as a service");
            }
            if what == "off" {
                let _ = plasma::notify(
                    "Your old desktop is back",
                    "Fresnel was uninstalled, so it put everything back.",
                );
            }
            return Ok(());
        }
        while !ino
            .read_events_blocking(&mut buf)?
            .any(|e| e.name.is_some_and(|n| n == name))
        {}
    }
}

/// Light by day, dark by night. Acts only when the sun has crossed the
/// horizon since last time, so what you change in between stays.
fn daylight(p: &Paths) -> Result<()> {
    let _l = lock(p)?;
    let mut opt: Options = read_json(&p.options())?.unwrap_or_default();
    if !opt.daylight || !p.saved().exists() {
        return Ok(());
    }
    let day = sky::is_day(weather::now() as f64, &opt.here().0);
    if read_json::<bool>(&p.daylight()).ok().flatten() == Some(day) {
        return Ok(());
    }
    opt.mode = if day { Mode::Light } else { Mode::Dark };
    let wall = if day { &opt.day_wall } else { &opt.night_wall };
    let pick = wall
        .as_ref()
        .and_then(|w| library(p, &opt).find(&w.to_string_lossy()).ok());
    if pick.is_some() {
        opt.wallpaper = None;
    }
    write_json(&p.options(), &opt)?;
    apply_wall(p, true, pick.as_ref())?;
    let _ = widgets(p, &opt, true);
    write_json(&p.daylight(), &day)
}

/// A few settings at once, and the way back.
fn scene(p: &Paths, args: &[&str]) -> Result<()> {
    let mut opt: Options = read_json(&p.options())?.unwrap_or_default();
    let now = |opt: &Options| Scene {
        layout: Some(opt.layout),
        mode: Some(opt.mode),
        glass: Some(opt.glass),
        tiling: Some(opt.tiling),
        wallpaper: plasma::wallpaper().ok(),
        vitals: Some(opt.vitals),
        note: Some(opt.note),
        sky: Some(opt.sky),
        weather: Some(opt.weather),
    };
    let known = |n: &str| scene::NAMES.contains(&n);
    let next = match args {
        [n, "save"] if known(n) => {
            let mine = now(&opt);
            opt.scenes.insert((*n).into(), mine);
            if opt.scene.as_deref() != Some(n) {
                // What you have is this scene now; there is nothing else to go back to.
                opt.yours = Some(now(&opt));
                opt.scene = Some((*n).into());
            }
            return write_json(&p.options(), &opt);
        }
        [n, "reset"] if known(n) => {
            opt.scenes.remove(*n);
            return write_json(&p.options(), &opt);
        }
        _ if !p.saved().exists() => bail!("glass is off; run `fresnel on` first"),
        ["yours"] => {
            let Some(yours) = opt.yours.take() else {
                return Ok(());
            };
            opt.scene = None;
            yours
        }
        [n] if known(n) => {
            if opt.scene.is_none() || opt.yours.is_none() {
                opt.yours = Some(now(&opt));
            }
            opt.scene = Some((*n).into());
            opt.scenes
                .get(*n)
                .cloned()
                .unwrap_or_else(|| scene::standard(n))
        }
        _ => bail!("Scenes are work, gaming, night and yours"),
    };
    let was = (opt.mode, opt.glass, opt.tiling);
    opt.layout = next.layout.unwrap_or(opt.layout);
    opt.mode = next.mode.unwrap_or(opt.mode);
    opt.glass = next.glass.unwrap_or(opt.glass);
    opt.tiling = next.tiling.unwrap_or(opt.tiling);
    opt.vitals = next.vitals.unwrap_or(opt.vitals);
    opt.note = next.note.unwrap_or(opt.note);
    opt.sky = next.sky.unwrap_or(opt.sky);
    opt.weather = next.weather.unwrap_or(opt.weather);
    let hangs = plasma::wallpaper().ok();
    // A picture that is gone since is no reason to stop.
    let pick = next
        .wallpaper
        .and_then(|w| library(p, &opt).find(&w.to_string_lossy()).ok())
        .filter(|w| Some(&w.path) != hangs.as_ref());
    if pick.is_some() {
        opt.wallpaper = None;
    }
    write_json(&p.options(), &opt)?;
    let _l = lock(p)?;
    if pick.is_some() || was.0 != opt.mode || was.1 != opt.glass {
        apply_wall(p, true, pick.as_ref())?;
    }
    if was.2 != opt.tiling {
        tiling_load(p, opt.tiling)?;
    }
    relayout(p, &mut opt)?;
    widgets(p, &opt, true)
}

/// Take the last change back.
fn undo(p: &Paths) -> Result<()> {
    if !p.saved().exists() {
        bail!("glass is off; run `fresnel on` first");
    }
    let mut all: Vec<undo::Step> = read_json(&p.history()).ok().flatten().unwrap_or_default();
    let step = all.pop().context("nothing to take back")?;
    // Off the list first: a step that fails must not block the ones below it.
    write_json(&p.history(), &all)?;
    if let Some(back) = &step.back {
        let back: Vec<&str> = back.iter().map(String::as_str).collect();
        obey(p, &back)?;
    } else {
        go_back(p, &step)?;
    }
    println!("Taken back: {}", step.what);
    Ok(())
}

/// Make things as this step found them.
fn go_back(p: &Paths, step: &undo::Step) -> Result<()> {
    let was: Options = read_json(&p.options())?.unwrap_or_default();
    let mut now = serde_json::to_value(&was)?;
    if let Some(o) = now.as_object_mut() {
        o.extend(step.was.clone());
    }
    let mut opt: Options = serde_json::from_value(now)?;
    let touched = |keys: &[&str]| keys.iter().any(|k| step.was.contains_key(*k));
    write_json(&p.options(), &opt)?;
    {
        let _l = lock(p)?;
        if let Some(attic) = &step.panels {
            let _ = widgets(p, &was, false);
            unshelve(p, attic, &opt)?;
        } else if touched(&["panels"]) {
            let _ = widgets(p, &was, false);
            if opt.panels {
                bar_on(p, &opt)?;
            } else {
                bar_off(p)?;
            }
        }
        if touched(&["apps"]) && !opt.apps {
            thaw(p)?;
        }
        let hung = step.wall.as_ref().filter(|w| w.exists());
        if hung.is_some() || touched(&["mode", "glass", "wallpaper", "apps"]) {
            // With colours from a fixed picture, the wallpaper only hangs.
            let known = hung
                .filter(|_| opt.wallpaper.is_none())
                .and_then(|w| library(p, &opt).find(&w.to_string_lossy()).ok())
                .filter(|k| Some(&k.path) == hung);
            if known.is_none()
                && let Some(w) = hung
            {
                plasma::hang(w)?;
            }
            apply_wall(p, true, known.as_ref())?;
        }
        if touched(&["tiling"]) {
            tiling_load(p, opt.tiling)?;
        }
        if touched(&["layout"]) {
            relayout(p, &mut opt)?;
        }
        widgets(p, &opt, true)?;
    }
    if touched(&["panels", "daylight"]) {
        // Not dressed anew: the look from before is back already.
        if opt.daylight {
            let day = sky::is_day(weather::now() as f64, &opt.here().0);
            write_json(&p.daylight(), &day)?;
        }
        let _ = systemctl(&["restart", UNIT]);
    }
    if let Some(gone) = step.wall.as_ref().filter(|w| !w.exists()) {
        bail!("the picture from before is gone: {}", gone.display());
    }
    Ok(())
}

const LAYOUTS: [Layout; 4] = [
    Layout::Islands,
    Layout::Classic,
    Layout::Side,
    Layout::Focus,
];

/// Move a file if it is there; whatever sat in its new place goes.
fn shift(from: &Path, to: &Path) -> Result<()> {
    if from.exists() {
        fs::rename(from, to).with_context(|| format!("moving {}", from.display()))?;
    }
    Ok(())
}

/// Put every arrangement of yours, and where your widgets sat, in the attic.
fn shelve(p: &Paths, attic: &Path) -> Result<()> {
    for file in LAYOUTS.map(|l| p.mine_of(l)).iter().chain([&p.places()]) {
        shift(file, &attic.join(file.file_name().unwrap_or_default()))?;
    }
    Ok(())
}

/// The other way round, and your panels go up again.
fn unshelve(p: &Paths, attic: &Path, opt: &Options) -> Result<()> {
    let back = |file: PathBuf| shift(&attic.join(file.file_name().unwrap_or_default()), &file);
    let up = p.bar().exists();
    let _ = fs::remove_file(p.mine_of(opt.layout));
    back(p.mine_of(opt.layout))?;
    if !opt.panels {
        bar_off(p)?;
    } else if up {
        let saved = read_json::<bar::Saved>(&p.bar())?.context("the note about your panels")?;
        bar_rearrange(p, saved, Some(opt.layout))?;
    } else {
        bar_on(p, opt)?;
    }
    // Last, because changing the panels wrote the fresh ones down.
    for file in LAYOUTS.map(|l| p.mine_of(l)) {
        back(file)?;
    }
    back(p.places())?;
    let _ = fs::remove_dir_all(attic);
    Ok(())
}

#[derive(Serialize, Deserialize)]
struct Greeting {
    options: serde_json::Value,
    wall: Option<PathBuf>,
    /// Never used on this account before, so there is nothing to clear.
    new: bool,
}

/// The welcome: `begin` notes what you have, `skip` gives it back, and `done`
/// makes a clean slate around what you picked.
fn welcome(p: &Paths, what: &str) -> Result<()> {
    if !p.saved().exists() {
        bail!("glass is off; run `fresnel on` first");
    }
    let note = p.greeting();
    let begun: Option<Greeting> = read_json(&note).ok().flatten();
    if what == "begin" {
        // Closed half way last time? Then the note from then is the true one.
        let begun = match begun {
            Some(b) => b,
            None => Greeting {
                new: !p.options().exists(),
                options: Remember::options(p).context("reading your settings")?,
                wall: plasma::wallpaper().ok(),
            },
        };
        write_json(&note, &begun)?;
        println!("{}", serde_json::json!({ "new": begun.new }));
        return Ok(());
    }
    let begun = begun.context("the welcome isn't open")?;
    let wall = plasma::wallpaper().ok();
    let mut step = undo::Step {
        what: "the welcome".into(),
        was: undo::touched(
            &begun.options,
            &Remember::options(p).context("reading your settings")?,
        ),
        wall: begun
            .wall
            .clone()
            .filter(|w| wall.as_ref().is_some_and(|n| n != w)),
        at: weather::now(),
        back: None,
        panels: None,
    };
    if what == "skip" {
        if !step.was.is_empty() || step.wall.is_some() {
            go_back(p, &step)?;
        }
    } else {
        step.panels = clean_slate(p, begun.new)?;
        step.was = undo::touched(
            &begun.options,
            &Remember::options(p).context("reading your settings")?,
        );
        let mut all: Vec<undo::Step> = read_json(&p.history()).ok().flatten().unwrap_or_default();
        undo::push(&mut all, step);
        write_json(&p.history(), &all)?;
    }
    let mut opt: Options = read_json(&p.options())?.unwrap_or_default();
    opt.welcomed = WELCOME;
    write_json(&p.options(), &opt)?;
    let _ = fs::remove_file(note);
    Ok(())
}

/// Everything as new, but for what you just picked and what is truly yours:
/// favourites, folders, your town, your scenes and the words on the note.
/// Says where the old panels are.
fn clean_slate(p: &Paths, new: bool) -> Result<Option<PathBuf>> {
    let was: Options = read_json(&p.options())?.unwrap_or_default();
    let opt = Options {
        mode: was.mode,
        layout: was.layout,
        walls: was.walls.clone(),
        default_walls: was.default_walls,
        favourites: was.favourites.clone(),
        place: was.place.clone(),
        fahrenheit: was.fahrenheit,
        scenes: was.scenes.clone(),
        sky_picture: was.sky_picture.clone(),
        note_size: was.note_size,
        forecast: was.forecast || was.weather,
        ..Options::default()
    };
    let attic = p.attic();
    let mut shelved = None;
    {
        let _l = lock(p)?;
        let saved = read_json::<bar::Saved>(&p.bar())?;
        let plain = new
            && saved.as_ref().is_some_and(|s| {
                match (Ini::load(&p.applets()), Ini::load(&p.views())) {
                    (Ok(a), Ok(v)) => bar::untouched(&a, &v, s),
                    _ => false,
                }
            });
        if !plain {
            let _ = widgets(p, &was, false);
            let _ = fs::remove_dir_all(&attic);
            fs::create_dir_all(&attic)?;
            shelve(p, &attic)?;
            let done = match saved {
                Some(s) => bar_rearrange(p, s, Some(opt.layout)),
                None => bar_on(p, &opt),
            };
            if let Err(e) = done {
                // Your panels stand as they did; put their company back too.
                for file in LAYOUTS.map(|l| p.mine_of(l)).iter().chain([&p.places()]) {
                    let _ = shift(&attic.join(file.file_name().unwrap_or_default()), file);
                }
                let _ = widgets(p, &was, true);
                return Err(e);
            }
            // The ones that were up have just been written down.
            let last = p.mine_of(opt.layout);
            shift(&last, &attic.join(last.file_name().unwrap_or_default()))?;
            shelved = Some(attic);
        }
        write_json(&p.options(), &opt)?;
        if was.glass != opt.glass || was.apps != opt.apps || was.wallpaper.is_some() {
            apply_wall(p, true, None)?;
        }
        if was.tiling != opt.tiling {
            tiling_load(p, opt.tiling)?;
        }
        widgets(p, &opt, true)?;
    }
    if was.daylight || !was.panels {
        let _ = fs::remove_file(p.daylight());
        let _ = systemctl(&["restart", UNIT]);
    }
    Ok(shelved)
}

/// Bring the panels to the layout in `opt`. If that fails the old one stays,
/// and the settings say so.
fn relayout(p: &Paths, opt: &mut Options) -> Result<()> {
    let Some(saved) = read_json::<bar::Saved>(&p.bar())? else {
        return Ok(());
    };
    if saved.arrangement == opt.layout {
        return Ok(());
    }
    let _ = widgets(p, opt, false);
    let done = bar_move(p, opt.layout);
    if done.is_err() {
        opt.layout = saved.arrangement;
        write_json(&p.options(), opt)?;
        let _ = widgets(p, opt, true);
    }
    done
}

/// Where you are.
fn place(p: &Paths, args: &[&str]) -> Result<()> {
    let mut opt: Options = read_json(&p.options())?.unwrap_or_default();
    match args {
        [] => {
            let (at, guessed) = opt.here();
            println!(
                "{}{}",
                at.name,
                if guessed {
                    " (guessed from your time zone)"
                } else {
                    ""
                }
            );
            return Ok(());
        }
        ["find", name] => {
            println!("{}", serde_json::Value::from(weather::find(name)?));
            return Ok(());
        }
        ["auto"] => opt.place = None,
        [name] => {
            let all = weather::find(name)?;
            let best = all
                .first()
                .with_context(|| format!("no place called {name}"))?;
            opt.place = Some(serde_json::from_value(best.clone())?);
        }
        [name, lat, lon] => {
            let number = |s: &str, most: f64| {
                s.parse::<f64>()
                    .ok()
                    .filter(|n| n.abs() <= most)
                    .context("a place needs a latitude and a longitude")
            };
            opt.place = Some(Place {
                name: (*name).into(),
                lat: number(lat, 90.0)?,
                lon: number(lon, 180.0)?,
            });
        }
        _ => bail!("Use: fresnel place NAME, or fresnel place auto"),
    }
    write_json(&p.options(), &opt)?;
    println!("{}", opt.here().0.name);
    if p.saved().exists() {
        {
            let _l = lock(p)?;
            widgets(p, &opt, true)?;
        }
        return daylight(p);
    }
    Ok(())
}

/// Sleeps until Plasma or skwd writes down a new wallpaper. No polling.
fn watch(p: &Paths) -> Result<()> {
    use inotify::{Inotify, WatchMask};
    let _remote = listen().inspect_err(|e| eprintln!("the tiling shortcut won't work: {e:#}"));
    let opt: Options = read_json(&p.options())?.unwrap_or_default();
    let lib = library(p, &opt);
    std::thread::spawn(move || {
        if let Err(e) = tend_library(&lib) {
            eprintln!("not watching the wallpaper folder: {e:#}");
        }
    });
    if let Some(rested) = read_either::<rivals::Rested>(&p.rested()) {
        std::thread::spawn(move || {
            for _ in 0..10 {
                rivals::hush(&rested);
                std::thread::sleep(Duration::from_secs(4));
            }
        });
    }
    let me = program()?;
    std::thread::spawn(move || {
        if let Err(e) = tend_program(&me) {
            eprintln!("not watching for updates: {e:#}");
        }
    });
    if opt.daylight {
        std::thread::spawn(|| {
            loop {
                if let Err(e) = Paths::new().and_then(|p| daylight(&p)) {
                    eprintln!("day and night have to wait: {e:#}");
                }
                // Short enough to notice the evening after a laptop's nap.
                std::thread::sleep(Duration::from_secs(300));
            }
        });
    }
    if p.bar().exists() {
        let note = p.state.join("plasma-version");
        std::thread::spawn(move || check_login(&note));
    } else {
        std::thread::spawn(|| {
            if let Err(e) = tray::show() {
                eprintln!("no tray icon: {e:#}");
            }
        });
    }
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
    let lib = library(p, &opt);
    println!(
        "Wallpapers: {} in {}",
        lib.walls().len(),
        lib.folder.display()
    );
    println!("Tiling: {}", if opt.tiling { "on" } else { "off" });
    println!(
        "Inside of apps: {}",
        match (p.frost().exists(), plasma::has_kvantum()) {
            (true, _) => "frosted",
            (false, true) => "solid",
            (false, false) => "solid (for frost, install kvantum)",
        }
    );
    if let Some(a) = read_json::<Active>(&p.active())? {
        println!("Colours from: {}", a.wallpaper.display());
    }
    match plasma::frame_engine() {
        Some(e) => println!("Frame engine: {e}"),
        None => println!("! KWin's SVG frame engine is missing: install aurorae"),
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
    // From the library when it can, so this stays quick.
    let seed = library(p, &opt)
        .walls()
        .iter()
        .find(|w| w.path == active.wallpaper)
        .map(|w| w.seed)
        .or_else(|| {
            let f = palette::resolve_image(&active.wallpaper, opt.mode).ok()?;
            palette::seed_from_file(&f).ok()
        });
    let colors = seed.map_or_else(
        || serde_json::json!({ "window": "#201c2c", "text": "#ece8f2", "accent": "#cbb2e8" }),
        |s| {
            let c = Palette::new(s, opt.mode);
            serde_json::json!({ "window": c.window.hex(), "text": c.text.hex(), "accent": c.accent.hex() })
        },
    );
    let here = opt.here();
    let rested: Option<rivals::Rested> = read_either(&p.rested());
    let mut resting = rested.as_ref().map(|r| r.names()).unwrap_or_default();
    if p.skwd().exists() && !resting.iter().any(|n| n == "skwd") {
        resting.push("skwd".into());
    }
    let scenes: BTreeMap<&str, _> = scene::NAMES
        .iter()
        .map(|n| {
            let own = opt.scenes.get(*n);
            let s = own.cloned().unwrap_or_else(|| scene::standard(n));
            let layout = s.layout.unwrap_or(opt.layout);
            (
                *n,
                serde_json::json!({ "own": own.is_some(), "layout": layout }),
            )
        })
        .collect();
    println!(
        "{}",
        serde_json::json!({
            "on": p.saved().exists(),
            "mode": opt.mode,
            "glass": opt.glass,
            "apps": p.frost().exists(),
            "tiling": opt.tiling,
            "panels": p.bar().exists(),
            "wallpaper": opt.wallpaper.unwrap_or_default(),
            "source": active.wallpaper,
            "picture": palette::resolve_image(&active.wallpaper, opt.mode).unwrap_or_default(),
            "colors": colors,
            "vitals": opt.vitals,
            "vitals_side": if opt.vitals_left { "left" } else { "right" },
            "vitals_hide": opt.vitals_hide,
            "note": opt.note,
            "note_size": opt.note_size,
            "sky": opt.sky,
            "sky_still": opt.sky_still,
            "sky_picture": opt.sky_picture,
            "weather": opt.weather,
            // The dashboard's own question; a card on the desktop answers it too.
            "forecast": opt.forecast || opt.weather,
            "welcome": opt.welcomed < WELCOME,
            "unit": if opt.fahrenheit { "f" } else { "c" },
            "place": here.0.name,
            "guessed": here.1,
            "layout": opt.layout,
            "glow": opt.glow,
            "daylight": opt.daylight,
            "day_wall": opt.day_wall,
            "night_wall": opt.night_wall,
            "scene": opt.scene,
            // What `fresnel undo` would take back.
            "undo": read_json::<Vec<undo::Step>>(&p.history()).ok().flatten().and_then(|a| a.last().map(|s| s.what.clone())),
            "way_out": report::way_out(&program()?, &p.home),
            "scenes": scenes,
            // Never used on this account: the app switches it on by itself.
            "fresh": !p.saved().exists() && !p.options().exists() && !p.last_wall().exists(),
            // Other shells that are running now, and those that rest.
            "rivals": rivals::find(&p.views()).names(),
            "rested": resting,
            "may_wake": rested.is_none_or(|r| r.may_wake()),
        })
    );
    Ok(())
}

/// Commands that restart Plasma's shell must not be the shell's own children,
/// or systemd stops them halfway along with it. The pane's commands are, so
/// hand those over to systemd to run on their own. The same goes for our own
/// background service, which `off` stops.
fn step_outside(args: &[String]) -> Result<bool> {
    let restarts = matches!(
        args.first().map(String::as_str),
        Some("on" | "off" | "quit" | "toggle" | "app" | "scene" | "rest" | "wake" | "undo")
    ) || (args.first().is_some_and(|a| a == "welcome")
        && args.get(1).is_some_and(|a| a != "begin"))
        || (args.first().is_some_and(|a| a == "set")
            && args.get(1).is_some_and(|a| a == "panels" || a == "layout"));
    let inside = fs::read_to_string("/proc/self/cgroup")
        .is_ok_and(|c| c.contains("plasma-plasmashell.service") || c.contains(UNIT))
        || std::env::var_os("FRESNEL_TEST_INSIDE").is_some();
    if !restarts || !inside {
        return Ok(false);
    }
    // Uninstalled? Then the follower's own copy does the last job.
    let me = match program()? {
        me if me.exists() => me,
        _ => std::env::current_exe()?,
    };
    let mut c = Command::new("systemd-run");
    c.args(["--user", "--collect", "--quiet", "--"])
        .arg(me)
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
                let _ = widgets(p, &o, false);
                let done = if o.panels { bar_on(p, &o) } else { bar_off(p) };
                let done = done.and_then(|()| widgets(p, &o, true));
                // The follower shows a tray icon when our top bar doesn't.
                let _ = systemctl(&["restart", UNIT]);
                return done;
            }
        }
        ("layout", v) => {
            o.layout = Layout::parse(v).context("layouts are islands, classic, side and focus")?;
            write_json(&p.options(), &o)?;
            if p.bar().exists() {
                let _l = lock(p)?;
                relayout(p, &mut o)?;
                return widgets(p, &o, true);
            }
            return Ok(());
        }
        ("daylight", "on" | "off") => {
            o.daylight = value == "on";
            write_json(&p.options(), &o)?;
            let _ = fs::remove_file(p.daylight());
            if p.saved().exists() {
                daylight(p)?;
                systemctl(&["restart", UNIT])?;
            }
            return Ok(());
        }
        ("day-wallpaper" | "night-wallpaper", v) => {
            let wall = match v {
                "none" => None,
                v => Some(library(p, &o).find(v)?.path),
            };
            if key == "day-wallpaper" {
                o.day_wall = wall
            } else {
                o.night_wall = wall
            }
            write_json(&p.options(), &o)?;
            let _ = fs::remove_file(p.daylight());
            return daylight(p);
        }
        ("apps", "on" | "off") => {
            o.apps = value == "on";
            write_json(&p.options(), &o)?;
            if p.saved().exists() && !o.apps {
                let _l = lock(p)?;
                return thaw(p);
            }
            if o.apps && !plasma::has_kvantum() {
                bail!(
                    "Kvantum is missing. Install it with: {}",
                    plasma::install_with("kvantum", "kvantum")
                );
            }
        }
        ("vitals" | "note" | "sky" | "weather" | "glow", "on" | "off")
        | ("vitals-side", "left" | "right")
        | ("note-size", "small" | "medium" | "large")
        | ("unit", "c" | "f")
        | ("sky-motion", "on" | "off")
        | ("sky-picture", _)
        | ("vitals-hide", _) => {
            let on = value == "on";
            match key {
                "vitals" => o.vitals = on,
                "note" => o.note = on,
                "sky" => o.sky = on,
                "weather" => o.weather = on,
                "glow" => o.glow = on,
                "vitals-side" => o.vitals_left = value == "left",
                "note-size" => {
                    o.note_size = match value {
                        "small" => 13,
                        "medium" => 15,
                        _ => 19,
                    }
                }
                "unit" => o.fahrenheit = value == "f",
                "sky-motion" => o.sky_still = !on,
                "sky-picture" if value == "none" => o.sky_picture = None,
                "sky-picture" => {
                    let f =
                        fs::canonicalize(value).with_context(|| format!("no file at {value}"))?;
                    // The desktop keeps playing it, so nothing enormous.
                    if fs::metadata(&f)?.len() > 30_000_000 {
                        bail!("that picture is over 30 MB; a smaller one is kinder to the desktop");
                    }
                    palette::seed_from_file(&f)?;
                    o.sky_picture = Some(f);
                }
                _ => {
                    const ROWS: [&str; 4] = ["graphics", "memory", "fan", "battery"];
                    let hide: Vec<&str> = value
                        .split(',')
                        .filter(|v| !matches!(*v, "" | "none"))
                        .collect();
                    if let Some(odd) = hide.iter().find(|r| !ROWS.contains(r)) {
                        bail!("vitals has no row called {odd}");
                    }
                    o.vitals_hide = hide.into_iter().map(str::to_owned).collect();
                }
            }
            write_json(&p.options(), &o)?;
            if p.saved().exists() {
                let _l = lock(p)?;
                return widgets(p, &o, true);
            }
            return Ok(());
        }
        ("forecast", "on" | "off") => {
            o.forecast = value == "on";
            return write_json(&p.options(), &o);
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
        _ => bail!("I don't know that setting. `fresnel help` lists them"),
    }
    write_json(&p.options(), &o)?;
    if p.saved().exists() {
        refresh(p)?;
        if key == "glass" {
            // The colours stay, so our widgets wouldn't notice by themselves.
            widgets(p, &o, true)?;
        }
        Ok(())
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
    let before = Remember::start(&p, &a);
    let done = obey(&p, &a);
    if let Some(b) = before {
        // Also after trouble: half a change is worth taking back too.
        b.finish(&p);
    }
    done
}

/// What stood before a command that changes something.
struct Remember {
    what: &'static str,
    options: serde_json::Value,
    wall: Option<PathBuf>,
    back: Option<Vec<String>>,
}

impl Remember {
    fn start(p: &Paths, args: &[&str]) -> Option<Self> {
        // The welcome is one step, whatever you try on the way.
        let what = undo::name(args).filter(|_| p.saved().exists() && !p.greeting().exists())?;
        Some(Remember {
            back: Self::back(args),
            what,
            options: Self::options(p)?,
            wall: plasma::wallpaper().ok(),
        })
    }
    /// Panels and tray icons live with Plasma, so ask it how they are.
    fn back(args: &[&str]) -> Option<Vec<String>> {
        let all = matches!(args, ["panels" | "tray", ..]).then(|| panels::list().ok())??;
        let words = |w: &[&str]| w.iter().map(|w| (*w).to_owned()).collect();
        match *args {
            ["panels", id, key, new] => {
                let p = all["panels"]
                    .as_array()?
                    .iter()
                    .find(|p| p["id"].to_string() == id)?;
                let old = match (key, p["hide"].as_str()?) {
                    ("size", _) => p["size"].to_string(),
                    (_, "autohide") => "always".into(),
                    (_, "dodgewindows") => "dodge".into(),
                    (_, "none") => "never".into(),
                    _ => return None,
                };
                (old != new).then(|| words(&["panels", id, key, &old]))
            }
            ["tray", id, how] => {
                let t = all["tray"].as_array()?.iter().find(|t| t["id"] == id)?;
                let old = if t["shown"] == true { "show" } else { "tuck" };
                (old != how).then(|| words(&["tray", id, old]))
            }
            _ => None,
        }
    }
    fn options(p: &Paths) -> Option<serde_json::Value> {
        let o: Options = read_json(&p.options()).ok()?.unwrap_or_default();
        serde_json::to_value(o).ok()
    }
    fn finish(self, p: &Paths) {
        let Some(now) = Self::options(p) else { return };
        let wall = plasma::wallpaper().ok();
        let step = undo::Step {
            what: self.what.into(),
            was: undo::touched(&self.options, &now),
            wall: self.wall.filter(|w| wall.as_ref().is_some_and(|n| n != w)),
            at: weather::now(),
            back: self.back,
            panels: None,
        };
        let mut all: Vec<undo::Step> = read_json(&p.history()).ok().flatten().unwrap_or_default();
        undo::push(&mut all, step);
        let _ = write_json(&p.history(), &all);
    }
}

fn obey(p: &Paths, a: &[&str]) -> Result<()> {
    match *a {
        ["on"] => on(p, false),
        ["on", "--take-over"] => on(p, true),
        ["rest"] if p.saved().exists() => {
            take_over(p, true)?;
            free_keys(p);
            Ok(())
        }
        ["keys", ref rest @ ..] => shortcuts(p, rest),
        ["report"] => tell(p, false),
        ["report", "--json"] => tell(p, true),
        ["wake"] => wake_beside(p),
        ["off"] => off(p),
        ["quit"] => quit(p),
        ["toggle"] => {
            if p.saved().exists() {
                off(p)
            } else {
                on(p, false).inspect_err(|e| {
                    let _ = plasma::notify("Fresnel is still off", &format!("{e:#}"));
                })
            }
        }
        ["refresh"] => refresh(p),
        ["status"] => status(p),
        ["app"] => app(p, ""),
        [
            "app",
            page @ ("wallpapers" | "look" | "panels" | "widgets" | "scenes" | "help"),
        ] => app(p, page),
        // The open window waits here to be sent to a page.
        ["listen"] => await_page(p),
        ["vitals"] => {
            println!("{}", vitals::read(Path::new("/")));
            Ok(())
        }
        ["note", ref rest @ ..] => note(p, rest),
        ["scene", ref rest @ ..] => scene(p, rest),
        ["place", ref rest @ ..] => place(p, rest),
        ["panels"] => {
            println!("{}", panels::list()?);
            Ok(())
        }
        ["panels", id, key, value] => panels::set(id, key, value),
        ["tray", id, how @ ("show" | "tuck")] => {
            panels::tuck(id, how == "show")?;
            if id.starts_with("fresnel:") {
                instead(p, true);
            }
            Ok(())
        }
        ["sky"] => {
            let (at, guessed) = read_json::<Options>(&p.options())?
                .unwrap_or_default()
                .here();
            let mut now = sky::read(weather::now() as f64, &at, guessed);
            now["south"] = (at.lat < 0.0).into();
            println!("{now}");
            Ok(())
        }
        ["weather"] => {
            let o: Options = read_json(&p.options())?.unwrap_or_default();
            println!(
                "{}",
                weather::read(&p.weather(), &o.here().0, o.fahrenheit)?
            );
            Ok(())
        }
        ["edit"] => plasma::edit_mode(),
        ["state"] => state(p),
        ["watch"] => watch(p),
        ["undo"] => undo(p),
        ["welcome", what @ ("begin" | "done" | "skip")] => welcome(p, what),
        ["set", k, v] => set(p, k, v),
        ["wall", ref rest @ ..] => wall(p, rest),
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
            let body =
                image::open(wall).map_or(0.7, |i| palette::clearest(&pal, &palette::patches(&i)));
            println!("clearest {body}");
            style::write(
                &dir.join("style"),
                &style::name(mode, body, b""),
                mode,
                body,
            )?;
            apps::write(&dir.join("kv/Fresnel"), "Fresnel", &pal, body)?;
            deco::write_theme(&dir.join("Fresnel"), "Fresnel", &pal, body)
        }
        _ => bail!("I don't know that command. `fresnel help` lists them"),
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
