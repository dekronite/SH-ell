import Quickshell
import ".."
import "."

BarWidget {
    IconButton {
        glyph: "◈"
        onClicked: Quickshell.execDetached(["sh", "-c", "pkill -x skyline || (command -v skyline >/dev/null 2>&1 && skyline || /usr/local/bin/skyline)"])
    }
}
