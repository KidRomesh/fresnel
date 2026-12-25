/* One icon in the island, with what hangs below it. */
import QtQuick
import QtQuick.Layouts
import QtQuick.Window
import org.kde.kirigami as Kirigami
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid

MouseArea {
    id: spot

    // One of our own, by its name in icons/. Icon themes answer some of these
    // names with a coloured picture, which as a mask is only a blob.
    property string icon
    // Does this machine have it at all?
    property bool here: true
    property string about
    // A few letters beside the icon, for a moment after a change.
    property string word
    property Component sheet
    readonly property bool open: hanging.visible
    signal rolled(int by)

    readonly property bool quick: Kirigami.Units.longDuration <= 1
    readonly property color ink: Kirigami.Theme.textColor
    // The accent can be as dark as the glass; this always stands out.
    readonly property color lit: {
        const c = Kirigami.Theme.highlightColor;
        return Qt.hsla(Math.max(0, c.hslHue), Math.min(0.85, c.hslSaturation + 0.15), ink.hslLightness > 0.5 ? 0.78 : 0.34, 1);
    }

    property bool talking: false
    function speak() {
        if (!open) {
            talking = true;
            hush.restart();
        }
    }
    Timer {
        id: hush
        // Long enough to slide out, be read, and go.
        interval: 1700
        onTriggered: spot.talking = false
    }

    property real closed: 0
    property bool made: false
    function toggle() {
        // Clicking the icon of an open sheet closes it first, by itself.
        if (!hanging.visible && Date.now() - closed > 250) {
            talking = false;
            // Made first, shown second: KDE measures it as it opens.
            made = true;
            hanging.visible = true;
        } else {
            hanging.visible = false;
        }
    }

    readonly property real slot: Math.round(height * 1.15)
    implicitWidth: slot + (talking ? note.width + 14 : 0)
    // Room for "100" from the start: a number that grows or shrinks would shake
    // the whole island. And an island that hugs its icons is a window of its
    // own, which can't be stretched smoothly; only a full bar can glide.
    TextMetrics {
        id: widest
        font: note.font
        text: "100"
    }
    readonly property bool bar: Window.window?.lengthMode === 0
    Behavior on implicitWidth {
        enabled: !spot.quick && spot.bar
        NumberAnimation { duration: 220; easing.type: Easing.OutCubic }
    }

    hoverEnabled: true
    activeFocusOnTab: true
    clip: true
    Accessible.role: Accessible.Button
    Accessible.name: about
    Accessible.onPressAction: toggle()
    Keys.onReturnPressed: toggle()
    Keys.onSpacePressed: toggle()
    onClicked: toggle()
    property real wheeled: 0
    onWheel: wheel => {
        wheeled += (wheel.inverted ? -1 : 1) * (wheel.angleDelta.y || -wheel.angleDelta.x);
        while (Math.abs(wheeled) >= 120) {
            const by = wheeled > 0 ? 1 : -1;
            wheeled -= by * 120;
            rolled(by);
        }
    }

    Text {
        id: note
        anchors { right: picture.left; rightMargin: 9; verticalCenter: parent.verticalCenter }
        text: spot.word
        width: Math.min(160, /^\d+$/.test(text) ? Math.max(implicitWidth, Math.ceil(widest.advanceWidth)) : implicitWidth)
        horizontalAlignment: Text.AlignRight
        elide: Text.ElideRight
        color: spot.lit
        opacity: spot.talking ? 1 : 0
        font.pixelSize: Math.round(spot.height * 0.58)
        font.features: { "tnum": 1 }
        textFormat: Text.PlainText
        Behavior on opacity {
            enabled: !spot.quick
            NumberAnimation { duration: 180 }
        }
    }
    Kirigami.Icon {
        id: picture
        x: spot.width - (spot.slot + width) / 2
        anchors.verticalCenter: parent.verticalCenter
        width: Math.round(Math.min(22, spot.height * 0.72))
        height: width
        roundToIconSize: false
        source: Qt.resolvedUrl("icons/fresnel-" + spot.icon + ".svg")
        isMask: true
        color: spot.open || spot.talking ? spot.lit : spot.ink
        opacity: spot.open || spot.talking || spot.containsMouse || spot.activeFocus ? 1 : 0.82
        Behavior on color { ColorAnimation { duration: 160 } }
    }

    // KDE hangs a list right on its parent's edge; this one reaches past the
    // panel's rim, so that a little air stays between the two.
    Item {
        id: hook
        x: picture.x
        width: picture.width
        y: -14
        height: spot.height + 28
    }
    PlasmaCore.Dialog {
        id: hanging
        visualParent: hook
        location: Plasmoid.location
        // With a gap it keeps all its corners; without one KDE glues it on.
        floating: Kirigami.Units.largeSpacing
        hideOnWindowDeactivate: true
        flags: Qt.WindowStaysOnTopHint
        onVisibleChanged: {
            if (!visible) {
                spot.closed = Date.now();
                spot.made = false;
            }
        }
        mainItem: Loader {
            active: spot.made
            focus: true
            // KDE's window keeps the largest size it ever had, unless what
            // it holds says itself how small and how large it may be.
            Layout.minimumWidth: item?.implicitWidth ?? 0
            Layout.maximumWidth: item?.implicitWidth ?? 0
            Layout.minimumHeight: item?.implicitHeight ?? 0
            Layout.maximumHeight: item?.implicitHeight ?? 0
            sourceComponent: spot.sheet
            Keys.onEscapePressed: hanging.visible = false
        }
    }
}
