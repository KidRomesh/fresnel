/* What drops down from the clock. */
import QtQuick
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.plasma.components as PC

FocusScope {
    id: board

    property date time: new Date()
    property bool open: false
    property var plugins: []
    property int firstDay: -1
    property int tick: 0
    // The card that is large, or "".
    property string big: ""
    onBigChanged: choosing = false
    // Which calendars to show is asked right in the calendar.
    property bool choosing: false
    signal choose(var list)

    readonly property bool quick: Kirigami.Units.longDuration <= 1
    readonly property color ink: Kirigami.Theme.textColor
    // The accent can be as dark as the glass; this always stands out.
    readonly property color accent: {
        const c = Kirigami.Theme.highlightColor;
        return Qt.hsla(Math.max(0, c.hslHue), Math.min(0.7, c.hslSaturation), ink.hslLightness > 0.5 ? 0.76 : 0.34, 1);
    }
    readonly property color lit: ink.hslLightness > 0.5 ? "#16131d" : "#ffffff"

    implicitWidth: Kirigami.Units.gridUnit * 21
    implicitHeight: all.implicitHeight + 8
    Layout.minimumWidth: implicitWidth
    Layout.maximumWidth: implicitWidth
    Layout.minimumHeight: implicitHeight
    Layout.maximumHeight: implicitHeight
    focus: true
    Keys.onEscapePressed: event => {
        event.accepted = big !== "";
        big = "";
    }

    // The weather and the machine are asked only while this is open.
    property var weather: null
    property real asked: 0
    property var now: ({ cpu: {}, gpu: { state: "none" }, mem: {}, battery: {} })
    property var last: null
    property real load: 0
    readonly property bool weatherOn: teller.state.forecast === true
    readonly property var player: music.item?.player ?? null
    readonly property bool playing: music.item?.there ?? false
    onPlayingChanged: if (!playing && big === "music") big = ""
    onWeatherOnChanged: look()
    // Nothing goes out before you say so.
    function allow(yes) {
        teller.ask(["set", "forecast", yes ? "on" : "off"], () => {
            asked = 0;
            weather = null;
            teller.look();
        });
    }

    function look() {
        if (open && weatherOn && Date.now() - asked > (weather === null ? 1 : 30) * 60000) {
            asked = Date.now();
            teller.ask(["weather"], out => {
                if (out !== null) weather = JSON.parse(out);
            });
        }
    }
    function measure() {
        teller.ask(["vitals"], out => {
            if (out === null) return;
            const v = JSON.parse(out);
            if (last !== null && v.cpu.total > last.total) {
                load = 100 * (v.cpu.busy - last.busy) / (v.cpu.total - last.total);
            }
            last = { busy: v.cpu.busy, total: v.cpu.total, first: last === null };
            now = v;
        });
    }
    function start() {
        big = "";
        last = null;
        month.today();
        teller.look();
        look();
        measure();
        forceActiveFocus();
    }
    onOpenChanged: if (open) start()
    Component.onCompleted: if (open) start()

    Teller {
        id: teller
        program: "@FRESNEL@"
        visible: false
        tick: board.tick
    }
    Timer {
        // Load is the difference of two looks, so the first two are close.
        interval: board.last === null || board.last.first ? 250 : 2000
        running: board.open
        repeat: true
        onTriggered: {
            board.measure();
            board.look();
        }
    }
    // Both lean on parts of Plasma that may differ elsewhere: without them
    // the rest of the board still works.
    Loader {
        id: music
        source: "Music.qml"
        onLoaded: item.watching = Qt.binding(() => board.open)
    }
    Loader {
        id: diary
        active: board.plugins.length > 0 || board.big === "calendar"
        source: "Diary.qml"
        onLoaded: {
            item.plugins = Qt.binding(() => board.plugins);
            item.month = Qt.binding(() => month.first);
        }
    }

    component Word: PC.Label {
        elide: Text.ElideRight
        textFormat: Text.PlainText
    }
    component Quiet: Word {
        opacity: 0.75
        font.pixelSize: 12
    }
    component Card: Rectangle {
        id: card
        property string name
        property string about
        default property alias inside: hold.data
        property alias padding: hold.anchors.margins
        Layout.fillWidth: true
        // Not by what is visible: nothing here is while another card is large.
        property real tall: hold.children[0]?.implicitHeight ?? 0
        implicitHeight: tall + 2 * padding
        radius: 14
        color: Qt.alpha(board.ink, press.pressed ? 0.15 : press.containsMouse || activeFocus ? 0.11 : 0.06)
        border.width: activeFocus ? 1 : 0
        border.color: board.accent
        activeFocusOnTab: true
        Accessible.role: Accessible.Button
        Accessible.name: about
        Accessible.onPressAction: board.big = name
        Keys.onReturnPressed: board.big = name
        Keys.onSpacePressed: board.big = name
        MouseArea {
            id: press
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: board.big = card.name
        }
        Item {
            id: hold
            anchors { fill: parent; margins: 12 }
        }
    }
    component Meter: ColumnLayout {
        property string name
        property string value
        property real part: 0
        Layout.fillWidth: true
        spacing: 4
        RowLayout {
            Layout.fillWidth: true
            Quiet { Layout.fillWidth: true; text: parent.parent.name }
            Word { font.pixelSize: 12; font.features: { "tnum": 1 }; text: parent.parent.value }
        }
        Rectangle {
            Layout.fillWidth: true
            implicitHeight: 5
            radius: 2.5
            color: Qt.alpha(board.ink, 0.14)
            Rectangle {
                width: Math.max(height, parent.width * Math.min(1, Math.max(0, parent.parent.part)))
                height: parent.height
                radius: parent.radius
                color: board.accent
                Behavior on width {
                    enabled: !board.quick && board.open
                    NumberAnimation { duration: 400; easing.type: Easing.OutCubic }
                }
            }
        }
    }
    component Knob: MouseArea {
        property string icon
        property string about
        property int size: 32
        implicitWidth: size
        implicitHeight: size
        hoverEnabled: true
        activeFocusOnTab: true
        opacity: enabled ? 1 : 0.35
        cursorShape: Qt.PointingHandCursor
        Accessible.role: Accessible.Button
        Accessible.name: about
        Accessible.onPressAction: clicked(null)
        Keys.onReturnPressed: clicked(null)
        Keys.onSpacePressed: clicked(null)
        Rectangle {
            anchors.fill: parent
            radius: height / 2
            color: Qt.alpha(board.ink, parent.pressed ? 0.24 : parent.containsMouse || parent.activeFocus ? 0.14 : 0)
        }
        Kirigami.Icon {
            anchors.centerIn: parent
            width: Math.round(parent.size * 0.6)
            height: width
            source: parent.icon
            isMask: true
            color: board.ink
        }
    }
    component Knobs: Row {
        property int size: 32
        spacing: 2
        Knob { size: parent.size; icon: "media-skip-backward"; about: "Previous song"; enabled: board.player?.canGoPrevious ?? false; onClicked: board.player.Previous() }
        Knob { size: parent.size; icon: music.item?.running ? "media-playback-pause" : "media-playback-start"; about: music.item?.running ? "Pause" : "Play"; onClicked: board.player.PlayPause() }
        Knob { size: parent.size; icon: "media-skip-forward"; about: "Next song"; enabled: board.player?.canGoNext ?? false; onClicked: board.player.Next() }
    }
    component Cover: Rectangle {
        radius: 10
        color: Qt.alpha(board.accent, 0.35)
        clip: true
        Kirigami.Icon {
            anchors.centerIn: parent
            visible: art.status !== Image.Ready
            width: parent.width * 0.45
            height: width
            source: "audio-x-generic"
            isMask: true
            color: board.ink
        }
        Image {
            id: art
            anchors.fill: parent
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
            sourceSize: Qt.size(400, 400)
            source: board.player?.artUrl ?? ""
        }
    }
    function degrees(n) {
        return n === undefined || n === null ? "" : n + "°";
    }
    function gigas(n) {
        return (n / 1073741824).toFixed(n < 10737418240 ? 1 : 0);
    }

    ColumnLayout {
        id: all
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: 4 }
        spacing: 8
        opacity: board.big === "" ? 1 : 0
        visible: opacity > 0
        enabled: board.big === ""
        Behavior on opacity { enabled: !board.quick; NumberAnimation { duration: 130 } }

        Card {
            name: "music"
            about: board.playing ? "Music: " + music.item.title : "Nothing playing"
            // Always in its place, so you know it is there; slim while quiet.
            visible: music.item !== null
            enabled: board.playing
            tall: board.playing ? song.implicitHeight : quiet.implicitHeight
            RowLayout {
                id: quiet
                visible: !board.playing
                anchors { left: parent.left; right: parent.right; leftMargin: 6; verticalCenter: parent.verticalCenter }
                spacing: 10
                Kirigami.Icon { implicitWidth: 18; implicitHeight: 18; source: "audio-x-generic"; isMask: true; color: board.ink; opacity: 0.7 }
                Quiet { Layout.fillWidth: true; font.pixelSize: 13; text: "Nothing playing" }
            }
            RowLayout {
                id: song
                visible: board.playing
                anchors { left: parent.left; right: parent.right }
                spacing: 12
                Cover { implicitWidth: 48; implicitHeight: 48 }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 0
                    Word { Layout.fillWidth: true; font.weight: Font.DemiBold; text: music.item?.title ?? "" }
                    Quiet { Layout.fillWidth: true; visible: text !== ""; text: board.player?.artist ?? "" }
                }
                Knobs {}
            }
        }
        Card {
            name: "calendar"
            about: "Calendar"
            ColumnLayout {
                anchors { left: parent.left; right: parent.right }
                spacing: 6
                Word {
                    Layout.leftMargin: 6
                    font.weight: Font.DemiBold
                    text: Qt.locale().standaloneMonthName(board.time.getMonth()) + " " + board.time.getFullYear()
                }
                Month {
                    Layout.fillWidth: true
                    time: board.time
                    firstDay: board.firstDay
                    ink: board.ink
                    accent: board.accent
                    lit: board.lit
                    marks: diary.item?.marks ?? []
                    first: new Date(board.time.getFullYear(), board.time.getMonth(), 1)
                }
            }
        }
        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            uniformCellSizes: true
            Card {
                name: "weather"
                about: "Weather"
                Layout.fillHeight: true
                Layout.preferredWidth: 1
                tall: board.weatherOn ? outside.implicitHeight : offer.implicitHeight
                RowLayout {
                    id: offer
                    visible: !board.weatherOn
                    anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter }
                    spacing: 10
                    Kirigami.Icon { implicitWidth: 28; implicitHeight: 28; source: "weather-few-clouds" }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 0
                        Word { Layout.fillWidth: true; font.pixelSize: 13; text: "Weather" }
                        Quiet { Layout.fillWidth: true; text: "Off. Click to see" }
                    }
                }
                ColumnLayout {
                    id: outside
                    visible: board.weatherOn
                    anchors { left: parent.left; right: parent.right }
                    spacing: 0
                    RowLayout {
                        Layout.fillWidth: true
                        Word {
                            Layout.fillWidth: true
                            font.pixelSize: 28
                            font.weight: Font.Light
                            text: board.degrees(board.weather?.temp) || "–"
                        }
                        Kirigami.Icon { implicitWidth: 32; implicitHeight: 32; source: board.weather?.icon ?? "weather-none-available" }
                    }
                    Word { Layout.fillWidth: true; font.pixelSize: 13; text: board.weather?.text ?? "Looking outside…" }
                    Quiet { Layout.fillWidth: true; text: board.weather?.place ?? "" }
                }
            }
            Card {
                name: "vitals"
                about: "Vitals"
                Layout.fillHeight: true
                Layout.preferredWidth: 1
                ColumnLayout {
                    anchors { left: parent.left; right: parent.right }
                    spacing: 10
                    Meter { name: "Processor"; value: Math.round(board.load) + "%"; part: board.load / 100 }
                    Meter {
                        readonly property real share: board.now.mem.total > 0 ? board.now.mem.used / board.now.mem.total : 0
                        name: "Memory"
                        value: Math.round(share * 100) + "%"
                        part: share
                    }
                }
            }
        }
    }

    // One card, large.
    ColumnLayout {
        id: one
        anchors { fill: parent; margins: 4 }
        spacing: 8
        opacity: board.big === "" ? 0 : 1
        visible: opacity > 0
        enabled: board.big !== ""
        Behavior on opacity { enabled: !board.quick; NumberAnimation { duration: 130 } }

        RowLayout {
            Layout.fillWidth: true
            spacing: 6
            Knob {
                id: back
                icon: "go-previous"
                about: "Back"
                onClicked: board.big = ""
            }
            Word {
                Layout.fillWidth: true
                font.pixelSize: 16
                font.weight: Font.DemiBold
                text: board.big === "calendar" ? Qt.locale().standaloneMonthName(month.first.getMonth()) + " " + month.first.getFullYear() : ({ music: "Music", weather: "Weather", vitals: "Vitals" })[board.big] ?? ""
            }
            Row {
                visible: board.big === "calendar"
                spacing: 2
                Knob {
                    visible: !month.isNow
                    icon: "go-jump-today"
                    about: "Today"
                    onClicked: month.today()
                }
                Knob {
                    visible: (diary.item?.sources ?? null) !== null
                    icon: board.choosing ? "dialog-ok-apply" : "configure"
                    about: board.choosing ? "Done" : "Choose calendars"
                    onClicked: board.choosing = !board.choosing
                }
                Knob { icon: "go-up"; about: "Month before"; onClicked: month.turn(-1) }
                Knob { icon: "go-down"; about: "Month after"; onClicked: month.turn(1) }
            }
        }
        Rectangle {
            Layout.fillWidth: true
            Layout.fillHeight: true
            radius: 14
            color: Qt.alpha(board.ink, 0.06)

            ColumnLayout {
                visible: board.big === "music"
                anchors { fill: parent; margins: 16 }
                spacing: 4
                Item { Layout.fillHeight: true }
                Cover {
                    readonly property real side: Math.max(80, Math.min(parent.width * 0.62, parent.height - 130))
                    Layout.alignment: Qt.AlignHCenter
                    Layout.bottomMargin: 8
                    Layout.preferredWidth: side
                    Layout.preferredHeight: side
                }
                Word { Layout.fillWidth: true; horizontalAlignment: Text.AlignHCenter; font.pixelSize: 16; font.weight: Font.DemiBold; text: music.item?.title ?? "" }
                Quiet {
                    Layout.fillWidth: true
                    horizontalAlignment: Text.AlignHCenter
                    text: [board.player?.artist, board.player?.album].filter(t => t).join(" · ")
                }
                RowLayout {
                    id: road
                    readonly property real length: board.player?.length ?? 0
                    readonly property real at: Math.min(length, music.item?.position ?? 0)
                    function minutes(t) {
                        const s = Math.floor(t / 1000000);
                        return Math.floor(s / 60) + ":" + String(s % 60).padStart(2, "0");
                    }
                    Layout.fillWidth: true
                    visible: length > 0
                    spacing: 8
                    Quiet { font.features: { "tnum": 1 }; text: road.minutes(road.at) }
                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: 5
                        radius: 2.5
                        color: Qt.alpha(board.ink, 0.14)
                        Rectangle { width: parent.width * (road.length > 0 ? road.at / road.length : 0); height: parent.height; radius: 2.5; color: board.accent }
                        MouseArea {
                            anchors { fill: parent; margins: -8 }
                            enabled: board.player?.canSeek ?? false
                            cursorShape: Qt.PointingHandCursor
                            onClicked: mouse => music.item.jump(road.length * Math.max(0, Math.min(1, (mouse.x - 8) / parent.width)))
                        }
                    }
                    Quiet { font.features: { "tnum": 1 }; text: road.minutes(road.length) }
                }
                Knobs { Layout.alignment: Qt.AlignHCenter; size: 44 }
                Item { Layout.fillHeight: true }
            }

            ColumnLayout {
                visible: board.big === "calendar"
                anchors { fill: parent; margins: 12 }
                spacing: 6
                Month {
                    id: month
                    Layout.fillWidth: true
                    time: board.time
                    firstDay: board.firstDay
                    ink: board.ink
                    accent: board.accent
                    lit: board.lit
                    marks: diary.item?.marks ?? []
                    pick: true
                }
                Word {
                    Layout.fillWidth: true
                    Layout.leftMargin: 6
                    Layout.topMargin: 4
                    font.pixelSize: 13
                    font.weight: Font.DemiBold
                    text: board.choosing ? "Show in the calendar" : Qt.locale().toString(month.chosen, "dddd d MMMM")
                }
                ListView {
                    visible: board.choosing
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    clip: true
                    boundsBehavior: Flickable.StopAtBounds
                    model: board.choosing ? diary.item?.sources ?? null : null
                    delegate: MouseArea {
                        id: source
                        required property var model
                        readonly property bool on: board.plugins.includes(model.pluginId)
                        width: ListView.view.width
                        height: 30
                        hoverEnabled: true
                        activeFocusOnTab: true
                        cursorShape: Qt.PointingHandCursor
                        Accessible.role: Accessible.CheckBox
                        Accessible.name: model.display
                        Accessible.checked: on
                        Accessible.onPressAction: clicked(null)
                        Keys.onSpacePressed: clicked(null)
                        Keys.onReturnPressed: clicked(null)
                        onClicked: {
                            const rest = Array.from(board.plugins).filter(p => p !== model.pluginId);
                            board.choose(on ? rest : rest.concat(model.pluginId));
                        }
                        Rectangle {
                            anchors.fill: parent
                            radius: 8
                            color: Qt.alpha(board.ink, source.containsMouse || source.activeFocus ? 0.1 : 0)
                        }
                        RowLayout {
                            anchors { fill: parent; leftMargin: 6; rightMargin: 6 }
                            spacing: 10
                            Rectangle {
                                implicitWidth: 16
                                implicitHeight: 16
                                radius: 5
                                color: source.on ? board.accent : "transparent"
                                border.width: source.on ? 0 : 1.5
                                border.color: Qt.alpha(board.ink, 0.5)
                                Text { anchors.centerIn: parent; visible: source.on; text: "✓"; color: board.lit; font.pixelSize: 12; font.weight: Font.Bold }
                            }
                            Word { font.pixelSize: 13; text: source.model.display }
                            Quiet { Layout.fillWidth: true; text: source.model.toolTip ?? "" }
                        }
                    }
                }
                ListView {
                    id: plans
                    visible: !board.choosing
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    Layout.leftMargin: 6
                    clip: true
                    boundsBehavior: Flickable.StopAtBounds
                    spacing: 6
                    model: {
                        diary.item?.marks;
                        return diary.item?.on(month.chosen) ?? [];
                    }
                    delegate: RowLayout {
                        id: plan
                        required property var modelData
                        width: ListView.view.width
                        spacing: 8
                        Rectangle { implicitWidth: 3; implicitHeight: 14; radius: 1.5; color: plan.modelData.eventColor || board.accent }
                        Word { Layout.fillWidth: true; font.pixelSize: 13; text: plan.modelData.title }
                        Quiet { visible: !plan.modelData.isAllDay; text: plan.modelData.isAllDay ? "" : Qt.formatTime(plan.modelData.startDateTime) }
                    }
                    Quiet {
                        visible: plans.count === 0 && board.plugins.length > 0
                        text: "Nothing planned"
                    }
                    Quiet {
                        visible: plans.count === 0 && board.plugins.length === 0 && (diary.item?.sources ?? null) !== null
                        font.underline: true
                        text: "Choose what to show here, such as holidays"
                        Accessible.role: Accessible.Button
                        MouseArea {
                            anchors { fill: parent; margins: -4 }
                            cursorShape: Qt.PointingHandCursor
                            onClicked: board.choosing = true
                        }
                    }
                }
            }

            ColumnLayout {
                visible: board.big === "weather" && !board.weatherOn
                anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: 26 }
                spacing: 12
                Kirigami.Icon { Layout.alignment: Qt.AlignHCenter; implicitWidth: 56; implicitHeight: 56; source: "weather-few-clouds" }
                Word {
                    Layout.fillWidth: true
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.Wrap
                    elide: Text.ElideNone
                    text: "The weather in " + (teller.state.place ?? "your town") + " comes from Open-Meteo. Fresnel sends them the place, and nothing else."
                }
                PC.Button {
                    Layout.alignment: Qt.AlignHCenter
                    text: "Show the weather"
                    onClicked: board.allow(true)
                }
                Quiet {
                    Layout.fillWidth: true
                    horizontalAlignment: Text.AlignHCenter
                    text: "Wrong town? Change it in Fresnel, on the Widgets page"
                }
            }

            ColumnLayout {
                visible: board.big === "weather" && board.weatherOn
                anchors { fill: parent; margins: 18 }
                spacing: 4
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 14
                    Word { font.pixelSize: 52; font.weight: Font.Light; text: board.degrees(board.weather?.temp) || "–" }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 1
                        Word { Layout.fillWidth: true; font.pixelSize: 16; font.weight: Font.DemiBold; text: board.weather?.text ?? "" }
                        Quiet { Layout.fillWidth: true; font.pixelSize: 13; text: board.weather?.place ?? "" }
                    }
                    Kirigami.Icon { implicitWidth: 56; implicitHeight: 56; source: board.weather?.icon ?? "weather-none-available" }
                }
                Quiet {
                    Layout.fillWidth: true
                    text: board.weather ? "Feels " + board.weather.feels + "° · " + board.weather.humidity + "% humid · " + board.weather.wind + " km/h" : "No weather yet"
                }
                Item { Layout.fillHeight: true }
                Repeater {
                    model: board.weather?.days ?? []
                    RowLayout {
                        id: ahead
                        required property var modelData
                        required property int index
                        Layout.fillWidth: true
                        spacing: 10
                        Word {
                            Layout.preferredWidth: 84
                            font.pixelSize: 13
                            // The place's own day, wherever this computer is.
                            text: ahead.index === 0 ? "Today" : Qt.locale().dayName(new Date((ahead.modelData.at + board.weather.offset) * 1000).getUTCDay(), Locale.LongFormat)
                        }
                        Kirigami.Icon { implicitWidth: 24; implicitHeight: 24; source: ahead.modelData.icon }
                        Quiet { Layout.fillWidth: true; text: ahead.modelData.text }
                        Word { font.pixelSize: 13; font.features: { "tnum": 1 }; text: ahead.modelData.high + "° / " + ahead.modelData.low + "°" }
                    }
                }
                Item { Layout.fillHeight: true }
                Quiet {
                    Layout.fillWidth: true
                    // The card on the desktop has a switch of its own.
                    visible: teller.state.weather !== true
                    horizontalAlignment: Text.AlignRight
                    font.underline: true
                    text: "Switch the weather off"
                    Accessible.role: Accessible.Button
                    MouseArea {
                        anchors { fill: parent; margins: -4 }
                        cursorShape: Qt.PointingHandCursor
                        onClicked: board.allow(false)
                    }
                }
            }

            ColumnLayout {
                visible: board.big === "vitals"
                anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: 18 }
                spacing: 18
                Meter {
                    name: "Processor"
                    value: Math.round(board.load) + "%" + (board.now.cpu.temp ? "  " + Math.round(board.now.cpu.temp) + "°" : "")
                    part: board.load / 100
                }
                Meter {
                    visible: board.now.gpu.state !== "none"
                    name: "Graphics"
                    value: board.now.gpu.state === "on" ? Math.round(board.now.gpu.use) + "%" + (board.now.gpu.temp ? "  " + Math.round(board.now.gpu.temp) + "°" : "") : "asleep"
                    part: board.now.gpu.state === "on" ? board.now.gpu.use / 100 : 0
                }
                Meter {
                    name: "Memory"
                    value: board.gigas(board.now.mem.used ?? 0) + " of " + board.gigas(board.now.mem.total ?? 0) + " GB"
                    part: board.now.mem.total > 0 ? board.now.mem.used / board.now.mem.total : 0
                }
                Meter {
                    visible: board.now.disk?.total > 0
                    name: "Disk"
                    value: board.gigas(board.now.disk?.used ?? 0) + " of " + board.gigas(board.now.disk?.total ?? 0) + " GB"
                    part: board.now.disk?.total > 0 ? board.now.disk.used / board.now.disk.total : 0
                }
                Meter {
                    visible: board.now.battery.level !== undefined
                    name: board.now.battery.charging ? "Battery, charging" : "Battery"
                    value: (board.now.battery.level ?? 0) + "%"
                    part: (board.now.battery.level ?? 0) / 100
                }
                Quiet { visible: (board.now.fan ?? 0) > 0; text: "Fan at " + board.now.fan + " turns a minute" }
            }
        }
    }
}
