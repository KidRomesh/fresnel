# Changelog

## 2.0.0

- **Our own icons in the tray:** Wi-Fi, Bluetooth, sound, brightness, battery, clipboard and notifications, drawn by us so they look the same with every icon theme. Click one and a plain list drops down: join a network, pair headphones, set each app's volume, warm the evening light, search what you copied, answer a message. Press a number and a slider comes out. System Settings is only the last line.
- **Meta+V opens our clipboard list**: arrows and Enter pick, typing searches. Tuck its icon away or quit, and the key goes back to KDE's own window.
- KDE's tray stays beside them for the icons of your apps, and still shows the pop-ups. What you had tucked away stays away, and quitting brings KDE's own icons back.
- The tray comes out for a moment when you change the volume or the brightness, and says how much. KDE's volume bar rests meanwhile; all its other messages stay.
- **The day behind the clock.** Click the clock and it drops down: what is playing, a calendar with the events you have in KDE, the weather, and the machine. Click a card to open it large, Esc to go back. It rests while it is closed. KDE's own clock returns when you quit.
- The clock shows the weather beside the time, so KDE's weather widget and its empty margin are gone from our panels.
- **Choose your calendars** right in the calendar: holidays, astronomical events, or whatever else KDE has. The clock keeps the font and size you gave KDE's.
- The Fresnel window shows its own icon when you switch windows, not Qt's.
- Pop-ups have rounder corners, to match the cards, with room between them and the text, KDE's own notifications and clipboard included, and the blur no longer peeks out past the rim of panels.
- **Undo.** One click, Ctrl+Z or `fresnel undo` takes the last change back: wallpaper, colours, layouts, scenes, widgets, panel sizes, tray icons. Twenty steps.
- **A welcome** in four steps, for everybody once: shade, layout, wallpaper, and how to find your way. Each pick shows on your desktop at once. If you had Fresnel already, *Keep my setup* leaves everything as it is but the clock; finishing gives you a clean slate, and Undo brings your arrangement back.
- The weather can live in the dashboard alone. Nothing is asked for before you say so.

## 1.5.3

- **Notifications stay on the screen.** With the tray on a short panel in a corner, KDE let them run past the edge, close button and all. They now open in that corner. A place you chose yourself stays, and quitting puts KDE's setting back.
- **Help** is in the tray menu too, and Quit sits at its foot.

## 1.5.2

- **`fresnel off` works in every terminal.** On Fedora it was hidden in a folder that some terminals don't look in. It also goes on when a step fails, and always wakes the other shell.
- **Quit** is at the bottom of every page, not only in the tray.
- **Help page:** KDE's keyboard shortcuts in one list, and the command that brings your old desktop back.
- **Something's wrong?** One button (or `fresnel report`) checks everything, says what to do, and writes a file you can share. It changes nothing, sends nothing, and leaves names out.
- When another shell goes to rest, KDE gets back the shortcuts that shell had taken, such as Meta for the launcher.

## 1.5.1

- The sky rests only when a window really hides it, not when one just touches it, and Show Desktop wakes it.
- The moon glows less, its clouds look like clouds, and the stars are livelier.

## 1.5.0

Asked for by the first person who tried Fresnel on Fedora.

- **The sky is alive:** stars twinkle and sometimes fall, thin clouds cross the moon, and the sun shimmers on its way. It rests while a window is over it, and it can be still if you like that better.
- **Somebody by the moon:** any GIF or picture of yours can sit on the sky card.
- **Vitals start like a bike:** everything sweeps up once, then falls back to the real values.
- The panels carry their own copy of the colours, so no other program can leave them dark while the rest is light.
- Cards keep a thin outline, and weather icons a shadow, so neither gets lost on a pale wallpaper.

## 1.4.1

- A panel that docks to the screen's edge and floats again no longer keeps an outline of its other shape. The light under the cursor follows its corners too.
- Follow the sun: when a new town, a scene or the sun itself changes day to night, the Fresnel window changes with everything else.

## 1.4.0

- **Real glass:** one recipe for every surface. It keeps the wallpaper's own colours: airy with dark text in light mode, deep with white text in dark mode. The window and the widgets on the desktop bend the picture at their rim.
- **The glass slider** now reaches everything, from solid to as clear as text allows. Fresnel measures the wallpaper, so text on panels, widgets and title bars stays readable, the buttons of unfocused windows too.
- **Wallpapers by colour:** dots next to Favourites show only the red, blue or green ones, and so on. Only colours you have get a dot.
- **Refresh** on the Look page reads the wallpaper again when a colour looks stuck.
- The tray shows which scene is on.
- The window has no close button any more: Esc hides it in the tray.
- One plain warning when another shell is running, with `fresnel off` to copy and keep.
- The main button of a dialog lost its stray grey corner, and its focus line sits on the edge.

## 1.3.4

- **Light mode:** the glass is whiter and thicker, so a dark wallpaper no longer turns windows, panels and widgets grey.
- A widget you made smaller stays that size. Plasma used to grow it back to its default each time it returned, which also pushed its neighbours away.

## 1.3.3

- A switch on the Look page for shells that rest, such as skwd: bring them back without switching Fresnel off.
- Vitals: the processor's colour stands out on dark glass, and the numbers keep clear of the edge.
- Widgets on the desktop keep their exact place and size when a scene, a layout or the main switch takes them away and brings them back. Each layout has its own places.
- Panels have no shadow any more. Plasma sometimes left a faint box between a floating panel and the edge of the screen.
- Weather: the line with wind and humidity fits in a small card. The two switches at the top of the window line up.

## 1.3.1

- **Other shells:** if Caelestia, skwd or another shell is running, Fresnel asks before it takes over, lets the other one rest, and brings it back when you switch off or quit. Off now simply means: only wallpapers.
- **Fedora:** the same installer works there, built into your home folder.

## 1.3.0

The first public release.

- **Panels:** four layouts (Islands, Classic, Side dock, Focus). Each remembers what you change in it. Size and hiding per panel, a choice of tray icons, and a soft glow that follows the cursor.
- **Widgets:** weather, and the sky (sunrise, sunset, the moon), next to vitals and the sticky note. Options unfold under each one.
- **Scenes:** Work, Gaming and Night, from the app or the tray. Save your own version of each; Yours goes back.
- **Wallpapers:** favourites, and light by day and dark by night with a picture for each.
- **Installing:** a normal Arch package. Fresnel switches on the first time you open it, follows updates by itself, and gives your old desktop back if you uninstall it while it is on.

## 0.11.0 and before

Built in the open on one laptop: the glass, palette from the wallpaper, title bars, dock and islands, frosted apps, tiling, the wallpaper shelf, the app window, vitals and the note.
