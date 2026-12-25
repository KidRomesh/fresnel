# Fresnel

**Ricing for dummies, but with a vision.**

A glass shell for KDE Plasma 6 that follows your wallpaper: colours, title bars, panels, a tray and widgets of its own. One switch turns it on. The same switch gives you your old desktop back, exactly.

It runs inside Plasma's own shell. The dock and the launcher are still KDE's, for now.

![The widgets and the tray menu](docs/widgets.png)

*Pictures drawn with sample numbers by Fresnel's test tools.*

(Snell's law says how light bends through glass. Fresnel's equations say how much reflects off it.)

## Install

For Plasma 6 on Wayland.

**Arch and its relatives:** download the `.pkg.tar.zst` from the releases page, then:

```
sudo pacman -U ./fresnel-*.pkg.tar.zst
```

pacman brings everything it needs. Open **Fresnel** from your launcher and it switches on by itself, the first time only, and asks what you like in four short steps. Esc hides the window; the tray icon brings it back.

**Fedora (new, please report):** run the release's setup file as yourself. It builds Fresnel into your home folder, for your account only.

```
bash fresnel-*-setup.sh
```

The same file builds the package from source on Arch.

**Leaving:** *Quit Fresnel*, in the window or the tray, brings your own wallpaper, colours and panels back. `sudo pacman -Rs fresnel` uninstalls it, and does the same first if it was on.

## What you get

![The wallpaper shelf, light](docs/wallpapers.png)

- **Glass** that keeps the wallpaper's colours: airy in light mode, deep in dark mode, and never so clear that text stops being readable.
- **Wallpapers** on a shelf. Hang one and everything takes its colours. Nine come along; add your own folder, pick by colour, mark favourites, or follow the sun: light by day, dark by night.
- **Four layouts:** Islands (clock on top, tray and dock hide), Classic (one bar at the bottom), Side dock, and Focus (everything hides). Add panels and widgets of your own; each layout remembers them.
- **The day behind the clock.** Click the clock: music, calendar with your KDE events, weather, vitals. Click a card and it opens large.
- **A tray of its own:** Wi-Fi, Bluetooth, sound, brightness, battery, clipboard, notifications. Each drops down a plain list that does the whole job: join a network, pair headphones, set each app's volume, answer a message. KDE's tray stays beside it for the icons of your apps.
- **Meta+V** opens what you copied before. Arrows and Enter pick, typing searches.
- **Undo.** Every change can be taken back: Ctrl+Z, or `fresnel undo`.
- **Widgets:** vitals that slide out of the screen's edge, the weather, a living sky with room for a GIF of yours, a sticky note. They rest when you don't look.
- **Scenes:** Work, Gaming, Night. One click in the tray, one click back.
- **Tiling** when you want it (Meta+Shift+T).

![The Look page, dark](docs/look.png)

## Privacy

Fresnel sends nothing anywhere, with one exception. The weather is off until you switch it on, in the dashboard or as a widget; then it asks [Open-Meteo.com](https://open-meteo.com/) for the weather, which means sending the coordinates of your town (or of your time zone's city, until you say where you are). Searching for a town sends its name there. Weather data by Open-Meteo.com, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Sun and moon are worked out on your machine. The dashboard shows the cover your music player names; for streaming players that picture comes from their own server, as in KDE's media widget.

## Next to another shell

Two shells can't share one desktop. If Caelestia, skwd, Waybar or another shell is running, Fresnel asks first. Say yes and the other one rests while Fresnel is on, and comes back when you switch Fresnel off, quit or uninstall it. Its settings are never touched. With the switch off, Fresnel only hangs wallpapers.

On Hyprland and other compositors Fresnel can't run: it needs Plasma.

## If something looks wrong

Run `fresnel off`. It works from a text console too (Ctrl+Alt+F3, log in, run it). **Help > Something's wrong?**, or `fresnel report`, checks everything and writes `~/fresnel-report.txt`: please attach it when you report a problem. It leaves out names of people, places and pictures, but read it before you share it. `fresnel help` lists every command.

While glass is on, your old look is in `~/.local/state/fresnel` (`before.json` and `bar.json`, each with a spare copy).

## What it changes

- `kdeglobals`: colours, accent and widget style. `kwinrc`: the window decoration and one script. `plasmarc`: the Plasma style.
- Your panels (`plasma-org.kde.plasma.desktop-appletsrc`, `plasmashellrc`): saved word for word, and put back when you quit. Plasma's shell restarts for a moment when panels change; your windows stay open.
- `kglobalshortcutsrc`: Meta+V opens our list instead of KDE's. `plasmaparc`: KDE's volume bar rests, because the tray says the number. `plasmanotifyrc`: the corner where notifications open. All three go back when you quit.
- Two Kvantum themes, a colour scheme, a title bar theme, a few Plasma widgets and one user service. All go when you quit.

It needs no root to run, and does not touch icons, fonts or your session.

## Limits

- Apps that were open when you first switch on turn to glass after you reopen them.
- Light bends only at the rim of the Fresnel window and the desktop widgets. Panels and other apps get KDE's own blur.
- System Settings, Discover and other QML apps keep a solid background. Apps that draw their own title bar (Brave, Chrome, Steam) keep theirs.
- An icon in the tray needs the part of KDE behind it (`plasma-nm`, `plasma-pa`, `bluedevil`, `powerdevil`). Without that part, only that icon is missing.
- Tray icons of Electron apps can't be tucked away from Fresnel; use the tray's own settings for those.
- Made on one laptop and one screen. Reports from other machines are welcome.

## Building

`cargo test`, `cargo build --release`. `install.sh` puts a build in `~/.local` without pacman. To release: set the version in `Cargo.toml` and `packaging/PKGBUILD`, write the changelog, push a tag like `v2.0.0`, and the GitHub Action makes the package.

## About

**The code was written with AI assistance (Claude).** The vision, the design decisions, the testing and every bug report came from a human who wanted ricing to be easy.

MIT licence, see [LICENSE](LICENSE).
