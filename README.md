# Fresnel

**Ricing for dummies, but with a vision.**

A glass skin for KDE Plasma 6 that follows your wallpaper. One switch turns it on; the same switch puts your old look back.

(Snell's law says how light bends through glass. Fresnel's equations say how much reflects off it.)

## Install (Arch)

```
sudo pacman -S --needed rust aurorae kvantum kdeplasma-addons qt6-declarative
./install.sh
~/.local/bin/fresnel status
~/.local/bin/fresnel on
```

## Commands

| Command | What it does |
|---|---|
| `fresnel on` | Saves your current look, then switches to glass |
| `fresnel off` | Puts everything back |
| `fresnel toggle` | On if off, off if on |
| `fresnel refresh` | Reads the wallpaper again now |
| `fresnel status` | Shows what is on and what needs attention |
| `fresnel set mode dark` or `light` | Theme brightness |
| `fresnel set glass 0-100` | 0 is solid title bars, 100 is almost clear (default 45) |
| `fresnel set panels on` or `off` | Top islands and dock, or your own taskbar |
| `fresnel set apps on` or `off` | Frost inside Dolphin, Kate and other KDE apps |
| `fresnel set tiling on` or `off` | Windows share the screen (Meta+Shift+T does the same) |
| `fresnel quit` | Put everything back and close the window |
| `fresnel set skwd pause` or `keep` | Stop skwd changing your wallpaper at login. Quitting brings it back |
| `fresnel app` | Open the window: wallpapers on a curved shelf, and every switch. It is in the launcher as "Fresnel" |
| `fresnel wall set NAME` | Hang a wallpaper by name, part of a name, or path. The colours change with it |
| `fresnel wall next`, `previous`, `random` | Step through the library |
| `fresnel wall list`, `scan` | Show the library, or look for new pictures now |
| `fresnel wall folder DIR` | Use another folder (default `~/Pictures/Wallpapers`) |
| `fresnel set wallpaper FILE` or `auto` | Take colours from one picture, or follow the desktop |

## The app and the tray icon

**Fresnel** in your launcher opens the app: every wallpaper, and every switch. Drag any empty spot to move the window, press Esc to close it. The prism in the system tray holds the quick switches; middle-click it to open the app.

**Quit Fresnel** in the tray brings your own desktop back: wallpaper, colours, panels and all. Fresnel remembers its side for next time. If the note about your old look is ever lost, you get KDE's defaults.

The tray and the dock hide by themselves: push the mouse against the top-right corner or the bottom edge.

## Tiling

Off by default. Switch it from the pane, the terminal or with Meta+Shift+T.

- One window alone keeps its own size. Two sit side by side; three make one big and two small; four or more make a grid.
- Minimise one and the others fill in. Drop a window on another to swap them. Drag the middle edge to change the split.
- Games, dialogs, mpv and small tools are left alone. The list is `LEAVE_ALONE` in `tiling/contents/code/main.js`.
- Switching off puts every window back where it was.

## If something looks wrong

Run `~/.local/bin/fresnel off`. It also works from a text console (Ctrl+Alt+F3, log in, run it).
Your saved look is in `~/.local/state/fresnel/before.json` while glass is on.

## What it changes

- `~/.config/kdeglobals`: colours and accent only
- `~/.config/kwinrc`: the window decoration group only
- Adds a colour scheme, a title bar theme and a user service, all removed by `off`

- Swaps your taskbar for two top islands and a dock (`plasma-org.kde.plasma.desktop-appletsrc` and `plasmashellrc`, panels only). Your old panels are saved word for word in `~/.local/state/fresnel/bar.json` and come back with `off`. Panels you add or change while glass is on are kept too, and return the next time you switch it on.
- Sets the Plasma style in `plasmarc`

Plasma's shell restarts for a few seconds when the taskbar changes. Your open windows stay open.

- Adds two Kvantum themes (`Fresnel`, `FresnelDark`) in `~/.config/Kvantum`, picks them in `kvantum.kvconfig` and sets the widget style in `kdeglobals`. Your own Kvantum choice comes back with `off`.
- Adds a KWin script for tiling. KDE may keep a leftover entry for its shortcut in `kglobalshortcutsrc`; it does nothing.

It needs no root, and it does not touch icons or fonts. Your old wallpaper comes back when you quit.

## Limits

- Apps already open when you first switch on turn see-through after you reopen them. Later colour changes reach them live.
- System Settings, Discover and other QML apps keep a solid background. Video players and a few drawing apps are kept solid on purpose.
- Apps that draw their own title bar (Brave, Chrome, Steam) keep theirs.
- Video wallpapers have no still picture to read: use `fresnel set wallpaper FILE`.
- Colours can take about 10 seconds to follow a change made in System Settings.

## Roadmap

1. Switch, palette, title bars (done)
2. Top bar: date, weather, tray, Wi-Fi, Bluetooth, sound (done)
3. Dock, minimise all and restore (done)
4. Optional tiling (done)
5. Clock, Raaga and weather cards
6. Wallpaper scroller
