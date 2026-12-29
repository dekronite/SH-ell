import Quickshell.Services.Mpris
import QtQuick
import ".."
import "."

BarWidget {
    id: root
    readonly property var player: Mpris.players.values.length > 0 ? Mpris.players.values[0] : null
    shown: player !== null

    BarText {
        readonly property string icon: root.player && root.player.isPlaying ? "♪" : "‖"
        color: Config.accent2
        width: Config.vertical ? implicitWidth : Math.min(implicitWidth, root.options.maxLength || 200)
        elide: Text.ElideRight
        text: !root.player ? "" : Config.vertical ? icon : icon + " " + root.player.trackTitle

        MouseArea {
            anchors.fill: parent
            onClicked: if (root.player) root.player.togglePlaying()
        }
    }
}
