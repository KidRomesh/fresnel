/* Does a window hide us? Asks KDE's own window list, so nothing polls. In a
   file of its own: without that list the widget still works, it just never
   rests. A window that only touches the card doesn't count, you still see it. */
import QtQuick
import org.kde.kwindowsystem
import org.kde.taskmanager as TaskManager

Item {
    id: watch
    property rect area
    property int over: 0
    readonly property bool covered: over > 0 && !KWindowSystem.showingDesktop

    TaskManager.VirtualDesktopInfo { id: desktops }
    TaskManager.ActivityInfo { id: activities }
    TaskManager.TasksModel {
        id: windows
        filterByRegion: TaskManager.RegionFilterMode.Intersect
        regionGeometry: watch.area
        filterByVirtualDesktop: true
        virtualDesktop: desktops.currentDesktop
        filterByActivity: true
        activity: activities.currentActivity
        filterMinimized: true
        filterHidden: true
        groupMode: TaskManager.TasksModel.GroupDisabled
    }
    Instantiator {
        model: windows
        delegate: QtObject {
            required property var model
            readonly property rect where: model.Geometry ?? Qt.rect(0, 0, 0, 0)
            // A sliver of the card may show: its rim, or a window's gap.
            readonly property bool hides: where.x <= watch.area.x + 12 && where.y <= watch.area.y + 12 && where.x + where.width >= watch.area.x + watch.area.width - 12 && where.y + where.height >= watch.area.y + watch.area.height - 12
            property bool counted: false
            function count() {
                if (hides !== counted) {
                    counted = hides;
                    watch.over += hides ? 1 : -1;
                }
            }
            onHidesChanged: count()
            Component.onCompleted: count()
        }
        onObjectRemoved: (index, object) => {
            if (object.counted) {
                object.counted = false;
                watch.over -= 1;
            }
        }
    }
}
