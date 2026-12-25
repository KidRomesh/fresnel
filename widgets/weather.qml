/* The weather on frosted glass: now, and the four days after.
   Asks at most every half hour, and only while it is there to be seen. */
import QtQuick
import QtQuick.Effects
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid

PlasmoidItem {
    id: root

    property var now: null
    property bool failed: false
    property real asked: 0

    Plasmoid.backgroundHints: PlasmaCore.Types.NoBackground
    preferredRepresentation: fullRepresentation

    function look() {
        asked = Date.now();
        teller.ask(["weather"], out => {
            failed = out === null;
            if (out !== null) now = JSON.parse(out);
        });
    }
    Component.onCompleted: look()
    Teller {
        id: teller
        program: "@FRESNEL@"
        tick: Plasmoid.configuration.tick ?? 0
        onTickChanged: root.look()
        onMinute: if (Date.now() - root.asked > (root.failed ? 5 : 30) * 60000) root.look()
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

        // Icon themes draw clouds white; on light glass they need a shadow.
        component Sign: Kirigami.Icon {
            layer.enabled: frost.ground.hslLightness > 0.5
            layer.effect: MultiEffect {
                shadowEnabled: true
                shadowColor: frost.ink
                shadowOpacity: 0.75
                shadowBlur: 0.25
                shadowVerticalOffset: 1
            }
        }

        Frost {
            id: frost
            anchors.fill: parent
            look: teller.state
        }
        Word {
            visible: root.now === null
            anchors.centerIn: parent
            width: parent.width - 40
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            font.pixelSize: 14
            text: root.failed ? "No weather yet. Trying again when the internet is back." : "Looking outside…"
        }
        ColumnLayout {
            visible: root.now !== null
            anchors { fill: parent; margins: 18; topMargin: 14; bottomMargin: 14 }
            spacing: 4

            RowLayout {
                Layout.fillWidth: true
                spacing: 12
                Word {
                    font.pixelSize: 46
                    font.weight: Font.Light
                    text: (root.now?.temp ?? "") + "°"
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 1
                    Word {
                        Layout.fillWidth: true
                        font.pixelSize: 15
                        font.weight: Font.DemiBold
                        fontSizeMode: Text.HorizontalFit
                        minimumPixelSize: 10
                        text: root.now?.text ?? ""
                    }
                    Word {
                        Layout.fillWidth: true
                        font.pixelSize: 13
                        opacity: 0.8
                        text: root.now?.place ?? ""
                    }
                }
                Sign {
                    Layout.preferredWidth: 48
                    Layout.preferredHeight: 48
                    source: root.now?.icon ?? ""
                }
            }
            Word {
                Layout.fillWidth: true
                opacity: 0.8
                fontSizeMode: Text.HorizontalFit
                minimumPixelSize: 9
                text: root.now ? "Feels " + root.now.feels + "° · " + root.now.humidity + "% humid · " + root.now.wind + " km/h" : ""
            }
            Item { Layout.fillHeight: true }
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 1
                color: Qt.alpha(frost.ink, 0.14)
            }
            Row {
                id: week
                Layout.fillWidth: true
                Layout.topMargin: 4
                Repeater {
                    model: (root.now?.days ?? []).slice(1, 5)
                    ColumnLayout {
                        id: day
                        required property var modelData
                        width: week.width / 4
                        spacing: 1
                        Word {
                            Layout.alignment: Qt.AlignHCenter
                            opacity: 0.8
                            // The place's own calendar day, wherever this computer is.
                            text: Qt.locale().dayName(new Date((day.modelData.at + root.now.offset) * 1000).getUTCDay(), Locale.ShortFormat)
                        }
                        Sign {
                            Layout.alignment: Qt.AlignHCenter
                            Layout.preferredWidth: 22
                            Layout.preferredHeight: 22
                            source: day.modelData.icon
                        }
                        Word {
                            Layout.alignment: Qt.AlignHCenter
                            text: day.modelData.high + "° " + day.modelData.low + "°"
                        }
                    }
                }
            }
        }
    }
}
