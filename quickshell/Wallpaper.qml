pragma Singleton

import Quickshell
import Quickshell.Io
import QtQuick

Singleton {
    id: root

    property var list: []
    property string current: ""

    function set(path) {
        current = path
        saveProc.running = true
    }

    function next() {
        if (list.length === 0) return
        const i = list.indexOf(current)
        set(list[(i + 1) % list.length])
    }

    // switch to the image with this file name, if it is in the folder
    function pair(file) {
        if (!file) return
        for (let i = 0; i < list.length; i++) {
            if (list[i].endsWith("/" + file)) { set(list[i]); return }
        }
    }

    function refresh() { listProc.running = true }

    Process {
        id: listProc
        command: ["sh", "-c", "$HOME/.config/quickshell/scripts/list-wallpapers.sh"]
        running: true
        stdout: StdioCollector {
            onStreamFinished: {
                root.list = this.text.trim().split("\n").filter(s => s.length > 0)
                if (root.current === "" && root.list.length > 0) root.current = root.list[0]
            }
        }
    }

    Process {
        id: saveProc
        command: ["sh", "-c", "mkdir -p $HOME/.local/state/rice && printf '%s' \"$1\" > $HOME/.local/state/rice/wallpaper", "sh", root.current]
    }

    Process {
        id: loadProc
        command: ["sh", "-c", "cat $HOME/.local/state/rice/wallpaper 2>/dev/null"]
        running: true
        stdout: StdioCollector {
            onStreamFinished: {
                const saved = this.text.trim()
                if (saved.length > 0) root.current = saved
            }
        }
    }
}
