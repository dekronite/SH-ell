import Quickshell
import Quickshell.Hyprland
import QtQuick

Item {
    id: root
    required property var bar
    readonly property bool open: bar.openPopup === "wallpaper"

    implicitWidth: button.width
    implicitHeight: button.height

    Rectangle {
        id: button
        height: 28
        width: label.implicitWidth + 24
        radius: 14
        color: (mouse.containsMouse || root.open) ? Theme.surface : "transparent"
        border.width: 1
        border.color: root.open ? Theme.accent : Theme.muted
        Behavior on color { ColorAnimation { duration: 150 } }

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
            cursorShape: Qt.PointingHandCursor
            onClicked: {
                if (!root.open) Wallpaper.refresh()
                root.bar.openPopup = root.open ? "" : "wallpaper"
            }
        }
    }

    HyprlandFocusGrab {
        windows: [ popup, root.bar ]
        active: root.open
        onCleared: root.bar.openPopup = ""
    }

    PopupWindow {
        id: popup
        visible: root.open
        anchor.item: button
        anchor.edges: Edges.Bottom | Edges.Right
        anchor.gravity: Edges.Bottom | Edges.Left
        implicitWidth: 420
        implicitHeight: 340
        color: "transparent"

        Rectangle {
            anchors.fill: parent
            anchors.topMargin: 8
            radius: 16
            color: Qt.rgba(Theme.bg.r, Theme.bg.g, Theme.bg.b, 0.95)
            border.width: 1
            border.color: Theme.muted

            Text {
                visible: Wallpaper.list.length === 0
                anchors.centerIn: parent
                text: "No images in ~/Pictures/Wallpapers"
                color: Theme.muted
                font.pixelSize: 13
            }

            GridView {
                id: grid
                anchors { fill: parent; margins: 12 }
                cellWidth: 132
                cellHeight: 88
                clip: true
                model: Wallpaper.list

                delegate: Item {
                    id: cell
                    required property string modelData
                    width: grid.cellWidth
                    height: grid.cellHeight

                    Rectangle {
                        anchors { fill: parent; margins: 4 }
                        radius: 10
                        color: Theme.surface
                        border.width: cell.modelData === Wallpaper.current ? 2 : 0
                        border.color: Theme.accent

                        Image {
                            anchors { fill: parent; margins: 3 }
                            source: "file://" + cell.modelData
                            sourceSize.width: 240
                            sourceSize.height: 160
                            fillMode: Image.PreserveAspectCrop
                            asynchronous: true
                            clip: true
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: Wallpaper.set(cell.modelData)
                        }
                    }
                }
            }
        }
    }
}
