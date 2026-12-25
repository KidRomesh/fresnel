/* Our icons at the right end. Each opens a small list right below itself,
   and says briefly what changed when you use the keys. */
import QtQuick
import QtQuick.Layouts
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid

PlasmoidItem {
    id: root

    Plasmoid.backgroundHints: PlasmaCore.Types.NoBackground
    // The island hides by itself. It stays while a list is open, and comes
    // out for a moment when an icon has something to say.
    property bool open: false
    property bool talking: false
    Plasmoid.status: open ? PlasmaCore.Types.RequiresAttentionStatus : talking ? PlasmaCore.Types.NeedsAttentionStatus : PlasmaCore.Types.ActiveStatus
    preferredRepresentation: fullRepresentation
    // Meta+V, which Fresnel hands to this widget while it is on.
    signal paste()
    Plasmoid.onActivated: paste()

    fullRepresentation: RowLayout {
        id: row
        readonly property var spots: {
            const all = [];
            for (let i = 0; i < icons.count; ++i) all.push(icons.itemAt(i)?.item ?? null);
            return all.filter(s => s !== null);
        }
        readonly property bool open: spots.some(s => s.open)
        readonly property bool talking: spots.some(s => s.talking)
        onOpenChanged: root.open = open
        onTalkingChanged: root.talking = talking
        spacing: 0
        Loader {
            source: "Keep.qml"
            visible: false
        }
        function named(name) {
            for (let i = 0; i < icons.count; ++i) {
                if (icons.itemAt(i)?.modelData === name) return icons.itemAt(i).item;
            }
            return null;
        }
        Loader {
            source: "Ears.qml"
            visible: false
            onLoaded: item.heard.connect(icon => {
                soon.icon = icon;
                soon.restart();
            })
        }
        Timer {
            id: soon
            property string icon
            // The new value first, then the word about it.
            interval: 90
            onTriggered: {
                if (icon === "Microphone") {
                    row.named("Sound")?.speakMic();
                } else {
                    row.named(icon)?.speak();
                }
            }
        }
        Connections {
            target: root
            function onPaste() {
                row.named("Clipboard")?.toggle();
            }
        }
        // Each by itself: where a part of Plasma is missing, or the machine
        // has no such thing, only that icon stays away.
        Repeater {
            id: icons
            model: ["Wifi", "Bluetooth", "Sound", "Brightness", "Battery", "Clipboard", "Notifications"]
            Loader {
                required property string modelData
                active: !Array.from(Plasmoid.configuration.off ?? []).includes(modelData)
                source: modelData + ".qml"
                visible: active && (item?.here ?? false)
                Layout.fillHeight: true
                Layout.minimumWidth: item?.implicitWidth ?? 0
                Layout.maximumWidth: item?.implicitWidth ?? 0
            }
        }
    }
}
