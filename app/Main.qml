/* Fresnel: the wallpapers on a curved shelf, and every switch below them.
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
    property var now: ({ on: false, mode: "dark", glass: 45, apps: false, tiling: false, panels: false, wallpaper: "", skwd: "none" })
    property var walls: []
    property string current: ""
    property string folder: ""
    property string problem: ""
    property string doing: "Reading your wallpapers…"
    property var queue: []
    property bool busy: false

    readonly property var shown: {
        const want = search.text.trim().toLowerCase();
        return want === "" ? walls : walls.filter(w => name(w.path).toLowerCase().includes(want));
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
    readonly property bool filled: visibility === Window.Maximized || visibility === Window.FullScreen
    readonly property int corner: filled ? 0 : 20
    property bool leaving: false

    // Finish what is running first: half a switch is worse than a late goodbye.
    onClosing: close => {
        if (busy) {
            close.accepted = false;
            leaving = true;
            hide();
        }
    }

    Shortcut {
        sequence: "Escape"
        onActivated: {
            if (win.problem !== "") {
                win.problem = "";
            } else if (search.text !== "") {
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
        run(["state"], out => now = JSON.parse(out));
        reload(true);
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
    function run(args, done, label) {
        queue.push({ args: args, done: done, label: label ?? "" });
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
            problem = String(data.stderr).trim().replace(/^fresnel: /, "") || "That didn't work.";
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
    function reload(scan) {
        if (scan) {
            run(["wall", "scan"], null, "Reading your wallpapers…");
        }
        run(["wall", "list", "--json"], out => {
            const all = JSON.parse(out);
            const keep = scan ? all.current : (picked?.path ?? all.current);
            folder = all.folder;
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

    P5Support.DataSource {
        id: shell
        engine: "executable"
        onNewData: (source, data) => {
            disconnectSource(source);
            win.finished(data);
        }
    }

    // Frost: the chosen picture, far out of focus. Two layers, so it cross-fades.
    Item {
        id: frost
        anchors.fill: parent
        layer.enabled: !win.filled
        layer.effect: MultiEffect {
            maskEnabled: true
            maskSource: outline
            maskThresholdMin: 0.5
            maskSpreadAtMin: 1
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
        Rectangle {
            anchors.fill: parent
            gradient: Gradient {
                GradientStop { position: 0; color: win.alpha(win.ground, 0.62) }
                GradientStop { position: 0.5; color: win.alpha(win.ground, 0.42) }
                GradientStop { position: 1; color: win.alpha(win.ground, 0.78) }
            }
        }
    }

    Item {
        id: outline
        anchors.fill: parent
        visible: false
        layer.enabled: true
        Rectangle {
            anchors.fill: parent
            anchors.margins: 0.5
            radius: win.corner
        }
    }
    Rectangle {
        anchors.fill: parent
        radius: win.corner
        color: "transparent"
        border.width: win.filled ? 0 : 1
        border.color: win.alpha(win.ink, 0.2)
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
        color: win.alpha(win.ground, 0.5)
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
    component Setting: RowLayout {
        property alias text: word.text
        property alias value: flick.value
        signal flip(bool on)
        spacing: 12
        Word {
            id: word
            Layout.fillWidth: true
        }
        Toggle {
            id: flick
            Accessible.name: word.text
            onFlip: on => parent.flip(on)
        }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 22
        spacing: 16

        RowLayout {
            Layout.fillWidth: true
            spacing: 10

            C.TextField {
                id: search
                Layout.preferredWidth: 260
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
            Word {
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignRight
                opacity: 0.75
                text: win.doing || (win.now.on ? "Glass is on" : "Glass is off")
            }
            Toggle {
                Layout.rightMargin: 6
                value: win.now.on
                enabled: !win.busy
                Accessible.name: "Fresnel on or off"
                onFlip: on => win.change([on ? "on" : "off"], on ? "Switching glass on…" : "Bringing your old desktop back…")
            }
            Chip {
                implicitWidth: 38
                text: "✕"
                Accessible.name: "Close"
                onClicked: win.close()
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
            }

            ColumnLayout {
                anchors.centerIn: parent
                visible: shelf.count === 0 && !win.busy
                spacing: 14
                Word {
                    Layout.alignment: Qt.AlignHCenter
                    font.pixelSize: 18
                    text: search.text !== "" ? "No wallpaper called “" + search.text + "”" : "No pictures here yet"
                }
                Chip {
                    Layout.alignment: Qt.AlignHCenter
                    visible: search.text === ""
                    strong: true
                    text: "Choose a folder"
                    onClicked: folders.open()
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            visible: win.now.on && win.now.skwd !== "none"
            spacing: 12
            Item { Layout.fillWidth: true }
            Word {
                Layout.maximumWidth: win.width - 160
                opacity: 0.85
                text: win.now.skwd === "paused" ? "skwd is paused while Fresnel is on" : "Pause skwd, or it puts its own wallpaper back at login"
            }
            Toggle {
                value: win.now.skwd === "paused"
                enabled: !win.busy
                Accessible.name: "Pause skwd"
                onFlip: on => win.change(["set", "skwd", on ? "pause" : "keep"], on ? "Pausing skwd…" : "Waking skwd…")
            }
            Item { Layout.fillWidth: true }
        }

        RowLayout {
            Layout.alignment: Qt.AlignHCenter
            Layout.fillWidth: false
            spacing: 14
            visible: win.picked !== null && shelf.count > 0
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

        Glass {
            Layout.fillWidth: true
            implicitHeight: 118
            GridLayout {
                anchors.fill: parent
                anchors.margins: 20
                anchors.leftMargin: 24
                anchors.rightMargin: 24
                columns: 3
                columnSpacing: 44
                rowSpacing: 10
                enabled: win.now.on
                opacity: win.now.on ? 1 : 0.5

                RowLayout {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 10
                    spacing: 12
                    Word { text: "Glass" }
                    C.Slider {
                        id: glass
                        Layout.fillWidth: true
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
                        opacity: 0.75
                        text: Math.round(glass.value) + "%"
                    }
                }
                Setting {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 10
                    text: "Frost inside apps"
                    value: win.now.apps
                    onFlip: on => win.change(["set", "apps", on ? "on" : "off"], "Changing the frost…")
                }
                Setting {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 10
                    text: "Our top bar and dock"
                    value: win.now.panels
                    onFlip: on => win.change(["set", "panels", on ? "on" : "off"], "Rearranging the panels…")
                }
                RowLayout {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 10
                    spacing: 8
                    Word {
                        Layout.fillWidth: true
                        text: "Look"
                    }
                    Repeater {
                        model: ["dark", "light"]
                        Chip {
                            required property string modelData
                            implicitHeight: 32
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
                Setting {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 10
                    text: "Tile windows"
                    value: win.now.tiling
                    onFlip: on => win.change(["set", "tiling", on ? "on" : "off"], "Changing the tiling…")
                }
                RowLayout {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 10
                    Word {
                        Layout.fillWidth: true
                        text: "Colours from wallpaper"
                        visible: win.now.wallpaper === ""
                        opacity: 0.75
                    }
                    Word {
                        Layout.fillWidth: true
                        text: "Colours fixed to a picture"
                        visible: win.now.wallpaper !== ""
                    }
                    Chip {
                        implicitHeight: 32
                        text: win.now.wallpaper === "" ? "Refresh" : "Follow wallpaper"
                        enabled: !win.busy
                        onClicked: win.change(win.now.wallpaper === "" ? ["refresh"] : ["set", "wallpaper", "auto"], "Mixing the colours…")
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
