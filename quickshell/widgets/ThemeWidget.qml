import QtQuick
import ".."
import "."

BarWidget {
    id: root
    readonly property bool open: bar.openPopup === "theme"

    Rectangle {
        id: button
        width: Config.vertical ? Config.itemSize : row.implicitWidth + 24
        height: Config.itemSize
        radius: Math.min(Config.radius, height / 2)
        color: (mouse.containsMouse || root.open) ? Config.surface : "transparent"
        border.width: 1
        border.color: root.open ? Config.accent : Config.muted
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
                color: Config.accent
            }

            BarText {
                visible: !Config.vertical
                anchors.verticalCenter: parent.verticalCenter
                text: Theme.name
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

    BarPopup {
        bar: root.bar
        target: button
        name: "theme"
        implicitWidth: 276
        implicitHeight: list.implicitHeight + 36

        Rectangle {
            anchors.fill: parent
            anchors.margins: 8
            radius: 16
            color: Qt.rgba(Config.bg.r, Config.bg.g, Config.bg.b, 0.95)
            border.width: 1
            border.color: Config.muted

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
                        color: itemMouse.containsMouse ? Config.surface : "transparent"
                        border.width: item.index === Theme.index ? 1 : 0
                        border.color: Config.accent

                        Column {
                            anchors { left: parent.left; leftMargin: 12; verticalCenter: parent.verticalCenter }
                            spacing: 5

                            Text {
                                text: item.modelData.name
                                color: Config.text
                                font.pixelSize: Config.fontSize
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
                                        border.color: Config.muted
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
