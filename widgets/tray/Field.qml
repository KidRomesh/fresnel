/* A place to type in. */
import QtQuick
import QtQuick.Layouts

Rectangle {
    id: field
    required property Item tone
    property string hint
    property bool secret: false
    property bool shown: false
    property bool grab: true
    // A list that wants the arrow keys and Enter while you type.
    property Item list: null
    property alias text: input.text
    // The word at the end; Enter does the same.
    property string act
    signal sent(string text)

    Layout.fillWidth: true
    implicitHeight: 36
    radius: 10
    color: Qt.alpha(tone.ink, 0.1)
    border.width: input.activeFocus ? 1 : 0
    border.color: Qt.alpha(tone.lit, 0.6)
    RowLayout {
        anchors { fill: parent; leftMargin: 12; rightMargin: 12 }
        spacing: 12
        TextInput {
            id: input
            Layout.fillWidth: true
            echoMode: field.secret && !field.shown ? TextInput.Password : TextInput.Normal
            inputMethodHints: field.secret ? Qt.ImhSensitiveData | Qt.ImhNoPredictiveText | Qt.ImhNoAutoUppercase : Qt.ImhNone
            color: field.tone.ink
            selectionColor: Qt.alpha(field.tone.lit, 0.4)
            selectByMouse: true
            activeFocusOnTab: true
            font.pixelSize: 14
            clip: true
            Accessible.name: field.hint
            Component.onCompleted: if (field.grab) forceActiveFocus()
            Keys.forwardTo: field.list ? [field.list] : []
            onAccepted: if (text !== "") field.sent(text)
            Text {
                anchors.fill: parent
                verticalAlignment: Text.AlignVCenter
                visible: input.text === ""
                text: field.hint
                color: field.tone.ink
                opacity: 0.6
                font.pixelSize: 13
                elide: Text.ElideRight
            }
        }
        Repeater {
            model: (field.secret ? [field.shown ? "Hide" : "Show"] : []).concat(field.act ? [field.act] : [])
            MouseArea {
                id: end
                required property string modelData
                implicitWidth: label.implicitWidth
                implicitHeight: 36
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                Accessible.role: Accessible.Button
                Accessible.name: modelData
                Accessible.onPressAction: clicked(null)
                onClicked: {
                    if (modelData === field.act) {
                        if (input.text !== "") field.sent(input.text);
                    } else {
                        field.shown = !field.shown;
                    }
                }
                Text {
                    id: label
                    anchors.centerIn: parent
                    text: end.modelData
                    color: end.containsMouse ? field.tone.lit : field.tone.ink
                    font.pixelSize: 12
                    font.weight: Font.Medium
                }
            }
        }
    }
}
