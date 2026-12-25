/* Frosted glass for the desktop: the piece of wallpaper behind it, out of focus. */
import QtQuick
import QtQuick.Effects
import QtQuick.Window

Item {
    id: frost

    property var look
    property bool bright: false
    readonly property color ground: look.colors.window
    readonly property color ink: look.colors.text

    // Where we are on the screen, for the right piece of wallpaper.
    property point at: Qt.point(0, 0)
    function place() {
        at = frost.mapToItem(null, 0, 0);
    }
    Component.onCompleted: {
        for (let i = frost; i; i = i.parent) {
            i.xChanged.connect(place);
            i.yChanged.connect(place);
        }
        place();
    }
    Window.onWindowChanged: place()

    component Piece: Image {
        x: -frost.at.x
        y: -frost.at.y
        width: frost.Window.width
        height: frost.Window.height
        source: frost.look.picture ? "file://" + frost.look.picture.split("/").map(encodeURIComponent).join("/") : ""
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
    }
    Item {
        id: view
        anchors.fill: parent
        clip: true
        visible: false
        layer.enabled: true
        // Small on purpose: out of focus anyway, and light on memory.
        Piece { sourceSize.width: 160 }
    }
    // In focus: the rim bends this one.
    Item {
        id: crisp
        anchors.fill: parent
        clip: true
        visible: false
        layer.enabled: true
        Piece { sourceSize.width: 960 }
    }
    MultiEffect {
        id: soft
        anchors.fill: parent
        source: view
        autoPaddingEnabled: false
        blurEnabled: true
        blur: 1
        blurMax: 48
        visible: false
        layer.enabled: true
    }
    ShaderEffect {
        id: glass
        anchors.fill: parent
        property var source: soft
        property var sharp: crisp
        property size size: Qt.size(width, height)
        property real radius: 18
        property real light: frost.ground.hslLightness > 0.5 ? 1 : 0
        property real body: 0.05 + (1 - (frost.look.glass ?? 45) / 100) * 0.95
        property color tint: frost.ground
        fragmentShader: Qt.resolvedUrl("glass.frag.qsb")
    }
    // Plain tint where the shader can't run. The line keeps light glass from
    // vanishing on a pale picture, and gets stronger while you write.
    Rectangle {
        readonly property bool plain: glass.status === ShaderEffect.Error
        readonly property bool pale: frost.ground.hslLightness > 0.5
        anchors.fill: parent
        radius: 18
        color: plain ? Qt.alpha(frost.ground, 0.85) : "transparent"
        border.width: frost.bright || plain || pale ? 1 : 0
        border.color: Qt.alpha(frost.ink, frost.bright ? 0.35 : 0.2)
    }
}
