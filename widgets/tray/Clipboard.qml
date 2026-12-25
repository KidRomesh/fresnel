/* What you copied last. KDE keeps the list; what a password manager marks as
   secret never gets into it. */
import QtQuick
import QtQuick.Layouts
import org.kde.kitemmodels as KItemModels
import org.kde.plasma.private.clipboard

Spot {
    id: board

    icon: "copied"
    about: "Clipboard"

    HistoryModel { id: copies }
    // KDE's own way to clear puts a question on the screen each time. What you
    // chose to keep stays either way.
    Instantiator {
        id: sweep
        active: false
        model: copies
        delegate: QtObject {
            required property var model
        }
    }
    // Up here, because the line that was picked is gone before this is done.
    function take(uuid) {
        toggle();
        copies.moveToTop(uuid);
    }
    function clear() {
        sweep.active = true;
        const gone = [];
        for (let i = 0; i < sweep.count; ++i) {
            const m = sweep.objectAt(i)?.model;
            if (m && !m.starred) gone.push(m.uuid);
        }
        sweep.active = false;
        gone.forEach(id => copies.remove(id));
    }

    sheet: Sheet {
        id: paper
        tone: board
        Sheet.Title {
            tone: board
            text: copies.count > 0 ? "Copied" : "Nothing copied yet"
        }
        Sheet.Under {
            tone: board
            visible: copies.count > 0
            text: "Click one to have it back"
        }
        Field {
            id: seek
            tone: board
            visible: copies.count > 4
            Layout.topMargin: 8
            hint: "Search"
            list: copied
            onTextChanged: copied.currentIndex = 0
        }
        Rule {
            tone: board
            visible: copies.count > 0
        }
        // A view and not a repeater: only the lines you see get made, however
        // long KDE's list is.
        ListView {
            id: copied
            // Emptied, it still remembers how tall it was.
            visible: count > 0
            Layout.fillWidth: true
            // Room for the light behind a line, which reaches past it.
            Layout.leftMargin: -8
            Layout.rightMargin: -8
            implicitHeight: Math.min(330, contentHeight)
            // Something to begin with, before the first line is measured.
            Layout.minimumHeight: Math.min(330, count * 36)
            interactive: contentHeight > height
            boundsBehavior: Flickable.StopAtBounds
            clip: true
            // Meta+V, arrows, Enter: no mouse needed.
            currentIndex: 0
            keyNavigationEnabled: true
            Component.onCompleted: if (!seek.visible) forceActiveFocus()
            Keys.onReturnPressed: currentItem?.chosen()
            Keys.onEnterPressed: currentItem?.chosen()
            model: KItemModels.KSortFilterProxyModel {
                sourceModel: copies
                filterRoleName: "display"
                // What you type is meant as it stands.
                filterRegularExpression: new RegExp(seek.text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), "i")
            }
            delegate: Fold {
                id: one
                required property var model
                required property int index
                readonly property string text: String(model.display ?? "")
                readonly property bool drawn: text.trim() === "" || String(model.decoration ?? "") !== ""
                width: ListView.view.width
                inset: 8
                tone: board
                page: paper
                key: model.uuid
                direct: true
                marked: ListView.isCurrentItem
                // Long text only shows how it starts.
                name: drawn ? "Picture" : text.slice(0, 120).replace(/\s+/g, " ").trim()
                active: index === 0 && seek.text === ""
                word: (model.starred ? "★ " : "") + (active ? "✓" : "")
                onChosen: board.take(model.uuid)
                inside: ColumnLayout {
                    spacing: 0
                    Image {
                        visible: one.drawn
                        Layout.fillWidth: true
                        Layout.preferredHeight: visible ? 110 : 0
                        source: one.drawn ? one.model.decoration ?? "" : ""
                        sourceSize.height: 220
                        fillMode: Image.PreserveAspectFit
                        horizontalAlignment: Image.AlignLeft
                        asynchronous: true
                    }
                    Text {
                        visible: !one.drawn
                        Layout.fillWidth: true
                        text: one.text.slice(0, 1000)
                        color: board.ink
                        opacity: 0.8
                        font.pixelSize: 12
                        textFormat: Text.PlainText
                        wrapMode: Text.WrapAtWordBoundaryOrAnywhere
                        maximumLineCount: 8
                        elide: Text.ElideRight
                    }
                    Entry {
                        tone: board
                        name: "Keep"
                        more: "Stays when you clear the list"
                        flips: true
                        on: one.model.starred ?? false
                        onActed: one.model.starred = !one.model.starred
                    }
                    Entry {
                        tone: board
                        name: "Remove"
                        onClicked: copies.remove(one.model.uuid)
                    }
                }
            }
        }
        Rule {
            tone: board
            visible: copies.count > 0
        }
        Entry {
            tone: board
            visible: copies.count > 0
            name: "Clear the list"
            onClicked: board.clear()
        }
    }
}
