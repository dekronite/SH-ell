import QtQuick
import ".."
import "."

BarWidget {
    Rectangle {
        width: Config.vertical ? Config.itemSize : label.implicitWidth + 24
        height: Config.itemSize
        radius: Math.min(Config.radius, height / 2)
        color: mouse.containsMouse ? Config.surface : "transparent"
        border.width: 1
        border.color: mouse.containsMouse ? Config.accent : Config.muted

        BarText {
            id: label
            anchors.centerIn: parent
            text: Config.vertical ? "▣" : "Wallpaper"
        }

        MouseArea {
            id: mouse
            anchors.fill: parent
            hoverEnabled: true
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            cursorShape: Qt.PointingHandCursor
            onClicked: event => event.button === Qt.RightButton ? Wallpaper.next() : Wallpaper.open()
        }
    }
}
