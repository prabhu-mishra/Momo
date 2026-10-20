import Quickshell
import QtQuick

// Short, local welcome text. Position is supplied by shell.qml in parent-window
// coordinates so this popup stays beside Momo on Wayland.
PopupWindow {
    id: bubble

    property bool active: false
    property bool reducedMotion: false
    property bool nowPlayingMode: false
    property string titleText: "Welcome back! ♡"
    property string subtitleText: "I missed you! Let's hang out~"
    property int placementX: 0
    property int placementY: 0
    property bool tailOnLeft: true
    readonly property int tailExtent: 9

    implicitWidth: 264
    implicitHeight: contentColumn.implicitHeight + 22
    color: "transparent"
    visible: active || bubblePanel.opacity > 0

    anchor.rect.x: placementX
    anchor.rect.y: placementY
    anchor.rect.width: 1
    anchor.rect.height: 1

    function setPosition(x, y) {
        placementX = Math.round(x)
        placementY = Math.round(y)
    }

    Rectangle {
        id: speechTail
        width: 13
        height: 13
        x: bubble.tailOnLeft ? -6 : bubble.width - 7
        y: 21
        rotation: 45
        color: "#fff7f0"
        border.color: "#d9aa99"
        opacity: bubblePanel.opacity
    }

    Rectangle {
        id: bubblePanel
        anchors.fill: parent
        color: "#fff7f0"
        radius: 13
        border.color: "#d9aa99"
        border.width: 1
        opacity: bubble.active ? 1 : 0

        Behavior on opacity {
            NumberAnimation {
                duration: bubble.reducedMotion ? 0 : 180
                easing.type: Easing.OutCubic
            }
        }
    }

    Column {
        id: contentColumn
        anchors.fill: parent
        anchors.margins: 11
        spacing: 4

        Text {
            width: parent.width
            text: bubble.titleText
            textFormat: Text.PlainText
            color: "#583b36"
            font.pixelSize: bubble.nowPlayingMode ? 13 : 17
            font.bold: true
            elide: Text.ElideRight
            wrapMode: bubble.nowPlayingMode ? Text.NoWrap : Text.Wrap
        }

        Text {
            width: parent.width
            text: bubble.subtitleText
            textFormat: Text.PlainText
            color: "#805e55"
            font.pixelSize: bubble.nowPlayingMode ? 10 : 12
            wrapMode: bubble.nowPlayingMode ? Text.NoWrap : Text.Wrap
            elide: bubble.nowPlayingMode ? Text.ElideRight : Text.ElideNone
        }
    }
}
