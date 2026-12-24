/* Asks the fresnel program things, and says when to ask again. */
import QtQuick
import org.kde.kirigami as Kirigami
import org.kde.plasma.plasma5support as P5Support

Item {
    id: teller

    required property string program
    // Fresnel turns this up when a setting of this widget changed.
    property int tick: 0
    property var state: ({ picture: "", colors: { window: "#201c2c", text: "#ece8f2", accent: "#cbb2e8" } })
    property var waiting: ({})
    signal minute

    function quote(text) {
        return "'" + String(text).replace(/'/g, "'\\''") + "'";
    }
    // `done` gets the words, or null when it didn't work.
    function ask(args, done) {
        const line = [program].concat(args).map(quote).join(" ");
        waiting[line] = done ?? (() => {});
        shell.connectSource(line);
    }
    function look() {
        ask(["state"], out => {
            if (out !== null) state = JSON.parse(out);
        });
    }
    Component.onCompleted: look()
    onTickChanged: soon.restart()

    // A new wallpaper brings new colours; that is the sign to look again.
    readonly property string mood: String(Kirigami.Theme.highlightColor) + Kirigami.Theme.backgroundColor
    onMoodChanged: soon.restart()
    Timer {
        id: soon
        interval: 700
        onTriggered: teller.look()
    }
    Timer {
        interval: 60000
        running: teller.visible
        repeat: true
        onTriggered: teller.minute()
    }
    P5Support.DataSource {
        id: shell
        engine: "executable"
        onNewData: (source, data) => {
            disconnectSource(source);
            const done = teller.waiting[source];
            delete teller.waiting[source];
            done?.(data["exit code"] === 0 ? String(data.stdout) : null);
        }
    }
}
