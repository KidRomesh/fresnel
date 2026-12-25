/* Sound: how loud, where to, and which app how much. */
import QtQuick
import QtQuick.Layouts
import org.kde.kcmutils as KCMUtils
import org.kde.plasma.private.volume

Spot {
    id: sound

    // What PulseAudio and PipeWire call 100%.
    readonly property int full: 65536
    readonly property var sink: PreferredDevice.sink ?? null
    readonly property int level: sink ? Math.round(sink.volume / full * 100) : 0
    readonly property bool still: sink?.muted ?? true

    icon: still || level === 0 ? "sound-off" : level < 25 ? "sound-0" : level < 60 ? "sound-1" : "sound-2"
    about: sink ? "Sound, " + (still ? "muted" : level + " percent") : "No sound device"
    word: talking && ear ? (mic?.muted ? "Mic off" : "Mic on") : still ? "Mute" : level
    // The word is about the microphone this time.
    property bool ear: false
    onTalkingChanged: if (!talking) ear = false
    function speakMic() {
        if (!mic) return;
        ear = true;
        speak();
    }

    // "Speakers" and "Headphones" say more than "Built-in Audio Analog Stereo".
    // Only for what is built in; anything you plug in has a name of its own.
    function called(it) {
        if (!it) return "";
        const own = /^alsa_(output|input)\.(pci|platform)/.test(it.name);
        return own && it.ports?.[it.activePortIndex]?.description || it.description || it.name;
    }
    function put(thing, percent) {
        thing.volume = Math.round(full * percent / 100);
        if (percent > 0 && thing.muted) thing.muted = false;
    }
    function nudge(thing, by) {
        const now = Math.round(thing.volume / full * 100);
        // Louder than full only if you already went there.
        put(thing, Math.max(0, Math.min(Math.max(100, now), now + 5 * by)));
    }
    onRolled: by => {
        if (sink) nudge(sink, by);
    }

    // Speak up when it changes, but not when it is only found at the start
    // or when another device takes over.
    property bool settled: false
    onSinkChanged: {
        settled = false;
        settle.restart();
    }
    Timer {
        id: settle
        interval: 600
        running: true
        onTriggered: sound.settled = true
    }
    onLevelChanged: if (settled) {
        ear = false;
        speak();
    }
    onStillChanged: if (settled) {
        ear = false;
        speak();
    }

    SinkModel {
        id: devices
    }
    SinkInputModel {
        id: streams
    }
    readonly property var mic: PreferredDevice.source ?? null
    readonly property int hears: mic ? Math.round(mic.volume / full * 100) : 0
    SourceModel {
        id: mics
    }

    sheet: Sheet {
        id: paper
        tone: sound
        Figure {
            tone: sound
            about: "Volume"
            value: sound.level
            opacity: sound.still ? 0.55 : 1
            onWanted: to => {
                if (sound.sink) sound.put(sound.sink, to);
            }
            Entry {
                tone: sound
                Layout.fillWidth: false
                Layout.preferredWidth: 78
                Layout.alignment: Qt.AlignVCenter
                name: "Mute"
                flips: true
                on: sound.still
                onActed: if (sound.sink) sound.sink.muted = !sound.sink.muted
            }
        }
        Sheet.Under {
            tone: sound
            visible: sound.sink === null
            text: "No sound device"
        }
        Rule { tone: sound }
        Repeater {
            model: devices
            Entry {
                required property var model
                readonly property var it: model.PulseObject
                tone: sound
                // Only real places to listen to.
                visible: it && !it.virtualDevice && it.name !== "auto_null"
                name: sound.called(it)
                active: it === sound.sink
                word: active ? "✓" : ""
                onClicked: it.default = true
            }
        }
        Rule {
            tone: sound
            visible: apps.some > 0
        }
        Repeater {
            id: apps
            readonly property int some: {
                let n = 0;
                for (let i = 0; i < count; ++i) if (itemAt(i)?.real) ++n;
                return n;
            }
            model: streams
            Fold {
                id: app
                required property var model
                required property int index
                readonly property var it: model.PulseObject
                readonly property bool real: it && !it.virtualStream && it.client?.name !== "libcanberra"
                readonly property int much: it ? Math.round(it.volume / sound.full * 100) : 0
                tone: sound
                page: paper
                key: "app" + (it?.index ?? index)
                visible: real
                name: it?.client?.name || it?.name || ""
                word: it?.muted ? "Muted" : much
                rolls: true
                onRolled: by => sound.nudge(it, by)
                inside: ColumnLayout {
                    spacing: 0
                    Slide {
                        tone: sound
                        about: app.name
                        value: app.much
                        most: Math.max(100, app.much)
                        onWanted: to => sound.put(app.it, Math.round(to))
                    }
                    Entry {
                        tone: sound
                        name: "Mute"
                        flips: true
                        on: app.it?.muted ?? false
                        onActed: app.it.muted = !app.it.muted
                    }
                }
            }
        }
        Rule {
            tone: sound
            visible: sound.mic !== null
        }
        Fold {
            tone: sound
            page: paper
            key: "mic"
            visible: sound.mic !== null
            name: "Microphone"
            more: sound.called(sound.mic)
            word: sound.mic?.muted ? "Muted" : sound.hears
            active: false
            // On means: it can hear you.
            flips: true
            on: !(sound.mic?.muted ?? true)
            onActed: sound.mic.muted = !sound.mic.muted
            rolls: true
            onRolled: by => sound.nudge(sound.mic, by)
            inside: ColumnLayout {
                spacing: 0
                Slide {
                    tone: sound
                    about: "Microphone"
                    value: sound.hears
                    most: Math.max(100, sound.hears)
                    onWanted: to => sound.put(sound.mic, Math.round(to))
                }
                Repeater {
                    model: mics
                    Entry {
                        required property var model
                        readonly property var it: model.PulseObject
                        tone: sound
                        // Every output also offers itself as something to record.
                        visible: it && !it.virtualDevice && !/\.monitor$/.test(it.name) && it.name !== "auto_null"
                        name: sound.called(it)
                        active: it === sound.mic
                        word: active ? "✓" : ""
                        onClicked: it.default = true
                    }
                }
            }
        }
        Rule { tone: sound }
        Entry {
            tone: sound
            name: "System Settings"
            word: "↗"
            onClicked: KCMUtils.KCMLauncher.openSystemSettings("kcm_pulseaudio")
        }
    }
}
