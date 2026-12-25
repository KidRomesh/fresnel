/* What came in while you looked elsewhere. KDE keeps the list and shows the
   pop-ups; this only reads it. */
import QtQuick
import QtQuick.Layouts
import org.kde.kcmutils as KCMUtils
import org.kde.notificationmanager as Notes

Spot {
    id: bell

    readonly property bool hushed: rules.notificationsInhibitedByApplication || (!isNaN(until.getTime()) && until.getTime() > Date.now())
    readonly property date until: rules.notificationsInhibitedUntil ?? new Date(NaN)
    readonly property int unread: past.unreadNotificationsCount
    here: Notes.Server.valid
    icon: hushed ? "bell-off" : unread > 0 ? "bell-new" : "bell"
    about: "Notifications" + (unread > 0 ? ", " + unread + " new" : "")

    function loud() {
        rules.notificationsInhibitedUntil = undefined;
        rules.revokeApplicationInhibitions();
        rules.save();
    }
    function ago(when) {
        if (!when) return "";
        const now = new Date();
        const min = Math.floor((now - when) / 60000);
        if (min < 1) return "Now";
        if (min < 60) return min + " min";
        if (when.toDateString() === now.toDateString()) return Math.floor(min / 60) + " h";
        return min < 6 * 1440 ? Qt.formatDate(when, "ddd") : Qt.formatDate(when, "d MMM");
    }
    // The text of a message can hold markup; here only its words count.
    function words(body) {
        const bare = String(body ?? "").replace(/<[^>]*>/g, " ");
        const signs = { "&lt;": "<", "&gt;": ">", "&quot;": '"', "&apos;": "'", "&#39;": "'", "&nbsp;": " ", "&amp;": "&" };
        return bare.replace(/&(lt|gt|quot|apos|#39|nbsp|amp);/g, s => signs[s]).replace(/\s+/g, " ").trim().slice(0, 600);
    }

    Notes.Settings { id: rules }
    Notes.Notifications {
        id: past
        showExpired: true
        showDismissed: true
        showJobs: false
        sortMode: Notes.Notifications.SortByDate
        groupMode: Notes.Notifications.GroupDisabled
        ignoreBlacklistDuringInhibition: true
        blacklistedDesktopEntries: rules.historyBlacklistedApplications
        blacklistedNotifyRcNames: rules.historyBlacklistedServices
        urgencies: Notes.Notifications.CriticalUrgency | Notes.Notifications.NormalUrgency | (rules.lowPriorityHistory ? Notes.Notifications.LowUrgency : 0)
    }

    function finish(at, model, action) {
        // Done with, unless the app wants it to stay.
        const then = model.resident ? Notes.Notifications.None : Notes.Notifications.Close;
        if (action === "") {
            past.invokeDefaultAction(at, then);
        } else {
            past.invokeAction(at, action, then);
        }
        toggle();
    }
    function quiet(date) {
        rules.notificationsInhibitedUntil = date;
        rules.save();
    }
    function later(kind) {
        const d = new Date();
        d.setSeconds(0);
        if (kind === 0) d.setHours(d.getHours() + 1);
        if (kind === 1) d.setHours(19, 0);
        if (kind === 2) {
            d.setDate(d.getDate() + 1);
            d.setHours(8, 0);
        }
        // KDE's own "until I turn it off".
        if (kind === 3) d.setFullYear(d.getFullYear() + 1);
        return d;
    }

    sheet: Sheet {
        id: paper
        tone: bell
        // How many were new when you opened it; opening reads them.
        property int fresh: 0
        Component.onCompleted: {
            fresh = bell.unread;
            past.lastRead = undefined;
        }
        Sheet.Title {
            tone: bell
            text: notes.count === 0 ? "All quiet" : paper.fresh > 0 ? paper.fresh + " new" : "Nothing new"
            color: paper.fresh > 0 ? bell.lit : bell.ink
        }
        Rule {
            tone: bell
            visible: notes.count > 0
        }
        ListView {
            id: notes
            // Emptied, it still remembers how tall it was.
            visible: count > 0
            Layout.fillWidth: true
            // Room for the light behind a line, which reaches past it.
            Layout.leftMargin: -8
            Layout.rightMargin: -8
            implicitHeight: Math.min(360, contentHeight)
            Layout.minimumHeight: Math.min(250, count * 50)
            interactive: contentHeight > height
            boundsBehavior: Flickable.StopAtBounds
            clip: true
            model: past
            delegate: Fold {
                id: one
                required property var model
                required property int index
                readonly property bool alive: !model.expired
                readonly property string said: bell.words(model.body)
                readonly property var verbs: alive ? Array.from(model.actionNames ?? []) : []
                width: ListView.view.width
                inset: 8
                tone: bell
                page: paper
                key: "note" + model.notificationId
                name: model.summary || model.applicationName || ""
                more: [bell.ago(model.updated?.getTime() ? model.updated : model.created), said || model.applicationName].filter(t => t).join(" · ")
                active: index < paper.fresh
                act: "Clear"
                onActed: past.close(past.index(index, 0))
                inside: ColumnLayout {
                    spacing: 0
                    Text {
                        Layout.fillWidth: true
                        Layout.bottomMargin: 4
                        visible: one.said !== ""
                        text: one.said
                        color: bell.ink
                        opacity: 0.85
                        font.pixelSize: 13
                        textFormat: Text.PlainText
                        wrapMode: Text.WrapAtWordBoundaryOrAnywhere
                    }
                    Sheet.Under {
                        tone: bell
                        visible: text !== ""
                        text: one.model.applicationName ?? ""
                    }
                    Loader {
                        Layout.fillWidth: true
                        Layout.topMargin: 6
                        active: one.alive && (one.model.hasReplyAction ?? false)
                        visible: active
                        sourceComponent: Field {
                            tone: bell
                            hint: one.model.replyPlaceholderText || "Reply"
                            act: one.model.replySubmitButtonText || "Send"
                            onSent: text => past.reply(past.index(one.index, 0), text, one.model.resident ? Notes.Notifications.None : Notes.Notifications.Close)
                        }
                    }
                    Entry {
                        tone: bell
                        visible: one.alive && (one.model.hasDefaultAction ?? false)
                        name: one.model.defaultActionLabel || "Open"
                        onClicked: bell.finish(past.index(one.index, 0), one.model, "")
                    }
                    Repeater {
                        model: one.verbs
                        Entry {
                            required property string modelData
                            required property int index
                            tone: bell
                            name: one.model.actionLabels?.[index] || modelData
                            onClicked: bell.finish(past.index(one.index, 0), one.model, modelData)
                        }
                    }
                    Repeater {
                        // A screenshot just taken, a file received.
                        model: one.verbs.length || (one.alive && one.model.hasDefaultAction) ? [] : Array.from(one.model.urls ?? []).slice(0, 3)
                        Entry {
                            required property var modelData
                            tone: bell
                            name: "Open " + decodeURIComponent(String(modelData).split("/").pop())
                            onClicked: {
                                Qt.openUrlExternally(modelData);
                                bell.toggle();
                            }
                        }
                    }
                }
            }
        }
        Rule { tone: bell }
        Fold {
            tone: bell
            page: paper
            key: "hush"
            name: "Do not disturb"
            flips: true
            on: bell.hushed
            readonly property real rest: bell.until.getTime() - Date.now()
            word: !on ? "" : rest > 0 && rest < 7 * 86400000 ? "Until " + Qt.formatDateTime(bell.until, rest < 72000000 ? "hh:mm" : "ddd hh:mm") : ""
            onActed: on ? bell.loud() : bell.quiet(bell.later(3))
            inside: ColumnLayout {
                spacing: 0
                Repeater {
                    model: [[0, "For an hour"], [1, "Until this evening"], [2, "Until tomorrow morning"], [3, "Until I turn it off"]].filter(c => c[0] !== 1 || new Date().getHours() < 18)
                    Entry {
                        required property var modelData
                        tone: bell
                        name: modelData[1]
                        onClicked: {
                            bell.quiet(bell.later(modelData[0]));
                            paper.unfolded = "";
                        }
                    }
                }
            }
        }
        Entry {
            tone: bell
            visible: notes.count > 0
            name: "Clear all"
            onClicked: {
                paper.fresh = 0;
                past.clear(Notes.Notifications.ClearExpired);
            }
        }
        Entry {
            tone: bell
            name: "System Settings"
            word: "↗"
            onClicked: KCMUtils.KCMLauncher.openSystemSettings("kcm_notifications")
        }
    }
}
