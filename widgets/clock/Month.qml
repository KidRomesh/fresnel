/* A month, six weeks tall so nothing jumps when you turn the page. */
import QtQuick
import QtQuick.Layouts

GridLayout {
    id: grid

    property date time: new Date()
    property date first: new Date(time.getFullYear(), time.getMonth(), 1)
    property date chosen: time
    // -1 is what your country does.
    property int firstDay: -1
    property color ink
    property color accent
    property color lit
    // Days with something on them, as "2026-11-25" (months from 0).
    property var marks: []
    property bool pick: false

    readonly property int starts: firstDay >= 0 && firstDay < 7 ? firstDay : Qt.locale().firstDayOfWeek % 7
    readonly property int lead: (first.getDay() - starts + 7) % 7
    readonly property bool isNow: first.getFullYear() === time.getFullYear() && first.getMonth() === time.getMonth()

    function key(d) {
        return d.getFullYear() + "-" + d.getMonth() + "-" + d.getDate();
    }
    function turn(by) {
        first = new Date(first.getFullYear(), first.getMonth() + by, 1);
    }
    function today() {
        first = new Date(time.getFullYear(), time.getMonth(), 1);
        chosen = time;
    }

    columns: 7
    rowSpacing: 1
    columnSpacing: 0
    uniformCellWidths: true

    Repeater {
        model: 7
        Text {
            required property int index
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            text: Qt.locale().standaloneDayName((grid.starts + index) % 7, Locale.NarrowFormat)
            color: grid.ink
            opacity: 0.6
            font.pixelSize: 11
        }
    }
    Repeater {
        model: 42
        Item {
            id: cell
            required property int index
            readonly property date day: new Date(grid.first.getFullYear(), grid.first.getMonth(), 1 - grid.lead + index)
            readonly property bool mine: day.getMonth() === grid.first.getMonth()
            readonly property bool now: grid.key(day) === grid.key(grid.time)
            readonly property bool picked: grid.pick && !now && grid.key(day) === grid.key(grid.chosen)
            Layout.fillWidth: true
            implicitHeight: 27
            Rectangle {
                anchors.centerIn: parent
                width: 27
                height: 27
                radius: 13.5
                visible: cell.now || cell.picked || touch.containsMouse
                color: cell.now ? grid.accent : Qt.alpha(grid.ink, cell.picked ? 0.2 : 0.1)
            }
            Text {
                anchors.centerIn: parent
                text: cell.day.getDate()
                color: cell.now ? grid.lit : grid.ink
                opacity: cell.mine || cell.now ? 1 : 0.4
                font.pixelSize: 13
                font.weight: cell.now ? Font.DemiBold : Font.Normal
                font.features: { "tnum": 1 }
            }
            Rectangle {
                anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 2 }
                width: 4
                height: 4
                radius: 2
                visible: grid.marks.includes(grid.key(cell.day))
                color: cell.now ? grid.lit : grid.accent
            }
            MouseArea {
                id: touch
                anchors.fill: parent
                enabled: grid.pick
                hoverEnabled: grid.pick
                onClicked: {
                    grid.chosen = cell.day;
                    if (!cell.mine) grid.first = new Date(cell.day.getFullYear(), cell.day.getMonth(), 1);
                }
            }
        }
    }
    WheelHandler {
        enabled: grid.pick
        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        property real rolled: 0
        onWheel: event => {
            rolled += event.angleDelta.y;
            if (Math.abs(rolled) >= 120) {
                grid.turn(rolled > 0 ? -1 : 1);
                rolled = 0;
            }
        }
    }
}
