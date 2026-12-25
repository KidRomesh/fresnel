/* A thin slider. Drag it, click anywhere on it, use the wheel or the arrow
   keys. */
import QtQuick
import QtQuick.Layouts

MouseArea {
    id: slide
    required property Item tone
    property real value: 0
    property real most: 100
    property real step: 5
    property string about
    signal wanted(real to)
    // Let go: this is the one to keep.
    signal settled()

    Layout.fillWidth: true
    implicitHeight: 34
    hoverEnabled: true
    activeFocusOnTab: true
    preventStealing: true
    cursorShape: Qt.PointingHandCursor
    Accessible.role: Accessible.Slider
    Accessible.name: about + " " + Math.round(value)
    Accessible.onIncreaseAction: ask(value + step)
    Accessible.onDecreaseAction: ask(value - step)

    function ask(to) {
        wanted(Math.max(0, Math.min(most, to)));
        calm.restart();
    }
    function at(x) {
        ask(most * (x - knob.width / 2) / Math.max(1, width - knob.width));
    }
    Timer {
        id: calm
        interval: 350
        onTriggered: slide.settled()
    }
    onPressed: mouse => at(mouse.x)
    onPositionChanged: mouse => {
        if (pressed) at(mouse.x);
    }
    Keys.onRightPressed: ask(value + step)
    Keys.onUpPressed: ask(value + step)
    Keys.onLeftPressed: ask(value - step)
    Keys.onDownPressed: ask(value - step)
    property real wheeled: 0
    onWheel: wheel => {
        wheeled += wheel.angleDelta.y;
        while (Math.abs(wheeled) >= 120) {
            const by = wheeled > 0 ? 1 : -1;
            wheeled -= by * 120;
            ask(value + by * step);
        }
    }
    Rectangle {
        anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter }
        height: 3
        radius: 1.5
        color: Qt.alpha(slide.tone.ink, 0.22)
        Rectangle {
            width: knob.x + knob.width / 2
            height: parent.height
            radius: 1.5
            color: slide.tone.lit
        }
    }
    Rectangle {
        id: knob
        anchors.verticalCenter: parent.verticalCenter
        x: (slide.width - width) * Math.max(0, Math.min(1, slide.most > 0 ? slide.value / slide.most : 0))
        width: 14
        height: 14
        radius: 7
        color: slide.tone.lit
        scale: slide.pressed || slide.activeFocus ? 1.25 : slide.containsMouse ? 1.12 : 1
        Behavior on scale { NumberAnimation { duration: 120 } }
    }
}
