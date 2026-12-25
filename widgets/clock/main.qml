/* The clock. Click it and the day drops down: music, calendar, weather and
   vitals. A card opens large when you click it, and Esc goes back.
   Only the time itself runs while this is closed. */
import QtQuick
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasma5support as P5Support
import org.kde.plasma.plasmoid

PlasmoidItem {
    id: root

    // The names of KDE's own clock settings, so yours come along.
    readonly property var wish: Plasmoid.configuration
    readonly property bool seconds: wish.showSeconds === 2
    property date time: new Date()
    readonly property string clock: {
        let f = Qt.locale().timeFormat(Locale.ShortFormat);
        if (wish.use24hFormat === 0 && !/ap/i.test(f)) {
            f = f.replace(/H+/, "h") + " AP";
        } else if (wish.use24hFormat === 2) {
            f = f.replace(/[\s\u202f]*ap?[\s\u202f]*/i, "").replace(/h+/i, "HH");
        }
        return Qt.formatTime(time, seconds ? f.replace(/mm/, "mm:ss") : f);
    }
    readonly property string day: {
        if (!wish.showDate) return "";
        switch (wish.dateFormat) {
        case "custom": return Qt.locale().toString(time, wish.customDateFormat);
        case "isoDate": return Qt.formatDate(time, "yyyy-MM-dd");
        case "longDate": return Qt.locale().toString(time, Locale.LongFormat).split(clock)[0].trim() || Qt.locale().toString(time, "dddd, d MMMM yyyy");
        default: return Qt.locale().toString(time, Qt.locale().dateFormat(Locale.ShortFormat));
        }
    }

    preferredRepresentation: compactRepresentation
    toolTipMainText: Qt.locale().toString(time, "dddd")
    toolTipSubText: Qt.locale().toString(time, "d MMMM yyyy") + (sky ? "\n" + sky.temp + "° " + sky.text + ", " + sky.place : "")
    hideOnWindowDeactivate: !wish.pin

    // KDE's time source keeps step after sleep and when the clock is set.
    P5Support.DataSource {
        engine: "time"
        connectedSources: ["Local"]
        interval: root.seconds ? 1000 : 60000
        intervalAlignment: root.seconds ? P5Support.Types.NoAlignment : P5Support.Types.AlignToMinute
        onNewData: root.time = new Date()
    }

    // The cloud beside the time. Asked every half hour, and only if you
    // wanted the weather at all.
    property var sky: null
    readonly property bool cloudy: wish.showWeather === true && scout.state.forecast === true
    onCloudyChanged: cloudy ? peek() : sky = null
    onExpandedChanged: if (!root.expanded) scout.look()
    function peek() {
        scout.ask(["weather"], out => {
            if (out !== null && cloudy) sky = JSON.parse(out);
            later.interval = out === null ? 300000 : 1800000;
            later.restart();
        });
    }
    Timer {
        id: later
        onTriggered: if (root.cloudy) root.peek()
    }
    Teller {
        id: scout
        program: "@FRESNEL@"
        visible: false
        tick: root.wish.tick ?? 0
    }

    compactRepresentation: MouseArea {
        id: face
        readonly property bool upright: Plasmoid.formFactor === PlasmaCore.Types.Vertical
        // Below each other where one line has no room, or if you like it so.
        readonly property bool stacked: root.day !== "" && (upright || root.wish.dateDisplayFormat === 2 || root.wish.dateDisplayFormat === 0 && height >= Kirigami.Units.gridUnit * 2.2)
        // As tall as the panel, or as large as you once set it.
        readonly property bool own: !root.wish.autoFontAndSize
        // Your size is meant for a panel of the usual 36; a larger one, larger.
        readonly property real most: Math.min(height, own ? root.wish.fontSize * 96 / 72 * line.height / 100 * (upright ? 1 : Math.max(0.6, height / 28)) : 60)
        readonly property string letters: own && root.wish.fontFamily ? root.wish.fontFamily : Kirigami.Theme.defaultFont.family
        property bool wasOpen: false
        // The same room on both ends.
        readonly property int rim: upright ? 2 : 6

        Layout.minimumWidth: upright ? 0 : all.implicitWidth + 2 * rim
        Layout.maximumWidth: upright ? Infinity : all.implicitWidth + 2 * rim
        Layout.minimumHeight: upright ? all.implicitHeight + 2 * rim : 0
        Layout.maximumHeight: upright ? all.implicitHeight + 2 * rim : Infinity

        activeFocusOnTab: true
        hoverEnabled: true
        Accessible.role: Accessible.Button
        Accessible.name: root.clock + " " + root.day
        Accessible.onPressAction: root.expanded = !root.expanded
        Keys.onReturnPressed: root.expanded = !root.expanded
        Keys.onSpacePressed: root.expanded = !root.expanded
        onPressed: wasOpen = root.expanded
        onClicked: root.expanded = !wasOpen

        FontMetrics {
            id: line
            font.family: face.letters
            font.pixelSize: 100
        }
        component Word: Text {
            property real room: 20
            color: Kirigami.Theme.textColor
            textFormat: Text.PlainText
            font.family: face.letters
            // Older settings count weights another way; those mean normal.
            font.weight: face.own && root.wish.fontWeight >= 100 ? root.wish.fontWeight : Font.Normal
            font.italic: face.own && root.wish.italicText
            font.features: { "tnum": 1 }
            font.pixelSize: Math.max(9, Math.floor(room * 100 / line.height))
            horizontalAlignment: Text.AlignHCenter
            // A panel at the side is only so wide.
            fontSizeMode: face.upright ? Text.HorizontalFit : Text.FixedSize
            minimumPixelSize: 7
            Layout.preferredWidth: face.upright ? face.width : -1
        }
        GridLayout {
            id: all
            anchors.centerIn: parent
            columns: face.upright ? 1 : 2
            rowSpacing: 2
            columnSpacing: words.columnSpacing
            GridLayout {
                id: words
                Layout.alignment: Qt.AlignCenter
                columns: face.stacked ? 1 : 2
                rowSpacing: 0
                // Between them, one space of the same letters.
                columnSpacing: Math.max(4, Math.round(line.advanceWidth(" ") * Math.max(9, Math.floor(face.most * 100 / line.height)) / 100))
                Word {
                    Layout.alignment: Qt.AlignHCenter
                    room: face.upright ? Math.min(32, face.width * 0.42) : face.stacked ? face.most * 0.56 : face.most
                    text: root.clock
                }
                Word {
                    Layout.alignment: Qt.AlignHCenter
                    visible: root.day !== ""
                    room: face.upright ? Math.min(24, face.width * 0.3) : face.stacked ? face.most * 0.44 : face.most
                    text: root.day
                }
            }
            Kirigami.Icon {
                // Its picture has a little air of its own on every side.
                Layout.rightMargin: face.upright ? 0 : -Math.round(size / 8)
                roundToIconSize: false
                readonly property int size: face.upright ? Math.min(22, face.width * 0.6) : Math.round(Math.min(face.height * 0.8, Math.max(16, face.most * 0.95)))
                Layout.alignment: Qt.AlignCenter
                visible: root.sky !== null
                implicitWidth: size
                implicitHeight: size
                source: (root.sky?.icon ?? "weather-few-clouds") + "-symbolic"
                fallback: root.sky?.icon ?? ""
            }
        }
    }

    fullRepresentation: Board {
        time: root.time
        open: root.expanded
        plugins: root.wish.enabledCalendarPlugins ?? []
        firstDay: root.wish.firstDayOfWeek ?? -1
        tick: root.wish.tick ?? 0
        onChoose: list => Plasmoid.configuration.enabledCalendarPlugins = list
    }
}
