import Quickshell
import Quickshell.Hyprland
import QtQuick

Item {
    id: root
    required property var bar
    readonly property bool open: bar.openPopup === "theme"

    implicitWidth: button.width
    implicitHeight: button.height

    Rectangle {
        id: button
        height: 28
        width: row.implicitWidth + 24
        radius: 14
        color: (mouse.containsMouse || root.open) ? Theme.surface : "transparent"
        border.width: 1
        border.color: root.open ? Theme.accent : Theme.muted
        Behavior on color { ColorAnimation { duration: 150 } }

        Row {
            id: row
            anchors.centerIn: parent
            spacing: 8

            Rectangle {
                anchors.verticalCenter: parent.verticalCenter
                width: 10
                height: 10
                radius: 5
                color: Theme.accent
            }

            Text {
                anchors.verticalCenter: parent.verticalCenter
                text: Theme.name
                color: Theme.text
                font.pixelSize: 13
            }
        }

        MouseArea {
            id: mouse
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: root.bar.openPopup = root.open ? "" : "theme"
        }
    }

    // closes the popup when you click somewhere else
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
        implicitWidth: 260
        implicitHeight: list.implicitHeight + 36
        color: "transparent"

        Rectangle {
            anchors.fill: parent
            anchors.topMargin: 8
            radius: 16
            color: Qt.rgba(Theme.bg.r, Theme.bg.g, Theme.bg.b, 0.95)
            border.width: 1
            border.color: Theme.muted

            Column {
                id: list
                anchors { fill: parent; margins: 10 }
                spacing: 6

                Repeater {
                    model: Theme.themes

                    Rectangle {
                        id: item
                        required property var modelData
                        required property int index

                        width: list.width
                        height: 48
                        radius: 12
                        color: itemMouse.containsMouse ? Theme.surface : "transparent"
                        border.width: item.index === Theme.index ? 1 : 0
                        border.color: Theme.accent

                        Column {
                            anchors { left: parent.left; leftMargin: 12; verticalCenter: parent.verticalCenter }
                            spacing: 5

                            Text {
                                text: item.modelData.name
                                color: Theme.text
                                font.pixelSize: 13
                                font.bold: item.index === Theme.index
                            }

                            Row {
                                spacing: 4

                                Repeater {
                                    model: [item.modelData.bg, item.modelData.surface, item.modelData.accent,
                                            item.modelData.accent2, item.modelData.text]

                                    Rectangle {
                                        required property var modelData
                                        width: 14
                                        height: 14
                                        radius: 4
                                        color: modelData
                                        border.width: 1
                                        border.color: Theme.muted
                                    }
                                }
                            }
                        }

                        MouseArea {
                            id: itemMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: Theme.set(item.index)
                        }
                    }
                }
            }
        }
    }
}
