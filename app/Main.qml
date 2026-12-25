/* Fresnel: five pages. Wallpapers on a curved shelf, then look, panels, widgets, scenes.
   It only shows what `fresnel` reports and runs `fresnel` commands. */
import QtQuick
import QtQuick.Controls.Basic as C
import QtQuick.Dialogs as Dialogs
import QtQuick.Effects
import QtQuick.Layouts
import org.kde.plasma.plasma5support as P5Support

Window {
    id: win

    readonly property string program: "@FRESNEL@"
    property var now: ({ on: false, mode: "dark", glass: 45, apps: false, tiling: false, panels: false, wallpaper: "", rivals: [], rested: [], may_wake: true, vitals: false, note: false, vitals_side: "right", vitals_hide: [], note_size: 15, sky: false, weather: false, unit: "c", place: "", guessed: true, layout: "islands", glow: true, daylight: false, day_wall: null, night_wall: null, scene: null, scenes: {}, fresh: false })
    property var panels: ({ panels: [], tray: [] })
    property var found: []
    property var keys: []
    property var told: null
    property bool leavingAsked: false
    readonly property string wayOut: now.way_out ?? "fresnel off"
    property bool starred: false
    property string family: ""
    readonly property var families: [["red", "#e5484d"], ["orange", "#f28c38"], ["yellow", "#f2c94c"], ["green", "#3fb77a"], ["blue", "#4c8df6"], ["purple", "#8b6cf0"], ["pink", "#ee7fb5"], ["grey", "#9aa0aa"]]
    // Which colour a picture counts as: its strongest one.
    function kin(w) {
        const h = w.hue;
        if (w.grey) return "grey";
        return h < 38 || h >= 352 ? "red" : h < 70 ? "orange" : h < 115 ? "yellow" : h < 190 ? "green" : h < 278 ? "blue" : h < 322 ? "purple" : "pink";
    }
    property var walls: []
    property string current: ""
    property string folder: ""
    property bool defaults: true
    property bool hasDefaults: false
    property string problem: ""
    property string doing: "Reading your wallpapers…"
    property var queue: []
    property bool busy: false
    property string page: "@PAGE@"
    onPageChanged: {
        if (page === "wallpapers") {
            shelf.forceActiveFocus();
        } else if (page === "panels") {
            measure();
        } else if (page === "help") {
            run(["keys", "--json"], out => keys = JSON.parse(out), "Asking KDE about its keys…");
        }
    }

    readonly property var shown: {
        const want = search.text.trim().toLowerCase();
        return walls.filter(w => (!starred || w.favourite) && (family === "" || kin(w) === family) && name(w.path).toLowerCase().includes(want));
    }
    readonly property var picked: shown[shelf.currentIndex] ?? walls.find(w => w.path === current) ?? null
    property color accent: picked?.accent ?? "#cbb2e8"
    property color accentInk: picked?.on_accent ?? "#221d2c"
    property color ground: picked?.window ?? "#16131d"
    property color ink: picked?.text ?? "#ece8f2"
    Behavior on accent { ColorAnimation { duration: 260 } }
    Behavior on ground { ColorAnimation { duration: 260 } }
    Behavior on ink { ColorAnimation { duration: 260 } }

    width: 1180
    height: 740
    minimumWidth: 860
    minimumHeight: 560
    title: "Fresnel"
    color: "transparent"
    visible: false
    // No title bar: drag any empty spot to move, any edge to resize.
    flags: Qt.Window | Qt.FramelessWindowHint
    // Panels can change while you are elsewhere, in KDE's own edit mode too.
    onActiveChanged: if (active && page === "panels" && !busy && !greeting) measure()
    readonly property bool filled: visibility === Window.Maximized || visibility === Window.FullScreen
    readonly property int corner: filled ? 0 : 20
    property bool leaving: false
    readonly property string undoable: now.on ? now.undo ?? "" : ""
    function undo() {
        if (undoable === "" || asking || leavingAsked || greeting) {
            return;
        }
        problem = "";
        run(["undo"], null, "Taking back: " + undoable + "…");
        run(["state"], out => now = JSON.parse(out));
        reload(false);
        if (page === "panels") {
            measure();
        }
    }

    // Day or night can fall in many ways: a switch, a scene, a new town, or
    // the sun itself while this window is open. The colours follow them all.
    property string toned: ""
    onNowChanged: {
        if (now.on && now.welcome && !begun) {
            greet();
        }
        if (toned !== "" && toned !== now.mode) {
            reload(false);
        }
        toned = now.mode;
    }
    SystemPalette { id: kde }
    readonly property color deskTone: kde.window
    onDeskToneChanged: listen.restart()
    Timer {
        id: listen
        interval: 600
        onTriggered: if (!win.busy) win.run(["state"], out => win.now = JSON.parse(out))
    }

    // The welcome: everybody sees it once. Leaving it early keeps what you had.
    property bool greeting: false
    property bool begun: false
    property bool newcomer: true
    property int leaf: 0
    function greet() {
        begun = true;
        run(["welcome", "begin"], out => {
            newcomer = JSON.parse(out).new;
            leaf = 0;
            greeting = true;
            reload(false);
        });
    }
    function depart(done) {
        greeting = false;
        problem = "";
        queue = queue.filter((j, i) => i === 0 && busy);
        run(["welcome", done ? "done" : "skip"], null, done ? "Making it yours…" : "Keeping your setup…");
        run(["state"], out => now = JSON.parse(out));
        reload(false);
        measure();
    }

    // Finish what is running first: half a switch is worse than a late goodbye.
    onClosing: close => {
        if (greeting) {
            depart(false);
        }
        if (busy) {
            close.accepted = false;
            leaving = true;
            hide();
        }
    }

    Shortcut {
        sequences: [StandardKey.Undo]
        // In a text field it belongs to the text.
        enabled: !(win.activeFocusItem instanceof TextInput)
        onActivated: win.undo()
    }
    Shortcut {
        sequence: "Escape"
        onActivated: {
            if (win.leavingAsked) {
                win.leavingAsked = false;
            } else if (win.asking) {
                win.asking = false;
            } else if (win.problem !== "") {
                win.problem = "";
            } else if (win.page === "wallpapers" && search.text !== "") {
                search.clear();
                win.show(win.current);
                shelf.forceActiveFocus();
            } else {
                win.close();
            }
        }
    }

    Component.onCompleted: {
        // Gives the window its own icon and name in the dock.
        Application.domain = "fresnel.org";
        visible = true;
        search.focus = false;
        shelf.forceActiveFocus();
        run(["state"], out => {
            now = JSON.parse(out);
            // The very first time, Fresnel shows what it does by itself,
            // unless that would push somebody else aside.
            if (now.fresh && now.rivals.length > 0) {
                asking = true;
            } else if (now.fresh) {
                change(["on"], "Switching glass on for the first time…");
                run(["wall", "list", "--json"], out => {
                    current = JSON.parse(out).current ?? "";
                    show(current);
                });
            }
        });
        reload(true);
        if (page === "panels") {
            measure();
        }
    }

    function name(path) {
        return String(path).split("/").pop().replace(/\.[^.]+$/, "");
    }
    function url(path) {
        return "file://" + String(path).split("/").map(encodeURIComponent).join("/");
    }
    function alpha(c, a) {
        return Qt.rgba(c.r, c.g, c.b, a);
    }

    // One command at a time, in order.
    function run(args, done, label, failed) {
        queue.push({ args: args, done: done, label: label ?? "", failed: failed });
        step();
    }
    function step() {
        if (busy) {
            return;
        }
        if (queue.length === 0) {
            doing = "";
            if (leaving) {
                Qt.quit();
            }
            return;
        }
        busy = true;
        doing = queue[0].label || doing;
        const quote = t => "'" + String(t).replace(/'/g, "'\\''") + "'";
        shell.connectSource([program].concat(queue[0].args).map(quote).join(" "));
    }
    function finished(data) {
        const job = queue.shift();
        busy = false;
        if (data["exit code"] === 0) {
            if (job.done) {
                job.done(String(data.stdout));
            }
        } else {
            const said = String(data.stderr).trim().replace(/^fresnel: /, "") || "That didn't work.";
            // Whoever asked may know better than to complain.
            if (!job.failed || !job.failed(said)) {
                problem = said;
            }
        }
        step();
    }
    function change(args, label) {
        problem = "";
        // A slider or a quick double click: only the newest wish counts.
        queue = queue.filter((j, i) => i === 0 && busy || j.args.join() !== "state" && !(j.args[0] === args[0] && j.args[1] === args[1]));
        run(args, null, label);
        run(["state"], out => now = JSON.parse(out));
    }
    // On means everything; off means only wallpapers.
    property bool asking: false
    function flip(on) {
        problem = "";
        if (on && now.rivals.length > 0) {
            asking = true;
        } else {
            change([on ? "on" : "off"], on ? "Switching glass on…" : "Bringing your old desktop back…");
        }
    }
    // Settings that move panels: read them again afterwards.
    function rearrange(args, label) {
        change(args, label);
        measure();
    }
    function measure() {
        queue = queue.filter((j, i) => i === 0 && busy || j.args.join() !== "panels");
        run(["panels"], out => panels = JSON.parse(out));
    }
    // Shown at once; Plasma follows a moment later.
    function tune(bar, to, args, again) {
        panels = { panels: panels.panels.map(p => p.id === bar.id ? Object.assign({}, p, to) : p), tray: panels.tray };
        const want = ["panels", String(bar.id)].concat(args);
        queue = queue.filter((j, i) => i === 0 && busy || j.args.slice(0, 3).join() !== want.slice(0, 3).join());
        problem = "";
        run(want, () => {
            if (queue.length === 0) run(["state"], out => now = JSON.parse(out));
        }, "", said => {
            // Built anew meanwhile? Then the one with this name is meant.
            if (again || !said.startsWith("there is no panel")) return false;
            run(["panels"], out => {
                panels = JSON.parse(out);
                const same = panels.panels.filter(p => p.name === bar.name);
                if (same.length === 1) tune(same[0], to, args, true);
            });
            return true;
        });
    }
    function resize(bar, by) {
        const size = Math.max(24, Math.min(120, bar.size + by));
        tune(bar, { size: size }, ["size", String(size)]);
    }
    function tuck(icon) {
        panels = { panels: panels.panels, tray: panels.tray.map(t => t.id === icon.id ? Object.assign({}, t, { shown: !t.shown }) : t) };
        problem = "";
        run(["tray", icon.id, icon.shown ? "tuck" : "show"]);
        run(["state"], out => now = JSON.parse(out));
    }
    function onOff(on) {
        return on ? "on" : "off";
    }
    function star(wall) {
        const keep = wall.path;
        run(["wall", "favourite", wall.path], () => {
            walls = walls.map(w => w.path === keep ? Object.assign({}, w, { favourite: !w.favourite }) : w);
            show(keep);
        });
    }
    function reload(scan) {
        if (scan) {
            run(["wall", "scan"], null, "Reading your wallpapers…");
        }
        run(["wall", "list", "--json"], out => {
            const all = JSON.parse(out);
            // Looking at the one on the desktop? Then stay with the desktop.
            const keep = scan || picked?.path === current ? all.current : (picked?.path ?? all.current);
            folder = all.folder;
            defaults = all.defaults;
            hasDefaults = all.has_defaults;
            current = all.current ?? "";
            walls = all.walls;
            show(keep);
        });
    }
    function show(path) {
        const i = shown.findIndex(w => w.path === path);
        shelf.jump(Math.max(0, i));
    }
    function hang(wall) {
        if (!wall || (wall.path === current && now.wallpaper === "")) {
            return;
        }
        problem = "";
        // Skip any older pick still waiting.
        queue = queue.filter((j, i) => i === 0 && busy || !(j.args[0] === "wall" && j.args[1] === "set"));
        run(["wall", "set", wall.path], () => {
            current = wall.path;
        }, "Hanging " + name(wall.path) + "…");
        run(["state"], out => now = JSON.parse(out));
    }

    // The tray can send an open window to another page; this waits for it.
    P5Support.DataSource {
        id: post
        readonly property string ask: "'" + win.program.replace(/'/g, "'\\''") + "' listen"
        engine: "executable"
        connectedSources: [ask]
        onNewData: (source, data) => {
            disconnectSource(source);
            const to = String(data.stdout).trim();
            if (data["exit code"] === 0) {
                if (["wallpapers", "look", "panels", "widgets", "scenes", "help"].includes(to)) {
                    win.page = to;
                }
                again.start();
            }
        }
    }
    Timer {
        id: again
        interval: 50
        onTriggered: post.connectSource(post.ask)
    }

    P5Support.DataSource {
        id: shell
        engine: "executable"
        onNewData: (source, data) => {
            disconnectSource(source);
            win.finished(data);
        }
    }

    // The same picture in focus: the rim bends this one.
    Image {
        id: crisp
        anchors.fill: parent
        visible: false
        layer.enabled: true
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        source: win.picked ? win.url(win.picked.thumb) : ""
    }
    // Frost: the chosen picture, far out of focus. Two layers, so it cross-fades.
    Item {
        id: frost
        anchors.fill: parent
        layer.enabled: !win.filled
        layer.effect: ShaderEffect {
            property var sharp: crisp
            property size size: Qt.size(width, height)
            property real radius: win.corner
            property real light: win.ground.hslLightness > 0.5 ? 1 : 0
            property real body: 0.05 + (1 - win.now.glass / 100) * 0.95
            property color tint: win.ground
            fragmentShader: Qt.resolvedUrl("glass.frag.qsb")
        }
        Rectangle {
            anchors.fill: parent
            color: win.ground
        }
        property bool flip: false
        readonly property string want: win.picked ? win.url(win.picked.thumb) : ""
        onWantChanged: linger.restart()
        Timer {
            id: linger
            interval: 90
            onTriggered: {
                (frost.flip ? one : two).source = frost.want;
                frost.flip = !frost.flip;
            }
        }
        component Haze: Item {
            id: haze
            property alias source: photo.source
            property bool front
            anchors.fill: parent
            opacity: front && photo.status === Image.Ready ? 1 : 0
            Behavior on opacity { NumberAnimation { duration: 320; easing.type: Easing.InOutQuad } }
            Image {
                id: photo
                anchors.fill: parent
                // Tiny on purpose: it is blurred away, and this keeps it cheap.
                sourceSize.width: 96
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
                visible: false
            }
            MultiEffect {
                anchors.fill: parent
                source: photo
                autoPaddingEnabled: false
                blurEnabled: true
                blur: 1
                blurMax: 64
                saturation: 0.15
            }
        }
        Haze { id: one; front: !frost.flip }
        Haze { id: two; front: frost.flip }
    }

    Rectangle {
        anchors.fill: parent
        radius: win.corner
        color: "transparent"
        border.width: win.filled ? 0 : 1
        border.color: "transparent"
    }
    Item {
        anchors.fill: parent
        DragHandler {
            target: null
            onActiveChanged: if (active) win.startSystemMove()
        }
        TapHandler {
            onDoubleTapped: win.filled ? win.showNormal() : win.showMaximized()
        }
    }

    component Glass: Rectangle {
        radius: 18
        color: win.alpha(win.ground, win.ground.hslLightness > 0.5 ? 0.34 : 0.30)
        border.width: 1
        border.color: win.alpha(win.ink, 0.14)
    }
    component Word: Text {
        color: win.ink
        font.pixelSize: 14
        elide: Text.ElideRight
        textFormat: Text.PlainText
        verticalAlignment: Text.AlignVCenter
    }
    component Chip: C.AbstractButton {
        id: chip
        property bool strong: false
        implicitHeight: 38
        implicitWidth: label.implicitWidth + 32
        opacity: enabled ? 1 : 0.45
        Accessible.name: text
        HoverHandler { cursorShape: Qt.PointingHandCursor }
        background: Rectangle {
            radius: height / 2
            color: chip.strong || chip.checked ? win.accent : win.alpha(win.ink, chip.down ? 0.2 : chip.hovered ? 0.15 : 0.08)
            border.width: chip.visualFocus ? 2 : 0
            border.color: win.ink
        }
        contentItem: Word {
            id: label
            text: chip.text
            horizontalAlignment: Text.AlignHCenter
            color: chip.strong || chip.checked ? win.accentInk : win.ink
            font.weight: chip.strong ? Font.DemiBold : Font.Normal
        }
    }
    component Toggle: C.AbstractButton {
        id: toggle
        // What Fresnel says it is, and what to run when flipped.
        property bool value: false
        signal flip(bool on)
        implicitWidth: 50
        implicitHeight: 28
        opacity: enabled ? 1 : 0.45
        Accessible.role: Accessible.CheckBox
        Accessible.checked: value
        onClicked: flip(!value)
        HoverHandler { cursorShape: Qt.PointingHandCursor }
        background: Rectangle {
            radius: height / 2
            color: toggle.value ? win.accent : win.alpha(win.ink, 0.18)
            border.width: toggle.visualFocus ? 2 : 0
            border.color: win.ink
            Behavior on color { ColorAnimation { duration: 150 } }
        }
        contentItem: Item {
            Rectangle {
                width: 20
                height: 20
                radius: 10
                y: 4
                x: toggle.value ? 26 : 4
                color: toggle.value ? win.accentInk : win.ink
                Behavior on x { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
            }
        }
    }
    component Tab: C.AbstractButton {
        id: tab
        implicitHeight: 38
        implicitWidth: title.implicitWidth + 30
        Accessible.role: Accessible.PageTab
        HoverHandler { cursorShape: Qt.PointingHandCursor }
        background: Item {
            Rectangle {
                anchors.fill: parent
                radius: height / 2
                color: win.alpha(win.ink, tab.checked ? 0 : tab.hovered ? 0.08 : 0)
                border.width: tab.visualFocus ? 2 : 0
                border.color: win.ink
            }
            Rectangle {
                anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom }
                width: tab.checked ? title.implicitWidth : 0
                height: 3
                radius: 1.5
                color: win.accent
                Behavior on width { NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
            }
        }
        contentItem: Word {
            id: title
            text: tab.text
            horizontalAlignment: Text.AlignHCenter
            font.pixelSize: 15
            font.weight: tab.checked ? Font.DemiBold : Font.Normal
            opacity: tab.checked ? 1 : 0.75
        }
    }
    component Gear: C.AbstractButton {
        id: gear
        implicitWidth: 34
        implicitHeight: 34
        checkable: true
        Accessible.name: "Options"
        HoverHandler { cursorShape: Qt.PointingHandCursor }
        background: Rectangle {
            radius: 17
            color: win.alpha(win.ink, gear.checked ? 0.18 : gear.hovered ? 0.1 : 0)
            border.width: gear.visualFocus ? 2 : 0
            border.color: win.ink
        }
        // Three sliders: options, drawn rather than borrowed.
        contentItem: Item {
            Repeater {
                model: [[11, 21], [17, 12], [23, 19]]
                Item {
                    required property var modelData
                    Rectangle { x: 9; y: modelData[0] - 0.75; width: 16; height: 1.5; radius: 0.75; color: win.alpha(win.ink, 0.65) }
                    Rectangle { x: modelData[1] - 2.5; y: modelData[0] - 2.5; width: 5; height: 5; radius: 2.5; color: win.ink }
                }
            }
        }
    }
    // One setting: words on the left, its control on the right, and
    // sometimes options that unfold underneath.
    component Line: Item {
        id: line
        property string text
        property string hint
        property bool first: false
        default property alias control: seat.data
        property alias more: drawer.data
        readonly property bool open: gear.checked && gear.visible
        Layout.fillWidth: true
        implicitHeight: top.height + (open ? drawer.implicitHeight + 18 : 0)
        clip: true
        Behavior on implicitHeight { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }
        Rectangle {
            visible: !line.first
            anchors { left: parent.left; right: parent.right; top: parent.top; leftMargin: 24; rightMargin: 24 }
            height: 1
            color: win.alpha(win.ink, 0.1)
        }
        RowLayout {
            id: top
            anchors { left: parent.left; right: parent.right; top: parent.top; leftMargin: 24; rightMargin: 24 }
            height: Math.max(66, words.implicitHeight + 24, seat.implicitHeight + 24)
            spacing: 20
            ColumnLayout {
                id: words
                Layout.fillWidth: true
                spacing: 3
                Word {
                    Layout.fillWidth: true
                    font.pixelSize: 15
                    text: line.text
                }
                Word {
                    Layout.fillWidth: true
                    visible: text !== ""
                    font.pixelSize: 13
                    opacity: 0.75
                    wrapMode: Text.Wrap
                    text: line.hint
                }
            }
            Gear {
                id: gear
                visible: drawer.children.length > 0
            }
            RowLayout {
                id: seat
                spacing: 8
            }
        }
        ColumnLayout {
            id: drawer
            anchors { left: parent.left; right: parent.right; top: top.bottom; leftMargin: 24; rightMargin: 24 }
            visible: line.open
            spacing: 10
        }
    }
    // Inside unfolded options: a word and some chips.
    // A command, with a button that copies it.
    component Typed: Rectangle {
        id: typed
        property string text
        Layout.fillWidth: true
        implicitHeight: 48
        radius: 12
        color: win.alpha(win.accent, 0.16)
        border.width: 1
        border.color: win.alpha(win.accent, 0.55)
        TextEdit {
            id: clip
            visible: false
            text: typed.text
        }
        RowLayout {
            anchors { fill: parent; leftMargin: 16; rightMargin: 6 }
            Word {
                Layout.fillWidth: true
                font.family: "monospace"
                font.pixelSize: 16
                font.weight: Font.DemiBold
                text: typed.text
            }
            Chip {
                property bool done: false
                implicitHeight: 36
                text: done ? "Copied ✓" : "Copy"
                onClicked: {
                    clip.selectAll();
                    clip.copy();
                    done = true;
                }
            }
        }
    }
    component Option: RowLayout {
        id: option
        property string text
        default property alias picks: chips.data
        Layout.fillWidth: true
        spacing: 12
        Word {
            Layout.preferredWidth: 110
            font.pixelSize: 13
            opacity: 0.8
            text: option.text
        }
        Flow {
            id: chips
            Layout.fillWidth: true
            spacing: 8
        }
    }
    component Page: Item {
        id: sheet
        property string name
        default property alias lines: list.data
        visible: win.page === name
        Layout.fillWidth: true
        Layout.fillHeight: true
        Flickable {
            id: roll
            anchors.fill: parent
            contentHeight: body.implicitHeight + 24
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            C.ScrollBar.vertical: C.ScrollBar {
                policy: roll.contentHeight > roll.height ? C.ScrollBar.AlwaysOn : C.ScrollBar.AlwaysOff
                contentItem: Rectangle {
                    implicitWidth: 5
                    radius: 2.5
                    color: win.alpha(win.ink, 0.3)
                }
            }
            ColumnLayout {
                id: body
                x: (roll.width - width) / 2
                y: 12
                width: Math.min(roll.width - 24, 760)
                spacing: 16
                Glass {
                    Layout.fillWidth: true
                    implicitHeight: list.implicitHeight + 12
                    ColumnLayout {
                        id: list
                        anchors { left: parent.left; right: parent.right; top: parent.top; topMargin: 6 }
                        spacing: 0
                        enabled: win.now.on
                        opacity: win.now.on ? 1 : 0.5
                    }
                }
                Word {
                    Layout.leftMargin: 24
                    visible: !win.now.on
                    opacity: 0.8
                    text: "Switch glass on, top right, to change these."
                }
            }
        }
    }
    // One panel in it; an outline means it hides.
    component Bar: Rectangle {
        property bool hidden: false
        property color tone
        radius: 2.5
        color: hidden ? "transparent" : tone
        border.width: hidden ? 1 : 0
        border.color: tone
        opacity: hidden ? 0.7 : 1
    }
    // A little desktop that shows where a layout puts things.
    component Mini: Rectangle {
        id: mini
        property string layout
        property bool lit: false
        radius: 10
        color: win.alpha(win.ink, 0.1)
        readonly property color tone: lit ? win.accent : win.alpha(win.ink, 0.75)
        Item {
            anchors.fill: parent
            anchors.margins: 6
            visible: mini.layout === "islands" || mini.layout === "focus"
            Bar { tone: mini.tone; hidden: mini.layout === "focus"; anchors.horizontalCenter: parent.horizontalCenter; width: parent.width * 0.34; height: 6 }
            Bar { tone: mini.tone; hidden: true; anchors.right: parent.right; width: parent.width * 0.2; height: 6 }
            Bar { tone: mini.tone; hidden: true; anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom } width: parent.width * 0.46; height: 9 }
        }
        Item {
            anchors.fill: parent
            anchors.margins: 6
            visible: mini.layout === "classic"
            Bar { tone: mini.tone; anchors { left: parent.left; right: parent.right; bottom: parent.bottom } height: 9 }
        }
        Item {
            anchors.fill: parent
            anchors.margins: 6
            visible: mini.layout === "side"
            Bar { tone: mini.tone; width: parent.width; height: 6 }
            Bar { tone: mini.tone; y: 6 + (parent.height - 6 - height) / 2; width: 9; height: parent.height * 0.6 }
        }
    }

    ColumnLayout {
        visible: !win.greeting
        anchors.fill: parent
        anchors.margins: 22
        anchors.bottomMargin: 40
        spacing: 16

        RowLayout {
            Layout.fillWidth: true
            spacing: 4

            Repeater {
                model: [["wallpapers", "Wallpapers"], ["look", "Look"], ["panels", "Panels"], ["widgets", "Widgets"], ["scenes", "Scenes"], ["help", "Help"]]
                Tab {
                    required property var modelData
                    text: modelData[1]
                    checked: win.page === modelData[0]
                    onClicked: win.page = modelData[0]
                }
            }
            Word {
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignRight
                opacity: 0.75
                text: win.doing || (win.now.on ? "Glass is on" : "Wallpapers only")
            }
            Toggle {
                Layout.leftMargin: 8
                Layout.rightMargin: 4
                value: win.now.on
                enabled: !win.busy
                Accessible.name: "Fresnel on or off"
                onFlip: on => win.flip(on)
            }
        }

        RowLayout {
            Layout.fillWidth: true
            visible: win.page === "wallpapers"
            spacing: 10

            C.TextField {
                id: search
                Layout.preferredWidth: win.width < 1080 ? 150 : 220
                implicitHeight: 38
                leftPadding: 18
                rightPadding: 18
                color: win.ink
                font.pixelSize: 14
                placeholderText: "Search wallpapers"
                placeholderTextColor: win.alpha(win.ink, 0.6)
                selectionColor: win.accent
                selectedTextColor: win.accentInk
                Accessible.name: "Search wallpapers"
                background: Rectangle {
                    radius: height / 2
                    color: win.alpha(win.ink, search.activeFocus ? 0.14 : 0.08)
                    border.width: search.activeFocus ? 1.5 : 0
                    border.color: win.accent
                }
                onTextChanged: shelf.jump(0)
                Keys.onReturnPressed: win.hang(win.picked)
                Keys.onDownPressed: shelf.forceActiveFocus()
            }
            Chip {
                text: "Folder…"
                onClicked: folders.open()
            }
            Chip {
                text: win.starred ? "★ Favourites" : "☆ Favourites"
                checked: win.starred
                onClicked: {
                    const keep = win.picked?.path;
                    win.starred = !win.starred;
                    win.show(keep);
                    shelf.forceActiveFocus();
                }
            }
            Chip {
                visible: win.width >= 1080 || win.families.length === 0
                text: "Surprise me"
                enabled: win.shown.length > 1
                onClicked: {
                    let i;
                    do {
                        i = Math.floor(Math.random() * win.shown.length);
                    } while (win.shown[i].path === win.current);
                    shelf.jump(i);
                    win.hang(win.shown[i]);
                }
            }
            RowLayout {
                Layout.leftMargin: 8
                spacing: 2
                Repeater {
                    model: win.families.filter(f => win.walls.some(w => win.kin(w) === f[0]))
                    C.AbstractButton {
                        id: dot
                        required property var modelData
                        readonly property bool here: win.family === modelData[0]
                        implicitWidth: 30
                        implicitHeight: 38
                        opacity: win.family === "" || here ? 1 : 0.45
                        Accessible.name: "Only " + modelData[0]
                        HoverHandler { cursorShape: Qt.PointingHandCursor }
                        background: Item {
                            Rectangle {
                                anchors.centerIn: parent
                                width: 26
                                height: 26
                                radius: 13
                                color: "transparent"
                                border.width: dot.here || dot.visualFocus ? 2 : 0
                                border.color: win.ink
                            }
                            Rectangle {
                                anchors.centerIn: parent
                                width: 18
                                height: 18
                                radius: 9
                                color: dot.modelData[1]
                                border.width: 1
                                border.color: Qt.rgba(1, 1, 1, 0.45)
                            }
                        }
                        onClicked: {
                            const keep = win.picked?.path;
                            win.family = here ? "" : modelData[0];
                            win.show(keep);
                            shelf.forceActiveFocus();
                        }
                    }
                }
            }
            Item { Layout.fillWidth: true }
            Word {
                visible: win.hasDefaults
                opacity: 0.75
                text: win.width < 1080 ? "Defaults" : "Default wallpapers"
            }
            Toggle {
                visible: win.hasDefaults
                Layout.leftMargin: 8
                Layout.rightMargin: 4
                value: win.defaults
                enabled: !win.busy
                Accessible.name: "Default wallpapers"
                onFlip: on => {
                    win.problem = "";
                    search.clear();
                    win.run(["wall", "defaults", on ? "on" : "off"], null, on ? "Bringing them back…" : "Putting them away…");
                    win.reload(false);
                }
            }
        }

        PathView {
            id: shelf

            readonly property int seats: Math.max(1, Math.min(7, count))
            readonly property real cardHeight: Math.min(height * 0.8, width * 0.33)
            readonly property real cardWidth: cardHeight * 1.6
            readonly property real gap: cardWidth * 0.5

            Layout.fillWidth: true
            Layout.fillHeight: true
            visible: win.page === "wallpapers"
            model: win.shown
            pathItemCount: seats
            cacheItemCount: 4
            preferredHighlightBegin: 0.5
            preferredHighlightEnd: 0.5
            highlightRangeMode: PathView.StrictlyEnforceRange
            highlightMoveDuration: 240
            snapMode: PathView.SnapToItem
            flickDeceleration: 900
            focus: true
            activeFocusOnTab: true
            Accessible.role: Accessible.List
            Accessible.name: "Wallpapers"

            function jump(i) {
                const pace = highlightMoveDuration;
                highlightMoveDuration = 0;
                currentIndex = i;
                highlightMoveDuration = pace;
            }

            path: Path {
                startX: shelf.width / 2 - shelf.gap * shelf.seats / 2
                startY: shelf.height / 2
                PathLine {
                    x: shelf.width / 2 + shelf.gap * shelf.seats / 2
                    y: shelf.height / 2
                }
            }

            Keys.onLeftPressed: decrementCurrentIndex()
            Keys.onRightPressed: incrementCurrentIndex()
            Keys.onReturnPressed: win.hang(win.picked)
            Keys.onEnterPressed: win.hang(win.picked)
            Keys.onSpacePressed: win.hang(win.picked)
            Keys.onPressed: event => {
                if (event.text.length === 1 && event.text > " " && !(event.modifiers & (Qt.ControlModifier | Qt.MetaModifier | Qt.AltModifier))) {
                    search.forceActiveFocus();
                    search.insert(search.length, event.text);
                    event.accepted = true;
                }
            }
            WheelHandler {
                property real turned: 0
                acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                onWheel: event => {
                    turned += event.angleDelta.y || event.angleDelta.x;
                    while (Math.abs(turned) >= 120) {
                        if (turned < 0) shelf.incrementCurrentIndex();
                        else shelf.decrementCurrentIndex();
                        turned -= 120 * Math.sign(turned);
                    }
                }
            }

            delegate: Item {
                id: card
                required property int index
                required property var modelData
                // Seats away from the middle; negative is left.
                readonly property real off: (x + width / 2 - shelf.width / 2) / Math.max(1, shelf.gap)
                readonly property real far: Math.min(1, Math.abs(off))
                readonly property bool here: PathView.isCurrentItem
                readonly property bool hung: modelData.path === win.current

                width: shelf.cardWidth
                height: shelf.cardHeight
                z: 100 - Math.abs(off) * 10
                scale: 1 - 0.2 * far - 0.055 * Math.max(0, Math.abs(off) - 1)
                opacity: Math.max(0, Math.min(1, (shelf.seats / 2 - Math.abs(off)) * 1.4))
                transform: Rotation {
                    origin.x: card.width / 2
                    origin.y: card.height / 2
                    axis { x: 0; y: 1; z: 0 }
                    angle: -Math.max(-1.25, Math.min(1.25, card.off)) * 34
                }
                Accessible.role: Accessible.ListItem
                Accessible.name: win.name(modelData.path)

                RectangularShadow {
                    anchors.fill: parent
                    radius: 20
                    blur: 40
                    offset.y: 12
                    color: Qt.rgba(0, 0, 0, 0.4)
                }
                Rectangle {
                    anchors.fill: parent
                    radius: 20
                    color: card.modelData.window
                    visible: photo.status !== Image.Ready
                }
                Image {
                    id: photo
                    anchors.fill: parent
                    source: win.url(card.modelData.thumb)
                    fillMode: Image.PreserveAspectCrop
                    asynchronous: true
                    visible: false
                    layer.enabled: true
                }
                // A clear rim around the shape keeps tilted edges smooth.
                Item {
                    id: shape
                    anchors.fill: parent
                    visible: false
                    layer.enabled: true
                    layer.smooth: true
                    Rectangle {
                        anchors.fill: parent
                        anchors.margins: 1.5
                        radius: 19
                    }
                }
                MultiEffect {
                    anchors.fill: parent
                    source: photo
                    maskEnabled: true
                    maskSource: shape
                    maskThresholdMin: 0.5
                    maskSpreadAtMin: 1
                }
                Rectangle {
                    anchors.fill: parent
                    anchors.margins: 1
                    radius: 19
                    antialiasing: true
                    color: Qt.rgba(0, 0, 0, 0.38 * card.far)
                }
                Rectangle {
                    anchors.fill: parent
                    radius: 20
                    color: "transparent"
                    antialiasing: true
                    border.width: card.here && shelf.activeFocus ? 2.5 : 1
                    border.color: card.here && shelf.activeFocus ? win.accent : Qt.rgba(1, 1, 1, 0.22)
                }
                Rectangle {
                    visible: card.hung
                    anchors { right: parent.right; top: parent.top; margins: 14 }
                    width: tag.implicitWidth + 22
                    height: 28
                    radius: 14
                    color: win.accent
                    Word {
                        id: tag
                        anchors.centerIn: parent
                        text: "On your desktop"
                        color: win.accentInk
                        font.pixelSize: 12
                        font.weight: Font.DemiBold
                    }
                }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        shelf.forceActiveFocus();
                        if (card.here) win.hang(card.modelData);
                        else shelf.currentIndex = card.index;
                    }
                }
                C.AbstractButton {
                    id: starry
                    visible: card.here || card.modelData.favourite
                    enabled: card.here
                    x: 12
                    y: 12
                    width: 36
                    height: 36
                    Accessible.name: "Favourite"
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                    background: Rectangle {
                        radius: 18
                        color: Qt.rgba(0, 0, 0, starry.hovered ? 0.55 : 0.4)
                    }
                    contentItem: Text {
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                        font.pixelSize: 19
                        color: card.modelData.favourite ? "#ffd98a" : "white"
                        text: card.modelData.favourite ? "★" : "☆"
                    }
                    onClicked: win.star(card.modelData)
                }
            }

            ColumnLayout {
                anchors.centerIn: parent
                visible: shelf.count === 0 && !win.busy
                spacing: 14
                Word {
                    Layout.alignment: Qt.AlignHCenter
                    font.pixelSize: 18
                    text: win.starred && search.text === "" ? "No favourites yet. Click the star on a wallpaper" : search.text !== "" ? "No wallpaper called “" + search.text + "”" : win.family !== "" ? "No " + win.family + " wallpapers here" : "No pictures here yet"
                }
                Chip {
                    Layout.alignment: Qt.AlignHCenter
                    visible: search.text === "" && !win.starred && win.family === ""
                    strong: true
                    text: "Choose a folder"
                    onClicked: folders.open()
                }
            }
        }

        RowLayout {
            Layout.alignment: Qt.AlignHCenter
            Layout.fillWidth: false
            spacing: 14
            visible: win.page === "wallpapers" && win.picked !== null && shelf.count > 0
            Word {
                Layout.maximumWidth: 460
                font.pixelSize: 17
                font.weight: Font.DemiBold
                text: win.picked ? win.name(win.picked.path) : ""
            }
            Word {
                opacity: 0.7
                text: win.picked ? win.picked.width + " × " + win.picked.height + "   ·   " + (shelf.currentIndex + 1) + " of " + shelf.count : ""
            }
            Chip {
                strong: enabled
                enabled: win.picked !== null && (win.picked.path !== win.current || win.now.wallpaper !== "")
                text: enabled ? "Use this" : "In use"
                onClicked: win.hang(win.picked)
            }
        }

        Word {
            Layout.alignment: Qt.AlignHCenter
            visible: win.page === "wallpapers" && !win.now.on && win.now.rivals.length > 0
            opacity: 0.8
            text: "The other shell may draw its own wallpaper over the one you pick here."
        }

        Page {
            name: "look"
            Line {
                first: true
                text: "Glass"
                hint: "How much shines through"
                C.Slider {
                        id: glass
                        Layout.preferredWidth: 240
                        from: 0
                        to: 100
                        stepSize: 5
                        Accessible.name: "Glass amount"
                        Binding on value {
                            when: !glass.pressed && !settle.running && !win.busy
                            value: win.now.glass
                        }
                        onMoved: settle.restart()
                        onPressedChanged: if (!pressed) settle.restart()
                        Timer {
                            id: settle
                            interval: 350
                            onTriggered: {
                                const v = Math.round(glass.value);
                                if (!glass.pressed && v !== win.now.glass) {
                                    win.change(["set", "glass", String(v)], "Changing the glass…");
                                }
                            }
                        }
                        background: Rectangle {
                            x: glass.leftPadding
                            y: glass.topPadding + glass.availableHeight / 2 - 3
                            width: glass.availableWidth
                            height: 6
                            radius: 3
                            color: win.alpha(win.ink, 0.18)
                            Rectangle {
                                width: glass.visualPosition * parent.width
                                height: 6
                                radius: 3
                                color: win.accent
                            }
                        }
                        handle: Rectangle {
                            x: glass.leftPadding + glass.visualPosition * (glass.availableWidth - width)
                            y: glass.topPadding + glass.availableHeight / 2 - height / 2
                            width: 20
                            height: 20
                            radius: 10
                            color: win.ink
                            border.width: glass.visualFocus ? 3 : 0
                            border.color: win.accent
                        }
                    }
                Word {
                    Layout.preferredWidth: 40
                    horizontalAlignment: Text.AlignRight
                    text: Math.round(glass.value) + "%"
                }
            }
            Line {
                text: "Glow"
                hint: "A soft light in the panels that follows the cursor"
                Toggle {
                    value: win.now.glow
                    enabled: win.now.panels
                    Accessible.name: "Glow"
                    onFlip: on => win.change(["set", "glow", win.onOff(on)], "Changing the light…")
                }
            }
            Line {
                text: "Shade"
                Repeater {
                    model: ["dark", "light"]
                    Chip {
                        required property string modelData
                        text: modelData === "dark" ? "Dark" : "Light"
                        checked: win.now.mode === modelData
                        onClicked: {
                            if (win.now.mode !== modelData) {
                                win.change(["set", "mode", modelData], "Changing the look…");
                                win.reload(false);
                            }
                        }
                    }
                }
            }
            Line {
                text: "Follow the sun"
                hint: "Light by day, dark by night, in " + win.now.place
                Toggle {
                    value: win.now.daylight
                    enabled: !win.busy
                    Accessible.name: "Follow the sun"
                    onFlip: on => {
                        win.change(["set", "daylight", win.onOff(on)], "Looking at the sun…");
                        win.reload(false);
                    }
                }
                more: [
                    Repeater {
                        model: [["day", "Day picture"], ["night", "Night picture"]]
                        Option {
                            id: half
                            required property var modelData
                            readonly property string wall: win.now[modelData[0] + "_wall"] ?? ""
                            text: modelData[1]
                            Chip {
                                text: half.wall === "" ? "Keep what is there" : win.name(half.wall)
                                checked: true
                                enabled: false
                                opacity: 1
                            }
                            Chip {
                                visible: win.current !== "" && half.wall !== win.current
                                text: "Use the one on my desktop"
                                onClicked: win.change(["set", half.modelData[0] + "-wallpaper", win.current], "Remembering it…")
                            }
                            Chip {
                                visible: half.wall !== ""
                                text: "Clear"
                                onClicked: win.change(["set", half.modelData[0] + "-wallpaper", "none"])
                            }
                        }
                    }
                ]
            }
            Line {
                text: "Colours"
                hint: win.now.wallpaper === "" ? "From your wallpaper" : "From " + win.name(win.now.wallpaper)
                Chip {
                    text: "↻  Refresh"
                    onClicked: win.change(["refresh"], "Mixing the colours…")
                }
                Rectangle {
                    implicitWidth: 1
                    implicitHeight: 20
                    color: win.alpha(win.ink, 0.2)
                }
                Chip {
                    text: "Wallpaper"
                    checked: win.now.wallpaper === ""
                    onClicked: if (win.now.wallpaper !== "") win.change(["set", "wallpaper", "auto"], "Mixing the colours…")
                }
                Chip {
                    text: "Picture…"
                    checked: win.now.wallpaper !== ""
                    onClicked: pictures.open()
                }
            }
            Line {
                text: "Frost inside apps"
                hint: "Dolphin, Kate and other KDE apps"
                Toggle {
                    value: win.now.apps
                    Accessible.name: "Frost inside apps"
                    onFlip: on => win.change(["set", "apps", on ? "on" : "off"], "Changing the frost…")
                }
            }
            Line {
                readonly property var all: win.now.rivals.concat(win.now.rested.filter(n => !win.now.rivals.includes(n)))
                readonly property bool resting: win.now.rivals.length === 0
                visible: win.now.on && all.length > 0
                text: "Let the other shell rest"
                hint: !resting ? "Two shells paint over each other"
                    : win.now.may_wake ? "Resting. Switch this off to use it next to Fresnel"
                    : "Resting. Comes back when you switch Fresnel off"
                Toggle {
                    visible: win.now.rivals.length > 0 || win.now.may_wake
                    value: win.now.rivals.length === 0
                    enabled: !win.busy
                    Accessible.name: "Let other shells rest"
                    onFlip: on => win.change([on ? "rest" : "wake"], on ? "Putting it to rest…" : "Waking it…")
                }
            }
        }

        Page {
            name: "panels"
            Line {
                first: true
                text: "Fresnel's panels"
                hint: "Off brings your own taskbar back; the glass stays"
                Toggle {
                    value: win.now.panels
                    enabled: !win.busy
                    Accessible.name: "Fresnel's panels"
                    onFlip: on => win.rearrange(["set", "panels", win.onOff(on)], "Rearranging the panels…")
                }
            }
            RowLayout {
                visible: win.now.panels
                Layout.fillWidth: true
                Layout.margins: 24
                Layout.topMargin: 6
                spacing: 14
                uniformCellSizes: true
                Repeater {
                    model: [["islands", "Islands"], ["classic", "Classic"], ["side", "Side dock"], ["focus", "Focus"]]
                    C.AbstractButton {
                        id: plan
                        required property var modelData
                        readonly property bool here: win.now.layout === modelData[0]
                        Layout.fillWidth: true
                        implicitHeight: 128
                        enabled: !win.busy || here
                        Accessible.name: modelData[1]
                        HoverHandler { cursorShape: Qt.PointingHandCursor }
                        onClicked: if (!here) win.rearrange(["set", "layout", modelData[0]], "Moving the panels…")
                        background: Rectangle {
                            radius: 14
                            color: win.alpha(win.ink, plan.here ? 0.12 : plan.hovered ? 0.08 : 0)
                            border.width: plan.here || plan.visualFocus ? 1.5 : 0
                            border.color: plan.here ? win.accent : win.ink
                        }
                        contentItem: ColumnLayout {
                            spacing: 8
                            Mini {
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                Layout.margins: 10
                                Layout.bottomMargin: 0
                                layout: plan.modelData[0]
                                lit: plan.here
                            }
                            Word {
                                Layout.alignment: Qt.AlignHCenter
                                Layout.bottomMargin: 8
                                font.pixelSize: 13
                                text: plan.modelData[1]
                            }
                        }
                    }
                }
            }
            Repeater {
                model: win.now.panels ? win.panels.panels : []
                Line {
                    id: bar
                    required property var modelData
                    text: modelData.name
                    Chip {
                        implicitWidth: 34
                        implicitHeight: 34
                        text: "−"
                        enabled: bar.modelData.size > 24
                        Accessible.name: "Thinner"
                        onClicked: win.resize(bar.modelData, -4)
                    }
                    Word {
                        Layout.preferredWidth: 26
                        horizontalAlignment: Text.AlignHCenter
                        text: bar.modelData.size
                    }
                    Chip {
                        implicitWidth: 34
                        implicitHeight: 34
                        text: "+"
                        enabled: bar.modelData.size < 120
                        Accessible.name: "Thicker"
                        onClicked: win.resize(bar.modelData, 4)
                    }
                    Item { implicitWidth: 8 }
                    Repeater {
                        model: [["never", "none", "Stays"], ["always", "autohide", "Hides"], ["dodge", "dodgewindows", "Makes way"]]
                        Chip {
                            required property var modelData
                            implicitHeight: 34
                            text: modelData[2]
                            checked: bar.modelData.hide === modelData[1]
                            onClicked: if (!checked) win.tune(bar.modelData, { hide: modelData[1] }, ["hide", modelData[0]])
                        }
                    }
                }
            }
            Line {
                visible: win.now.panels && win.panels.tray.length > 0
                text: "Tray icons"
                hint: win.panels.tray.filter(t => !t.shown).length ? win.panels.tray.filter(t => !t.shown).length + " out of sight" : "All in sight when they have something to say"
                more: [
                    Flow {
                        Layout.fillWidth: true
                        spacing: 8
                        Repeater {
                            model: win.panels.tray
                            Chip {
                                required property var modelData
                                implicitHeight: 32
                                text: modelData.name
                                checked: modelData.shown
                                onClicked: win.tuck(modelData)
                            }
                        }
                    }
                ]
            }
            Line {
                visible: win.now.panels
                text: "Make it yours"
                hint: "Move panels, or add your own. Every layout remembers them"
                Chip {
                    text: "Edit panels"
                    onClicked: {
                        win.run(["edit"]);
                        win.showMinimized();
                    }
                }
            }
            Line {
                text: "Tile windows"
                hint: "Meta+Shift+T does the same"
                Toggle {
                    value: win.now.tiling
                    Accessible.name: "Tile windows"
                    onFlip: on => win.change(["set", "tiling", win.onOff(on)], "Changing the tiling…")
                }
            }
        }

        Page {
            name: "widgets"
            Line {
                first: true
                text: "Vitals"
                hint: "Push the cursor against the middle of the " + win.now.vitals_side + " edge"
                Toggle {
                    value: win.now.vitals
                    Accessible.name: "Vitals"
                    onFlip: on => win.change(["set", "vitals", win.onOff(on)], on ? "Adding the vitals…" : "Putting the vitals away…")
                }
                more: [
                    Option {
                        text: "Edge"
                        Repeater {
                            model: [["left", "Left"], ["right", "Right"]]
                            Chip {
                                required property var modelData
                                implicitHeight: 32
                                text: modelData[1]
                                checked: win.now.vitals_side === modelData[0]
                                onClicked: win.change(["set", "vitals-side", modelData[0]])
                            }
                        }
                    },
                    Option {
                        text: "Show"
                        Repeater {
                            model: [["graphics", "Graphics"], ["memory", "Memory"], ["fan", "Fan"], ["battery", "Battery"]]
                            Chip {
                                required property var modelData
                                readonly property var hidden: win.now.vitals_hide
                                implicitHeight: 32
                                text: modelData[1]
                                checked: !hidden.includes(modelData[0])
                                onClicked: {
                                    const rest = hidden.filter(h => h !== modelData[0]);
                                    win.change(["set", "vitals-hide", (checked ? rest.concat(modelData[0]) : rest).join(",") || "none"]);
                                }
                            }
                        }
                    }
                ]
            }
            Line {
                text: "Weather"
                hint: "Now and the next four days, from Open-Meteo.com"
                Toggle {
                    value: win.now.weather
                    Accessible.name: "Weather"
                    onFlip: on => win.change(["set", "weather", win.onOff(on)], on ? "Looking outside…" : "Putting the weather away…")
                }
                more: [
                    Option {
                        text: "Degrees"
                        Repeater {
                            model: [["c", "Celsius"], ["f", "Fahrenheit"]]
                            Chip {
                                required property var modelData
                                implicitHeight: 32
                                text: modelData[1]
                                checked: win.now.unit === modelData[0]
                                onClicked: win.change(["set", "unit", modelData[0]])
                            }
                        }
                    }
                ]
            }
            Line {
                text: "Sky"
                hint: "Sunrise, sunset and the moon"
                Toggle {
                    value: win.now.sky
                    Accessible.name: "Sky"
                    onFlip: on => win.change(["set", "sky", win.onOff(on)], on ? "Looking up…" : "Putting the sky away…")
                }
                more: [
                    Option {
                        text: "Motion"
                        Repeater {
                            model: [["on", "Alive", false], ["off", "Still", true]]
                            Chip {
                                required property var modelData
                                implicitHeight: 32
                                text: modelData[1]
                                checked: (win.now.sky_still ?? false) === modelData[2]
                                onClicked: win.change(["set", "sky-motion", modelData[0]])
                            }
                        }
                    },
                    Option {
                        text: "By the moon"
                        Chip {
                            implicitHeight: 32
                            text: win.now.sky_picture ? win.name(win.now.sky_picture) : "Your GIF or picture…"
                            checked: !!win.now.sky_picture
                            onClicked: friends.open()
                        }
                        Chip {
                            implicitHeight: 32
                            visible: !!win.now.sky_picture
                            text: "Remove"
                            onClicked: win.change(["set", "sky-picture", "none"])
                        }
                    }
                ]
            }
            Line {
                text: "Sticky note"
                hint: "What you write is kept"
                Toggle {
                    value: win.now.note
                    Accessible.name: "Sticky note"
                    onFlip: on => win.change(["set", "note", win.onOff(on)], on ? "Sticking the note…" : "Putting the note away…")
                }
                more: [
                    Option {
                        text: "Writing"
                        Repeater {
                            model: [["small", "Small", 13], ["medium", "Medium", 15], ["large", "Large", 19]]
                            Chip {
                                required property var modelData
                                implicitHeight: 32
                                text: modelData[1]
                                checked: win.now.note_size === modelData[2]
                                onClicked: win.change(["set", "note-size", modelData[0]])
                            }
                        }
                    }
                ]
            }
            Line {
                text: "Where you are"
                hint: win.now.place + (win.now.guessed ? ", going by your time zone" : "")
                Chip {
                    visible: !win.now.guessed
                    text: "Forget"
                    onClicked: win.change(["place", "auto"], "Forgetting…")
                }
                more: [
                    C.TextField {
                        id: town
                        Layout.fillWidth: true
                        implicitHeight: 38
                        leftPadding: 18
                        color: win.ink
                        font.pixelSize: 14
                        placeholderText: "Type your town and press Enter"
                        placeholderTextColor: win.alpha(win.ink, 0.6)
                        selectionColor: win.accent
                        selectedTextColor: win.accentInk
                        Accessible.name: "Your town"
                        background: Rectangle {
                            radius: height / 2
                            color: win.alpha(win.ink, town.activeFocus ? 0.14 : 0.08)
                            border.width: town.activeFocus ? 1.5 : 0
                            border.color: win.accent
                        }
                        onAccepted: {
                            const want = text.trim();
                            if (want !== "") {
                                win.problem = "";
                                win.run(["place", "find", want], out => {
                                    win.found = JSON.parse(out);
                                    if (win.found.length === 0) win.problem = "No town called “" + want + "”.";
                                }, "Looking for " + want + "…");
                            }
                        }
                    },
                    Flow {
                        Layout.fillWidth: true
                        spacing: 8
                        Repeater {
                            model: win.found
                            Chip {
                                required property var modelData
                                implicitHeight: 32
                                text: modelData.name + (modelData.detail ? ", " + modelData.detail : "")
                                onClicked: {
                                    win.change(["place", modelData.name, String(modelData.lat), String(modelData.lon)], "Moving there…");
                                    win.found = [];
                                    town.clear();
                                }
                            }
                        }
                    }
                ]
            }
        }

        Page {
            name: "scenes"
            Repeater {
                model: [
                    ["work", "Work", "One bar at the bottom, windows side by side, a note at hand"],
                    ["gaming", "Gaming", "Everything hides, and nothing is left running on the desktop"],
                    ["night", "Night", "Dark, clearer glass, the sky, and a calm picture"]
                ]
                Line {
                    id: scene
                    required property int index
                    required property var modelData
                    readonly property var about: win.now.scenes[modelData[0]] ?? ({ own: false, layout: "islands" })
                    readonly property bool here: win.now.scene === modelData[0]
                    first: index === 0
                    text: modelData[1]
                    hint: about.own ? "Your own version" : modelData[2]
                    Mini {
                        implicitWidth: 104
                        implicitHeight: 62
                        layout: scene.about.layout
                        lit: scene.here
                    }
                    Chip {
                        text: scene.here ? "On" : "Switch"
                        checked: scene.here
                        enabled: !win.busy || scene.here
                        onClicked: {
                            if (!scene.here) {
                                win.rearrange(["scene", scene.modelData[0]], "Setting the scene…");
                                win.reload(false);
                            }
                        }
                    }
                    more: [
                        Option {
                            text: "This scene"
                            Chip {
                                implicitHeight: 32
                                text: "Make it what I have now"
                                onClicked: win.change(["scene", scene.modelData[0], "save"], "Remembering…")
                            }
                            Chip {
                                implicitHeight: 32
                                visible: scene.about.own
                                text: "Back to Fresnel's"
                                onClicked: win.change(["scene", scene.modelData[0], "reset"])
                            }
                        }
                    ]
                }
            }
            Line {
                text: "Yours"
                hint: win.now.scene ? "Back to how it was before the scene" : "What you have now"
                Chip {
                    text: win.now.scene ? "Go back" : "On"
                    checked: !win.now.scene
                    enabled: !win.busy || !win.now.scene
                    onClicked: {
                        if (win.now.scene) {
                            win.rearrange(["scene", "yours"], "Going back…");
                            win.reload(false);
                        }
                    }
                }
            }
        }

        Page {
            name: "help"
            Line {
                first: true
                text: "Welcome"
                hint: "Choose a look from the start, or see again how things work"
                Chip {
                    text: "Show it"
                    enabled: !win.busy
                    onClicked: win.greet()
                }
            }
            Line {
                text: "Something's wrong?"
                hint: win.told === null ? "Checks everything and writes one file. It changes nothing and sends nothing" : win.told.bad.length === 0 ? "All " + win.told.count + " checks are fine. Details are in fresnel-report.txt in your home folder" : win.told.bad.length + " of " + win.told.count + " checks failed. Details are in fresnel-report.txt in your home folder"
                Chip {
                    visible: win.told !== null
                    text: "Open the file"
                    onClicked: Qt.openUrlExternally(win.url(win.told.file))
                }
                Chip {
                    text: win.told === null ? "Check" : "Again"
                    enabled: !win.busy
                    onClicked: {
                        win.problem = "";
                        win.run(["report", "--json"], out => win.told = JSON.parse(out), "Looking at everything…");
                    }
                }
            }
            Repeater {
                model: win.told?.bad ?? []
                Line {
                    required property var modelData
                    text: "✗  " + modelData.what
                    hint: modelData.cure
                }
            }
            Line {
                text: "Way out"
                hint: "If the window won't open, this brings your old desktop back. Works in any terminal"
                Typed {
                    Layout.preferredWidth: 330
                    Layout.fillWidth: false
                    text: win.wayOut
                }
            }
            Line {
                id: keyboard
                readonly property int missing: win.keys.filter(k => k.missing).length
                text: "Keys"
                hint: missing > 0 ? missing + " have no key. Another shell may have taken them" : "KDE's own shortcuts. Change them in System Settings > Keyboard > Shortcuts"
                Chip {
                    visible: keyboard.missing > 0
                    strong: true
                    text: "Give KDE its keys back"
                    enabled: !win.busy
                    onClicked: {
                        win.problem = "";
                        win.run(["keys", "restore"], null, "Giving the keys back…");
                        win.run(["keys", "--json"], out => win.keys = JSON.parse(out));
                    }
                }
            }
            GridLayout {
                Layout.fillWidth: true
                Layout.leftMargin: 24
                Layout.rightMargin: 24
                Layout.bottomMargin: 20
                columns: win.width < 1000 ? 1 : 2
                columnSpacing: 36
                rowSpacing: 8
                uniformCellWidths: true
                Repeater {
                    model: win.keys
                    RowLayout {
                        id: combo
                        required property var modelData
                        Layout.fillWidth: true
                        spacing: 10
                        Word {
                            Layout.fillWidth: true
                            font.pixelSize: 14
                            text: combo.modelData.name
                        }
                        Rectangle {
                            implicitWidth: cap.implicitWidth + 18
                            implicitHeight: 26
                            radius: 7
                            color: win.alpha(combo.modelData.missing ? "#e5484d" : win.ink, combo.modelData.missing ? 0.22 : 0.09)
                            border.width: 1
                            border.color: win.alpha(win.ink, 0.16)
                            Word {
                                id: cap
                                anchors.centerIn: parent
                                font.pixelSize: 13
                                text: combo.modelData.missing ? "none, usually " + combo.modelData.usual.split("  or  ")[0] : combo.modelData.keys
                            }
                        }
                    }
                }
            }
        }

    }

    Glass {
        visible: win.problem !== ""
        anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: 72 }
        width: Math.min(parent.width - 80, 640)
        height: trouble.implicitHeight + 32
        color: win.alpha(win.ground, 0.94)
        z: 500
        RowLayout {
            anchors { fill: parent; margins: 16; leftMargin: 20 }
            spacing: 14
            Word {
                id: trouble
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                maximumLineCount: 6
                text: win.problem
            }
            Chip {
                text: "OK"
                onClicked: win.problem = ""
            }
        }
    }

    Row {
        visible: !win.greeting
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 9 }
        spacing: 10
        Word {
            anchors.verticalCenter: parent.verticalCenter
            font.pixelSize: 12
            opacity: 0.8
            text: "Esc hides Fresnel in the tray"
        }
        Word {
            anchors.verticalCenter: parent.verticalCenter
            visible: back.visible
            font.pixelSize: 12
            opacity: 0.5
            text: "·"
        }
        C.AbstractButton {
            id: back
            anchors.verticalCenter: parent.verticalCenter
            visible: win.undoable !== ""
            enabled: !win.busy
            opacity: enabled ? 1 : 0.6
            implicitWidth: backText.implicitWidth + 12
            implicitHeight: 22
            Accessible.name: "Undo: " + win.undoable
            HoverHandler { cursorShape: Qt.PointingHandCursor }
            background: Rectangle {
                radius: height / 2
                color: win.alpha(win.ink, back.down ? 0.2 : back.hovered ? 0.14 : 0)
                border.width: back.visualFocus ? 1 : 0
                border.color: win.ink
            }
            contentItem: Word {
                id: backText
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
                font.pixelSize: 12
                font.underline: true
                text: "Undo: " + win.undoable
            }
            onClicked: win.undo()
        }
        Word {
            anchors.verticalCenter: parent.verticalCenter
            font.pixelSize: 12
            opacity: 0.5
            text: "·"
        }
        C.AbstractButton {
            id: leave
            anchors.verticalCenter: parent.verticalCenter
            implicitWidth: bye.implicitWidth + 12
            implicitHeight: 22
            Accessible.name: "Quit Fresnel"
            HoverHandler { cursorShape: Qt.PointingHandCursor }
            background: Rectangle {
                radius: height / 2
                color: win.alpha(win.ink, leave.down ? 0.2 : leave.hovered ? 0.14 : 0)
                border.width: leave.visualFocus ? 1 : 0
                border.color: win.ink
            }
            contentItem: Word {
                id: bye
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
                font.pixelSize: 12
                font.underline: true
                text: "Quit Fresnel"
            }
            onClicked: win.leavingAsked = true
        }
    }

    // The welcome. Every pick shows on the desktop at once; only "Done" makes
    // it stay.
    component Pick: C.AbstractButton {
        id: pick
        property bool here: false
        default property alias picture: frame.data
        Layout.fillWidth: true
        Layout.fillHeight: true
        Accessible.name: text + (here ? ", chosen" : "")
        HoverHandler { cursorShape: Qt.PointingHandCursor }
        background: Rectangle {
            radius: 16
            color: win.alpha(win.ink, pick.here ? 0.14 : pick.hovered ? 0.1 : 0.05)
            border.width: pick.here || pick.visualFocus ? 2 : 1
            border.color: pick.here ? win.accent : win.alpha(win.ink, pick.visualFocus ? 1 : 0.12)
        }
        contentItem: ColumnLayout {
            spacing: 0
            Item {
                id: frame
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.margins: 12
                Layout.bottomMargin: 0
            }
            Word {
                Layout.fillWidth: true
                Layout.margins: 10
                horizontalAlignment: Text.AlignHCenter
                font.weight: pick.here ? Font.DemiBold : Font.Normal
                text: pick.text
            }
        }
    }
    component Tip: RowLayout {
        property alias about: about.text
        property alias how: how.text
        Layout.fillWidth: true
        spacing: 20
        Word {
            id: about
            Layout.fillWidth: true
            font.pixelSize: 16
        }
        Rectangle {
            implicitWidth: how.implicitWidth + 28
            implicitHeight: 36
            radius: 10
            color: win.alpha(win.accent, 0.18)
            border.width: 1
            border.color: win.alpha(win.accent, 0.5)
            Word {
                id: how
                anchors.centerIn: parent
                font.weight: Font.DemiBold
            }
        }
    }
    ColumnLayout {
        id: hello
        // One picture of each kind of colour, and the one that hangs.
        readonly property var samples: {
            const all = win.walls.slice().sort((a, b) => a.hue - b.hue);
            const most = 8, some = [];
            for (let i = 0; i < Math.min(most, all.length); ++i) {
                some.push(all[Math.floor(i * all.length / Math.min(most, all.length))]);
            }
            const hung = win.walls.find(w => w.path === first);
            if (hung && !some.some(w => w.path === hung.path)) {
                some[0] = hung;
            }
            return some;
        }
        // Stays while you try others, so the pictures keep their places.
        property string first: ""
        visible: win.greeting
        onVisibleChanged: if (visible) {
            first = win.current;
            next.forceActiveFocus();
        }
        anchors { top: parent.top; bottom: parent.bottom; horizontalCenter: parent.horizontalCenter; topMargin: 44; bottomMargin: 28 }
        width: Math.min(parent.width - 80, 820)
        spacing: 6

        Word {
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            font.pixelSize: 28
            font.weight: Font.DemiBold
            text: [win.newcomer ? "Welcome to Fresnel" : "Fresnel 2.0 is here", "Where should things sit?", "Pick a wallpaper", "Good to know"][win.leaf]
        }
        Word {
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            font.pixelSize: 15
            opacity: 0.8
            text: [win.newcomer ? "Which do you like better?" : "Start fresh in four steps, or keep your setup. Which do you like better?", "Look at your desktop: it follows. The panels blink for a moment", "Everything takes its colours", "You find all of this again on the Help page"][win.leaf]
        }
        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.topMargin: 22
            Layout.bottomMargin: 22

            RowLayout {
                anchors { fill: parent; leftMargin: 60; rightMargin: 60 }
                visible: win.leaf === 0
                spacing: 18
                uniformCellSizes: true
                Repeater {
                    model: [["dark", "Dark", "#1b1f2e", "#e9ebf5"], ["light", "Light", "#eef2fa", "#1d2433"]]
                    Pick {
                        id: shade
                        required property var modelData
                        text: modelData[1]
                        here: win.now.mode === modelData[0]
                        onClicked: if (!here) win.change(["set", "mode", modelData[0]], "Changing the look…")
                        Rectangle {
                            anchors.fill: parent
                            radius: 10
                            color: shade.modelData[2]
                            Column {
                                anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: 28 }
                                spacing: 14
                                Repeater {
                                    model: [0.55, 0.85, 0.7]
                                    Rectangle {
                                        required property real modelData
                                        required property int index
                                        width: parent.width * modelData
                                        height: 10
                                        radius: 5
                                        color: index === 0 ? win.accent : win.alpha(Qt.color(shade.modelData[3]), 0.55)
                                    }
                                }
                            }
                        }
                    }
                }
            }
            GridLayout {
                anchors { fill: parent; leftMargin: 60; rightMargin: 60 }
                visible: win.leaf === 1
                columns: 2
                rowSpacing: 14
                columnSpacing: 18
                uniformCellWidths: true
                uniformCellHeights: true
                Repeater {
                    model: [["islands", "Islands: clock on top, the rest slides in"], ["classic", "Classic: one bar at the bottom"], ["side", "Side dock: a dock on the left"], ["focus", "Focus: everything hides"]]
                    Pick {
                        id: place
                        required property var modelData
                        text: modelData[1]
                        here: win.now.panels && win.now.layout === modelData[0]
                        onClicked: {
                            if (!win.now.panels) win.rearrange(["set", "panels", "on"], "Bringing the panels…");
                            if (!here) win.rearrange(["set", "layout", modelData[0]], "Moving the panels…");
                        }
                        Mini {
                            anchors.centerIn: parent
                            width: Math.min(parent.width, parent.height * 1.6)
                            height: width / 1.6
                            layout: place.modelData[0]
                            lit: place.here
                        }
                    }
                }
            }
            GridLayout {
                anchors.fill: parent
                visible: win.leaf === 2
                columns: 4
                rowSpacing: 14
                columnSpacing: 14
                uniformCellWidths: true
                uniformCellHeights: true
                Repeater {
                    model: hello.samples
                    Pick {
                        id: sample
                        required property var modelData
                        text: win.name(modelData.path)
                        here: win.current === modelData.path
                        onClicked: if (!here) win.hang(modelData)
                        Rectangle {
                            anchors.fill: parent
                            radius: 10
                            color: sample.modelData.window
                            clip: true
                            Image {
                                anchors.fill: parent
                                source: win.url(sample.modelData.thumb)
                                fillMode: Image.PreserveAspectCrop
                                asynchronous: true
                            }
                        }
                    }
                }
            }
            ColumnLayout {
                anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; leftMargin: 60; rightMargin: 60 }
                visible: win.leaf === 3
                spacing: 14
                Tip { about: "Open your apps"; how: "Meta key" }
                Tip { about: "Music, calendar, weather and vitals"; how: "Click the clock" }
                Tip { about: "Wi-Fi, sound, battery and the rest"; how: "The icons in the tray" }
                Tip { about: "What you copied before"; how: "Meta+V" }
                Tip { about: "Didn't like a change?"; how: "Undo, or Ctrl+Z" }
                Tip { about: "Change anything"; how: "The prism in the tray" }
                Tip { about: "Your old desktop back"; how: "Quit Fresnel" }
            }
        }
        Word {
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            font.pixelSize: 13
            opacity: 0.75
            text: win.doing !== "" ? win.doing : win.newcomer ? " " : win.leaf === 3 ? "Done puts new panels up. Your own arrangement is kept, and Undo brings it back" : "Nothing is final before the last step"
        }
        RowLayout {
            Layout.fillWidth: true
            Layout.topMargin: 6
            spacing: 10
            Chip {
                text: win.newcomer ? "Skip" : "Keep my setup"
                onClicked: win.depart(false)
            }
            Item { Layout.fillWidth: true }
            Row {
                spacing: 8
                Repeater {
                    model: 4
                    Rectangle {
                        required property int index
                        width: index === win.leaf ? 22 : 8
                        height: 8
                        radius: 4
                        color: index === win.leaf ? win.accent : win.alpha(win.ink, 0.25)
                    }
                }
            }
            Item { Layout.fillWidth: true }
            Chip {
                visible: win.leaf > 0
                text: "Back"
                onClicked: win.leaf -= 1
            }
            Chip {
                id: next
                strong: true
                text: win.leaf === 3 ? "Done" : "Next"
                onClicked: {
                    if (win.leaf === 3) {
                        win.depart(true);
                    } else {
                        win.leaf += 1;
                    }
                }
            }
        }
    }

    Rectangle {
        anchors.fill: parent
        visible: win.asking
        radius: win.corner
        color: Qt.rgba(0, 0, 0, 0.45)
        z: 550
        MouseArea {
            anchors.fill: parent
            hoverEnabled: true
        }
        Glass {
            anchors.centerIn: parent
            width: Math.min(parent.width - 80, 520)
            height: question.implicitHeight + 56
            color: win.ground
            ColumnLayout {
                id: question
                anchors { left: parent.left; right: parent.right; top: parent.top; margins: 28 }
                spacing: 14
                Word {
                    Layout.fillWidth: true
                    font.pixelSize: 19
                    font.weight: Font.DemiBold
                    text: "Another shell is running"
                }
                Word {
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    lineHeight: 1.25
                    text: "Fresnel will take over your panels, colours and wallpaper until you switch it off. The other shell rests, its settings stay as they are, and it comes back afterwards."
                }
                Word {
                    Layout.fillWidth: true
                    Layout.topMargin: 4
                    wrapMode: Text.Wrap
                    font.pixelSize: 14
                    text: "Remember this one. In a terminal, it brings your old desktop back:"
                }
                Typed { text: win.wayOut }
                RowLayout {
                    Layout.alignment: Qt.AlignRight
                    Layout.topMargin: 6
                    spacing: 10
                    Chip {
                        text: "Only wallpapers"
                        onClicked: win.asking = false
                    }
                    Chip {
                        strong: true
                        text: "Take over"
                        onClicked: {
                            win.asking = false;
                            win.change(["on", "--take-over"], "Taking over…");
                            win.reload(false);
                        }
                    }
                }
            }
        }
    }

    Rectangle {
        anchors.fill: parent
        visible: win.leavingAsked
        radius: win.corner
        color: Qt.rgba(0, 0, 0, 0.45)
        z: 550
        MouseArea {
            anchors.fill: parent
            hoverEnabled: true
        }
        Glass {
            anchors.centerIn: parent
            width: Math.min(parent.width - 80, 480)
            height: farewell.implicitHeight + 56
            color: win.ground
            ColumnLayout {
                id: farewell
                anchors { left: parent.left; right: parent.right; top: parent.top; margins: 28 }
                spacing: 14
                Word {
                    Layout.fillWidth: true
                    font.pixelSize: 19
                    font.weight: Font.DemiBold
                    text: "Quit Fresnel?"
                }
                Word {
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    lineHeight: 1.25
                    text: "Your own wallpaper, colours and panels come back" + (win.now.rested.length ? ", and so does your other shell" : "") + ". The panels blink for a moment. To return, open Fresnel from your launcher."
                }
                RowLayout {
                    Layout.alignment: Qt.AlignRight
                    Layout.topMargin: 6
                    spacing: 10
                    Chip {
                        text: "Stay"
                        onClicked: win.leavingAsked = false
                    }
                    Chip {
                        strong: true
                        text: "Quit"
                        onClicked: {
                            win.leavingAsked = false;
                            // Fresnel closes this window itself, once all is back.
                            win.run(["quit"], null, "Putting everything back…");
                        }
                    }
                }
            }
        }
    }

    // Edges and corners to pull on.
    Repeater {
        model: [Qt.LeftEdge, Qt.RightEdge, Qt.TopEdge, Qt.BottomEdge, Qt.LeftEdge | Qt.TopEdge, Qt.RightEdge | Qt.TopEdge, Qt.LeftEdge | Qt.BottomEdge, Qt.RightEdge | Qt.BottomEdge]
        MouseArea {
            required property int modelData
            readonly property bool l: modelData & Qt.LeftEdge
            readonly property bool r: modelData & Qt.RightEdge
            readonly property bool t: modelData & Qt.TopEdge
            readonly property bool b: modelData & Qt.BottomEdge
            readonly property bool side: l || r
            readonly property bool level: t || b
            readonly property int grip: side && level ? 14 : 6
            visible: !win.filled
            z: 600
            x: r ? win.width - grip : side ? 0 : 14
            y: b ? win.height - grip : level ? 0 : 14
            width: side ? grip : win.width - 28
            height: level ? grip : win.height - 28
            cursorShape: side && level ? ((l && t) || (r && b) ? Qt.SizeFDiagCursor : Qt.SizeBDiagCursor) : side ? Qt.SizeHorCursor : Qt.SizeVerCursor
            onPressed: win.startSystemResize(modelData)
        }
    }

    Dialogs.FileDialog {
        id: pictures
        title: "Take colours from this picture"
        nameFilters: ["Pictures (*.jpg *.jpeg *.png *.webp *.bmp *.gif)"]
        onAccepted: win.change(["set", "wallpaper", decodeURIComponent(String(selectedFile).replace(/^file:\/\//, ""))], "Mixing the colours…")
    }

    Dialogs.FileDialog {
        id: friends
        title: "Who sits by the moon?"
        nameFilters: ["GIFs and pictures (*.gif *.webp *.png *.jpg *.jpeg)"]
        onAccepted: win.change(["set", "sky-picture", decodeURIComponent(String(selectedFile).replace(/^file:\/\//, ""))], "Making room…")
    }

    Dialogs.FolderDialog {
        id: folders
        title: "Where are your wallpapers?"
        currentFolder: win.folder !== "" ? win.url(win.folder) : ""
        onAccepted: {
            const dir = decodeURIComponent(String(selectedFolder).replace(/^file:\/\//, ""));
            win.problem = "";
            search.clear();
            win.run(["wall", "folder", dir], null, "Reading your wallpapers…");
            win.reload(false);
        }
    }
}
