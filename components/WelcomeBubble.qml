import QtQuick

// Short, local welcome text inside Momo's screen-sized overlay. Its position is
// supplied by shell.qml in output-local coordinates so it follows Momo without
// moving a second top-level surface during dragging.
Item {
    id: bubble

    property bool active: false
    property bool reducedMotion: false
    property bool nowPlayingMode: false
    property bool dialogueMode: false
    property bool dismissible: false
    property string titleText: "Welcome back! ♡"
    property string subtitleText: "I missed you! Let's hang out~"
    property int placementX: 0
    property int placementY: 0
    property bool tailOnLeft: true
    readonly property int tailExtent: 9
    readonly property Item dismissHitArea: dismissArea

    signal dismissed()

    implicitWidth: 264
    implicitHeight: contentColumn.implicitHeight + 22
    width: implicitWidth
    height: implicitHeight
    visible: active || bubblePanel.opacity > 0

    x: placementX
    y: placementY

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
        anchors.rightMargin: bubble.dismissible ? 29 : 11
        spacing: 4

        Text {
            width: parent.width
            text: bubble.titleText
            visible: !bubble.dialogueMode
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
            font.pixelSize: bubble.dialogueMode ? 14 : bubble.nowPlayingMode ? 10 : 12
            font.bold: bubble.dialogueMode
            wrapMode: bubble.nowPlayingMode ? Text.NoWrap : Text.Wrap
            elide: bubble.nowPlayingMode ? Text.ElideRight : Text.ElideNone
        }
    }

    Rectangle {
        visible: bubble.dismissible
        anchors.top: parent.top
        anchors.right: parent.right
        anchors.topMargin: 6
        anchors.rightMargin: 7
        width: 19
        height: 19
        radius: 10
        color: dismissArea.containsMouse ? "#f4d9ca" : "#f9e9df"
        Text {
            anchors.centerIn: parent
            text: "×"
            color: "#805e55"
            font.pixelSize: 15
        }
        MouseArea {
            id: dismissArea
            anchors.fill: parent
            hoverEnabled: true
            onClicked: bubble.dismissed()
        }
    }
}
