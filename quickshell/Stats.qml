pragma Singleton

import Quickshell
import Quickshell.Io
import QtQuick

Singleton {
    id: root
    property int cpu: 0
    property int ram: 0
    property string gpu: "-"

    Process {
        id: proc
        command: ["sh", Qt.resolvedUrl("scripts/stats.sh").toString().replace("file://", "")]
        running: true
        stdout: StdioCollector {
            onStreamFinished: {
                const p = this.text.trim().split(" ")
                if (p.length >= 3) {
                    root.cpu = parseInt(p[0])
                    root.ram = parseInt(p[1])
                    root.gpu = p[2]
                }
            }
        }
    }

    Timer {
        interval: 3000
        running: true
        repeat: true
        onTriggered: proc.running = true
    }
}
