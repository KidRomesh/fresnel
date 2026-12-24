// Fresnel tiling. Does nothing until switched on; puts every window back
// where it was when switched off.
//
// One window alone is left as you placed it, so the desktop stays visible.
// Two or more share the screen. Drop a window on another to swap them; drag a
// middle edge to change the split.

"use strict";

const GAP = 10;
// Never touched, whatever they claim to be.
const LEAVE_ALONE = /^(plasmashell|krunner|spectacle|kcalc|ksnip|polkit|org\.kde\.(polkit|spectacle|krunner|kcalc|plasma)|steam_app_|steam_proton|gamescope|faugus|heroic|lutris|xwaylandvideobridge|mpv|.*\.exe$)/i;

let on = false;
let split = 0.5;
let order = []; // windows, oldest first: the first gets the big tile
let homes = new Map(); // window id -> { rect, maximized } before tiling
let watched = new Set();
let pending = false;
let placing = false;

function plain(r) {
    return { x: r.x, y: r.y, width: r.width, height: r.height };
}

function same(a, b) {
    return Math.abs(a.x - b.x) < 1 && Math.abs(a.y - b.y) < 1
        && Math.abs(a.width - b.width) < 1 && Math.abs(a.height - b.height) < 1;
}

function key(w) {
    return String(w.internalId);
}

// Windows this can tile at all.
function suitable(w) {
    return !!w && !w.deleted && w.managed && w.normalWindow && !w.specialWindow
        && !w.transient && !w.modal && !w.skipTaskbar && !w.keepAbove
        && w.moveable !== false && w.resizeable !== false
        && !LEAVE_ALONE.test(String(w.resourceClass)) && !LEAVE_ALONE.test(String(w.resourceName));
}

// ...and wants to be tiled right now.
function active(w) {
    return suitable(w) && !w.minimized && !w.fullScreen && w.maximizeMode === 0;
}

// Split `area` between `n` windows.
function layout(n, area, ratio) {
    const a = { x: area.x + GAP, y: area.y + GAP, width: area.width - GAP * 2, height: area.height - GAP * 2 };
    const column = (x, width, count) => {
        const h = (a.height - GAP * (count - 1)) / count;
        const cells = [];
        for (let i = 0; i < count; i++) {
            const top = Math.round(a.y + i * (h + GAP));
            const end = Math.round(a.y + i * (h + GAP) + h);
            cells.push({ x: x, y: top, width: width, height: end - top });
        }
        return cells;
    };
    if (n === 0) {
        return [];
    }
    if (n === 1) {
        return column(a.x, a.width, 1);
    }
    if (n <= 3) {
        // One big tile on the left, the rest stacked on the right.
        const left = Math.round((a.width - GAP) * ratio);
        return column(a.x, left, 1).concat(column(a.x + left + GAP, a.width - GAP - left, n - 1));
    }
    const cols = Math.ceil(Math.sqrt(n));
    const cells = [];
    for (let c = 0; c < cols; c++) {
        const rows = Math.floor(n / cols) + (c >= cols - (n % cols) ? 1 : 0);
        const x = Math.round(a.x + c * ((a.width - GAP * (cols - 1)) / cols + GAP));
        const end = Math.round(a.x + c * ((a.width - GAP * (cols - 1)) / cols + GAP) + (a.width - GAP * (cols - 1)) / cols);
        cells.push.apply(cells, column(x, end - x, rows));
    }
    return cells;
}

function remember(w) {
    if (!homes.has(key(w))) {
        homes.set(key(w), { rect: plain(w.frameGeometry), maximized: w.maximizeMode });
    }
}

function put(w, rect) {
    if (!same(plain(w.frameGeometry), rect)) {
        w.frameGeometry = rect;
    }
}

function goHome(w) {
    const home = homes.get(key(w));
    if (!home || w.deleted) {
        return;
    }
    put(w, home.rect);
    if (home.maximized !== 0) {
        w.setMaximize((home.maximized & 1) !== 0, (home.maximized & 2) !== 0);
    }
    homes.delete(key(w));
}

function has(list, item) {
    for (let i = 0; i < list.length; i++) {
        if (list[i] === item) {
            return true;
        }
    }
    return false;
}

function group(screen, desktop) {
    return order.filter(w => active(w) && w.output === screen && (w.onAllDesktops || has(w.desktops, desktop))
        && (w.activities.length === 0 || has(w.activities, workspace.currentActivity)));
}

function arrange() {
    if (!on) {
        return;
    }
    placing = true;
    const screens = workspace.screens;
    for (let s = 0; s < screens.length; s++) {
        const screen = screens[s];
        const desktop = workspace.currentDesktopForScreen ? workspace.currentDesktopForScreen(screen) : workspace.currentDesktop;
        const windows = group(screen, desktop);
        if (windows.some(w => w.move || w.resize)) {
            continue; // never pull a window out of your hand
        }
        if (windows.length === 1) {
            goHome(windows[0]);
            continue;
        }
        const cells = layout(windows.length, workspace.clientArea(KWin.MaximizeArea, screen, desktop), split);
        for (let i = 0; i < windows.length; i++) {
            remember(windows[i]);
            put(windows[i], cells[i]);
        }
    }
    placing = false;
}

// Several things often change at once (close, focus, desktop): arrange once.
const timer = new QTimer();
timer.singleShot = true;
timer.interval = 40;
timer.timeout.connect(() => {
    pending = false;
    arrange();
});

function soon() {
    if (on && !pending) {
        pending = true;
        timer.start();
    }
}

let before = null; // where a dragged window started

function dropped(w) {
    const start = before;
    before = null;
    if (!on || !start || !active(w)) {
        return;
    }
    const now = plain(w.frameGeometry);
    const resized = Math.abs(now.width - start.width) > 2 || Math.abs(now.height - start.height) > 2;
    const mates = group(w.output, workspace.currentDesktop);
    if (resized) {
        if (mates.length === 2 || mates.length === 3) {
            const area = workspace.clientArea(KWin.MaximizeArea, w.output, workspace.currentDesktop);
            const usable = area.width - GAP * 3;
            const first = mates[0] === w;
            split = Math.min(0.8, Math.max(0.2, (first ? now.width : usable - now.width) / usable));
        }
    } else {
        const p = workspace.cursorPos;
        const cells = layout(mates.length, workspace.clientArea(KWin.MaximizeArea, w.output, workspace.currentDesktop), split);
        for (let i = 0; i < mates.length; i++) {
            const c = cells[i];
            if (mates[i] !== w && p.x >= c.x && p.x < c.x + c.width && p.y >= c.y && p.y < c.y + c.height) {
                const a = order.indexOf(w), b = order.indexOf(mates[i]);
                order[a] = mates[i];
                order[b] = w;
                break;
            }
        }
        if (mates.length === 1) {
            homes.delete(key(w)); // alone: it stays where you put it
        }
    }
    soon();
}

function watch(w) {
    if (!suitable(w) || watched.has(key(w))) {
        return;
    }
    watched.add(key(w));
    order.push(w);
    w.minimizedChanged.connect(soon);
    w.fullScreenChanged.connect(soon);
    w.maximizedChanged.connect(() => { if (!placing) soon(); });
    w.desktopsChanged.connect(soon);
    w.outputChanged.connect(soon);
    w.activitiesChanged.connect(soon);
    w.interactiveMoveResizeStarted.connect(() => { before = plain(w.frameGeometry); });
    w.interactiveMoveResizeFinished.connect(() => dropped(w));
}

function forget(w) {
    order = order.filter(o => o !== w);
    watched.delete(key(w));
    homes.delete(key(w));
    soon();
}

function setOn(value) {
    if (value === on) {
        return;
    }
    if (value) {
        on = true;
        split = 0.5;
        for (const w of order) {
            if (suitable(w) && !w.minimized && !w.fullScreen && w.maximizeMode !== 0) {
                remember(w);
                w.setMaximize(false, false);
            }
        }
        arrange();
    } else {
        for (const w of order) {
            goHome(w);
        }
        homes.clear();
        on = false;
    }
}

function readSwitch() {
    setOn(String(readConfig("On", false)) === "true");
}

workspace.windowList().forEach(watch);
workspace.windowAdded.connect(w => { watch(w); soon(); });
workspace.windowRemoved.connect(forget);
workspace.currentDesktopChanged.connect(soon);
workspace.currentActivityChanged.connect(soon);
workspace.screensChanged.connect(soon);
workspace.virtualScreenGeometryChanged.connect(soon);
options.configChanged.connect(readSwitch);

// The switch itself lives in Fresnel, so the pane, the terminal and this
// shortcut always agree.
registerShortcut("FresnelTiling", "Fresnel: tiling on or off", "Meta+Shift+T", () => {
    callDBus("org.fresnel.Fresnel", "/org/fresnel/Fresnel", "org.fresnel.Fresnel", "ToggleTiling");
});

readSwitch();
