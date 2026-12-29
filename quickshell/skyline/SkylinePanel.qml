import Quickshell
import Quickshell.Io
import QtQuick
import ".."

// Calendar, clock and weather. `skyline fetch` supplies the settings and data.
Grid {
    id: root

    property int maxWidth: 1200
    signal closeRequested()

    property var settings: ({ h12: false, imperial: false, weekStartsMonday: true,
        showOverflowDays: true, stepHours: 3, refreshSecs: 1200,
        keys: { close: "Escape", prevMonth: "Left", nextMonth: "Right", prevDay: "Up", nextDay: "Down" } })
    property var weather: null
    property string status: "loading"
    property real askedAt: 0

    property int monthOffset: 0
    property int day: 0

    readonly property var now: clock.date
    readonly property var shownMonth: new Date(now.getFullYear(), now.getMonth() + monthOffset, 1)
    readonly property string degrees: settings.imperial ? "°F" : "°C"

    // three columns side by side, fewer where the screen is too narrow
    readonly property int calendarWidth: 7 * 34 + 6 * 4
    readonly property int detailWidth: 280
    columns: maxWidth >= calendarWidth + 400 + detailWidth + 2 * columnSpacing ? 3
           : maxWidth >= detailWidth + 400 + columnSpacing ? 2 : 1
    // the middle column gives way first
    readonly property int clockWidth: Math.min(400, maxWidth)
    columnSpacing: 24
    rowSpacing: 16
    horizontalItemAlignment: Grid.AlignHCenter
    verticalItemAlignment: Grid.AlignVCenter

    focus: true
    function handleKey(event) {
        const names = {}
        names[Qt.Key_Escape] = "Escape"; names[Qt.Key_Left] = "Left"; names[Qt.Key_Right] = "Right"
        names[Qt.Key_Up] = "Up"; names[Qt.Key_Down] = "Down"; names[Qt.Key_Return] = "Return"
        names[Qt.Key_Space] = "space"; names[Qt.Key_Tab] = "Tab"; names[Qt.Key_Home] = "Home"
        names[Qt.Key_End] = "End"; names[Qt.Key_PageUp] = "Page_Up"; names[Qt.Key_PageDown] = "Page_Down"
        const name = (names[event.key] || event.text).toLowerCase()
        const is = bind => name !== "" && name === bind.toLowerCase()
        const keys = settings.keys
        if (is(keys.close)) closeRequested()
        else if (is(keys.prevMonth)) monthOffset--
        else if (is(keys.nextMonth)) monthOffset++
        else if (is(keys.prevDay)) day = Math.max(0, day - 1)
        else if (is(keys.nextDay)) day = Math.min(6, day + 1)
        else return
        event.accepted = true
    }

    function time(t) { return Qt.formatDateTime(t, settings.h12 ? "h:mm AP" : "HH:mm") }

    function read(line) {
        const msg = JSON.parse(line)
        settings = msg.settings
        if (msg.weather) weather = msg.weather
        status = msg.error ? "offline" : msg.loading ? "loading" : ""
    }

    function refresh() {
        askedAt = Date.now()
        fetcher.running = true
    }

    // the current conditions for today, noon values for the other days
    readonly property var view: {
        const d = weather ? weather.daily[day] : null
        if (!d) return null
        const date = new Date(d.date + "T12:00")
        const at = day === 0 ? weather.now
            : weather.hourly.find(h => h.time === d.date + "T12:00") || {}
        return { name: Qt.formatDate(date, "dddd"), code: day === 0 ? weather.now.code : d.code,
                 temp: day === 0 ? weather.now.temp : d.hi, feels: at.feels ?? d.hi,
                 wind: at.wind ?? 0, humidity: at.humidity ?? 0,
                 rain: day === 0 ? weather.now.rain : d.rain }
    }

    // sunrise, sunset and how far the sun is between them
    readonly property var sun: {
        const d = weather ? weather.daily[0] : null
        if (!d) return null
        const rise = new Date(d.sunrise)
        const set = new Date(d.sunset)
        return { rise: rise, set: set,
                 frac: Math.max(0, Math.min(1, (now - rise) / Math.max(1, set - rise))) }
    }

    readonly property var hours: {
        if (!weather) return []
        const step = settings.stepHours
        const base = new Date(now.getFullYear(), now.getMonth(), now.getDate(),
                              Math.floor(now.getHours() / step) * step)
        const out = []
        for (let i = -1; i < 7; i++) {
            const t = new Date(base.getTime() + i * step * 3600000)
            const key = Qt.formatDateTime(t, "yyyy-MM-dd'T'HH':00'")
            const h = weather.hourly.find(x => x.time === key)
            if (h) out.push({ time: time(t), temp: Math.round(h.temp) + "°", code: h.code, current: i === 0 })
        }
        return out
    }

    SystemClock {
        id: clock
        precision: SystemClock.Seconds
        // only checked while the panel is open
        onDateChanged: if (date.getSeconds() === 0 && Date.now() - root.askedAt > root.settings.refreshSecs * 1000)
            root.refresh()
    }

    Process {
        id: fetcher
        command: ["sh", "-c", "exec \"$(command -v skyline || echo /usr/local/bin/skyline)\" fetch"]
        stdout: SplitParser { onRead: line => root.read(line) }
        onExited: code => { if (code !== 0) root.status = "offline" }
    }

    Component.onCompleted: {
        forceActiveFocus()
        refresh()
    }

    // ---------- calendar ----------
    Column {
        width: root.calendarWidth
        spacing: 10

        Item {
            width: parent.width
            height: 26

            NavButton { glyph: "‹"; onClicked: root.monthOffset-- }
            BarText {
                anchors.centerIn: parent
                font.bold: true
                text: Qt.formatDate(root.shownMonth, "MMMM yyyy")
            }
            NavButton { anchors.right: parent.right; glyph: "›"; onClicked: root.monthOffset++ }
        }

        Grid {
            id: month
            columns: 7
            spacing: 4

            // days of the previous month shown before the 1st
            readonly property int lead: (root.shownMonth.getDay() - (root.settings.weekStartsMonday ? 1 : 0) + 7) % 7

            Repeater {
                model: 7
                BarText {
                    required property int index
                    width: 34
                    height: 22
                    color: Config.muted
                    // 1 January 2024 was a Monday
                    text: Qt.formatDate(new Date(2024, 0, (root.settings.weekStartsMonday ? 1 : 0) + index), "ddd").slice(0, 2)
                }
            }

            Repeater {
                model: 42
                Rectangle {
                    id: cell
                    required property int index
                    readonly property var date: new Date(root.shownMonth.getFullYear(),
                        root.shownMonth.getMonth(), index - month.lead + 1)
                    readonly property bool inMonth: date.getMonth() === root.shownMonth.getMonth()
                    readonly property bool today: date.toDateString() === root.now.toDateString()

                    width: 34
                    height: 30
                    radius: 8
                    color: today ? Config.accent : "transparent"

                    BarText {
                        anchors.centerIn: parent
                        font.bold: true
                        color: cell.today ? Config.bg : cell.inMonth ? Config.text : Config.muted
                        text: cell.inMonth || root.settings.showOverflowDays ? cell.date.getDate() : ""
                    }
                }
            }
        }
    }

    // ---------- clock, sun and the next hours ----------
    Column {
        width: root.clockWidth
        spacing: 12

        Item {
            width: parent.width
            height: 164

            Canvas {
                id: arc
                anchors.fill: parent
                readonly property real frac: root.sun ? root.sun.frac : -1
                readonly property color ink: Config.accent
                onFracChanged: requestPaint()
                onInkChanged: requestPaint()

                onPaint: {
                    const ctx = getContext("2d")
                    ctx.reset()
                    const cx = width / 2
                    const cy = height - 20
                    const r = Math.min(width / 2 - 16, height - 30)
                    ctx.lineCap = "round"
                    ctx.lineWidth = 6
                    ctx.strokeStyle = Qt.rgba(ink.r, ink.g, ink.b, 0.22)
                    ctx.beginPath()
                    ctx.arc(cx, cy, r, Math.PI, 2 * Math.PI)
                    ctx.stroke()
                    if (frac <= 0) return
                    ctx.strokeStyle = ink
                    ctx.beginPath()
                    ctx.arc(cx, cy, r, Math.PI, Math.PI * (1 + frac))
                    ctx.stroke()
                    if (frac >= 1) return
                    ctx.fillStyle = ink
                    ctx.beginPath()
                    ctx.arc(cx + r * Math.cos(Math.PI * (1 + frac)), cy + r * Math.sin(Math.PI * (1 + frac)),
                            8, 0, 2 * Math.PI)
                    ctx.fill()
                }
            }

            Column {
                anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 8 }

                BarText {
                    anchors.horizontalCenter: parent.horizontalCenter
                    font.pixelSize: Config.fontSize * 3.4
                    font.bold: true
                    text: Qt.formatDateTime(root.now, root.settings.h12 ? "h:mm:ss" : "HH:mm:ss")
                        // "h" counts to 24 unless the format also has AM/PM
                        .replace(/^\d+/, h => root.settings.h12 ? String(h % 12 || 12) : h)
                }
                BarText {
                    anchors.horizontalCenter: parent.horizontalCenter
                    color: Config.muted
                    text: Qt.formatDate(root.now, "dddd, MMMM d")
                }
            }

            BarText {
                anchors { left: parent.left; bottom: parent.bottom }
                color: Config.muted
                text: root.sun ? root.time(root.sun.rise) : ""
            }
            BarText {
                anchors { right: parent.right; bottom: parent.bottom }
                color: Config.muted
                text: root.sun ? root.time(root.sun.set) : ""
            }
        }

        Row {
            id: fan
            anchors.horizontalCenter: parent.horizontalCenter
            height: 92
            spacing: 4

            Repeater {
                model: root.hours

                Rectangle {
                    id: pill
                    required property var modelData
                    required property int index
                    readonly property real lean: index - (root.hours.length - 1) / 2
                    readonly property color ink: modelData.current ? Config.bg : Config.text

                    width: (root.clockWidth - 7 * fan.spacing) / 8
                    height: 72
                    y: lean * lean * 0.9 + (modelData.current ? 0 : 6)
                    rotation: lean * 3
                    radius: 11
                    color: modelData.current ? Config.accent : Config.surface

                    Column {
                        anchors.centerIn: parent
                        spacing: 4

                        BarText {
                            anchors.horizontalCenter: parent.horizontalCenter
                            color: pill.ink
                            font.pixelSize: Config.fontSize - 3
                            text: pill.modelData.time.replace(":00 ", " ")
                        }
                        WeatherIcon {
                            anchors.horizontalCenter: parent.horizontalCenter
                            kind: pill.modelData.code
                            ink: pill.ink
                        }
                        BarText {
                            anchors.horizontalCenter: parent.horizontalCenter
                            color: pill.ink
                            font.bold: true
                            text: pill.modelData.temp
                        }
                    }
                }
            }
        }
    }

    // ---------- selected day ----------
    Column {
        width: root.detailWidth
        spacing: 8

        Item {
            width: parent.width
            height: 26

            NavButton { glyph: "‹"; onClicked: root.day = Math.max(0, root.day - 1) }
            BarText {
                anchors.centerIn: parent
                font.bold: true
                text: root.view ? root.view.name : "Weather"
            }
            NavButton { anchors.right: parent.right; glyph: "›"; onClicked: root.day = Math.min(6, root.day + 1) }
        }

        BarText {
            anchors.right: parent.right
            font.pixelSize: Config.fontSize * 3.6
            font.bold: true
            text: root.view ? root.view.temp.toFixed(1) + root.degrees : "--"
        }
        BarText {
            anchors.right: parent.right
            font.bold: true
            text: root.weather ? root.weather.city : root.status === "offline" ? "No forecast" : "Loading"
        }
        BarText {
            anchors.right: parent.right
            color: Config.muted
            text: {
                const names = { sun: "Clear", partly: "Partly cloudy", cloud: "Cloudy", fog: "Fog",
                                rain: "Rain", snow: "Snow", storm: "Thunderstorm" }
                const sky = root.view ? names[conditionIcon.shape] : ""
                if (root.status === "offline") return sky ? sky + " (offline)" : "Check the connection"
                return sky
            }
            WeatherIcon { id: conditionIcon; visible: false; kind: root.view ? root.view.code : 3 }
        }

        Row {
            spacing: 2

            Repeater {
                model: root.weather ? root.weather.daily.slice(0, 7) : []

                Rectangle {
                    id: tile
                    required property var modelData
                    required property int index

                    width: (root.detailWidth - 12) / 7
                    height: 76
                    radius: 10
                    color: index === root.day ? Config.surface : "transparent"

                    Column {
                        anchors.centerIn: parent
                        spacing: 5

                        BarText {
                            anchors.horizontalCenter: parent.horizontalCenter
                            color: tile.index === root.day ? Config.text : Config.muted
                            font.pixelSize: Config.fontSize - 2
                            text: Qt.formatDate(new Date(tile.modelData.date + "T12:00"), "ddd")
                        }
                        WeatherIcon {
                            anchors.horizontalCenter: parent.horizontalCenter
                            kind: tile.modelData.code
                            ink: Config.text
                        }
                        BarText {
                            anchors.horizontalCenter: parent.horizontalCenter
                            font.bold: true
                            font.pixelSize: Config.fontSize - 1
                            text: Math.round(tile.modelData.hi) + "°"
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.day = tile.index
                    }
                }
            }
        }

        Grid {
            columns: 2
            spacing: 8

            Repeater {
                model: [
                    { icon: "wind", label: "Wind", value: root.view ? Math.round(root.view.wind) + (root.settings.imperial ? " mph" : " km/h") : "--" },
                    { icon: "drop", label: "Humidity", value: root.view ? Math.round(root.view.humidity) + "%" : "--" },
                    { icon: "drop", label: "Rain", value: root.view ? Math.round(root.view.rain) + "%" : "--" },
                    { icon: "thermo", label: "Feels like", value: root.view ? root.view.feels.toFixed(1) + "°" : "--" }
                ]

                Rectangle {
                    required property var modelData
                    width: (root.detailWidth - 8) / 2
                    height: 46
                    radius: 12
                    color: Config.surface

                    Row {
                        anchors { left: parent.left; leftMargin: 12; verticalCenter: parent.verticalCenter }
                        spacing: 10

                        WeatherIcon {
                            anchors.verticalCenter: parent.verticalCenter
                            kind: modelData.icon
                            ink: Config.muted
                        }
                        Column {
                            BarText { horizontalAlignment: Text.AlignLeft; font.bold: true; text: modelData.value }
                            BarText { horizontalAlignment: Text.AlignLeft; font.pixelSize: Config.fontSize - 2; color: Config.muted; text: modelData.label }
                        }
                    }
                }
            }
        }
    }
}
