/* The battery: how much, how long, and how hard the machine works. */
import QtQuick
import QtQuick.Layouts
import org.kde.kcmutils as KCMUtils
import org.kde.plasma.private.battery
import org.kde.plasma.private.batterymonitor

Spot {
    id: battery

    readonly property int level: cell.percent
    readonly property bool charging: cell.state === BatteryControlModel.Charging
    readonly property bool plugged: cell.pluggedIn
    here: cell.hasInternalBatteries
    icon: "battery-" + Math.round(level / 10) + (plugged ? "-plug" : "")
    about: "Battery, " + level + " percent"
    word: level

    property bool settled: false
    onPluggedChanged: if (settled) speak()
    onLevelChanged: {
        // Worth a word only when it runs low.
        if (settled && !plugged && [20, 10, 5].includes(level)) speak();
    }
    Timer {
        interval: 3000
        running: true
        onTriggered: battery.settled = true
    }
    readonly property string doing: {
        if (plugged && !charging) return level >= 95 ? "Full" : "Plugged in, not charging";
        const left = Math.round(cell.smoothedRemainingMsec / 60000);
        const time = left <= 0 ? "" : left < 60 ? left + " min" : Math.floor(left / 60) + " h" + (left % 60 >= 5 ? " " + left % 60 + " min" : "");
        return charging ? "Charging" + (time ? ", full in " + time : "") : time ? time + " left" : "On battery";
    }

    BatteryControlModel { id: cell }
    PowerProfilesControl {
        id: gears
        isSilent: true
    }
    InhibitionControl {
        id: awake
        isSilent: true
    }

    // What keeps the machine from sleeping, ourselves left out.
    readonly property string mine: "Asked for in Fresnel"
    readonly property var guards: Array.from(awake.requestedInhibitions ?? []).filter(i => i.reason !== mine)

    sheet: Sheet {
        id: paper
        tone: battery
        Text {
            text: battery.level
            color: battery.ink
            font.pixelSize: 46
            font.weight: Font.Light
            font.features: { "tnum": 1 }
        }
        Sheet.Under {
            tone: battery
            text: battery.doing
        }
        Rule { tone: battery }
        Repeater {
            model: [["power-saver", "Quiet", "Longest on battery"], ["balanced", "Balanced", ""], ["performance", "Fast", "Warmer and louder"]].filter(p => gears.profiles.includes(p[0]))
            Entry {
                required property var modelData
                tone: battery
                name: modelData[1]
                more: modelData[2]
                active: gears.activeProfile === modelData[0]
                word: active ? "✓" : ""
                onClicked: if (!active) gears.setProfile(modelData[0])
            }
        }
        Sheet.Under {
            tone: battery
            visible: text !== ""
            wrapMode: Text.WordWrap
            text: gears.degradationReason ? "Fast is held back: " + ({ "lap-detected": "the laptop is on your lap", "high-operating-temperature": "it is too hot" }[gears.degradationReason] ?? gears.degradationReason) : ""
        }
        Rule {
            tone: battery
            visible: gears.profiles.length > 0
        }
        Entry {
            tone: battery
            name: "Stay awake"
            more: "No sleep, no screen lock"
            flips: true
            on: awake.isManuallyInhibited
            onActed: on ? awake.uninhibit() : awake.inhibit(battery.mine)
        }
        Repeater {
            model: battery.guards
            Entry {
                required property var modelData
                tone: battery
                name: modelData.prettyName || modelData.appName
                more: (modelData.allowed ? "Keeps it awake" : "Not allowed to keep it awake") + (modelData.reason ? ": " + modelData.reason : "")
                active: false
                flips: true
                on: modelData.allowed
                onActed: awake.setInhibitionAllowed(modelData.appName, modelData.reason, !modelData.allowed)
            }
        }
        Fold {
            tone: battery
            page: paper
            key: "facts"
            name: "Batteries"
            more: "Health, and what else runs on one"
            inside: ColumnLayout {
                spacing: 6
                Repeater {
                    model: cell
                    ColumnLayout {
                        id: one
                        required property var model
                        Layout.fillWidth: true
                        spacing: 4
                        Fact {
                            tone: battery
                            what: one.model.PrettyName
                            value: one.model.Percent + "%"
                        }
                        Fact {
                            tone: battery
                            visible: one.model.IsPowerSupply && one.model.Capacity > 0
                            what: "Health"
                            value: one.model.Capacity + "% of new"
                        }
                    }
                }
                Fact {
                    tone: battery
                    visible: cell.chargeStopThreshold > 0 && cell.chargeStopThreshold < 100
                    what: "Stops charging at"
                    value: cell.chargeStopThreshold + "%"
                }
            }
        }
        Rule { tone: battery }
        Entry {
            tone: battery
            name: "System Settings"
            word: "↗"
            onClicked: KCMUtils.KCMLauncher.openSystemSettings("kcm_powerdevilprofilesconfig")
        }
    }
}
