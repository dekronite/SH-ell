import QtQuick
import ".."
import "."

BarWidget {
    BarText {
        color: Config.muted
        text: (Config.vertical ? "ram\n" : "ram ") + Stats.ram + "%"
    }
}
