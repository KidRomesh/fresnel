/* The sky today: the sun on its way from rise to set, and tonight's moon.
   All worked out on this machine. */
import QtQuick
import QtQuick.Layouts
import QtQuick.Shapes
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
                border.color: Qt.alpha("#ffd98a", 0.35)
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
                Rectangle {
                    anchors.fill: parent
                    radius: moon.r
                    color: Qt.alpha("#10131c", 0.55)
                    border.width: 1
                    border.color: Qt.alpha(frost.ink, 0.15)
                }
                Shape {
                    anchors.fill: parent
                    preferredRendererType: Shape.CurveRenderer
                    // Light grows from the right, seen from the north; from the left in the south.
                    transform: Scale { origin.x: moon.r; xScale: moon.waxing !== (root.sky?.south ?? false) ? 1 : -1 }
                    ShapePath {
                        strokeWidth: -1
                        strokeColor: "transparent"
                        fillColor: "#f3eee0"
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
                        color: Qt.rgba(0.35, 0.35, 0.42, 0.16)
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
                    text: root.sky?.moon.name ?? ""
                }
                Word {
                    Layout.fillWidth: true
                    opacity: 0.8
                    text: Math.round(100 * (root.sky?.moon.lit ?? 0)) + "% lit   ·   " + root.full
                }
            }
        }
    }
}
