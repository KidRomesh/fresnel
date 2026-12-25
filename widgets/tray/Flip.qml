/* A small switch. */
import QtQuick

MouseArea {
    id: flip
    required property Item tone
    property bool on: false
    property string about
    signal flipped()

    implicitWidth: 32
    implicitHeight: 24
    hoverEnabled: true
    activeFocusOnTab: true
    cursorShape: Qt.PointingHandCursor
    Accessible.role: Accessible.CheckBox
    Accessible.name: about
    Accessible.checkable: true
    Accessible.checked: on
    Accessible.onToggleAction: flipped()
    Accessible.onPressAction: flipped()
    Keys.onReturnPressed: flipped()
    Keys.onSpacePressed: flipped()
    onClicked: flipped()
    Rectangle {
        anchors.centerIn: parent
        width: 32
        height: 18
        radius: 9
        color: flip.on ? flip.tone.lit : Qt.alpha(flip.tone.ink, 0.08)
        border.width: flip.activeFocus ? 2 : flip.on ? 0 : 1.5
        border.color: Qt.alpha(flip.tone.ink, flip.containsMouse || flip.activeFocus ? 0.9 : 0.55)
        Behavior on color { ColorAnimation { duration: 140 } }
        Rectangle {
            anchors.verticalCenter: parent.verticalCenter
            x: flip.on ? parent.width - width - 3 : 4
            width: flip.on ? 12 : 10
            height: width
            radius: width / 2
            // The place of the knob says it too, not only the colour.
            color: flip.on ? (flip.tone.ink.hslLightness > 0.5 ? "#12151f" : "#ffffff") : flip.tone.ink
            Behavior on x { enabled: !flip.tone.quick; NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }
        }
    }
}
