import QtQuick

// line icon for a WMO weather code, or one of "wind", "drop", "thermo"
Canvas {
    id: root

    property var kind: 3
    property color ink: "white"

    readonly property string shape: typeof kind === "string" ? kind
        : kind === 0 ? "sun"
        : kind === 1 || kind === 2 ? "partly"
        : kind === 45 || kind === 48 ? "fog"
        : (kind >= 51 && kind <= 67) || (kind >= 80 && kind <= 82) ? "rain"
        : (kind >= 71 && kind <= 77) || kind === 85 || kind === 86 ? "snow"
        : kind >= 95 ? "storm" : "cloud"

    implicitWidth: 22
    implicitHeight: 22
    onShapeChanged: requestPaint()
    onInkChanged: requestPaint()

    onPaint: {
        const ctx = getContext("2d")
        ctx.reset()
        const s = Math.min(width, height)
        const cx = width / 2
        const cy = height / 2
        ctx.fillStyle = ink
        ctx.strokeStyle = ink
        ctx.lineWidth = Math.max(1.2, s * 0.08)
        ctx.lineCap = "round"

        const dot = (x, y, r) => { ctx.beginPath(); ctx.arc(x, y, r, 0, 2 * Math.PI); ctx.fill() }
        const stroke = (x1, y1, x2, y2) => {
            ctx.beginPath(); ctx.moveTo(x1, y1); ctx.lineTo(x2, y2); ctx.stroke()
        }
        const sun = (x, y, r) => {
            dot(x, y, r)
            for (let i = 0; i < 8; i++) {
                const a = i * Math.PI / 4
                stroke(x + Math.cos(a) * r * 1.45, y + Math.sin(a) * r * 1.45,
                       x + Math.cos(a) * r * 1.85, y + Math.sin(a) * r * 1.85)
            }
        }
        const cloud = (x, y, k) => {
            dot(x - 0.20 * k, y + 0.08 * k, 0.16 * k)
            dot(x - 0.02 * k, y - 0.02 * k, 0.22 * k)
            dot(x + 0.20 * k, y + 0.08 * k, 0.16 * k)
            ctx.fillRect(x - 0.20 * k, y + 0.08 * k, 0.40 * k, 0.16 * k)
        }

        if (shape === "sun") {
            sun(cx, cy, s * 0.2)
        } else if (shape === "partly") {
            sun(cx + 0.16 * s, cy - 0.14 * s, s * 0.14)
            cloud(cx - 0.04 * s, cy + 0.08 * s, s * 0.85)
        } else if (shape === "cloud") {
            cloud(cx, cy, s)
        } else if (shape === "fog" || shape === "wind") {
            for (let i = -1; i <= 1; i++)
                stroke(cx - 0.3 * s, cy + i * 0.16 * s,
                       cx + (shape === "wind" ? 0.3 - Math.abs(i) * 0.12 : 0.3) * s, cy + i * 0.16 * s)
        } else if (shape === "drop") {
            ctx.beginPath()
            ctx.moveTo(cx, cy - 0.30 * s)
            ctx.bezierCurveTo(cx + 0.26 * s, cy + 0.04 * s, cx + 0.20 * s, cy + 0.30 * s, cx, cy + 0.30 * s)
            ctx.bezierCurveTo(cx - 0.20 * s, cy + 0.30 * s, cx - 0.26 * s, cy + 0.04 * s, cx, cy - 0.30 * s)
            ctx.fill()
        } else if (shape === "thermo") {
            ctx.lineWidth = s * 0.14
            stroke(cx, cy - 0.30 * s, cx, cy + 0.12 * s)
            dot(cx, cy + 0.20 * s, 0.14 * s)
        } else {
            cloud(cx, cy - 0.12 * s, s * 0.9)
            if (shape === "storm") {
                ctx.beginPath()
                ctx.moveTo(cx + 0.04 * s, cy + 0.14 * s)
                for (const [x, y] of [[-0.10, 0.32], [-0.01, 0.32], [-0.06, 0.46], [0.12, 0.24], [0.03, 0.24]])
                    ctx.lineTo(cx + x * s, cy + y * s)
                ctx.fill()
            } else {
                for (let i = -1; i <= 1; i++) {
                    const x = cx + i * 0.17 * s
                    if (shape === "snow") dot(x, cy + 0.30 * s, 0.05 * s)
                    else stroke(x, cy + 0.2 * s, x - 0.05 * s, cy + 0.36 * s)
                }
            }
        }
    }
}
