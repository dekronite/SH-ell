import Quickshell
import Quickshell.Wayland
import QtQuick

// A panel that grows out of the bar on whichever edge the bar is on.
// `bar` is the bar window, `target` the item to open next to (the middle of the
// bar if unset).
//
// It is its own layer surface over the whole screen, built only while open:
// that gets it the keyboard at once, and lets a click anywhere else close it.
LazyLoader {
    id: popup

    required property var bar
    required property string name
    property Item target: null
    property Component content

    readonly property int gap: 10                             // around the content
    readonly property int flare: Math.min(Config.radius, 20)  // curve into the bar
    readonly property int pad: Math.max(flare, Config.shadow) // room beside the panel
    readonly property int barDepth: Config.thickness + Config.edgeMargin + Config.shadow + Config.borderWidth

    // the largest content that still fits on the screen; more than that scrolls
    readonly property int maxContentWidth: bar.screen.width - 2 * gap - 8
        - (Config.vertical ? barDepth : 2 * pad)
    readonly property int maxContentHeight: bar.screen.height - 2 * gap - 8
        - (Config.vertical ? 2 * pad : barDepth)

    function toggleOff() { if (bar.openPopup === name) bar.openPopup = "" }

    // Escape closes, unless the content has its own handleKey(event)
    function handleKey(event, content) {
        if (content && typeof content.handleKey === "function") {
            content.handleKey(event)
        } else if (event.key === Qt.Key_Escape) {
            toggleOff()
            event.accepted = true
        }
    }

    active: bar.openPopup === name

    PanelWindow {
        id: window

        readonly property bool vertical: Config.vertical
        readonly property string edge: Config.position
        readonly property int bw: Config.borderWidth
        readonly property int innerWidth: Math.min(body.item ? body.item.implicitWidth : 0, popup.maxContentWidth)
        readonly property int innerHeight: Math.min(body.item ? body.item.implicitHeight : 0, popup.maxContentHeight)

        // size of the panel along the bar and away from it
        readonly property int along: (vertical ? innerHeight : innerWidth) + 2 * popup.gap
        readonly property int away: (vertical ? innerWidth : innerHeight) + 2 * popup.gap + bw

        readonly property int barLength: vertical ? popup.bar.height : popup.bar.width
        // the straight part of the bar's inner edge, where a panel can join it
        readonly property int corner: Config.style === "concave" ? Config.radius
            : Math.min(Config.radius, Config.thickness / 2)

        property real targetCentre: -1

        // where the panel starts, in bar window coordinates
        readonly property int start: {
            const wanted = (targetCentre < 0 ? barLength / 2 : targetCentre) - along / 2
            const low = corner + popup.flare
            const high = barLength - corner - popup.flare - along
            if (high >= low) return Math.round(Math.max(low, Math.min(high, wanted)))
            // longer than the bar: centre on it, but stay on the screen
            const screenLength = vertical ? popup.bar.screen.height : popup.bar.screen.width
            const inset = popup.bar.inset
            return Math.round(Math.max(4 - inset, Math.min(screenLength - inset - along - 4,
                                                           (barLength - along) / 2)))
        }
        readonly property bool flareStart: start - popup.flare >= corner
        readonly property bool flareEnd: start + along + popup.flare <= barLength - corner

        // ends of the join, relative to `start`
        readonly property int from: flareStart ? -popup.flare : Math.max(popup.flare, corner - start)
        readonly property int to: flareEnd ? along + popup.flare
            : Math.min(along - popup.flare, barLength - corner - start)

        readonly property var joint: ({ name: popup.name, from: start + from, to: start + to })
        onJointChanged: popup.bar.joint = joint

        Component.onCompleted: {
            if (popup.target) {
                const p = popup.target.mapToItem(null, popup.target.width / 2, popup.target.height / 2)
                targetCentre = vertical ? p.y : p.x
            }
            popup.bar.joint = joint
        }

        screen: popup.bar.screen
        anchors { top: true; bottom: true; left: true; right: true }
        exclusionMode: ExclusionMode.Ignore
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
        WlrLayershell.namespace: "sh-ell-popup"
        color: "transparent"

        BackgroundEffect.blurRegion: Config.blur ? glass : null

        // the panel without its shadow, and the curves into the bar
        Region {
            id: glass
            readonly property string edge: window.edge
            readonly property int r: Math.min(Config.radius, 20)
            // corner of the panel nearest the screen's top left
            readonly property int left: panel.x + (!window.vertical ? popup.pad : edge === "left" ? 0 : Config.shadow)
            readonly property int top: panel.y + (window.vertical ? popup.pad : edge === "top" ? 0 : Config.shadow)

            x: left
            y: top
            width: window.vertical ? window.away : window.along
            height: window.vertical ? window.along : window.away
            topLeftRadius: edge === "bottom" || edge === "right" ? r : 0
            topRightRadius: edge === "bottom" || edge === "left" ? r : 0
            bottomLeftRadius: edge === "top" || edge === "right" ? r : 0
            bottomRightRadius: edge === "top" || edge === "left" ? r : 0

            Flare {
                size: window.flareStart ? popup.flare : 0
                x: glass.edge === "left" ? glass.left
                 : glass.edge === "right" ? glass.left + glass.width - size : glass.left - size
                y: glass.edge === "top" ? glass.top
                 : glass.edge === "bottom" ? glass.top + glass.height - size : glass.top - size
                centreRight: glass.edge === "left"
                centreBottom: glass.edge === "top"
            }
            Flare {
                size: window.flareEnd ? popup.flare : 0
                x: glass.edge === "left" ? glass.left
                 : glass.edge === "right" ? glass.left + glass.width - size : glass.left + glass.width
                y: glass.edge === "top" ? glass.top
                 : glass.edge === "bottom" ? glass.top + glass.height - size : glass.top + glass.height
                centreRight: glass.edge !== "right"
                centreBottom: glass.edge !== "bottom"
            }
        }

        // where the bar window is on the screen
        readonly property int barX: edge === "right" ? width - popup.bar.width : vertical ? 0 : popup.bar.inset
        readonly property int barY: edge === "bottom" ? height - popup.bar.height : vertical ? popup.bar.inset : 0

        // the bar itself stays clickable
        mask: Region {
            width: window.width
            height: window.height
            Region {
                x: window.barX + (window.edge === "right" ? popup.bar.width - Config.thickness : 0)
                y: window.barY + (window.edge === "bottom" ? popup.bar.height - Config.thickness : 0)
                width: window.vertical ? Config.thickness : popup.bar.width
                height: window.vertical ? popup.bar.height : Config.thickness
                intersection: Intersection.Subtract
            }
        }

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            onPressed: popup.toggleOff()
        }

        // the panel and its shadow; it overlaps the bar by the border, which
        // the bar leaves open along the join
        Item {
            id: panel
            width: window.vertical ? window.away + Config.shadow : window.along + 2 * popup.pad
            height: window.vertical ? window.along + 2 * popup.pad : window.away + Config.shadow
            x: window.barX + (!window.vertical ? window.start - popup.pad
                : window.edge === "left" ? Config.thickness - window.bw
                : popup.bar.width - Config.thickness + window.bw - width)
            y: window.barY + (window.vertical ? window.start - popup.pad
                : window.edge === "top" ? Config.thickness - window.bw
                : popup.bar.height - Config.thickness + window.bw - height)
            focus: true
            Keys.onPressed: event => popup.handleKey(event, body.item)

            // clicks on the panel stay in it
            MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons }

            // Drawn as if the bar were on top: u runs along the bar, v away from it.
            Canvas {
                id: shape
                anchors.fill: parent

                readonly property var watched: [window.edge, Config.radius, Config.opacity, Config.shadow,
                    window.bw, Config.borderColor, Config.bg, window.along, window.away, window.from, window.to]
                onWatchedChanged: requestPaint()

                onPaint: {
                    const ctx = getContext("2d")
                    ctx.reset()

                    const pt = (u, v) => window.edge === "top" ? [popup.pad + u, v]
                                       : window.edge === "bottom" ? [popup.pad + u, height - v]
                                       : window.edge === "left" ? [v, popup.pad + u]
                                       : [width - v, popup.pad + u]
                    const move = (u, v) => ctx.moveTo(...pt(u, v))
                    const line = (u, v) => ctx.lineTo(...pt(u, v))
                    const arc = (u1, v1, u2, v2, r) => ctx.arcTo(...pt(u1, v1), ...pt(u2, v2), r)

                    const half = window.bw / 2
                    const near = half
                    const far = window.away - half
                    const left = half
                    const right = window.along - half
                    const f = popup.flare
                    const r = Math.min(Config.radius, 20)

                    // from one end of the join, round the panel, to the other end
                    const outline = () => {
                        arc(left, near, left, far, f)
                        arc(left, far, right, far, r)
                        arc(right, far, right, near, r)
                        arc(right, near, window.to, near, f)
                        line(window.to, near)
                    }

                    ctx.beginPath()
                    move(window.from, 0)
                    line(window.from, near)
                    outline()
                    line(window.to, 0)
                    ctx.closePath()
                    ctx.fillStyle = Qt.rgba(Config.bg.r, Config.bg.g, Config.bg.b, Config.opacity)
                    if (Config.shadow > 0) {
                        ctx.shadowColor = "rgba(0, 0, 0, 0.55)"
                        ctx.shadowBlur = Config.shadow
                    }
                    ctx.fill()
                    ctx.shadowColor = "transparent"

                    if (window.bw > 0) {
                        ctx.beginPath()
                        move(window.from, near)
                        outline()
                        ctx.lineWidth = window.bw
                        ctx.strokeStyle = Config.borderColor
                        ctx.stroke()
                    }
                }
            }

            Flickable {
                x: window.vertical ? (window.edge === "left" ? window.bw : Config.shadow) + popup.gap
                                   : popup.pad + popup.gap
                y: window.vertical ? popup.pad + popup.gap
                                   : (window.edge === "top" ? window.bw : Config.shadow) + popup.gap
                width: window.innerWidth
                height: window.innerHeight
                contentWidth: body.width
                contentHeight: body.height
                boundsBehavior: Flickable.StopAtBounds
                clip: true
                focus: true

                Loader {
                    id: body
                    focus: true
                    sourceComponent: popup.content
                }
            }
        }
    }
}
