/* The Fresnel tray icon: a prism and a short menu. No switches here; each
   button opens the app on its page. */
import QtQuick
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.plasma.components as PC
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasma5support as P5Support
import org.kde.plasma.plasmoid

PlasmoidItem {
    id: root

    readonly property string program: "@FRESNEL@"
    property string problem: ""
    property bool busy: false
    property bool confirmOff: false
    property string waiting: ""
    // The scene that is on, asked for whenever the menu opens.
    property string scene: ""

    toolTipMainText: "Fresnel"
    toolTipSubText: "Wallpapers, look, panels, widgets and scenes"
    // Active keeps it beside Wi-Fi and sound, not behind the tray's arrow.
    Plasmoid.status: PlasmaCore.Types.ActiveStatus
    Plasmoid.icon: "fresnel"
    Plasmoid.contextualActions: [
        PlasmaCore.Action {
            text: "Open Fresnel"
            icon.name: "fresnel"
            onTriggered: root.openApp()
        },
        PlasmaCore.Action {
            text: "Next wallpaper"
            icon.name: "go-next"
            onTriggered: root.run(["wall", "next"])
        },
        PlasmaCore.Action {
            text: "Quit Fresnel…"
            icon.name: "application-exit"
            onTriggered: {
                root.expanded = true;
                root.confirmOff = true;
            }
        }
    ]

    function openApp() {
        run(["app"]);
        expanded = false;
    }

    function quote(text) {
        return "'" + String(text).replace(/'/g, "'\\''") + "'";
    }

    // One command at a time; if you click faster, only the last one waits.
    function run(args) {
        const command = quote(program) + " " + args.map(quote).join(" ");
        if (busy) {
            waiting = command;
            return;
        }
        busy = true;
        shell.connectSource(command);
    }

    function finished(command, data) {
        problem = data["exit code"] === 0 ? "" : String(data.stderr).trim();
        busy = false;
        if (waiting !== "") {
            const next = waiting;
            waiting = "";
            busy = true;
            shell.connectSource(next);
        }
    }

    onExpandedChanged: {
        confirmOff = false;
        problem = "";
        if (expanded) {
            peek.connectSource(quote(program) + " " + quote("state"));
        }
    }

    P5Support.DataSource {
        id: peek
        engine: "executable"
        onNewData: (source, data) => {
            disconnectSource(source);
            if (data["exit code"] === 0 && !root.busy) {
                root.scene = JSON.parse(data.stdout).scene ?? "yours";
            }
        }
    }

    P5Support.DataSource {
        id: shell
        engine: "executable"
        onNewData: (source, data) => {
            disconnectSource(source);
            root.finished(source, data);
        }
    }

    compactRepresentation: MouseArea {
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.MiddleButton
        property bool wasOpen: false
        onPressed: wasOpen = root.expanded
        onClicked: mouse => {
            if (mouse.button === Qt.MiddleButton) {
                root.openApp();
            } else {
                root.expanded = !wasOpen;
            }
        }

        Kirigami.Icon {
            anchors.centerIn: parent
            width: Math.min(parent.width, parent.height)
            height: width
            source: Qt.resolvedUrl("prism.svg")
            isMask: true
            color: parent.containsMouse || root.expanded ? Kirigami.Theme.highlightColor : Kirigami.Theme.textColor
        }
    }

    // The tray's popup has a size of its own, and this fills it.
    fullRepresentation: Item {
        implicitWidth: Kirigami.Units.gridUnit * 17
        implicitHeight: menu.implicitHeight
        Layout.minimumWidth: implicitWidth
        Layout.minimumHeight: implicitHeight

        component Door: MouseArea {
            id: door
            property string text
            property string icon
            property bool quiet: false
            Layout.fillWidth: true
            implicitHeight: Kirigami.Units.gridUnit * 2.4
            hoverEnabled: true
            activeFocusOnTab: true
            cursorShape: Qt.PointingHandCursor
            Accessible.role: Accessible.Button
            Accessible.name: text
            Accessible.onPressAction: clicked(null)
            Keys.onReturnPressed: clicked(null)
            Keys.onSpacePressed: clicked(null)
            Rectangle {
                anchors.fill: parent
                radius: 10
                color: Qt.alpha(Kirigami.Theme.textColor, door.pressed ? 0.16 : door.containsMouse || door.activeFocus ? 0.09 : 0)
            }
            RowLayout {
                anchors { fill: parent; leftMargin: Kirigami.Units.largeSpacing; rightMargin: Kirigami.Units.largeSpacing }
                spacing: Kirigami.Units.largeSpacing
                opacity: door.quiet ? 0.7 : 1
                Kirigami.Icon {
                    Layout.preferredWidth: Kirigami.Units.iconSizes.smallMedium
                    Layout.preferredHeight: Kirigami.Units.iconSizes.smallMedium
                    source: Qt.resolvedUrl(door.icon + ".svg")
                    isMask: true
                    color: Kirigami.Theme.textColor
                }
                PC.Label {
                    Layout.fillWidth: true
                    text: door.text
                }
            }
        }

        ColumnLayout {
            id: menu
            anchors.fill: parent
            spacing: 2

            Repeater {
                model: root.confirmOff ? [] : [["wallpapers", "Wallpapers"], ["look", "Look"], ["panels", "Panels"], ["widgets", "Widgets"], ["scenes", "Scenes"]]
                Door {
                    required property var modelData
                    text: modelData[1]
                    icon: modelData[0]
                    onClicked: {
                        root.run(["app", modelData[0]]);
                        root.expanded = false;
                    }
                }
            }
            RowLayout {
                Layout.fillWidth: true
                Layout.leftMargin: Kirigami.Units.largeSpacing
                Layout.rightMargin: Kirigami.Units.largeSpacing
                Layout.bottomMargin: Kirigami.Units.smallSpacing
                visible: !root.confirmOff
                uniformCellSizes: true
                spacing: Kirigami.Units.smallSpacing
                Repeater {
                    model: [["work", "Work"], ["gaming", "Gaming"], ["night", "Night"], ["yours", "Yours"]]
                    MouseArea {
                        id: pill
                        required property var modelData
                        readonly property bool lit: root.scene === modelData[0]
                        Layout.fillWidth: true
                        Layout.preferredWidth: 1
                        implicitHeight: Kirigami.Units.gridUnit * 1.7
                        hoverEnabled: true
                        activeFocusOnTab: true
                        cursorShape: Qt.PointingHandCursor
                        enabled: !root.busy
                        opacity: enabled ? 1 : 0.5
                        Accessible.role: Accessible.Button
                        Accessible.name: "Scene: " + modelData[1]
                        Accessible.onPressAction: clicked(null)
                        Keys.onReturnPressed: clicked(null)
                        Keys.onSpacePressed: clicked(null)
                        Rectangle {
                            anchors.fill: parent
                            radius: height / 2
                            color: pill.lit ? Kirigami.Theme.highlightColor : Qt.alpha(Kirigami.Theme.textColor, pill.pressed ? 0.24 : pill.containsMouse || pill.activeFocus ? 0.17 : 0.08)
                            border.width: pill.lit && pill.activeFocus ? 2 : 0
                            border.color: Kirigami.Theme.textColor
                        }
                        PC.Label {
                            anchors.centerIn: parent
                            text: pill.modelData[1]
                            color: pill.lit ? Kirigami.Theme.highlightedTextColor : Kirigami.Theme.textColor
                        }
                        onClicked: {
                            root.scene = modelData[0];
                            root.run(["scene", modelData[0]]);
                            root.expanded = false;
                        }
                    }
                }
            }
            Door {
                visible: !root.confirmOff
                text: "Help"
                icon: "help"
                onClicked: {
                    root.run(["app", "help"]);
                    root.expanded = false;
                }
            }
            // The tray's popup is taller than this menu: Quit goes to its foot.
            Item {
                Layout.fillHeight: true
                visible: !root.confirmOff
            }
            Rectangle {
                Layout.fillWidth: true
                Layout.margins: Kirigami.Units.smallSpacing
                visible: !root.confirmOff
                implicitHeight: 1
                color: Qt.alpha(Kirigami.Theme.textColor, 0.12)
            }
            Door {
                visible: !root.confirmOff
                quiet: true
                text: "Quit Fresnel"
                icon: "quit"
                onClicked: root.confirmOff = true
            }

            // Quitting takes this icon with it, so say how to come back.
            ColumnLayout {
                Layout.fillWidth: true
                Layout.margins: Kirigami.Units.smallSpacing
                visible: root.confirmOff
                spacing: Kirigami.Units.largeSpacing
                PC.Label {
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: "Your own desktop comes back: wallpaper, colours, panels and all. To return, open Fresnel from the launcher."
                }
                RowLayout {
                    Layout.fillWidth: true
                    PC.Button {
                        Layout.fillWidth: true
                        text: "Stay"
                        enabled: !root.busy
                        onClicked: root.confirmOff = false
                    }
                    PC.Button {
                        Layout.fillWidth: true
                        text: root.busy ? "Quitting…" : "Quit"
                        enabled: !root.busy
                        onClicked: root.run(["quit"])
                    }
                }
            }
            PC.Label {
                Layout.fillWidth: true
                Layout.margins: Kirigami.Units.smallSpacing
                visible: root.problem !== ""
                wrapMode: Text.WordWrap
                color: Kirigami.Theme.negativeTextColor
                text: root.problem
            }
            Item {
                Layout.fillHeight: true
                visible: root.confirmOff
            }
        }
    }
}
