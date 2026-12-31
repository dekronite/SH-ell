pragma Singleton

import Quickshell
import Quickshell.Io
import QtQuick

// Bar settings, read from ~/.config/sh-ell/bar.json and reloaded when it changes.
Singleton {
    id: root

    readonly property var defaults: ({
        position: "top",          // top | bottom | left | right
        style: "floating",        // floating | attached | concave
        length: 1.0,              // share of the screen edge, 0.2 - 1
        thickness: 40,
        margin: { edge: 6, side: 8 },
        radius: 20,
        opacity: 0.4,
        blur: true,
        shadow: 0,                // shadow size in px, 0 = flat
        border: { width: 1, color: "" },
        colors: { background: "", surface: "", text: "", accent: "", accent2: "", muted: "" },
        font: { family: "", size: 13 },
        spacing: 14,
        padding: 12,
        start: ["workspaces", "title"],
        center: ["clock"],
        end: ["media", "cpu", "ram", "gpu", "volume", "wallpaper", "skyline", "settings", "launcher"]
    })

    // the default appearance, taken from assets/default.jpg
    readonly property var appearance: ({
        background: "#0c1d23",
        surface: "#1ce3ecea",     // a faint tint, #aarrggbb
        text: "#e3ecea",
        accent: "#8fc2c4",
        accent2: "#b9d4d2",
        muted: "#93adad"
    })

    property var data: defaults

    readonly property string position: oneOf(data.position, ["top", "bottom", "left", "right"], "top")
    readonly property string style: oneOf(data.style, ["floating", "attached", "concave"], "floating")
    readonly property bool vertical: position === "left" || position === "right"
    readonly property real length: num(data.length, 1, 0.2, 1)
    readonly property int thickness: num(data.thickness, 40, 24, 120)
    readonly property int edgeMargin: style === "floating" ? num(data.margin.edge, 6, 0, 200) : 0
    readonly property int sideMargin: style === "floating" ? num(data.margin.side, 8, 0, 500) : 0
    readonly property int radius: num(data.radius, 20, 0, 60)
    readonly property real opacity: num(data.opacity, 0.4, 0, 1)
    readonly property bool blur: data.blur !== false
    readonly property int shadow: num(data.shadow, 0, 0, 40)
    readonly property int borderWidth: num(data.border.width, 1, 0, 8)
    readonly property int spacing: num(data.spacing, 14, 0, 80)
    readonly property int padding: num(data.padding, 12, 0, 80)
    readonly property string fontFamily: data.font.family || Qt.application.font.family
    readonly property int fontSize: num(data.font.size, 13, 8, 32)
    readonly property int itemSize: Math.max(18, thickness - 12)

    readonly property color bg: data.colors.background || appearance.background
    readonly property color surface: data.colors.surface || appearance.surface
    readonly property color text: data.colors.text || appearance.text
    readonly property color accent: data.colors.accent || appearance.accent
    readonly property color accent2: data.colors.accent2 || appearance.accent2
    readonly property color muted: data.colors.muted || appearance.muted
    readonly property color borderColor: data.border.color || Qt.rgba(muted.r, muted.g, muted.b, 0.35)

    function oneOf(v, list, fallback) { return list.indexOf(v) >= 0 ? v : fallback }

    function num(v, fallback, min, max) {
        return typeof v === "number" && isFinite(v) ? Math.max(min, Math.min(max, v)) : fallback
    }

    // a widget entry is either "clock" or { "type": "clock", ...options }
    function widgets(section) {
        const list = Array.isArray(data[section]) ? data[section] : defaults[section]
        return list.map(e => typeof e === "string" ? { type: e } : e)
                   .filter(e => e && typeof e.type === "string" && /^[a-z]+$/.test(e.type))
    }

    function load(source) {
        let user
        try {
            user = JSON.parse(source)
        } catch (e) {
            console.warn("bar.json ignored:", e.message)
            return
        }
        const out = Object.assign({}, defaults, user)
        for (const key of ["margin", "border", "colors", "font"])
            out[key] = Object.assign({}, defaults[key], user[key])
        data = out
    }

    FileView {
        path: (Quickshell.env("XDG_CONFIG_HOME") || Quickshell.env("HOME") + "/.config") + "/sh-ell/bar.json"
        watchChanges: true
        printErrors: false
        onFileChanged: reload()
        onLoaded: root.load(text())
        onLoadFailed: root.data = root.defaults
    }
}
