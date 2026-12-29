import Quickshell.Wayland
import QtQuick
import ".."
import "."

BarWidget {
    id: root
    readonly property int maxLength: options.maxLength || 240
    shown: label.text !== ""

    Item {
        width: Config.vertical ? label.height : label.width
        height: Config.vertical ? label.width : label.height

        BarText {
            id: label
            anchors.centerIn: parent
            rotation: Config.vertical ? 90 : 0
            width: Math.min(implicitWidth, root.maxLength)
            elide: Text.ElideRight
            text: ToplevelManager.activeToplevel ? ToplevelManager.activeToplevel.title : ""
        }
    }
}
