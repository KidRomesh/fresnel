//! Everything that talks to the running desktop.
use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use zbus::blocking::{Connection, connection};

fn bus() -> Result<Connection> {
    connection::Builder::session()?
        .method_timeout(Duration::from_secs(5))
        .build()
        .context("no desktop session to talk to")
}

/// The picture on the main screen, asked from Plasma itself (skwd sets it there too).
pub fn wallpaper() -> Result<PathBuf> {
    const JS: &str = "var ds = desktops(); for (var i = 0; i < ds.length; i++) { var d = ds[i]; \
        if (d.screen < 0) continue; \
        d.currentConfigGroup = ['Wallpaper', d.wallpaperPlugin, 'General']; \
        print(d.screen + '\\t' + d.wallpaperPlugin + '\\t' + d.readConfig('Image', '') + '\\n'); }";
    let reply = bus()?
        .call_method(
            Some("org.kde.plasmashell"),
            "/PlasmaShell",
            Some("org.kde.PlasmaShell"),
            "evaluateScript",
            &(JS,),
        )
        .context("asking Plasma for the wallpaper")?;
    let text: String = reply.body().deserialize()?;
    parse_wallpaper(&text)
}

/// What hangs on one desktop.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Hung {
    pub id: u32,
    pub plugin: String,
    /// The picture kept for KDE's plain image wallpaper; other kinds keep their own settings.
    pub image: String,
}

pub fn hung() -> Result<Vec<Hung>> {
    let said = evaluate(
        "var ds = desktops(); for (var i = 0; i < ds.length; i++) { var d = ds[i]; \
         d.currentConfigGroup = ['Wallpaper', 'org.kde.image', 'General']; \
         print(d.id + '\\t' + d.wallpaperPlugin + '\\t' + d.readConfig('Image', '') + '\\n'); }",
    )?;
    Ok(said
        .lines()
        .filter_map(|l| {
            let mut f = l.splitn(3, '\t');
            Some(Hung {
                id: f.next()?.trim().parse().ok()?,
                plugin: f.next()?.to_owned(),
                image: f.next()?.to_owned(),
            })
        })
        .collect())
}

/// Put earlier wallpapers back where they hung.
pub fn rehang(walls: &[Hung]) -> Result<()> {
    let js = format!(
        "var w = {}; var ds = desktops(); for (var i = 0; i < ds.length; i++) {{ \
         for (var j = 0; j < w.length; j++) {{ if (w[j].id != ds[i].id) continue; var d = ds[i]; \
         d.currentConfigGroup = ['Wallpaper', 'org.kde.image', 'General']; \
         d.writeConfig('Image', w[j].image); d.wallpaperPlugin = w[j].plugin; }} }} print('rehung');",
        serde_json::to_string(walls)?
    );
    match evaluate(&js)?.trim() {
        "rehung" => Ok(()),
        s => bail!("Plasma answered: {s}"),
    }
}

/// Throw away every panel and ask KDE for its standard one.
pub fn standard_panel() -> Result<()> {
    evaluate(
        "var p = panels(); for (var i = 0; i < p.length; i++) p[i].remove(); \
         loadTemplate('org.kde.plasma.desktop.defaultPanel');",
    )
    .map(drop)
}

pub fn panel_count() -> Result<usize> {
    evaluate("print(panels().length);")?
        .trim()
        .parse()
        .context("counting panels")
}

/// Bring our window to the front, with a one-shot KWin script.
pub fn raise_app(script: &Path) -> Result<()> {
    crate::ini::write_atomic(
        script,
        b"for (const w of workspace.windowList()) if (String(w.resourceClass) === 'org.fresnel.qml') \
          { w.minimized = false; workspace.activeWindow = w; }\n",
    )?;
    const NAME: &str = "fresnel-raise";
    let b = bus()?;
    let call = |method: &str, name: bool| {
        let (to, at, what) = (
            Some("org.kde.KWin"),
            "/Scripting",
            Some("org.kde.kwin.Scripting"),
        );
        if name {
            b.call_method(to, at, what, method, &(NAME,))
        } else {
            b.call_method(to, at, what, method, &())
        }
    };
    let _ = call("unloadScript", true);
    b.call_method(
        Some("org.kde.KWin"),
        "/Scripting",
        Some("org.kde.kwin.Scripting"),
        "loadScript",
        &(script.to_string_lossy().as_ref(), NAME),
    )?;
    call("start", false)?;
    std::thread::sleep(Duration::from_millis(300));
    call("unloadScript", true)?;
    Ok(())
}

pub fn notify(title: &str, text: &str) -> Result<()> {
    let hints: std::collections::HashMap<&str, zbus::zvariant::Value> = Default::default();
    bus()?.call_method(
        Some("org.freedesktop.Notifications"),
        "/org/freedesktop/Notifications",
        Some("org.freedesktop.Notifications"),
        "Notify",
        &(
            "Fresnel",
            0u32,
            "fresnel",
            title,
            text,
            Vec::<&str>::new(),
            hints,
            0i32,
        ),
    )?;
    Ok(())
}

/// Hang a still picture on every screen. (`d.wallpaperPlugin` first: the
/// setting belongs to whichever wallpaper type is active.)
pub fn hang(picture: &Path) -> Result<()> {
    let url = serde_json::to_string(&to_url(picture))?;
    let js = format!(
        "var ds = desktops(); var n = 0; for (var i = 0; i < ds.length; i++) {{ var d = ds[i]; \
         if (d.screen < 0) continue; d.wallpaperPlugin = 'org.kde.image'; \
         d.currentConfigGroup = ['Wallpaper', 'org.kde.image', 'General']; \
         d.writeConfig('Image', {url}); n++; }} print('hung ' + n);"
    );
    let said = evaluate(&js).context("asking Plasma to change the wallpaper")?;
    match said.trim() {
        "hung 0" => bail!("Plasma has no desktop to hang it on"),
        s if s.starts_with("hung ") => Ok(()),
        s => bail!("Plasma answered: {s}"),
    }
}

fn to_url(p: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let mut s = String::from("file://");
    for &b in p.as_os_str().as_bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
            s.push(b as char);
        } else {
            s.push_str(&format!("%{b:02X}"));
        }
    }
    s
}

fn parse_wallpaper(text: &str) -> Result<PathBuf> {
    let mut rows: Vec<(u32, &str, &str)> = text
        .lines()
        .filter_map(|l| {
            let mut f = l.splitn(3, '\t');
            Some((f.next()?.trim().parse().ok()?, f.next()?, f.next()?.trim()))
        })
        .collect();
    rows.sort_by_key(|r| r.0);
    if let Some((_, _, img)) = rows.iter().find(|r| !r.2.is_empty()) {
        return Ok(from_url(img));
    }
    match rows.first() {
        Some((_, plugin, _)) => {
            bail!("the wallpaper type '{plugin}' has no still picture to read colours from")
        }
        None => bail!("Plasma reported no desktop"),
    }
}

fn from_url(s: &str) -> PathBuf {
    let Some(p) = s.strip_prefix("file://") else {
        return s.into();
    };
    // A literal path with % in it (skwd writes these) wins over decoding.
    if Path::new(p).exists() {
        return p.into();
    }
    let b = p.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%')
            .then(|| p.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match hex {
            Some(v) => {
                out.push(v);
                i += 3;
            }
            None => {
                out.push(b[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned().into()
}

pub fn reload_kwin() -> Result<()> {
    bus()?
        .call_method(
            Some("org.kde.KWin"),
            "/KWin",
            Some("org.kde.KWin"),
            "reconfigure",
            &(),
        )
        .context("asking KWin to reload")?;
    Ok(())
}

/// The broadcast KDE apps listen for to re-read their colours.
pub fn announce_palette() -> Result<()> {
    let c = bus()?;
    c.emit_signal(
        None::<&str>,
        "/KGlobalSettings",
        "org.kde.KGlobalSettings",
        "notifyChange",
        &(0i32, 0i32),
    )?;
    Ok(())
}

/// The broadcast that makes open apps load a different style.
pub fn announce_style() -> Result<()> {
    bus()?.emit_signal(
        None::<&str>,
        "/KGlobalSettings",
        "org.kde.KGlobalSettings",
        "notifyChange",
        &(2i32, 0i32),
    )?;
    Ok(())
}

pub fn set_scheme(name: &str) -> Result<()> {
    let mut c = Command::new("plasma-apply-colorscheme");
    c.arg(name);
    run(c, Duration::from_secs(15)).with_context(|| format!("switching colours to {name}"))
}

pub fn set_style(name: &str) -> Result<()> {
    let mut c = Command::new("plasma-apply-desktoptheme");
    c.arg(name);
    run(c, Duration::from_secs(15)).with_context(|| format!("switching the panel style to {name}"))
}

const SHELL: &str = "plasma-plasmashell.service";

fn user_unit(args: &[&str]) -> Result<()> {
    let mut c = Command::new("systemctl");
    c.arg("--user").args(args);
    run(c, Duration::from_secs(50))
}

pub fn shell_running() -> bool {
    bus().is_ok_and(|b| {
        b.call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "NameHasOwner",
            &("org.kde.plasmashell",),
        )
        .and_then(|r| r.body().deserialize::<bool>())
        .unwrap_or(false)
    })
}

/// Pause Plasma's shell (wallpaper and panels; your windows stay open).
/// It saves its files on the way out, so wait until it has really gone.
pub fn pause_shell() -> Result<()> {
    user_unit(&["stop", SHELL]).context("pausing Plasma's shell")?;
    for _ in 0..100 {
        if !shell_running() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    bail!("Plasma's shell is still running, so its files can't be changed safely")
}

pub fn start_shell() -> Result<()> {
    // Several restarts in a minute would otherwise make systemd refuse.
    let _ = user_unit(&["reset-failed", SHELL]);
    user_unit(&["start", SHELL]).context("starting Plasma's shell")
}

/// Wait until Plasma shows these panels.
pub fn wait_for_panels(ids: &[u32]) -> Result<()> {
    const JS: &str = "var p = panels(); for (var i = 0; i < p.length; i++) print(p[i].id + '\\n');";
    for _ in 0..50 {
        if let Ok(text) = evaluate(JS) {
            let shown: Vec<u32> = text.lines().filter_map(|l| l.trim().parse().ok()).collect();
            if ids.iter().all(|i| shown.contains(i)) {
                return Ok(());
            }
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    bail!("Plasma didn't show the new panels")
}

fn evaluate(js: &str) -> Result<String> {
    let reply = bus()?.call_method(
        Some("org.kde.plasmashell"),
        "/PlasmaShell",
        Some("org.kde.PlasmaShell"),
        "evaluateScript",
        &(js,),
    )?;
    Ok(reply.body().deserialize()?)
}

pub fn run(mut cmd: Command, limit: Duration) -> Result<()> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .with_context(|| format!("starting {:?}", cmd.get_program()))?;
    let end = Instant::now() + limit;
    loop {
        if let Some(s) = child.try_wait()? {
            if s.success() {
                return Ok(());
            }
            bail!("{:?} failed ({s})", cmd.get_program());
        }
        if Instant::now() > end {
            let _ = child.kill();
            let _ = child.wait();
            bail!("{:?} took too long", cmd.get_program());
        }
        std::thread::sleep(Duration::from_millis(40));
    }
}

fn plugin_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = std::env::var_os("QT_PLUGIN_PATH")
        .map(|v| std::env::split_paths(&v).collect())
        .unwrap_or_default();
    roots.extend(
        [
            "/usr/lib/qt6/plugins",
            "/usr/lib64/qt6/plugins",
            "/usr/lib/x86_64-linux-gnu/qt6/plugins",
        ]
        .map(PathBuf::from),
    );
    roots
}

/// Is this Plasma widget installed for everyone?
pub fn has_widget(id: &str) -> bool {
    let dirs = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|d| !d.is_empty());
    dirs.as_deref()
        .unwrap_or("/usr/local/share:/usr/share")
        .split(':')
        .any(|d| Path::new(d).join("plasma/plasmoids").join(id).exists())
        || plugin_roots()
            .iter()
            .any(|r| r.join(format!("plasma/applets/{id}.so")).exists())
}

pub fn has_kvantum() -> bool {
    plugin_roots()
        .iter()
        .any(|r| r.join("styles/libkvantum.so").exists())
}

/// Which SVG frame engine this KWin has. Newer Plasma calls it "v2".
pub fn frame_engine() -> Option<&'static str> {
    let roots = plugin_roots();
    ["org.kde.kwin.aurorae.v2", "org.kde.kwin.aurorae"]
        .into_iter()
        .find(|n| {
            roots.iter().any(|r| {
                r.join("org.kde.kdecoration3")
                    .join(format!("{n}.so"))
                    .exists()
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn urls_survive_the_trip() {
        for p in ["/a/b.png", "/x/A one #1%.JPG", "/படம்/it's \"q\".png"] {
            assert_eq!(from_url(&to_url(Path::new(p))), PathBuf::from(p));
        }
    }
    #[test]
    fn picks_first_screen_with_a_picture() {
        let t = "1\torg.kde.image\tfile:///b.png\n0\torg.kde.image\tfile:///a%20b.jpg\n";
        assert_eq!(parse_wallpaper(t).unwrap(), PathBuf::from("/a b.jpg"));
        assert!(
            parse_wallpaper("0\tsome.video\t\n")
                .unwrap_err()
                .to_string()
                .contains("some.video")
        );
        assert!(parse_wallpaper("").is_err());
    }
}
