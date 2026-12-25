/* Something that can't be taken back asks once more. */
import QtQuick

Entry {
    id: sure
    property bool asked: false
    signal yes()
    word: asked ? "Click again" : ""
    active: asked
    onClicked: {
        if (asked) {
            asked = false;
            yes();
        } else {
            asked = true;
            back.restart();
        }
    }
    Timer {
        id: back
        interval: 4000
        onTriggered: sure.asked = false
    }
}
