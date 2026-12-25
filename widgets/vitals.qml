/* Vitals: slides out of the right edge. It reads the machine only while the
   cursor is on it, and never wakes a sleeping graphics card. */
import QtQuick
import QtQuick.Layouts
import QtQuick.Shapes
import QtQuick.Window
import org.kde.kirigami as Kirigami
import org.kde.plasma.components as PC
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasma5support as P5Support
import org.kde.plasma.plasmoid

PlasmoidItem {
    id: root

    readonly property string command: "'" + "@FRESNEL@".replace(/'/g, "'\\''") + "' vitals"
    property var now: ({ host: "", cpu: {}, gpu: { state: "none" }, mem: {}, battery: {} })
    property real load: 0
    property var last: null
    property bool looking: false

    readonly property color accent: Kirigami.Theme.highlightColor
    // The accent itself can be as dark as the glass; these always stand out.
    readonly property color first: turned(0)
    readonly property color second: turned(0.18)
    readonly property color third: turned(-0.24)
    readonly property bool gpuOn: now.gpu.state === "on"
    readonly property real gpuTemp: gpuOn ? now.gpu.temp ?? 0 : 0
    readonly property bool gpuHotter: gpuTemp > (now.cpu.temp ?? 0)

    function turned(by) {
        const light = Kirigami.Theme.textColor.hslLightness > 0.5;
        return Qt.hsla((Math.max(0, accent.hslHue) + by + 1) % 1, 0.6, light ? 0.74 : 0.36, 1);
    }
    function look() {
        if (shell.connectedSources.length === 0) {
            shell.connectSource(command);
        }
    }
    // Rows you put away in the app.
    property var hidden: []
    Teller {
        id: teller
        program: "@FRESNEL@"
        visible: false
        tick: Plasmoid.configuration.tick ?? 0
        onStateChanged: root.hidden = state.vitals_hide ?? []
    }
    // Like a bike when you turn the key: everything sweeps up once and falls
    // back to what is true. The numbers never lie.
    property real rev: 0
    SequentialAnimation {
        id: ignition
        NumberAnimation { target: root; property: "rev"; to: 1; duration: 520; easing.type: Easing.InOutCubic }
        PauseAnimation { duration: 90 }
        NumberAnimation { target: root; property: "rev"; to: 0; duration: 780; easing.type: Easing.InOutQuad }
    }
    onLookingChanged: {
        if (looking) {
            if (Kirigami.Units.longDuration > 1) {
                ignition.restart();
            }
            last = null;
            look();
        }
    }

    Plasmoid.backgroundHints: PlasmaCore.Types.NoBackground
    preferredRepresentation: fullRepresentation
    toolTipMainText: ""
    toolTipSubText: ""

    // The whole panel counts, its rim at the very edge of the screen too.
    HoverHandler {
        parent: root.Window.window?.contentItem ?? root
        onHoveredChanged: root.looking = hovered
    }
    Timer {
        // The first two looks come close together: load is the difference.
        interval: root.last === null || root.last.first ? 250 : 1500
        running: root.looking
        repeat: true
        onTriggered: root.look()
    }
    P5Support.DataSource {
        id: shell
        engine: "executable"
        onNewData: (source, data) => {
            disconnectSource(source);
            let v;
            try {
                v = JSON.parse(data.stdout);
            } catch (error) {
                return;
            }
            const was = root.last;
            if (was !== null && v.cpu.total > was.total) {
                root.load = 100 * (v.cpu.busy - was.busy) / (v.cpu.total - was.total);
            }
            root.last = { busy: v.cpu.busy, total: v.cpu.total, first: was === null };
            root.now = v;
        }
    }

    fullRepresentation: ColumnLayout {
        id: sheet
        readonly property int side: Math.max(120, Math.min(width, 170))
        spacing: Kirigami.Units.smallSpacing
        Layout.preferredWidth: 164
        Layout.minimumHeight: implicitHeight
        Layout.preferredHeight: implicitHeight
        Layout.maximumHeight: implicitHeight

        component Ring: Shape {
            id: ring
            property real value: 0
            property real reach: 60
            property color tone: root.first
            anchors.fill: parent
            preferredRendererType: Shape.CurveRenderer
            Behavior on value {
                enabled: root.looking
                NumberAnimation { duration: 500; easing.type: Easing.OutCubic }
            }
            ShapePath {
                strokeWidth: 5
                strokeColor: Qt.alpha(ring.tone, 0.2)
                fillColor: "transparent"
                capStyle: ShapePath.RoundCap
                PathAngleArc {
                    centerX: ring.width / 2
                    centerY: ring.height / 2
                    radiusX: ring.reach
                    radiusY: ring.reach
                    startAngle: 135
                    sweepAngle: 270
                }
            }
            ShapePath {
                strokeWidth: 5
                strokeColor: ring.tone
                fillColor: "transparent"
                capStyle: ShapePath.RoundCap
                PathAngleArc {
                    centerX: ring.width / 2
                    centerY: ring.height / 2
                    radiusX: ring.reach
                    radiusY: ring.reach
                    startAngle: 135
                    sweepAngle: 270 * Math.max(0.004, root.rev, Math.min(1, ring.value / 100))
                }
            }
        }
        component Line: RowLayout {
            property alias name: name.text
            property alias value: value.text
            property color tone: Kirigami.Theme.textColor
            property bool dim: false
            Layout.fillWidth: true
            Layout.leftMargin: 7
            Layout.rightMargin: 7
            spacing: 6
            Rectangle {
                implicitWidth: 3
                implicitHeight: 12
                radius: 1.5
                color: parent.tone
                opacity: parent.dim ? 0.35 : 1
            }
            PC.Label {
                id: name
                Layout.fillWidth: true
                font.pixelSize: 12
                opacity: 0.75
            }
            PC.Label {
                id: value
                font.pixelSize: 12
                font.features: { "tnum": 1 }
                opacity: parent.dim ? 0.6 : 1
            }
        }

        PC.Label {
            Layout.alignment: Qt.AlignHCenter
            text: root.now.host
            font.pixelSize: 11
            font.letterSpacing: 3
            opacity: 0.7
        }

        Item {
            id: dial
            Layout.alignment: Qt.AlignHCenter
            Layout.preferredWidth: sheet.side
            Layout.preferredHeight: sheet.side * 0.92
            readonly property real reach: width / 2 - 4

            // Heat, as a scale of ticks around everything.
            Repeater {
                model: 41
                Rectangle {
                    required property int index
                    readonly property bool lit: index / 40 <= Math.max(root.rev > 0 ? root.rev : -1, (Math.max(root.now.cpu.temp ?? 0, root.gpuTemp) - 30) / 70)
                    x: dial.width / 2 - width / 2
                    y: dial.width / 2 - dial.reach
                    width: 1.5
                    height: index % 10 === 0 ? 8 : 5
                    radius: 0.75
                    antialiasing: true
                    color: !lit ? Qt.alpha(Kirigami.Theme.textColor, 0.22) : index > 31 ? Kirigami.Theme.negativeTextColor : Kirigami.Theme.textColor
                    transform: Rotation {
                        origin.x: 0.75
                        origin.y: dial.reach
                        angle: -135 + index * 6.75
                    }
                }
            }
            Item {
                width: dial.width
                height: dial.width
                Ring { value: root.load; reach: dial.reach - 15 }
                Ring { value: root.gpuOn ? root.now.gpu.use ?? 0 : 0; reach: dial.reach - 25; tone: root.second }
                Ring { value: root.now.mem.total ? 100 * root.now.mem.used / root.now.mem.total : 0; reach: dial.reach - 35; tone: root.third }
                Column {
                    anchors.centerIn: parent
                    PC.Label {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: root.now.cpu.temp ? Math.round(Math.max(root.now.cpu.temp, root.gpuTemp)) + "°" : "–"
                        font.pixelSize: 26
                        font.weight: Font.Light
                        font.features: { "tnum": 1 }
                    }
                    PC.Label {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: root.gpuHotter ? "graphics" : "processor"
                        font.pixelSize: 10
                        opacity: 0.7
                    }
                }
            }
        }

        Line {
            name: "Processor"
            value: Math.round(root.load) + "%"
            tone: root.first
        }
        Line {
            visible: root.now.gpu.state !== "none" && !root.hidden.includes("graphics")
            name: "Graphics"
            value: root.gpuOn ? Math.round(root.now.gpu.use ?? 0) + "%" : "asleep"
            tone: root.second
            dim: !root.gpuOn
        }
        Line {
            visible: !root.hidden.includes("memory")
            name: "Memory"
            value: root.now.mem.total ? (root.now.mem.used / 1073741824).toFixed(1) + " GB" : "–"
            tone: root.third
        }
        Line {
            visible: (root.now.fan ?? -1) >= 0 && !root.hidden.includes("fan")
            name: "Fan"
            value: root.now.fan > 0 ? root.now.fan + " rpm" : "silent"
        }
        Line {
            visible: root.now.battery.level !== undefined && !root.hidden.includes("battery")
            name: root.now.battery.charging ? "Charging" : "Battery"
            value: root.now.battery.level + "%"
            tone: (root.now.battery.level ?? 100) <= 20 ? Kirigami.Theme.negativeTextColor : Kirigami.Theme.textColor
        }
    }
}
