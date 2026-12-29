import QtQuick

// round bar button: a glyph, or any child placed inside it
Rectangle {
    id: root

    property string glyph: ""
    property bool active: false
    signal clicked(var event)

    width: Config.itemSize
    height: Config.itemSize
    radius: Math.min(Config.radius, height / 2)
    color: mouse.containsMouse || active ? Config.surface : "transparent"
    border.width: 1
    border.color: mouse.containsMouse || active ? Config.accent : Config.muted
    Behavior on color { ColorAnimation { duration: 150 } }

    BarText {
        anchors.centerIn: parent
        text: root.glyph
        color: Config.accent
    }

    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        cursorShape: Qt.PointingHandCursor
        onClicked: event => root.clicked(event)
    }
}
