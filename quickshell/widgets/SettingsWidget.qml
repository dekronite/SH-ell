import Quickshell
import ".."
import "."

BarWidget {
    IconButton {
        glyph: "⚙"
        onClicked: {
            bar.openPopup = ""
            Quickshell.execDetached(["sh", "-c", "pkill -x sh-ell-settings || sh-ell-settings"])
        }
    }
}
