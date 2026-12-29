import Quickshell
import QtQuick
import ".."
import "."

BarWidget {
    id: root

    IconButton {
        // options: "command": ["fuzzel"], "icon": "/path/to/icon.svg"
        onClicked: Quickshell.execDetached(root.options.command || ["rofi", "-show", "drun"])

        Image {
            id: logo
            anchors.centerIn: parent
            width: parent.width - 10
            height: width
            sourceSize.width: 96
            sourceSize.height: 96
            fillMode: Image.PreserveAspectFit
            source: root.options.icon ? "file://" + root.options.icon : Qt.resolvedUrl("../assets/cachyos.svg")
        }

        BarText {
            anchors.centerIn: parent
            visible: logo.status !== Image.Ready
            text: "≡"
            color: Config.accent
        }
    }
}
