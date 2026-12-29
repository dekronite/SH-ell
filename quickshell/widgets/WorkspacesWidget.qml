import Quickshell.Hyprland
import QtQuick
import ".."
import "."

BarWidget {
    id: root

    Grid {
        columns: Config.vertical ? 1 : -1
        rows: Config.vertical ? -1 : 1
        spacing: 6
        horizontalItemAlignment: Grid.AlignHCenter
        verticalItemAlignment: Grid.AlignVCenter

        Repeater {
            model: Niri.available
                ? Niri.workspaces.filter(w => w.output === root.bar.screen.name)
                : Hyprland.workspaces

            Rectangle {
                required property var modelData
                readonly property bool focused: Niri.available ? modelData.is_focused : modelData.focused
                readonly property bool current: Niri.available ? modelData.is_active : modelData.active
                readonly property int longSide: focused ? 28 : 10

                width: Config.vertical ? 10 : longSide
                height: Config.vertical ? longSide : 10
                radius: 5
                color: focused ? Config.accent : current ? Config.muted : Config.surface
                border.width: focused ? 0 : 1
                border.color: Config.muted
                Behavior on width { NumberAnimation { duration: 150 } }
                Behavior on height { NumberAnimation { duration: 150 } }

                MouseArea {
                    anchors.fill: parent
                    onClicked: Niri.available ? Niri.focusWorkspace(modelData.id) : modelData.activate()
                }
            }
        }
    }
}
