import Quickshell
import Quickshell.Hyprland
import Quickshell.Io
import Quickshell.Wayland
import QtQuick

Scope {
    Process {
        id: wallpaperDaemon
        command: ["sh", Qt.resolvedUrl("scripts/start-wallpaper.sh").toString().replace("file://", ""),
                  Qt.resolvedUrl("assets/default.jpg").toString().replace("file://", "")]
        running: true
    }

    IpcHandler {
        target: "wallpaper"
        function next(): void { Wallpaper.next() }
        function set(path: string): void { Wallpaper.set(path) }
        function open(): void { Wallpaper.open() }
    }

    IpcHandler {
        target: "skyline"
        function toggle(): void {
            const open = bars.instances.find(w => w.openPopup === "skyline")
            if (open) {
                open.openPopup = ""
                return
            }
            // open on the monitor in use
            const focused = Niri.available ? Niri.workspaces.find(w => w.is_focused)?.output
                                           : Hyprland.focusedMonitor?.name
            const bar = bars.instances.find(w => w.screen.name === focused) ?? bars.instances[0]
            if (bar) bar.openPopup = "skyline"
        }
    }

    // ---------- bar ----------
    Variants {
        id: bars
        model: Quickshell.screens

        PanelWindow {
            id: win
            required property var modelData
            screen: modelData

            // name of the open popup, "" for none
            property string openPopup: ""
            // set by the open popup: where it joins the bar
            property var joint: null
            // the skyline button, if the bar has one
            property Item skylineAnchor: null

            // a popup holds the keyboard, so close it when another monitor is used
            readonly property string focusedOutput: (Niri.available
                ? Niri.workspaces.find(w => w.is_focused)?.output
                : Hyprland.focusedMonitor?.name) ?? ""
            onFocusedOutputChanged: if (focusedOutput !== screen.name) openPopup = ""

            // popups are placed when they open, so close them if the bar moves
            Connections {
                target: Config
                function onDataChanged() { win.openPopup = "" }
            }

            readonly property string edge: Config.position
            readonly property bool vertical: Config.vertical
            // room beyond the bar for the shadow and the concave corners
            readonly property int overhang: Math.max(Config.shadow, Config.style === "concave" ? Config.radius : 0)
            readonly property int thick: Config.thickness + overhang
            // shortens the bar along its edge when length < 1
            readonly property int inset: Config.sideMargin
                + Math.round((vertical ? screen.height : screen.width) * (1 - Config.length) / 2)

            anchors {
                top: edge !== "bottom"
                bottom: edge !== "top"
                left: edge !== "right"
                right: edge !== "left"
            }
            margins {
                top: vertical ? inset : edge === "top" ? Config.edgeMargin : 0
                bottom: vertical ? inset : edge === "bottom" ? Config.edgeMargin : 0
                left: !vertical ? inset : edge === "left" ? Config.edgeMargin : 0
                right: !vertical ? inset : edge === "right" ? Config.edgeMargin : 0
            }
            implicitWidth: thick
            implicitHeight: thick
            exclusiveZone: Config.thickness
            color: "transparent"
            mask: Region { item: body }
            WlrLayershell.namespace: "sh-ell-bar"
            BackgroundEffect.blurRegion: Config.blur ? shape.blurRegion : null

            BarShape {
                id: shape
                anchors.fill: parent
                body: body
                joint: win.joint && win.joint.name === win.openPopup ? win.joint : null
            }

            SkylinePopup {
                bar: win
                target: win.skylineAnchor
            }

            Item {
                id: body
                x: win.edge === "right" ? win.width - width : 0
                y: win.edge === "bottom" ? win.height - height : 0
                width: win.vertical ? Config.thickness : win.width
                height: win.vertical ? win.height : Config.thickness

                Section {
                    id: startSection
                    bar: win
                    name: "start"
                    x: win.vertical ? (parent.width - width) / 2 : Config.padding
                    y: win.vertical ? Config.padding : (parent.height - height) / 2
                }

                Section {
                    bar: win
                    name: "center"
                    // centred, but pushed aside when a side group needs the room
                    function place(length, own, before, after) {
                        const low = Config.padding + before + Config.spacing
                        const high = length - Config.padding - after - Config.spacing - own
                        return Math.max(low, Math.min(high, (length - own) / 2))
                    }
                    x: win.vertical ? (parent.width - width) / 2
                                    : place(parent.width, width, startSection.width, endSection.width)
                    y: win.vertical ? place(parent.height, height, startSection.height, endSection.height)
                                    : (parent.height - height) / 2
                }

                Section {
                    id: endSection
                    bar: win
                    name: "end"
                    x: win.vertical ? (parent.width - width) / 2 : parent.width - width - Config.padding
                    y: win.vertical ? parent.height - height - Config.padding : (parent.height - height) / 2
                }
            }
        }
    }
}
