/* A line with more under it. A click unfolds it and closes the one before. */
import QtQuick
import QtQuick.Layouts

ColumnLayout {
    id: fold
    required property Item tone
    required property Item page
    // What this line is known by, however often the list is made anew.
    required property string key
    property alias name: head.name
    property alias word: head.word
    property alias more: head.more
    property alias picture: head.picture
    property alias act: head.act
    property alias active: head.active
    property alias flips: head.flips
    property alias on: head.on
    property alias busy: head.busy
    property alias rolls: head.rolls
    property alias marked: head.marked
    // Here a click on the line does the thing; only the arrow unfolds.
    property bool direct: false
    // A list cuts off what reaches past it; this keeps the line clear of that.
    property int inset: 0
    property Component inside
    readonly property bool open: page.unfolded === key
    signal acted()
    signal chosen()
    signal rolled(int by)

    function flip() {
        page.unfolded = open ? "" : key;
    }
    Layout.fillWidth: true
    spacing: 0
    Entry {
        id: head
        Layout.leftMargin: fold.inset
        Layout.rightMargin: fold.inset
        tone: fold.tone
        folds: true
        open: fold.open
        onClicked: fold.direct ? fold.chosen() : fold.flip()
        onFold: fold.flip()
        onActed: fold.acted()
        onRolled: by => fold.rolled(by)
    }
    Loader {
        Layout.fillWidth: true
        Layout.leftMargin: fold.inset + 12
        Layout.rightMargin: fold.inset
        Layout.topMargin: active ? 4 : 0
        Layout.bottomMargin: active ? 10 : 0
        active: fold.open
        visible: active
        sourceComponent: fold.inside
    }
}
