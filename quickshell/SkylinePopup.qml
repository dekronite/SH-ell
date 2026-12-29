import QtQuick
import "skyline"

// calendar and weather, joined to the bar
BarPopup {
    id: popup

    name: "skyline"
    content: Component {
        SkylinePanel {
            maxWidth: popup.maxContentWidth
            onCloseRequested: popup.toggleOff()
        }
    }}
