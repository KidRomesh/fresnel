/* The Fresnel tray icon: a prism, with the quick switches in its popup.
   It only shows what `fresnel state` says and runs `fresnel` commands. */
import QtQuick
import QtQuick.Layouts
import QtQuick.Dialogs as Dialogs
import org.kde.kirigami as Kirigami
import org.kde.plasma.components as PC
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasma5support as P5Support
import org.kde.plasma.plasmoid

PlasmoidItem {
    id: root

    readonly property string program: "@FRESNEL@"
    property var now: ({ mode: "dark", glass: 45, apps: false, tiling: false, wallpaper: "", source: "" })
    property string problem: ""
    property bool busy: false
    property bool confirmOff: false
    property string waiting: ""

    toolTipMainText: "Fresnel"
    toolTipSubText: "Click for quick switches, middle-click for the app"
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

    function read() {
        shell.connectSource(quote(program) + " state");
    }

    function finished(command, data) {
        if (command.endsWith(" state")) {
            try {
                now = JSON.parse(data.stdout);
            } catch (error) {
                problem = "Can't read Fresnel's settings. Is it installed?";
            }
            return;
        }
        problem = data["exit code"] === 0 ? "" : String(data.stderr).trim();
        busy = false;
        if (waiting !== "") {
            const next = waiting;
            waiting = "";
            busy = true;
            shell.connectSource(next);
        } else {
            read();
        }
    }

    Component.onCompleted: read()
    onExpandedChanged: {
        confirmOff = false;
        if (expanded) {
            read();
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

    // The tray's popup has a size of its own, so our part stays at the top.
    fullRepresentation: Item {
        implicitWidth: Kirigami.Units.gridUnit * 18
        implicitHeight: pane.implicitHeight
        Layout.minimumWidth: implicitWidth
        Layout.minimumHeight: implicitHeight

        ColumnLayout {
            id: pane

            anchors { left: parent.left; right: parent.right; top: parent.top }
            spacing: Kirigami.Units.largeSpacing

            component Label: PC.Label {
                Layout.fillWidth: true
                elide: Text.ElideMiddle
            }

            RowLayout {
                Layout.fillWidth: true
                Layout.margins: Kirigami.Units.smallSpacing
                spacing: Kirigami.Units.largeSpacing

                Kirigami.Icon {
                    Layout.preferredWidth: Kirigami.Units.iconSizes.medium
                    Layout.preferredHeight: Kirigami.Units.iconSizes.medium
                    source: Qt.resolvedUrl("prism.svg")
                    isMask: true
                    color: Kirigami.Theme.highlightColor
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 0
                    Label {
                        text: "Fresnel"
                        font.bold: true
                    }
                    Label {
                        text: root.busy ? "Changing the glass…" : "Glass is on"
                        opacity: 0.7
                    }
                }
                PC.ToolButton {
                    text: "Quit"
                    icon.name: "application-exit"
                    enabled: !root.busy && !root.confirmOff
                    onClicked: root.confirmOff = true
                }
            }

            // Off takes this pane with it, so say how to come back.
            ColumnLayout {
                Layout.fillWidth: true
                Layout.margins: Kirigami.Units.smallSpacing
                visible: root.confirmOff
                PC.Label {
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: "Your own desktop comes back: wallpaper, colours, panels and all. Fresnel remembers its side for next time. To return, open Fresnel from the launcher."
                }
                RowLayout {
                    Layout.fillWidth: true
                    PC.Button {
                        Layout.fillWidth: true
                        text: "Stay"
                        onClicked: root.confirmOff = false
                    }
                    PC.Button {
                        Layout.fillWidth: true
                        text: "Quit"
                        onClicked: root.run(["quit"])
                    }
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                Layout.margins: Kirigami.Units.smallSpacing
                visible: !root.confirmOff
                spacing: Kirigami.Units.largeSpacing

                PC.Button {
                    Layout.fillWidth: true
                    text: "Wallpapers and settings…"
                    icon.name: "preferences-desktop-wallpaper"
                    onClicked: {
                        root.openApp();
                    }
                }

                RowLayout {
                    Label { text: "Glass" }
                    PC.Label {
                        text: Math.round(glass.value) + "%"
                        opacity: 0.7
                    }
                }
                PC.Slider {
                    id: glass
                    Layout.fillWidth: true
                    from: 0
                    to: 100
                    stepSize: 5
                    Accessible.name: "Glass amount"
                    Binding on value {
                        when: !glass.pressed && !settle.running && !root.busy
                        value: root.now.glass
                    }
                    onMoved: settle.restart()
                    onPressedChanged: if (!pressed && settle.touched) settle.restart()
                    Timer {
                        id: settle
                        property bool touched: false
                        interval: 350
                        onRunningChanged: if (running) touched = true
                        onTriggered: {
                            if (glass.pressed) {
                                return;
                            }
                            touched = false;
                            if (Math.round(glass.value) !== root.now.glass) {
                                root.run(["set", "glass", Math.round(glass.value)]);
                            }
                        }
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    Label { text: "Frost inside apps" }
                    PC.Switch {
                        id: frost
                        enabled: !root.busy
                        Accessible.name: "Frost inside apps"
                        Binding on checked {
                            when: !root.busy
                            value: root.now.apps
                        }
                        onToggled: root.run(["set", "apps", checked ? "on" : "off"])
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    Label { text: "Tile windows" }
                    PC.Switch {
                        enabled: !root.busy
                        Accessible.name: "Tile windows"
                        Binding on checked {
                            when: !root.busy
                            value: root.now.tiling
                        }
                        onToggled: root.run(["set", "tiling", checked ? "on" : "off"])
                    }
                }

                Label { text: "Look" }
                RowLayout {
                    Layout.fillWidth: true
                    Repeater {
                        model: ["dark", "light"]
                        PC.Button {
                            required property string modelData
                            Layout.fillWidth: true
                            Layout.preferredWidth: 1
                            text: modelData === "dark" ? "Dark" : "Light"
                            down: root.now.mode === modelData ? true : undefined
                            enabled: !root.busy
                            onClicked: if (root.now.mode !== modelData) root.run(["set", "mode", modelData])
                        }
                    }
                }

                Label { text: "Colours from" }
                RowLayout {
                    Layout.fillWidth: true
                    PC.Button {
                        Layout.fillWidth: true
                        Layout.preferredWidth: 1
                        text: "Wallpaper"
                        down: root.now.wallpaper === "" ? true : undefined
                        enabled: !root.busy
                        onClicked: if (root.now.wallpaper !== "") root.run(["set", "wallpaper", "auto"])
                    }
                    PC.Button {
                        Layout.fillWidth: true
                        Layout.preferredWidth: 1
                        text: "Picture…"
                        down: root.now.wallpaper !== "" ? true : undefined
                        enabled: !root.busy
                        onClicked: picker.active = true
                    }
                }
                RowLayout {
                    Layout.fillWidth: true
                    Label {
                        text: root.now.source.split("/").pop()
                        opacity: 0.7
                    }
                    PC.ToolButton {
                        text: "Refresh"
                        icon.name: "view-refresh"
                        enabled: !root.busy
                        onClicked: root.run(["refresh"])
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
        }
    }

    Loader {
        id: picker
        active: false
        sourceComponent: Dialogs.FileDialog {
            title: "Take colours from this picture"
            nameFilters: ["Pictures (*.jpg *.jpeg *.png *.webp *.bmp *.gif)"]
            onAccepted: {
                root.run(["set", "wallpaper", decodeURIComponent(String(selectedFile).replace(/^file:\/\//, ""))]);
                picker.active = false;
            }
            onRejected: picker.active = false
        }
        onLoaded: item.open()
    }
}
