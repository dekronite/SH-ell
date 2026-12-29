import Quickshell.Services.Pipewire
import QtQuick
import ".."
import "."

BarWidget {
    readonly property var sink: Pipewire.defaultAudioSink

    PwObjectTracker { objects: [ Pipewire.defaultAudioSink ] }

    BarText {
        color: Config.accent
        text: {
            const audio = sink ? sink.audio : null
            const value = !audio ? "--" : audio.muted ? "off" : Math.round(audio.volume * 100) + "%"
            return (Config.vertical ? "vol\n" : "vol ") + value
        }

        MouseArea {
            anchors.fill: parent
            onClicked: if (sink && sink.audio) sink.audio.muted = !sink.audio.muted
            onWheel: event => {
                if (sink && sink.audio)
                    sink.audio.volume = Math.max(0, Math.min(1, sink.audio.volume + (event.angleDelta.y > 0 ? 0.05 : -0.05)))
            }
        }
    }
}
