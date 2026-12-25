/* One line of a sheet: a name, a word about it, and maybe something to do. */
import QtQuick
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

MouseArea {
    id: entry
    required property Item tone
    property string name
    property string word
    // A second, smaller line.
    property string more
    property string picture
    // A word of its own to click, at the end of the line.
    property string act
    // A switch at the end of the line; flipping it is acted() too.
    property bool flips: false
    property bool on: false
    property bool active: flips && on
    // Something is on its way.
    property bool busy: false
    // More hides under this line.
    property bool folds: false
    property bool open: false
    // Where the arrow keys are.
    property bool marked: false
    // Does the wheel change this line? If not, it scrolls the sheet.
    property bool rolls: false
    signal rolled(int by)
    signal acted()
    signal fold()

    Layout.fillWidth: true
    implicitHeight: more ? 50 : 36
    hoverEnabled: true
    activeFocusOnTab: true
    cursorShape: Qt.PointingHandCursor
    Accessible.role: Accessible.Button
    Accessible.name: [name, flips ? (on ? "on" : "off") : "", word, more].filter(t => t).join(", ")
    Accessible.onPressAction: clicked(null)
    // Without anything to unfold, the whole line is the switch.
    onClicked: if (flips && !folds) acted()
    Keys.onReturnPressed: clicked(null)
    Keys.onSpacePressed: clicked(null)
    Keys.onUpPressed: event => {
        event.accepted = rolls;
        if (rolls) rolled(1);
    }
    Keys.onDownPressed: event => {
        event.accepted = rolls;
        if (rolls) rolled(-1);
    }
    property real wheeled: 0
    onWheel: wheel => {
        wheel.accepted = rolls;
        if (!rolls) return;
        wheeled += wheel.angleDelta.y;
        while (Math.abs(wheeled) >= 120) {
            const by = wheeled > 0 ? 1 : -1;
            wheeled -= by * 120;
            rolled(by);
        }
    }
    // Where you are, for the mouse and for the Tab key alike.
    Rectangle {
        anchors { fill: parent; leftMargin: -8; rightMargin: -8 }
        radius: 9
        color: Qt.alpha(entry.tone.ink, entry.containsMouse || entry.activeFocus ? 0.07 : entry.marked ? 0.1 : 0)
        border.width: entry.activeFocus ? 1 : 0
        border.color: Qt.alpha(entry.tone.lit, 0.6)
    }
    RowLayout {
        anchors.fill: parent
        spacing: 10
        Kirigami.Icon {
            visible: entry.picture !== ""
            Layout.preferredWidth: 18
            Layout.preferredHeight: 18
            roundToIconSize: false
            source: entry.picture ? Qt.resolvedUrl("icons/fresnel-" + entry.picture + ".svg") : ""
            isMask: true
            color: entry.active ? entry.tone.lit : entry.tone.ink
        }
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 1
            Text {
                Layout.fillWidth: true
                text: entry.name
                color: entry.active ? entry.tone.lit : entry.tone.ink
                elide: Text.ElideRight
                textFormat: Text.PlainText
                font.pixelSize: 14
                font.weight: entry.active ? Font.Medium : Font.Normal
            }
            Text {
                Layout.fillWidth: true
                visible: entry.more !== ""
                text: entry.more
                color: entry.tone.ink
                opacity: 0.68
                elide: Text.ElideRight
                textFormat: Text.PlainText
                font.pixelSize: 12
            }
        }
        Text {
            visible: text !== ""
            text: entry.busy ? "…" : entry.word
            color: entry.active ? entry.tone.lit : entry.tone.ink
            opacity: entry.active ? 1 : 0.68
            textFormat: Text.PlainText
            font.pixelSize: 12
            font.features: { "tnum": 1 }
        }
        MouseArea {
            id: doer
            visible: entry.act !== "" && !entry.busy
            Layout.fillHeight: true
            implicitWidth: verb.implicitWidth + 4
            hoverEnabled: true
            activeFocusOnTab: true
            cursorShape: Qt.PointingHandCursor
            Accessible.role: Accessible.Button
            Accessible.name: entry.act + " " + entry.name
            Accessible.onPressAction: entry.acted()
            Keys.onReturnPressed: entry.acted()
            Keys.onSpacePressed: entry.acted()
            onClicked: entry.acted()
            Text {
                id: verb
                anchors.centerIn: parent
                text: entry.act
                color: doer.containsMouse || doer.activeFocus ? entry.tone.lit : entry.tone.ink
                font.pixelSize: 12
                font.weight: Font.Medium
                font.underline: doer.containsMouse || doer.activeFocus
                textFormat: Text.PlainText
            }
        }
        Flip {
            visible: entry.flips
            tone: entry.tone
            on: entry.on
            about: entry.name
            onFlipped: entry.acted()
        }
        MouseArea {
            visible: entry.folds
            Layout.fillHeight: true
            implicitWidth: 16
            cursorShape: Qt.PointingHandCursor
            Accessible.role: Accessible.Button
            Accessible.name: (entry.open ? "Less about " : "More about ") + entry.name
            Accessible.onPressAction: entry.fold()
            onClicked: entry.fold()
            Text {
                anchors.centerIn: parent
                text: "›"
                rotation: entry.open ? -90 : 90
                color: entry.tone.ink
                opacity: 0.7
                font.pixelSize: 17
            }
        }
    }
}
