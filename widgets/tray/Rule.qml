import QtQuick
import QtQuick.Layouts
Rectangle {
    required property Item tone
    Layout.fillWidth: true
    Layout.topMargin: 8
    Layout.bottomMargin: 6
    implicitHeight: 1
    color: Qt.alpha(tone.ink, 0.16)
}
