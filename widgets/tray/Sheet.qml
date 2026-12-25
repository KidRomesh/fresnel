/* What hangs below an icon: one large thing, then plain lines. Lines can
   unfold, one at a time; what gets too long scrolls. */
import QtQuick
import QtQuick.Layouts
import QtQuick.Window
import org.kde.kirigami as Kirigami

Item {
    id: sheet
    required property Item tone
    default property alias lines: list.data
    // The name of the line that is unfolded.
    property string unfolded: ""

    // The one large thing, where it is words and not a number.
    component Title: Text {
        required property Item tone
        Layout.fillWidth: true
        color: tone.ink
        font.pixelSize: 16
        font.weight: Font.Medium
        textFormat: Text.PlainText
        elide: Text.ElideRight
    }
    component Under: Text {
        required property Item tone
        Layout.fillWidth: true
        color: tone.ink
        opacity: 0.7
        font.pixelSize: 12
        textFormat: Text.PlainText
        elide: Text.ElideRight
    }

    readonly property real most: Math.round((Screen.height > 0 ? Screen.height : 900) * 0.72)
    implicitWidth: Kirigami.Units.gridUnit * 19 - 12
    implicitHeight: Math.min(most, list.implicitHeight + 16)
    Layout.minimumWidth: implicitWidth
    Layout.maximumWidth: implicitWidth
    Layout.minimumHeight: implicitHeight
    Layout.maximumHeight: implicitHeight

    Flickable {
        id: roll
        anchors { fill: parent; topMargin: 8; bottomMargin: 8 }
        contentHeight: list.implicitHeight
        interactive: contentHeight > height + 1
        boundsBehavior: Flickable.StopAtBounds
        clip: true
        ColumnLayout {
            id: list
            x: 10
            width: roll.width - 20
            spacing: 0
        }
    }
    // Shows that there is more, and where you are.
    Rectangle {
        visible: roll.interactive
        anchors { right: parent.right; rightMargin: -1 }
        width: 3
        radius: 1.5
        color: Qt.alpha(sheet.tone.ink, 0.35)
        height: Math.max(24, roll.height * roll.visibleArea.heightRatio)
        y: roll.y + roll.visibleArea.yPosition * roll.height
    }
}
