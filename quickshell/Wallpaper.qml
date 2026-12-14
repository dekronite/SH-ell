pragma Singleton

import Quickshell

Singleton {
    function set(path) {
        Quickshell.execDetached(["serpwall", "set", path])
    }

    function next() {
        Quickshell.execDetached(["serpwall", "random"])
    }

    function pair(file) {
        if (!file) return
        set(file)
    }

    function open() {
        Quickshell.execDetached(["serpwall"])
    }
}
