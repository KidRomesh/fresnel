/* A frosted sticky note. What you type is kept in a plain text file, so it
   survives restarts and switching Fresnel off. */
import QtQuick
import QtQuick.Layouts
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid

PlasmoidItem {
    id: root

    property bool loaded: false
    property string saved: ""
    signal arrived(string words)

    Plasmoid.backgroundHints: PlasmaCore.Types.NoBackground
    preferredRepresentation: fullRepresentation
    Component.onCompleted: teller.ask(["note"], out => {
        if (out !== null) {
            saved = out;
            loaded = true;
            arrived(out);
        }
    })
    Teller {
        id: teller
        program: "@FRESNEL@"
        tick: Plasmoid.configuration.tick ?? 0
    }

    fullRepresentation: Item {
        id: note
        implicitWidth: 280
        implicitHeight: 220
        // No preferred size: Plasma would grow a widget back to it each time
        // it returns, whatever size you had given it.
        Layout.minimumWidth: 140
        Layout.minimumHeight: 90

        Frost {
            id: frost
            anchors.fill: parent
            look: teller.state
            bright: text.activeFocus
        }

        Flickable {
            id: page
            anchors.fill: parent
            anchors.margins: 16
            contentWidth: width
            contentHeight: Math.max(height, text.implicitHeight)
            clip: true
            boundsBehavior: Flickable.StopAtBounds

            function follow(r) {
                if (contentY >= r.y) contentY = r.y;
                else if (contentY + height <= r.y + r.height) contentY = r.y + r.height - height;
            }

            TextEdit {
                id: text
                width: page.width
                height: page.contentHeight
                enabled: root.loaded
                wrapMode: TextEdit.Wrap
                textFormat: TextEdit.PlainText
                selectByMouse: true
                color: frost.ink
                selectionColor: teller.state.colors.accent
                selectedTextColor: frost.ground
                font.pixelSize: teller.state.note_size ?? 15
                Accessible.name: "Sticky note"
                onCursorRectangleChanged: page.follow(cursorRectangle)
                onTextChanged: if (root.loaded && text.text !== root.saved) keep.restart()
                onActiveFocusChanged: if (!activeFocus && keep.running) keep.save()
                Keys.onEscapePressed: focus = false

                Connections {
                    target: root
                    function onArrived(words) {
                        text.text = words;
                    }
                }
                Text {
                    visible: text.text === "" && root.loaded
                    text: "Write something…"
                    color: Qt.alpha(frost.ink, 0.6)
                    font: text.font
                }
                Timer {
                    id: keep
                    interval: 600
                    onTriggered: save()
                    function save() {
                        stop();
                        // Far more than a note needs, and what one command can carry.
                        const words = text.text.slice(0, 30000);
                        root.saved = words;
                        teller.ask(["note", "save", words]);
                    }
                }
            }
        }
    }
}
