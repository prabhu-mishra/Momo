import QtQuick

// Inline personality controls used by SettingsWindow. The shell remains the
// source of truth and persists updates through its existing settings store.
Item {
    id: panel

    property bool livingPersonalityEnabled: true
    property bool pointerAwarenessEnabled: true
    property bool welcomeBackGreetingsEnabled: true
    property bool personalityDialogueEnabled: true
    property bool musicAwarenessEnabled: true
    property bool dailyGreetingsEnabled: true
    property bool focusNudgesEnabled: false
    property bool dailySummaryEnabled: false
    property bool memoryCallbacksEnabled: false
    property bool reducedMotion: false

    signal settingChanged(string key, bool enabled)

    function settingEnabled(key) {
        if (key === "livingPersonalityEnabled") return livingPersonalityEnabled
        if (key === "pointerAwarenessEnabled") return pointerAwarenessEnabled
        if (key === "welcomeBackGreetingsEnabled") return welcomeBackGreetingsEnabled
        if (key === "personalityDialogueEnabled") return personalityDialogueEnabled
        if (key === "musicAwarenessEnabled") return musicAwarenessEnabled
        if (key === "dailyGreetingsEnabled") return dailyGreetingsEnabled
        if (key === "focusNudgesEnabled") return focusNudgesEnabled
        if (key === "dailySummaryEnabled") return dailySummaryEnabled
        if (key === "memoryCallbacksEnabled") return memoryCallbacksEnabled
        return false
    }

    implicitHeight: panelColumn.implicitHeight

    Column {
        id: panelColumn
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        spacing: 4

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
                  detail: "Notes and now-playing bubble" },
                { key: "dailyGreetingsEnabled", title: "Daily Greeting",
                  detail: "A warm hello after time away" },
                { key: "focusNudgesEnabled", title: "Focus Nudges",
                  detail: "One gentle task reminder each day" },
                { key: "dailySummaryEnabled", title: "Daily Summary",
                  detail: "Show a recap from Momo's menu" },
                { key: "memoryCallbacksEnabled", title: "Memory Callbacks",
                  detail: "Occasional callbacks to saved moments" }
            ]

            delegate: Item {
                id: settingRow
                required property var modelData
                property bool enabledSetting: panel.settingEnabled(modelData.key)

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
