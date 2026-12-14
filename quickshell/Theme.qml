pragma Singleton

import Quickshell
import Quickshell.Io
import QtQuick

Singleton {
    id: root

    // "wallpaper" is the file name (in ~/Pictures/Wallpapers) that goes with a theme
    readonly property var themes: [
        { name: "Mojave Night", wallpaper: "mojave-night.jpg",
          bg: "#0D0B14", surface: "#242233", text: "#E8E4F0",
          accent: "#A67BE0", accent2: "#D4685C", muted: "#6B6A80",
          good: "#8FBF8F", warn: "#D9A560", bad: "#E06C75" },
        { name: "Tokyo Ghoul", wallpaper: "tokyo-ghoul.png",
          bg: "#F4F4F6", surface: "#E2E2E8", text: "#111118",
          accent: "#C0172B", accent2: "#424153", muted: "#8A8A94",
          good: "#3E7C59", warn: "#B7791F", bad: "#C0172B" },
        { name: "Dracula",
          bg: "#282A36", surface: "#44475A", text: "#F8F8F2",
          accent: "#BD93F9", accent2: "#FF79C6", muted: "#6272A4",
          good: "#50FA7B", warn: "#FFB86C", bad: "#FF5555" },
        { name: "Frostwood",
          bg: "#0B1018", surface: "#141B26", text: "#E6EEF7",
          accent: "#6FA8DC", accent2: "#B08A4F", muted: "#3A4658",
          good: "#86A978", warn: "#D0A965", bad: "#D06A60" },
        { name: "Catppuccin Mocha", wallpaper: "snowy-map.png",
          bg: "#1E1E2E", surface: "#313244", text: "#CDD6F4",
          accent: "#89B4FA", accent2: "#CBA6F7", muted: "#6C7086",
          good: "#A6E3A1", warn: "#FAB387", bad: "#F38BA8" }
    ]

    property int index: 0
    readonly property var t: themes[index]

    readonly property string name: t.name
    readonly property color bg: t.bg
    readonly property color surface: t.surface
    readonly property color text: t.text
    readonly property color accent: t.accent
    readonly property color accent2: t.accent2
    readonly property color muted: t.muted
    readonly property color good: t.good
    readonly property color warn: t.warn
    readonly property color bad: t.bad

    function set(i) {
        index = ((i % themes.length) + themes.length) % themes.length
        saveProc.running = true
        applyProc.running = true
        // themes built around a picture switch to it
        Wallpaper.pair(themes[index].wallpaper)
    }

    function next() { set(index + 1) }

    Process {
        id: saveProc
        command: ["sh", "-c", "mkdir -p $HOME/.local/state/sh-ell && echo " + root.index + " > $HOME/.local/state/sh-ell/theme"]
    }

    // writes ~/.config/rofi/colors.rasi so rofi follows the theme
    Process {
        id: applyProc
        command: ["sh", "-c", Qt.resolvedUrl("scripts/apply-theme.sh").toString().replace("file://", "") + " \"$@\"", "sh",
                  root.t.bg, root.t.surface, root.t.text, root.t.accent, root.t.accent2, root.t.muted]
    }

    Process {
        id: loadProc
        command: ["sh", "-c", "cat $HOME/.local/state/sh-ell/theme $HOME/.local/state/rice/theme 2>/dev/null | head -n1 || echo 0"]
        running: true
        stdout: StdioCollector {
            onStreamFinished: {
                const n = parseInt(this.text)
                if (!isNaN(n)) root.index = ((n % root.themes.length) + root.themes.length) % root.themes.length
                applyProc.running = true
            }
        }
    }
}
