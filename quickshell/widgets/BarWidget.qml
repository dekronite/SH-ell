import QtQuick

// base of every bar widget
Item {
    required property var bar
    required property var options
    property bool shown: true

    implicitWidth: childrenRect.width
    implicitHeight: childrenRect.height
}
