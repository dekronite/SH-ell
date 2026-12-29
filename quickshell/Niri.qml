pragma Singleton

import Quickshell
import Quickshell.Io
import QtQuick

// Workspace state from the niri event stream (no polling).
Singleton {
    id: root

    readonly property string socketPath: Quickshell.env("NIRI_SOCKET") || ""
    readonly property bool available: socketPath !== ""
    property var workspaces: []

    function focusWorkspace(id) {
        request.pending = JSON.stringify({ Action: { FocusWorkspace: { reference: { Id: id } } } })
        request.connected = true
    }

    function handle(line) {
        const event = JSON.parse(line)
        if (event.WorkspacesChanged) {
            workspaces = event.WorkspacesChanged.workspaces.slice().sort((a, b) => a.idx - b.idx)
        } else if (event.WorkspaceActivated) {
            const hit = workspaces.find(w => w.id === event.WorkspaceActivated.id)
            if (!hit) return
            workspaces = workspaces.map(w => Object.assign({}, w, {
                is_active: w.output === hit.output ? w.id === hit.id : w.is_active,
                is_focused: event.WorkspaceActivated.focused ? w.id === hit.id : w.is_focused
            }))
        }
    }

    Process {
        command: ["niri", "msg", "--json", "event-stream"]
        running: root.available
        stdout: SplitParser { onRead: line => root.handle(line) }
    }

    Socket {
        id: request
        property string pending: ""
        path: root.socketPath
        onConnectedChanged: {
            if (!connected) return
            write(pending + "\n")
            flush()
        }
        parser: SplitParser { onRead: request.connected = false }
    }
}
