import Quickshell
import QtQuick

// A popup that opens away from the bar, whichever edge the bar is on.
PopupWindow {
    id: popup

    required property var bar
    required property Item target
    required property string name

    readonly property int side: ({ top: Edges.Bottom, bottom: Edges.Top,
                                   left: Edges.Right, right: Edges.Left })[Config.position]

    visible: bar.openPopup === name
    grabFocus: true          // clicking elsewhere closes it, on niri and Hyprland
    color: "transparent"
    anchor.item: target
    anchor.edges: side
    anchor.gravity: side

    onVisibleChanged: if (!visible && bar.openPopup === name) bar.openPopup = ""
}
