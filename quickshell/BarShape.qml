import Quickshell
import QtQuick

// Bar background. Drawn as if the bar were on top, then mapped to the real edge.
Canvas {
    id: root

    // where the bar body sits inside this canvas
    required property Item body
    // where an open popup joins the bar: { from, to } along the bar, or null
    property var joint: null
    readonly property var watched: [Config.position, Config.style, Config.radius, Config.opacity,
        Config.shadow, Config.borderWidth, Config.borderColor, Config.bg,
        joint, body.x, body.y, body.width, body.height]

    onWatchedChanged: requestPaint()

    // what the compositor blurs: the same outline as the one painted below
    readonly property Region blurRegion: Region {
        id: blur
        readonly property string edge: Config.position
        readonly property bool concave: Config.style === "concave"
        readonly property bool floating: Config.style === "floating"
        readonly property int corner: concave ? 0 : Math.min(Config.radius, Config.thickness / 2)
        readonly property int flare: concave ? Config.radius : 0

        item: root.body
        // attached bars are square against the screen edge
        topLeftRadius: floating || (edge !== "top" && edge !== "left") ? corner : 0
        topRightRadius: floating || (edge !== "top" && edge !== "right") ? corner : 0
        bottomLeftRadius: floating || (edge !== "bottom" && edge !== "left") ? corner : 0
        bottomRightRadius: floating || (edge !== "bottom" && edge !== "right") ? corner : 0

        // the inverted corners at both ends of a concave bar
        Flare {
            size: blur.flare
            x: blur.edge === "left" ? root.body.x + root.body.width
             : blur.edge === "right" ? root.body.x - size : root.body.x
            y: blur.edge === "top" ? root.body.y + root.body.height
             : blur.edge === "bottom" ? root.body.y - size : root.body.y
            centreRight: blur.edge !== "right"
            centreBottom: blur.edge !== "bottom"
        }
        Flare {
            size: blur.flare
            x: blur.edge === "left" ? root.body.x + root.body.width
             : blur.edge === "right" ? root.body.x - size : root.body.x + root.body.width - size
            y: blur.edge === "top" ? root.body.y + root.body.height
             : blur.edge === "bottom" ? root.body.y - size : root.body.y + root.body.height - size
            centreRight: blur.edge === "left"
            centreBottom: blur.edge === "top"
        }
    }

    onPaint: {
        const ctx = getContext("2d")
        ctx.reset()

        const edge = Config.position
        const vertical = Config.vertical
        const len = vertical ? body.height : body.width
        const thick = vertical ? body.width : body.height
        const pt = (u, v) => edge === "top" ? [body.x + u, body.y + v]
                           : edge === "bottom" ? [body.x + u, body.y + thick - v]
                           : edge === "left" ? [body.x + v, body.y + u]
                           : [body.x + thick - v, body.y + u]
        const move = (u, v) => ctx.moveTo(...pt(u, v))
        const line = (u, v) => ctx.lineTo(...pt(u, v))
        const arc = (u1, v1, u2, v2, r) => ctx.arcTo(...pt(u1, v1), ...pt(u2, v2), r)

        const half = Config.borderWidth / 2
        const r = Math.min(Config.radius, thick / 2)

        ctx.beginPath()
        if (Config.style === "floating") {
            move(r, half)
            arc(len - half, half, len - half, thick - half, r)
            arc(len - half, thick - half, half, thick - half, r)
            arc(half, thick - half, half, half, r)
            arc(half, half, len - half, half, r)
        } else if (Config.style === "attached") {
            move(half, 0)
            arc(half, thick - half, len - half, thick - half, r)
            arc(len - half, thick - half, len - half, 0, r)
            line(len - half, 0)
        } else {
            // concave: the ends flare into the screen with inverted corners
            const f = Config.radius
            move(0, 0)
            line(0, thick + f)
            arc(0, thick - half, f, thick - half, f)
            line(len - f, thick - half)
            arc(len, thick - half, len, thick + f, f)
            line(len, 0)
        }
        ctx.closePath()

        ctx.fillStyle = Qt.rgba(Config.bg.r, Config.bg.g, Config.bg.b, Config.opacity)
        if (Config.shadow > 0) {
            ctx.shadowColor = "rgba(0, 0, 0, 0.55)"
            ctx.shadowBlur = Config.shadow
        }
        ctx.fill()
        ctx.shadowColor = "transparent"

        if (Config.borderWidth > 0) {
            ctx.lineWidth = Config.borderWidth
            ctx.strokeStyle = Config.borderColor
            ctx.stroke()
        }

        // open the border (and shadow) where a popup continues the bar
        if (joint) {
            const a = pt(joint.from, thick - Config.borderWidth)
            const b = pt(joint.to, thick + Math.max(width, height))
            ctx.clearRect(Math.min(a[0], b[0]), Math.min(a[1], b[1]),
                          Math.abs(a[0] - b[0]), Math.abs(a[1] - b[1]))
        }
    }
}
