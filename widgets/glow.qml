/* A soft light in the panel's glass that follows the cursor. Takes one pixel
   of room, draws under the panel's own widgets, and sleeps when you leave. */
import QtQuick
import QtQuick.Layouts
import QtQuick.Shapes
import QtQuick.Window
import org.kde.kirigami as Kirigami
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid

PlasmoidItem {
    id: root

    Plasmoid.backgroundHints: PlasmaCore.Types.NoBackground
    preferredRepresentation: fullRepresentation

    fullRepresentation: Item {
        id: seed
        Layout.minimumWidth: 1
        Layout.preferredWidth: 1
        Layout.maximumWidth: 1
        Layout.minimumHeight: 1
        Layout.preferredHeight: 1
        Layout.maximumHeight: 1

        readonly property Item stage: Window.window?.contentItem ?? null
        property Item glass: null

        // The panel's visible background; which one it is depends on floating.
        function look(item, depth) {
            for (const child of item?.children ?? []) {
                if (child.visible && String(child.imagePath ?? "").endsWith("widgets/panel-background")) {
                    return child;
                }
                const found = depth > 0 ? look(child, depth - 1) : null;
                if (found) {
                    return found;
                }
            }
            return null;
        }

        HoverHandler {
            id: hover
            parent: seed.stage ?? seed
            onHoveredChanged: if (hovered) seed.glass = seed.look(seed.stage, 4)
        }

        Shape {
            id: light
            parent: seed.glass ?? seed
            anchors.fill: parent
            visible: opacity > 0 && seed.glass !== null
            opacity: hover.hovered ? 1 : 0
            preferredRendererType: Shape.CurveRenderer
            Behavior on opacity { NumberAnimation { duration: 260; easing.type: Easing.OutQuad } }

            readonly property point spot: seed.stage && seed.glass ? seed.glass.mapFromItem(seed.stage, hover.point.position.x, hover.point.position.y) : Qt.point(0, 0)
            readonly property real curve: Math.min(14, width / 2, height / 2)

            component Glow: RadialGradient {
                property color tone
                property real strength
                centerX: light.spot.x
                centerY: light.spot.y
                focalX: centerX
                focalY: centerY
                GradientStop { position: 0; color: Qt.alpha(tone, strength) }
                GradientStop { position: 0.5; color: Qt.alpha(tone, strength * 0.35) }
                GradientStop { position: 1; color: Qt.alpha(tone, 0) }
            }
            // The light in the glass…
            ShapePath {
                strokeColor: "transparent"
                strokeWidth: -1
                fillGradient: Glow { tone: Kirigami.Theme.highlightColor; strength: 0.2; centerRadius: 120 }
                PathRectangle { width: light.width; height: light.height; radius: light.curve }
            }
            // …and a brighter line where it catches the rim.
            ShapePath {
                strokeColor: "transparent"
                strokeWidth: -1
                fillRule: ShapePath.OddEvenFill
                fillGradient: Glow { tone: Kirigami.Theme.textColor; strength: 0.5; centerRadius: 90 }
                PathRectangle { width: light.width; height: light.height; radius: light.curve }
                PathRectangle { x: 1.2; y: 1.2; width: light.width - 2.4; height: light.height - 2.4; radius: Math.max(0, light.curve - 1.2) }
            }
        }
    }
}
