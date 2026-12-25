/* A code to scan with a phone. In a file of its own, because KDE's maker of
   such codes may be missing. */
import QtQuick
import org.kde.prison as Prison

Rectangle {
    id: code
    property string content
    implicitWidth: 168
    implicitHeight: 168
    radius: 10
    color: "white"
    Prison.Barcode {
        anchors { fill: parent; margins: 10 }
        barcodeType: Prison.Barcode.QRCode
        content: code.content
    }
}
