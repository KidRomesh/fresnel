//! Everything that talks to the running desktop.
use anyhow::{Context, Result, bail};
use std::path::PathBuf;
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
    if std::path::Path::new(p).exists() {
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
