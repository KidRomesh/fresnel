/* Hears the volume and brightness keys themselves. At 100 percent the number
   no longer changes, but whoever presses the key still wants an answer.
   In a file of its own: older Plasma can't listen like this. */
import QtQuick
import org.kde.plasma.workspace.dbus as DBus

Item {
    id: ears
    signal heard(string icon)

    component Ear: DBus.SignalWatcher {
        property string icon
        property var about
        busType: DBus.BusType.Session
        service: "org.kde.kglobalaccel"
        iface: "org.kde.kglobalaccel.Component"
        function dbusglobalShortcutPressed(part, action, time) {
            if (about.test(action)) ears.heard(icon);
        }
        function dbusglobalShortcutRepeated(part, action, time) {
            if (about.test(action)) ears.heard(icon);
        }
    }
    Ear {
        path: "/component/kmix"
        icon: "Sound"
        about: /^(mute|(in|de)crease_volume)/
    }
    Ear {
        path: "/component/kmix"
        icon: "Microphone"
        about: /^mic_mute/
    }
    Ear {
        path: "/component/org_kde_powerdevil"
        icon: "Brightness"
        about: /Screen Brightness/
    }
}
