import Quickshell
import QtQuick
import ".."
import "."

BarWidget {
    id: root

    SystemClock { id: clock; precision: SystemClock.Minutes }

    BarText {
        font.bold: true
        text: Qt.formatDateTime(clock.date, Config.vertical
            ? root.options.verticalFormat || "hh\nmm"
            : root.options.format || "ddd d MMM   hh:mm")
    }
}
