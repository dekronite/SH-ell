import Quickshell
import QtQuick
import ".."
import "."

BarWidget {
    id: root

    IconButton {
        // options: "command": ["fuzzel"], "glyph": "≡"
        glyph: root.options.glyph || "≡"
        onClicked: Quickshell.execDetached(root.options.command || ["rofi", "-show", "drun"])
    }
}
