/* The events you set up in KDE's calendar. */
import QtQuick
import org.kde.plasma.workspace.calendar as PlasmaCalendar

Item {
    id: diary
    visible: false

    property var plugins: []
    property date month: new Date()
    // Days that have something, in Month's way of writing them.
    property var marks: []

    function on(day) {
        return calendar.daysModel.eventsForDate(new Date(day.getFullYear(), day.getMonth(), day.getDate()));
    }
    function sweep() {
        const found = [];
        for (let i = -6; i < 43; ++i) {
            const d = new Date(month.getFullYear(), month.getMonth(), 1 + i);
            if (on(d).length > 0) {
                found.push(d.getFullYear() + "-" + d.getMonth() + "-" + d.getDate());
            }
        }
        marks = found;
    }
    onMonthChanged: {
        calendar.displayedDate = month;
        soon.restart();
    }
    // Everything this computer could show, on or off.
    readonly property var sources: manager.model
    PlasmaCalendar.EventPluginsManager {
        id: manager
        enabledPlugins: diary.plugins
    }
    PlasmaCalendar.Calendar {
        id: calendar
        days: 7
        weeks: 6
        firstDayOfWeek: Qt.locale().firstDayOfWeek
        today: new Date()
        Component.onCompleted: {
            daysModel.setPluginsManager(manager);
            displayedDate = diary.month;
        }
    }
    Connections {
        target: calendar.daysModel
        function onAgendaUpdated() {
            soon.restart();
        }
        function onDataChanged() {
            soon.restart();
        }
    }
    // Events arrive one by one; look once they have settled.
    Timer {
        id: soon
        interval: 150
        onTriggered: diary.sweep()
    }
}
