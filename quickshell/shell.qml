import Quickshell
import Quickshell.Io
import Quickshell.Hyprland
import Quickshell.Wayland
import Quickshell.Services.Mpris
import Quickshell.Services.Pipewire
import QtQuick

Scope {
    SystemClock { id: clock; precision: SystemClock.Minutes }
    PwObjectTracker { objects: [ Pipewire.defaultAudioSink ] }

    Process {
        id: serpwallDaemon
        command: ["serpwall", "daemon"]
        running: true
    }

    // quickshell ipc call theme next / quickshell ipc call wallpaper next
    IpcHandler {
        target: "theme"
        function next(): void { Theme.next() }
        function set(index: int): void { Theme.set(index) }
    }

    IpcHandler {
        target: "wallpaper"
        function next(): void { Wallpaper.next() }
        function set(path: string): void { Wallpaper.set(path) }
        function open(): void { Wallpaper.open() }
    }

    // ---------- bar ----------
    Variants {
        model: Quickshell.screens

        PanelWindow {
            id: win
            required property var modelData
            screen: modelData

            // which popup is open: "", "theme" or "wallpaper"
            property string openPopup: ""

            anchors { top: true; left: true; right: true }
            margins { top: 6; left: 8; right: 8 }
            implicitHeight: 40
            color: "transparent"

            Process {
                id: launcher
                command: ["rofi", "-show", "drun"]
            }

            Process {
                id: settingsProc
                command: ["sh", "-c", "pkill -x sh-ell-settings || sh-ell-settings"]
            }

            Rectangle {
                anchors.fill: parent
                radius: 20
                color: Qt.rgba(Theme.bg.r, Theme.bg.g, Theme.bg.b, 0.85)
                border.width: 1
                border.color: Theme.muted
                Behavior on color { ColorAnimation { duration: 250 } }
                Behavior on border.color { ColorAnimation { duration: 250 } }

                // ---------- left: workspaces and window title ----------
                Row {
                    anchors { left: parent.left; leftMargin: 16; verticalCenter: parent.verticalCenter }
                    spacing: 14

                    Row {
                        spacing: 6
                        anchors.verticalCenter: parent.verticalCenter

                        Repeater {
                            model: Hyprland.workspaces

                            Rectangle {
                                required property var modelData
                                anchors.verticalCenter: parent.verticalCenter
                                width: modelData.focused ? 28 : 10
                                height: 10
                                radius: 5
                                color: modelData.focused ? Theme.accent
                                     : modelData.active ? Theme.muted : Theme.surface

                                Behavior on width { NumberAnimation { duration: 150 } }
                                Behavior on color { ColorAnimation { duration: 200 } }

                                MouseArea {
                                    anchors.fill: parent
                                    onClicked: modelData.activate()
                                }
                            }
                        }
                    }

                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        width: Math.min(implicitWidth, 240)
                        elide: Text.ElideRight
                        color: Theme.text
                        font.pixelSize: 13
                        text: ToplevelManager.activeToplevel ? ToplevelManager.activeToplevel.title : ""
                    }
                }

                // ---------- centre: clock ----------
                Text {
                    anchors.centerIn: parent
                    color: Theme.text
                    font.pixelSize: 14
                    font.bold: true
                    text: Qt.formatDateTime(clock.date, "ddd d MMM   hh:mm")
                }

                // ---------- right ----------
                Row {
                    anchors { right: parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter }
                    spacing: 14

                    Text {
                        id: media
                        property var player: Mpris.players.values.length > 0 ? Mpris.players.values[0] : null
                        visible: player !== null
                        anchors.verticalCenter: parent.verticalCenter
                        width: Math.min(implicitWidth, 200)
                        elide: Text.ElideRight
                        color: Theme.accent2
                        font.pixelSize: 13
                        text: player ? (player.isPlaying ? "♪ " : "‖ ") + player.trackTitle : ""

                        MouseArea {
                            anchors.fill: parent
                            onClicked: if (media.player) media.player.togglePlaying()
                        }
                    }

                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        color: Theme.muted
                        font.pixelSize: 13
                        text: "cpu " + Stats.cpu + "%  ram " + Stats.ram + "%  gpu " + Stats.gpu + "°"
                    }

                    Text {
                        property var sink: Pipewire.defaultAudioSink
                        anchors.verticalCenter: parent.verticalCenter
                        color: Theme.accent
                        font.pixelSize: 13
                        text: sink && sink.audio
                            ? (sink.audio.muted ? "muted" : "vol " + Math.round(sink.audio.volume * 100) + "%")
                            : "vol --"
                    }

                    ThemeMenu {
                        bar: win
                        anchors.verticalCenter: parent.verticalCenter
                    }

                    WallpaperMenu {
                        anchors.verticalCenter: parent.verticalCenter
                    }

                    // Skyline widget toggle
                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        width: 28
                        height: 28
                        radius: 14
                        color: skylineMouse.containsMouse ? Theme.surface : "transparent"
                        border.width: 1
                        border.color: skylineMouse.containsMouse ? Theme.accent : Theme.muted
                        Behavior on color { ColorAnimation { duration: 150 } }
                        Behavior on border.color { ColorAnimation { duration: 150 } }

                        Text {
                            anchors.centerIn: parent
                            text: "◈"
                            color: Theme.accent
                            font.pixelSize: 13
                        }

                        MouseArea {
                            id: skylineMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: Quickshell.execDetached(["sh", "-c", "pkill -x skyline || (command -v skyline >/dev/null 2>&1 && skyline || /usr/local/bin/skyline)"])
                        }
                    }

                    // Settings button: opens sh-ell-settings
                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        width: 28
                        height: 28
                        radius: 14
                        color: settingsMouse.containsMouse ? Theme.surface : "transparent"
                        border.width: 1
                        border.color: settingsMouse.containsMouse ? Theme.accent : Theme.muted
                        Behavior on color { ColorAnimation { duration: 150 } }
                        Behavior on border.color { ColorAnimation { duration: 150 } }

                        Text {
                            anchors.centerIn: parent
                            text: "⚙"
                            color: Theme.accent
                            font.pixelSize: 14
                        }

                        MouseArea {
                            id: settingsMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                win.openPopup = ""
                                settingsProc.running = true
                            }
                        }
                    }

                    // CachyOS logo: opens rofi
                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        width: 28
                        height: 28
                        radius: 14
                        color: logoMouse.containsMouse ? Theme.surface : "transparent"
                        border.width: 1
                        border.color: logoMouse.containsMouse ? Theme.accent : Theme.muted

                        Image {
                            id: logo
                            anchors.centerIn: parent
                            width: 18
                            height: 18
                            sourceSize.width: 54
                            sourceSize.height: 54
                            fillMode: Image.PreserveAspectFit
                            source: Qt.resolvedUrl("assets/cachyos.svg")
                        }

                        Text {
                            anchors.centerIn: parent
                            visible: logo.status !== Image.Ready
                            text: "C"
                            color: Theme.accent
                            font.bold: true
                            font.pixelSize: 14
                        }

                        MouseArea {
                            id: logoMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: launcher.running = true
                        }
                    }
                }
            }
        }
    }
}
