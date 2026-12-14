import QtQuick

Item {
    id: root

    implicitWidth: button.width
    implicitHeight: button.height

    Rectangle {
        id: button
        height: 28
        width: label.implicitWidth + 24
        radius: 14
        color: mouse.containsMouse ? Theme.surface : "transparent"
        border.width: 1
        border.color: mouse.containsMouse ? Theme.accent : Theme.muted
        Behavior on color { ColorAnimation { duration: 150 } }
        Behavior on border.color { ColorAnimation { duration: 150 } }

        Text {
            id: label
            anchors.centerIn: parent
            text: "Wallpaper"
            color: Theme.text
            font.pixelSize: 13
        }

        MouseArea {
            id: mouse
            anchors.fill: parent
            hoverEnabled: true
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            cursorShape: Qt.PointingHandCursor
            onClicked: function(ev) {
                if (ev.button === Qt.RightButton) {
                    Wallpaper.next()
                } else {
                    Wallpaper.open()
                }
            }
        }
    }
}
