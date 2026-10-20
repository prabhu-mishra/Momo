import Quickshell
import QtQuick

// A small, self-contained settings popup. The shell owns persistence and
// connects the settingChanged signal to SettingsStore.
PopupWindow {
    id: panel

    property bool livingPersonalityEnabled: true
    property bool pointerAwarenessEnabled: true
    property bool welcomeBackGreetingsEnabled: true
    property bool personalityDialogueEnabled: true
    property bool musicAwarenessEnabled: true
    property bool reducedMotion: false
    property int placementX: 0
    property int placementY: 0

    signal settingChanged(string key, bool enabled)
    signal closeRequested()

    implicitWidth: 260
    implicitHeight: panelColumn.implicitHeight + 20
    color: "transparent"
    visible: false
    grabFocus: true

    anchor.rect.x: placementX
    anchor.rect.y: placementY
    anchor.rect.width: 1
    anchor.rect.height: 1

    function showAt(x, y) {
        placementX = Math.round(x)
        placementY = Math.round(y)
        visible = true
    }

    function setPosition(x, y) {
        placementX = Math.round(x)
        placementY = Math.round(y)
    }

    Rectangle {
        anchors.fill: parent
        color: "#fff7f0"
        radius: 12
        border.color: "#d9aa99"
        border.width: 1
    }

    Column {
        id: panelColumn
        anchors.fill: parent
        anchors.margins: 10
        spacing: 4

        Item {
            width: panelColumn.width
            height: 38

            Column {
                anchors.left: parent.left
                anchors.verticalCenter: parent.verticalCenter
                spacing: 1

                Text {
                    text: "Personality Settings"
                    color: "#583b36"
                    font.pixelSize: 14
                    font.bold: true
                }

                Text {
                    text: "Choose what Momo does on her own"
                    color: "#806b63"
                    font.pixelSize: 10
                }
            }

            Text {
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                text: "×"
                color: closeArea.containsMouse ? "#a85f5a" : "#806b63"
                font.pixelSize: 19

                MouseArea {
                    id: closeArea
                    anchors.fill: parent
                    anchors.margins: -5
                    hoverEnabled: true
                    onClicked: panel.closeRequested()
                }
            }
        }

        Repeater {
            model: [
                { key: "livingPersonalityEnabled", title: "Living Personality",
                  detail: "Occasional idle reactions" },
                { key: "pointerAwarenessEnabled", title: "Pointer Awareness",
                  detail: "Curious reaction on entry" },
                { key: "welcomeBackGreetingsEnabled", title: "Welcome-back Greetings",
                  detail: "Greeting on the next launch" },
                { key: "personalityDialogueEnabled", title: "Personality Dialogue",
                  detail: "Ordinary reaction and pat lines" },
                { key: "musicAwarenessEnabled", title: "Music Awareness",
                  detail: "Notes and now-playing bubble" }
            ]

            delegate: Item {
                id: settingRow
                required property var modelData
                property bool enabledSetting: modelData.key === "livingPersonalityEnabled"
                        ? panel.livingPersonalityEnabled
                        : modelData.key === "pointerAwarenessEnabled"
                          ? panel.pointerAwarenessEnabled
                          : modelData.key === "welcomeBackGreetingsEnabled"
                            ? panel.welcomeBackGreetingsEnabled
                            : modelData.key === "personalityDialogueEnabled"
                              ? panel.personalityDialogueEnabled
                              : panel.musicAwarenessEnabled

                width: panelColumn.width
                height: 48

                Rectangle {
                    anchors.fill: parent
                    radius: 7
                    color: rowArea.containsMouse ? "#fffaf6" : "transparent"
                }

                Column {
                    anchors.left: parent.left
                    anchors.leftMargin: 8
                    anchors.right: toggleTrack.left
                    anchors.rightMargin: 8
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 2

                    Text {
                        width: parent.width
                        text: settingRow.modelData.title
                        color: "#583b36"
                        font.pixelSize: 11
                        font.bold: true
                        elide: Text.ElideRight
                    }

                    Text {
                        width: parent.width
                        text: settingRow.modelData.detail
                        color: "#806b63"
                        font.pixelSize: 9
                        elide: Text.ElideRight
                    }
                }

                Rectangle {
                    id: toggleTrack
                    anchors.right: parent.right
                    anchors.rightMargin: 8
                    anchors.verticalCenter: parent.verticalCenter
                    width: 34
                    height: 19
                    radius: height / 2
                    color: settingRow.enabledSetting ? "#d9928b" : "#d8c6bf"

                    Rectangle {
                        id: toggleKnob
                        x: settingRow.enabledSetting ? parent.width - width - 2 : 2
                        anchors.verticalCenter: parent.verticalCenter
                        width: 15
                        height: 15
                        radius: height / 2
                        color: "#fffaf6"

                        Behavior on x {
                            NumberAnimation {
                                duration: panel.reducedMotion ? 0 : 120
                                easing.type: Easing.OutCubic
                            }
                        }
                    }
                }

                MouseArea {
                    id: rowArea
                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: panel.settingChanged(settingRow.modelData.key,
                                                    !settingRow.enabledSetting)
                }
            }
        }

        Rectangle {
            width: panelColumn.width
            height: 1
            color: "#e3c3b7"
        }

        Text {
            width: panelColumn.width
            height: 15
            text: "Changes save automatically"
            horizontalAlignment: Text.AlignHCenter
            color: "#8b746b"
            font.pixelSize: 9
        }
    }
}
