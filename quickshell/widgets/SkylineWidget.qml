import QtQuick
import ".."
import "."

BarWidget {
    id: root

    IconButton {
        id: button
        glyph: "◈"
        active: root.bar.openPopup === "skyline"
        onClicked: root.bar.openPopup = active ? "" : "skyline"
        Component.onCompleted: root.bar.skylineAnchor = button
    }
}
