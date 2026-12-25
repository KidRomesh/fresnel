/* The sky today: the sun on its way from rise to set, and tonight's moon.
   All worked out on this machine. */
import QtQuick
import QtQuick.Layouts
import QtQuick.Shapes
import QtQuick.Window
import org.kde.kirigami as Kirigami
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid

PlasmoidItem {
    id: root

    property var sky: null
    property real asked: 0
    // Seconds, like everything Fresnel tells us.
    property real clock: Date.now() / 1000

    Plasmoid.backgroundHints: PlasmaCore.Types.NoBackground
    preferredRepresentation: fullRepresentation

    function look() {
        asked = Date.now();
        teller.ask(["sky"], out => {
            if (out !== null) sky = JSON.parse(out);
            clock = Date.now() / 1000;
        });
    }
    function hour(t) {
        return t ? new Date(t * 1000).toLocaleTimeString(Qt.locale(), Locale.ShortFormat) : "–";
    }
    function span(seconds) {
        const m = Math.max(1, Math.round(seconds / 60));
        return m < 60 ? m + " min" : Math.floor(m / 60) + " h " + (m % 60 ? m % 60 + " min" : "");
    }
    readonly property string next: {
        if (!sky) return "";
        if (!sky.sunrise) return sky.day ? "The sun stays up today" : "No sunrise today";
        if (clock < sky.sunrise) return "Sunrise in " + span(sky.sunrise - clock);
        if (clock < sky.sunset) return "Sunset in " + span(sky.sunset - clock);
        return sky.next_sunrise ? "Sunrise in " + span(sky.next_sunrise - clock) : "";
    }
    readonly property string full: {
        if (!sky) return "";
        const days = Math.round((sky.moon.next_full - clock) / 86400);
        return days <= 0 || days >= 29 ? "Full tonight" : days === 1 ? "Full tomorrow" : "Full in " + days + " days";
    }

    Component.onCompleted: look()
    Teller {
        id: teller
        program: "@FRESNEL@"
        tick: Plasmoid.configuration.tick ?? 0
        onTickChanged: root.look()
        onMinute: {
            root.clock = Date.now() / 1000;
            if (Date.now() - root.asked > 30 * 60000) root.look();
        }
    }

    fullRepresentation: Item {
        id: card
        implicitWidth: 280
        implicitHeight: 200
        // No preferred size: Plasma would grow a widget back to it each time
        // it returns, whatever size you had given it.
        Layout.minimumWidth: 240
        Layout.minimumHeight: 180

        component Word: Text {
            color: frost.ink
            font.pixelSize: 12
            textFormat: Text.PlainText
            elide: Text.ElideRight
        }

        Frost {
            id: frost
            anchors.fill: parent
            look: teller.state
        }

        // Everything that moves goes by this one slow clock, and it stops when
        // a window is over the card, or when you chose a still sky.
        readonly property bool wanted: !(teller.state.sky_still ?? false) && Kirigami.Units.longDuration > 1
        readonly property bool alive: wanted && visible && !(watch.item?.covered ?? false)
        readonly property bool pale: frost.ground.hslLightness > 0.5
        readonly property bool night: root.sky !== null && !arc.up
        property real beat: 0
        Timer {
            interval: 66
            repeat: true
            running: card.alive
            onTriggered: card.beat += 0.066
        }
        Loader {
            id: watch
            active: card.wanted
            source: Qt.resolvedUrl("Watch.qml")
        }
        Binding {
            target: watch.item
            property: "area"
            value: Qt.rect(card.Screen.virtualX + frost.at.x, card.Screen.virtualY + frost.at.y, card.width, card.height)
        }

        // Night: stars that twinkle, and now and then one that falls.
        Repeater {
            model: [[0.07, 0.10, 2, 0], [0.16, 0.24, 1.5, 2], [0.24, 0.07, 1.5, 4], [0.33, 0.17, 2.5, 1], [0.42, 0.06, 1.5, 3], [0.52, 0.13, 2, 5], [0.60, 0.05, 1.5, 0.6], [0.69, 0.16, 2, 2.6], [0.78, 0.07, 2.5, 4.4], [0.86, 0.20, 1.5, 1.4], [0.93, 0.10, 2, 3.5], [0.29, 0.28, 1.5, 5.4], [0.71, 0.27, 1.5, 0.2], [0.94, 0.30, 1.5, 2.2], [0.05, 0.36, 1.5, 4.9]]
            Rectangle {
                required property var modelData
                required property int index
                readonly property real wave: 0.5 + 0.5 * Math.sin(card.beat * (1.3 + index % 5 * 0.4) + modelData[3])
                visible: card.night
                x: modelData[0] * card.width
                y: modelData[1] * card.height
                width: modelData[2] + 0.8 * wave
                height: width
                radius: width / 2
                antialiasing: true
                color: card.pale ? teller.state.colors.accent : "#ffffff"
                opacity: 0.12 + 0.78 * wave * wave
            }
        }
        Rectangle {
            id: falling
            property real way: 0
            property real from: 0.2
            visible: way > 0 && way < 1
            x: card.width * from + way * 110
            y: card.height * 0.06 + way * 46
            width: 44
            height: 1.6
            radius: 0.8
            rotation: 22.7
            antialiasing: true
            opacity: Math.sin(Math.PI * way)
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0; color: "transparent" }
                GradientStop { position: 1; color: card.pale ? teller.state.colors.accent : "#ffffff" }
            }
            NumberAnimation on way {
                id: fall
                running: false
                from: 0
                to: 1
                duration: 750
            }
        }
        Timer {
            interval: 3000
            repeat: true
            running: card.alive && card.night
            onTriggered: {
                falling.from = 0.05 + Math.random() * 0.5;
                fall.restart();
                interval = 8000 + Math.random() * 14000;
            }
        }

        // The sun's way over the horizon.
        Item {
            id: arc
            anchors { left: parent.left; right: parent.right; top: parent.top; leftMargin: 28; rightMargin: 28; topMargin: 18 }
            height: card.height * 0.36
            readonly property real reach: width / 2
            readonly property bool up: root.sky !== null && root.sky.sunrise && root.clock >= root.sky.sunrise && root.clock < root.sky.sunset
            readonly property real done: !root.sky?.sunrise ? 0 : Math.max(0, Math.min(1, (root.clock - root.sky.sunrise) / (root.sky.sunset - root.sky.sunrise)))

            component Way: ShapePath {
                property real sweep: 180
                strokeWidth: 2
                fillColor: "transparent"
                capStyle: ShapePath.RoundCap
                PathAngleArc {
                    centerX: arc.reach
                    centerY: arc.height
                    radiusX: arc.reach
                    radiusY: arc.height
                    startAngle: 180
                    sweepAngle: sweep
                }
            }
            Shape {
                anchors.fill: parent
                preferredRendererType: Shape.CurveRenderer
                Way { strokeColor: Qt.alpha(frost.ink, 0.22) }
                Way {
                    strokeColor: arc.up ? teller.state.colors.accent : "transparent"
                    sweep: Math.max(0.5, 180 * arc.done)
                }
            }
            Rectangle {
                y: arc.height
                x: -10
                width: arc.width + 20
                height: 1
                color: Qt.alpha(frost.ink, 0.25)
            }
            Rectangle {
                visible: arc.up
                readonly property real turn: Math.PI * (1 - arc.done)
                x: arc.reach + arc.reach * Math.cos(turn) - 8
                y: arc.height - arc.height * Math.sin(turn) - 8
                width: 16
                height: 16
                radius: 8
                color: "#ffd98a"
                border.width: 3
                border.color: Qt.alpha(card.pale ? "#e09a2b" : "#ffd98a", 0.45)
                Rectangle {
                    anchors.centerIn: parent
                    width: 28 + 5 * Math.sin(card.beat * 1.3)
                    height: width
                    radius: width / 2
                    z: -1
                    color: Qt.alpha("#ffc45e", 0.28)
                }
            }
            Word {
                anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 8 }
                font.pixelSize: 13
                text: root.next
            }
        }
        Word {
            anchors { left: arc.left; leftMargin: -10; top: arc.bottom; topMargin: 6 }
            text: root.hour(root.sky?.sunrise)
        }
        Word {
            anchors { right: arc.right; rightMargin: -10; top: arc.bottom; topMargin: 6 }
            text: root.hour(root.sky?.sunset)
        }

        RowLayout {
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 18; bottomMargin: 16 }
            spacing: 14
            visible: root.sky !== null

            Item {
                id: moon
                readonly property real r: 25
                readonly property real phase: root.sky?.moon.phase ?? 0
                readonly property bool waxing: phase < 0.5
                implicitWidth: 2 * r
                implicitHeight: 2 * r
                // Its glow, breathing with how much of it is lit.
                Shape {
                    id: halo
                    readonly property real span: 1.45 * moon.r
                    x: moon.r - span
                    y: moon.r - span
                    width: 2 * span
                    height: 2 * span
                    opacity: (root.sky?.moon.lit ?? 0) * (0.42 + 0.12 * Math.sin(card.beat * 1.4))
                    preferredRendererType: Shape.CurveRenderer
                    ShapePath {
                        strokeWidth: -1
                        strokeColor: "transparent"
                        fillGradient: RadialGradient {
                            centerX: halo.span
                            centerY: halo.span
                            focalX: centerX
                            focalY: centerY
                            centerRadius: halo.span
                            GradientStop { position: 0.45; color: Qt.alpha(card.pale ? "#eeb04a" : "#ffeebf", 0.5) }
                            GradientStop { position: 1; color: Qt.alpha(card.pale ? "#eeb04a" : "#ffeebf", 0) }
                        }
                        PathAngleArc {
                            centerX: halo.span
                            centerY: halo.span
                            radiusX: halo.span
                            radiusY: halo.span
                            startAngle: 0
                            sweepAngle: 360
                        }
                    }
                }
                Rectangle {
                    anchors.fill: parent
                    radius: moon.r
                    color: Qt.alpha("#10131c", 0.55)
                    border.width: 1
                    border.color: Qt.alpha(frost.ink, card.pale ? 0.35 : 0.15)
                }
                Shape {
                    anchors.fill: parent
                    preferredRendererType: Shape.CurveRenderer
                    // Light grows from the right, seen from the north; from the left in the south.
                    transform: Scale { origin.x: moon.r; xScale: moon.waxing !== (root.sky?.south ?? false) ? 1 : -1 }
                    ShapePath {
                        strokeWidth: -1
                        strokeColor: "transparent"
                        fillColor: card.pale ? "#f7e6b0" : "#f3eee0"
                        PathSvg {
                            path: {
                                const r = moon.r, c = Math.cos(2 * Math.PI * moon.phase), rx = Math.max(0.01, r * Math.abs(c));
                                return `M ${r} 0 A ${r} ${r} 0 0 1 ${r} ${2 * r} A ${rx} ${r} 0 0 ${c > 0 ? 0 : 1} ${r} 0 Z`;
                            }
                        }
                    }
                }
                // Its seas, so it reads as the moon.
                Repeater {
                    model: [[17, 13, 6], [30, 11, 4.5], [14, 25, 5], [33, 21, 4], [25, 37, 3]]
                    Rectangle {
                        required property var modelData
                        x: modelData[0] - modelData[2]
                        y: modelData[1] - modelData[2]
                        width: 2 * modelData[2]
                        height: width
                        radius: modelData[2]
                        color: Qt.rgba(0.35, 0.35, 0.42, card.pale ? 0.24 : 0.16)
                    }
                }
                // Clouds drifting across it.
                Item {
                    id: air
                    x: -13
                    width: 2 * moon.r + 26
                    height: 2 * moon.r + 6
                    visible: card.wanted
                    Repeater {
                        // Height, width, where it starts, seconds to cross.
                        model: [[31, 38, 0.3, 14], [9, 25, 0.8, 19]]
                        Item {
                            id: cloud
                            required property var modelData
                            readonly property real way: (card.beat / modelData[3] + modelData[2]) % 1
                            readonly property color tone: card.pale ? "#93a0bb" : "#7f8db3"
                            x: way * (air.width - width)
                            y: modelData[0]
                            width: modelData[1]
                            height: width * 0.42
                            // One flat shape, so the puffs don't show through each other.
                            layer.enabled: true
                            layer.smooth: true
                            opacity: 0.88 * Math.min(1, 4.5 * way, 4.5 * (1 - way))
                            Rectangle {
                                anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
                                height: cloud.height * 0.5
                                radius: height / 2
                                antialiasing: true
                                color: cloud.tone
                            }
                            Rectangle {
                                x: cloud.width * 0.18
                                y: cloud.height * 0.26
                                width: cloud.height * 0.66
                                height: width
                                radius: width / 2
                                antialiasing: true
                                color: cloud.tone
                            }
                            Rectangle {
                                x: cloud.width * 0.42
                                width: cloud.height * 0.92
                                height: width
                                radius: width / 2
                                antialiasing: true
                                color: cloud.tone
                            }
                        }
                    }
                }
            }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2
                Word {
                    Layout.fillWidth: true
                    font.pixelSize: 15
                    font.weight: Font.DemiBold
                    fontSizeMode: Text.HorizontalFit
                    minimumPixelSize: 10
                    text: root.sky?.moon.name ?? ""
                }
                Word {
                    Layout.fillWidth: true
                    opacity: 0.8
                    maximumLineCount: 2
                    text: Math.round(100 * (root.sky?.moon.lit ?? 0)) + "% lit" + (friend.shown ? "\n" : "   ·   ") + root.full
                }
            }
            // Room for the one below.
            Item {
                visible: friend.shown
                implicitWidth: friend.paintedWidth - 6
                implicitHeight: 1
            }
        }

        // Somebody of yours beside the moon: any GIF or picture.
        AnimatedImage {
            id: friend
            readonly property bool shown: status === Image.Ready
            anchors { right: parent.right; bottom: parent.bottom; rightMargin: 12; bottomMargin: 8 }
            width: card.width * 0.36
            height: card.height * 0.64 - 58
            horizontalAlignment: Image.AlignRight
            verticalAlignment: Image.AlignBottom
            fillMode: Image.PreserveAspectFit
            asynchronous: true
            cache: false
            visible: shown
            source: teller.state.sky_picture ? "file://" + teller.state.sky_picture.split("/").map(encodeURIComponent).join("/") : ""
            paused: !card.alive
        }
    }
}
