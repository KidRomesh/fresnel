/* A large number. Press it and a slider comes out below; the wheel and the
   arrow keys work on it right away. */
import QtQuick
import QtQuick.Layouts

ColumnLayout {
    id: figure
    required property Item tone
    property int value: 0
    property int most: 100
    property string about
    property bool open: false
    // What stands at the other end of the line.
    default property alias beside: row.data
    signal wanted(int to)

    function ask(to) {
        wanted(Math.max(0, Math.min(Math.max(most, value), Math.round(to))));
    }
    Layout.fillWidth: true
    spacing: 0
    RowLayout {
        id: row
        Layout.fillWidth: true
        MouseArea {
            id: digits
            implicitWidth: big.implicitWidth + 26
            implicitHeight: big.implicitHeight
            Layout.fillWidth: true
            hoverEnabled: true
            activeFocusOnTab: true
            cursorShape: Qt.PointingHandCursor
            Accessible.role: Accessible.SpinBox
            Accessible.name: figure.about + " " + figure.value
            Accessible.description: "Press for a slider"
            Accessible.onPressAction: figure.open = !figure.open
            Accessible.onIncreaseAction: figure.ask(figure.value + 5)
            Accessible.onDecreaseAction: figure.ask(figure.value - 5)
            onClicked: figure.open = !figure.open
            Keys.onReturnPressed: figure.open = !figure.open
            Keys.onSpacePressed: figure.open = !figure.open
            Keys.onUpPressed: figure.ask(figure.value + 5)
            Keys.onDownPressed: figure.ask(figure.value - 5)
            property real wheeled: 0
            onWheel: wheel => {
                wheeled += wheel.angleDelta.y;
                while (Math.abs(wheeled) >= 120) {
                    const by = wheeled > 0 ? 1 : -1;
                    wheeled -= by * 120;
                    figure.ask(figure.value + 5 * by);
                }
            }
            Text {
                id: big
                text: figure.value
                color: digits.containsMouse || digits.activeFocus ? figure.tone.lit : figure.tone.ink
                font.pixelSize: 46
                font.weight: Font.Light
                font.features: { "tnum": 1 }
            }
            // Says that there is more to it.
            Text {
                anchors { left: big.right; leftMargin: 10; verticalCenter: big.verticalCenter }
                text: "›"
                rotation: figure.open ? -90 : 90
                color: figure.tone.ink
                opacity: 0.7
                font.pixelSize: 20
            }
        }
    }
    Slide {
        visible: figure.open
        tone: figure.tone
        about: figure.about
        value: figure.value
        most: figure.most
        onWanted: to => figure.ask(to)
    }
}
