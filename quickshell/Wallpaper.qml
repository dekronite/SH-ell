pragma Singleton

import Quickshell

Singleton {
    function set(path) {
        Quickshell.execDetached(["wallpaper-switcher", "set", path])
    }

    function next() {
        Quickshell.execDetached(["wallpaper-switcher", "random"])
    }

    function pair(file) {
        if (!file) return
        set(file)
    }

    function open() {
        Quickshell.execDetached(["wallpaper-switcher"])
    }
}
