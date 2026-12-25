/* Light: the screen, the keyboard, and the warm colours of the evening. */
import QtQuick
import QtQuick.Layouts
import org.kde.kcmutils as KCMUtils
import org.kde.plasma.plasma5support as P5Support
import org.kde.plasma.private.brightnesscontrolplugin
import org.kde.plasma.workspace.dbus as DBus

Spot {
    id: light

    here: screens.isBrightnessAvailable && main !== null
    icon: level < 40 ? "light-low" : "light-high"
    about: "Brightness, " + level + " percent"
    word: level

    // The first screen; others get a line of their own.
    readonly property var main: watch.count > 0 ? watch.objectAt(0) : null
    readonly property int level: main?.percent ?? 0
    property bool settled: false
    onLevelChanged: if (settled) speak()
    onMainChanged: {
        settled = false;
        settle.restart();
    }
    Timer {
        id: settle
        interval: 1500
        running: true
        onTriggered: light.settled = true
    }
    function put(screen, percent) {
        // Never quite dark: nobody finds the way back on a black screen.
        const to = Math.max(1, Math.min(100, percent));
        screens.setBrightness(screen.model.displayName, Math.round(screen.model.maxBrightness * to / 100));
    }
    onRolled: by => {
        if (main) put(main, level + 5 * by);
    }

    ScreenBrightnessControl {
        id: screens
        isSilent: true
    }
    Instantiator {
        id: watch
        model: screens.displays
        delegate: QtObject {
            required property var model
            readonly property int percent: model.maxBrightness > 0 ? Math.round(100 * model.brightness / model.maxBrightness) : 0
        }
    }
    KeyboardBrightnessControl {
        id: keys
        isSilent: true
    }
    DBus.Properties {
        id: night
        busType: DBus.BusType.Session
        service: "org.kde.KWin.NightLight"
        path: "/org/kde/KWin/NightLight"
        iface: "org.kde.KWin.NightLight"
        readonly property bool set: Boolean(properties.enabled)
        readonly property bool paused: Boolean(properties.inhibited)
        readonly property bool warm: Boolean(properties.running) && Number(properties.currentTemperature) < 6400
        // Plain daylight is 6500; the smaller, the warmer.
        readonly property int aim: Number(properties.targetTemperature)
        onAimChanged: if (aim > 0 && aim < 6400) light.warmth = aim
    }
    property int warmth: 4500
    P5Support.DataSource {
        id: shell
        engine: "executable"
        onNewData: (source, data) => disconnectSource(source)
    }
    function keep(key, type, value) {
        shell.connectSource("kwriteconfig6 --notify --file kwinrc --group NightColor --key " + key + " --type " + type + " " + value);
    }
    function taste(how) {
        shell.connectSource("busctl --user call org.kde.KWin /org/kde/KWin/NightLight org.kde.KWin.NightLight " + how);
    }
    // Not every pixel of the way: five times a second is smooth enough.
    Timer {
        id: soon
        interval: 200
        onTriggered: light.taste("preview u " + light.warmth)
    }

    sheet: Sheet {
        id: paper
        tone: light
        Figure {
            tone: light
            about: "Brightness"
            value: light.level
            onWanted: to => {
                if (light.main) light.put(light.main, to);
            }
        }
        Sheet.Under {
            tone: light
            text: watch.count > 1 ? light.main?.model.label ?? "Screen" : "Screen"
        }
        Rule { tone: light }
        Repeater {
            model: Math.max(0, watch.count - 1)
            Fold {
                id: other
                required property int index
                readonly property var it: watch.objectAt(index + 1)
                tone: light
                page: paper
                key: "screen" + index
                name: it?.model.label ?? ""
                word: it?.percent ?? ""
                rolls: true
                onRolled: by => light.put(it, it.percent + 5 * by)
                inside: Slide {
                    tone: light
                    about: other.name
                    value: other.it?.percent ?? 0
                    onWanted: to => light.put(other.it, Math.round(to))
                }
            }
        }
        Fold {
            tone: light
            page: paper
            key: "keys"
            visible: keys.isBrightnessAvailable
            name: "Keyboard light"
            word: keys.brightness === 0 ? "" : Math.round(100 * keys.brightness / keys.brightnessMax)
            flips: true
            on: keys.brightness > 0
            onActed: keys.brightness = keys.brightness === 0 ? keys.brightnessMax : 0
            rolls: true
            onRolled: by => keys.brightness = Math.max(0, Math.min(keys.brightnessMax, keys.brightness + by * Math.max(1, Math.round(keys.brightnessMax / 10))))
            inside: Slide {
                tone: light
                about: "Keyboard light"
                value: keys.brightness
                most: keys.brightnessMax
                step: Math.max(1, keys.brightnessMax / 10)
                onWanted: to => keys.brightness = Math.round(to)
            }
        }
        Fold {
            tone: light
            page: paper
            key: "night"
            name: "Night light"
            more: !night.set ? "Warmer colours in the evening" : night.paused ? "Paused" : night.warm ? "On, warm colours" : "Starts in the evening"
            flips: true
            on: night.set
            onActed: light.keep("Active", "bool", night.set ? "false" : "true")
            inside: ColumnLayout {
                spacing: 0
                Sheet.Under {
                    tone: light
                    text: "How warm. The screen shows it while you move."
                }
                Slide {
                    tone: light
                    about: "Warmth"
                    value: (6500 - light.warmth) / 45
                    onWanted: to => {
                        light.warmth = Math.round((6500 - 45 * to) / 100) * 100;
                        if (!soon.running) soon.start();
                    }
                    onSettled: {
                        soon.stop();
                        light.keep("NightTemperature", "int", light.warmth);
                        light.taste("stopPreview");
                    }
                }
                Entry {
                    tone: light
                    visible: night.set
                    name: "Pause for now"
                    more: "For true colours, say in a photo"
                    flips: true
                    on: night.paused
                    onActed: NightLightInhibitor.toggleInhibition()
                }
            }
        }
        Rule { tone: light }
        Entry {
            tone: light
            name: "System Settings"
            word: "↗"
            onClicked: KCMUtils.KCMLauncher.openSystemSettings("kcm_nightlight")
        }
    }
}
