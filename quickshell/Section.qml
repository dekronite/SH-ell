import QtQuick
import "widgets"   // makes Quickshell scan the folder the Loader reads from

// one of the three widget groups; a row on horizontal bars, a column on vertical ones
Grid {
    id: root

    required property var bar
    required property string name

    columns: Config.vertical ? 1 : -1
    rows: Config.vertical ? -1 : 1
    spacing: Config.spacing
    horizontalItemAlignment: Grid.AlignHCenter
    verticalItemAlignment: Grid.AlignVCenter

    Repeater {
        model: Config.widgets(root.name)

        Loader {
            id: slot
            required property var modelData
            visible: status === Loader.Ready && item.shown

            Component.onCompleted: setSource(
                "widgets/" + modelData.type.charAt(0).toUpperCase() + modelData.type.slice(1) + "Widget.qml",
                { bar: root.bar, options: modelData })
        }
    }
}
