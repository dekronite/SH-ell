import QtQuick
import ".."

Rectangle {
    id: root

    property string glyph: ""
    signal clicked()

    width: 28
    height: 26
    radius: 9
    color: mouse.containsMouse ? Config.surface : "transparent"
    border.width: 1
    border.color: mouse.containsMouse ? Config.accent : Config.muted

    BarText { anchors.centerIn: parent; text: root.glyph }

    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: root.clicked()
    }
}
