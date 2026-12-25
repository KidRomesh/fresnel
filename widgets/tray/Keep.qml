/* Keeps KDE's clipboard awake: Meta+V and the history hang on it, and normally
   on KDE's own icon. */
import QtQuick
import org.kde.plasma.private.clipboard

Item {
    KlipperInterface {}
}
