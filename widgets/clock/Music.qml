/* Whatever is playing, through Plasma's own list of players. */
import QtQuick
import org.kde.plasma.private.mpris as Mpris

Item {
    id: music
    visible: false

    property bool watching: false
    readonly property Mpris.PlayerContainer player: players.currentPlayer
    // Some players never say what they play, so their own name has to do.
    readonly property bool there: (player?.playbackStatus ?? 0) > Mpris.PlaybackStatus.Stopped
    readonly property string title: player?.track || player?.identity || "Something is playing"
    readonly property bool running: player?.playbackStatus === Mpris.PlaybackStatus.Playing
    readonly property real position: player?.position ?? 0

    function jump(to) {
        player.position = Math.round(to);
    }
    Mpris.Mpris2Model {
        id: players
    }
    // Players don't tell where they are; they are asked while you look.
    Timer {
        interval: 1000
        running: music.watching && music.running
        repeat: true
        triggeredOnStart: true
        onTriggered: music.player?.updatePosition()
    }
}
