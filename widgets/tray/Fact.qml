/* A small fact: what, and how much. The value can be marked and copied. */
import QtQuick
import QtQuick.Layouts

RowLayout {
    id: fact
    required property Item tone
    property string what
    property string value
    Layout.fillWidth: true
    spacing: 12
    Text {
        Layout.alignment: Qt.AlignTop
        Layout.preferredWidth: 118
        text: fact.what
        color: fact.tone.ink
        opacity: 0.68
        font.pixelSize: 12
        wrapMode: Text.WordWrap
        textFormat: Text.PlainText
    }
    TextEdit {
        Layout.fillWidth: true
        text: fact.value
        color: fact.tone.ink
        selectionColor: Qt.alpha(fact.tone.lit, 0.4)
        font.pixelSize: 12
        readOnly: true
        selectByMouse: true
        wrapMode: TextEdit.WrapAtWordBoundaryOrAnywhere
        textFormat: TextEdit.PlainText
        Accessible.name: fact.what + ", " + fact.value
    }
}
