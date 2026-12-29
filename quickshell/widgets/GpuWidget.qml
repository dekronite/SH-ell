import QtQuick
import ".."
import "."

BarWidget {
    BarText {
        color: Config.muted
        text: (Config.vertical ? "gpu\n" : "gpu ") + Stats.gpu + "°"
    }
}
