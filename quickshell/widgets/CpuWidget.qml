import QtQuick
import ".."
import "."

BarWidget {
    BarText {
        color: Config.muted
        text: (Config.vertical ? "cpu\n" : "cpu ") + Stats.cpu + "%"
    }
}
