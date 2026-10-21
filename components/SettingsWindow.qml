import Quickshell
import QtQuick
import QtQuick.Controls

// Compact floating settings surface. Values remain owned by shell.qml and
// SettingsStore; this component only presents controls and emits edits.
PanelWindow {
    id: panel

    property real scaleValue: 1.0
    property real walkingSpeed: 80
    property bool roamingEnabled: false
    property bool soundEffectsEnabled: true
    property real soundEffectsVolume: 0.45
    property bool reducedMotion: false
    property bool livingPersonalityEnabled: true
    property bool pointerAwarenessEnabled: true
    property bool welcomeBackGreetingsEnabled: true
    property bool personalityDialogueEnabled: true
    property bool musicAwarenessEnabled: true
    property bool dailyGreetingsEnabled: true
    property bool focusNudgesEnabled: false
    property bool dailySummaryEnabled: false
    property bool memoryCallbacksEnabled: false
    property real availableWidth: 1024
    property real availableHeight: 700
    property real availableLeft: 0
    property real availableTop: 0
    property real availableRight: 1024
    property real availableBottom: 700
    property var targetScreen: null
    property int placementX: 0
    property int placementY: 0
    property string activeSection: "General"

    readonly property int panelWidth: Math.max(180, Math.min(520, Math.floor(availableWidth * 0.52)))
    readonly property int panelHeight: Math.max(160, Math.min(500, Math.floor(availableHeight - 24)))

    signal scaleValueEdited(real value)
    signal walkingSpeedEdited(real value)
    signal roamingEnabledEdited(bool enabled)
    signal soundEffectsEnabledEdited(bool enabled)
    signal soundEffectsVolumeEdited(real value)
    signal personalitySettingChanged(string key, bool enabled)
    signal ourMomentsRequested()
    signal positionCommitted(int x, int y)
    signal closeRequested()

    implicitWidth: panelWidth
    implicitHeight: panelHeight
    color: "transparent"
    visible: false
    screen: targetScreen
    anchors { top: true; left: true }
    margins { top: placementY; left: placementX }
    exclusiveZone: 0
    exclusionMode: ExclusionMode.Ignore
    aboveWindows: true
    focusable: false

    function showAt(x, y) {
        setPosition(x, y)
        visible = true
    }

    function setPosition(x, y) {
        var minX = availableLeft
        var minY = availableTop
        var maxX = Math.max(minX, availableRight - width)
        var maxY = Math.max(minY, availableBottom - height)
        placementX = Math.round(Math.max(minX, Math.min(maxX, x)))
        placementY = Math.round(Math.max(minY, Math.min(maxY, y)))
    }

    onAvailableWidthChanged: setPosition(placementX, placementY)
    onAvailableHeightChanged: setPosition(placementX, placementY)
    onAvailableLeftChanged: setPosition(placementX, placementY)
    onAvailableTopChanged: setPosition(placementX, placementY)
    onAvailableRightChanged: setPosition(placementX, placementY)
    onAvailableBottomChanged: setPosition(placementX, placementY)
    onWidthChanged: setPosition(placementX, placementY)
    onHeightChanged: setPosition(placementX, placementY)

    Rectangle {
        anchors.fill: parent
        color: "#fff9f4"
        radius: 16
        border.color: "#e5c9bc"
        border.width: 1
    }

    Column {
        anchors.fill: parent
        anchors.margins: 14
        spacing: 10

        Item {
            width: parent.width
            height: 44

            Column {
                anchors.left: parent.left
                anchors.verticalCenter: parent.verticalCenter
                spacing: 2
                Text { text: "Momo Settings"; color: "#583b36"; font.pixelSize: 17; font.bold: true }
                Text { text: "A few little comforts"; color: "#90786f"; font.pixelSize: 10 }
            }

            Text {
                id: closeGlyph
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                text: "×"
                color: closeMouse.containsMouse ? "#a85f5a" : "#806b63"
                font.pixelSize: 22
                MouseArea { id: closeMouse; anchors.fill: parent; anchors.margins: -8; hoverEnabled: true; onClicked: panel.closeRequested() }
            }

            Item {
                anchors.left: parent.left
                anchors.right: closeGlyph.left
                anchors.top: parent.top
                anchors.bottom: parent.bottom

                DragHandler {
                    target: null
                    property real originX: 0
                    property real originY: 0
                    onActiveChanged: {
                        if (active) {
                            originX = panel.placementX
                            originY = panel.placementY
                        } else {
                            panel.positionCommitted(panel.placementX, panel.placementY)
                        }
                    }
                    onTranslationChanged: {
                        if (active)
                            panel.setPosition(originX + translation.x, originY + translation.y)
                    }
                }
            }
        }

        Flickable {
            width: parent.width
            height: 34
            contentWidth: navigationRow.implicitWidth
            contentHeight: height
            clip: true
            interactive: contentWidth > width
            boundsBehavior: Flickable.StopAtBounds

            Row {
                id: navigationRow
                spacing: 5
                Repeater {
                    model: ["General", "Appearance", "Behaviour", "Personality", "Our Moments"]
                    delegate: Button {
                        id: navigationButton
                        required property string modelData
                        readonly property bool journalAction: modelData === "Our Moments"
                        readonly property bool selected: !journalAction && panel.activeSection === modelData
                        implicitWidth: navigationLabel.implicitWidth + 20
                        implicitHeight: 32
                        padding: 0
                        hoverEnabled: true
                        Accessible.name: journalAction ? "Our Moments, open journal" : modelData
                        background: Rectangle {
                            radius: 9
                            color: navigationButton.selected ? "#f1d8ce"
                                   : navigationButton.down ? "#f0d4c9"
                                   : navigationButton.hovered ? "#fff7f1" : "#fffdfb"
                            border.color: navigationButton.selected ? "#d8aaa0"
                                          : navigationButton.journalAction ? "#e5c9bc" : "#eee1d9"
                        }
                        contentItem: Text {
                            id: navigationLabel
                            text: navigationButton.modelData
                            color: navigationButton.selected || navigationButton.journalAction
                                   ? "#684b43" : "#806b63"
                            font.pixelSize: 11
                            font.weight: navigationButton.selected || navigationButton.journalAction
                                         ? Font.DemiBold : Font.Medium
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                        }
                        onClicked: {
                            if (journalAction)
                                panel.ourMomentsRequested()
                            else
                                panel.activeSection = modelData
                        }
                    }
                }
            }
        }

        Flickable {
            id: bodyScroll
            width: parent.width
            height: parent.height - 98
            clip: true
            contentWidth: width
            contentHeight: bodyColumn.implicitHeight
            boundsBehavior: Flickable.StopAtBounds

            Column {
                id: bodyColumn
                width: bodyScroll.width
                spacing: 9

                Rectangle {
                    visible: panel.activeSection === "General"
                    width: bodyColumn.width
                    height: Math.max(220, generalSettingsColumn.implicitHeight + 24)
                    radius: 12
                    color: "#fffdfb"
                    border.color: "#eee1d9"
                    Column {
                        id: generalSettingsColumn
                        anchors.fill: parent; anchors.margins: 12; spacing: 8
                        Text { text: "Window behaviour"; color: "#583b36"; font.pixelSize: 13; font.bold: true }
                        Text { width: parent.width; text: "Momo stays above regular windows. Settings open as a small floating panel and do not pause her."; wrapMode: Text.WordWrap; color: "#806b63"; font.pixelSize: 11 }

                        Rectangle { width: parent.width; height: 1; color: "#eee1d9" }

                        Item {
                            width: parent.width; height: 30
                            Text { text: "Sound effects"; anchors.left: parent.left; anchors.verticalCenter: parent.verticalCenter; color: "#583b36"; font.pixelSize: 12; font.bold: true }
                            Switch {
                                id: soundSwitch
                                anchors.right: parent.right
                                anchors.verticalCenter: parent.verticalCenter
                                width: 48; height: 30
                                checked: panel.soundEffectsEnabled
                                Accessible.name: "Sound effects"
                                onToggled: function (checked) { panel.soundEffectsEnabledEdited(checked) }
                                indicator: Rectangle {
                                    x: (soundSwitch.width - width) / 2
                                    y: (soundSwitch.height - height) / 2
                                    width: 44; height: 26; radius: height / 2
                                    color: soundSwitch.checked
                                           ? (soundSwitch.down ? "#b96f70" : "#cf8c88")
                                           : (soundSwitch.down ? "#ead4cb" : "#f0e3dc")
                                    border.color: soundSwitch.visualFocus ? "#80504c" : "#d9b8ad"
                                    border.width: soundSwitch.visualFocus ? 2 : 1
                                    Rectangle {
                                        x: soundSwitch.checked ? parent.width - width - 3 : 3
                                        y: (parent.height - height) / 2
                                        width: 20; height: 20; radius: width / 2
                                        color: "#fffaf7"; border.color: "#d6b8ad"; border.width: 1
                                        Behavior on x { NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }
                                    }
                                }
                                contentItem: Item { }
                            }
                        }
                        Text { width: parent.width; text: "Tiny offline cues for pats, reactions, tasks, and timers."; wrapMode: Text.WordWrap; color: "#806b63"; font.pixelSize: 10 }

                        Item {
                            width: parent.width; height: 18
                            opacity: panel.soundEffectsEnabled ? 1 : 0.55
                            Text { text: "Volume"; anchors.left: parent.left; anchors.verticalCenter: parent.verticalCenter; color: "#583b36"; font.pixelSize: 11; font.bold: true }
                            Text { text: Math.round(panel.soundEffectsVolume * 100) + "%"; anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; color: "#a36568"; font.pixelSize: 11; font.bold: true }
                        }
                        Slider {
                            id: soundVolumeSlider
                            width: parent.width
                            implicitHeight: 28
                            from: 0; to: 1; stepSize: 0.01
                            value: panel.soundEffectsVolume
                            enabled: panel.soundEffectsEnabled
                            Accessible.name: "Sound effects volume"
                            onMoved: panel.soundEffectsVolumeEdited(Math.round(value * 100) / 100)
                            background: Rectangle {
                                x: soundVolumeSlider.leftPadding + soundVolumeSlider.handle.width / 2
                                y: soundVolumeSlider.topPadding + soundVolumeSlider.availableHeight / 2 - height / 2
                                width: Math.max(0, soundVolumeSlider.availableWidth - soundVolumeSlider.handle.width)
                                height: 6; radius: 3; color: "#eadbd3"
                                Rectangle { width: soundVolumeSlider.visualPosition * parent.width; height: parent.height; radius: parent.radius; color: "#cf8c88" }
                            }
                            handle: Rectangle {
                                x: soundVolumeSlider.leftPadding + soundVolumeSlider.visualPosition * (soundVolumeSlider.availableWidth - width)
                                y: soundVolumeSlider.topPadding + soundVolumeSlider.availableHeight / 2 - height / 2
                                implicitWidth: 18; implicitHeight: 18; radius: width / 2
                                color: soundVolumeSlider.down ? "#a85f5a" : soundVolumeSlider.hovered ? "#bd7774" : "#fffaf7"
                                border.color: soundVolumeSlider.visualFocus ? "#80504c" : "#bd7774"
                                border.width: soundVolumeSlider.visualFocus ? 2 : 1
                            }
                        }
                    }
                }

                Rectangle {
                    visible: panel.activeSection === "Appearance"
                    width: bodyColumn.width
                    height: 154
                    radius: 13
                    color: "#fffdfb"
                    border.color: "#eadbd3"
                    Column {
                        anchors.fill: parent; anchors.margins: 13; spacing: 7
                        Item {
                            width: parent.width; height: 20
                            Text { text: "Momo's size"; anchors.left: parent.left; anchors.verticalCenter: parent.verticalCenter; color: "#583b36"; font.pixelSize: 13; font.bold: true }
                            Text { text: Math.round(panel.scaleValue * 100) + "%"; anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; color: "#a36568"; font.pixelSize: 12; font.bold: true }
                        }
                        Text { width: parent.width; text: "Artwork and interaction area scale together."; color: "#806b63"; font.pixelSize: 10; wrapMode: Text.WordWrap }
                        Slider {
                            id: scaleSlider
                            width: parent.width
                            implicitHeight: 32
                            from: 0.6; to: 1.25; stepSize: 0.01
                            value: panel.scaleValue
                            onMoved: panel.scaleValueEdited(Math.round(value * 100) / 100)
                            background: Rectangle {
                                x: scaleSlider.leftPadding + scaleSlider.handle.width / 2
                                y: scaleSlider.topPadding + scaleSlider.availableHeight / 2 - height / 2
                                width: Math.max(0, scaleSlider.availableWidth - scaleSlider.handle.width)
                                height: 6
                                radius: 3
                                color: "#eadbd3"
                                Rectangle {
                                    width: scaleSlider.visualPosition * parent.width
                                    height: parent.height
                                    radius: parent.radius
                                    color: "#cf8c88"
                                }
                            }
                            handle: Rectangle {
                                x: scaleSlider.leftPadding + scaleSlider.visualPosition
                                   * (scaleSlider.availableWidth - width)
                                y: scaleSlider.topPadding + scaleSlider.availableHeight / 2 - height / 2
                                implicitWidth: 20
                                implicitHeight: 20
                                radius: width / 2
                                color: scaleSlider.down ? "#a85f5a"
                                       : scaleSlider.hovered ? "#bd7774" : "#fffaf7"
                                border.color: scaleSlider.visualFocus ? "#80504c" : "#bd7774"
                                border.width: scaleSlider.visualFocus ? 2 : 1
                                Rectangle {
                                    anchors.centerIn: parent
                                    width: 8; height: 8; radius: 4
                                    color: scaleSlider.down || scaleSlider.hovered ? "#fffaf7" : "#cf8c88"
                                }
                            }
                        }
                        Item {
                            width: parent.width; height: 26
                            Text { text: "60%"; anchors.left: parent.left; anchors.verticalCenter: parent.verticalCenter; color: "#90786f"; font.pixelSize: 10 }
                            Text { text: "125%"; anchors.right: resetScaleButton.left; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter; color: "#90786f"; font.pixelSize: 10 }
                            Button {
                                id: resetScaleButton
                                anchors.right: parent.right
                                anchors.verticalCenter: parent.verticalCenter
                                text: "Reset"
                                width: 70; height: 26; padding: 0
                                onClicked: panel.scaleValueEdited(1.0)
                                background: Rectangle { radius: 9; color: resetScaleButton.down ? "#eac9c1" : resetScaleButton.hovered ? "#f1d8ce" : "#f7eae4"; border.color: resetScaleButton.visualFocus ? "#bd7774" : "#e8cec2"; border.width: resetScaleButton.visualFocus ? 2 : 1 }
                                contentItem: Text { text: resetScaleButton.text; color: "#684b43"; font.pixelSize: 10; font.weight: Font.DemiBold; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                            }
                        }
                    }
                }

                Rectangle {
                    visible: panel.activeSection === "Behaviour"
                    width: bodyColumn.width
                    height: 190
                    radius: 13
                    color: "#fffdfb"
                    border.color: "#eadbd3"
                    Column {
                        anchors.fill: parent; anchors.margins: 13; spacing: 7
                        Item {
                            width: parent.width; height: 32
                            Text { text: "Autonomous roaming"; color: "#583b36"; font.pixelSize: 13; font.bold: true; anchors.left: parent.left; anchors.verticalCenter: parent.verticalCenter }
                            Switch {
                                id: roamingSwitch
                                anchors.right: parent.right
                                anchors.verticalCenter: parent.verticalCenter
                                width: 48; height: 30
                                checked: panel.roamingEnabled
                                onToggled: function (checked) { panel.roamingEnabledEdited(checked) }
                                indicator: Rectangle {
                                    x: (roamingSwitch.width - width) / 2
                                    y: (roamingSwitch.height - height) / 2
                                    width: 44; height: 26
                                    radius: height / 2
                                    color: roamingSwitch.checked
                                           ? (roamingSwitch.down ? "#b96f70" : "#cf8c88")
                                           : (roamingSwitch.down ? "#ead4cb" : "#f0e3dc")
                                    border.color: roamingSwitch.visualFocus ? "#80504c" : "#d9b8ad"
                                    border.width: roamingSwitch.visualFocus ? 2 : 1
                                    Rectangle {
                                        x: roamingSwitch.checked ? parent.width - width - 3 : 3
                                        y: (parent.height - height) / 2
                                        width: 20; height: 20; radius: width / 2
                                        color: "#fffaf7"
                                        border.color: "#d6b8ad"
                                        border.width: 1
                                        Behavior on x { NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }
                                    }
                                }
                                contentItem: Item { }
                            }
                        }
                        Text { width: parent.width; text: "Momo wanders during quiet moments."; color: "#806b63"; font.pixelSize: 10; wrapMode: Text.WordWrap }
                        Item {
                            width: parent.width; height: 18
                            Text { text: "Walking speed"; anchors.left: parent.left; anchors.verticalCenter: parent.verticalCenter; color: "#583b36"; font.pixelSize: 12; font.bold: true }
                            Text { text: Math.round(panel.walkingSpeed) + " px/s"; anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; color: "#a36568"; font.pixelSize: 12; font.bold: true }
                        }
                        Slider {
                            id: walkingSlider
                            width: parent.width
                            implicitHeight: 32
                            from: 30; to: 140; stepSize: 1
                            value: panel.walkingSpeed
                            onMoved: panel.walkingSpeedEdited(Math.round(value))
                            background: Rectangle {
                                x: walkingSlider.leftPadding + walkingSlider.handle.width / 2
                                y: walkingSlider.topPadding + walkingSlider.availableHeight / 2 - height / 2
                                width: Math.max(0, walkingSlider.availableWidth - walkingSlider.handle.width)
                                height: 6
                                radius: 3
                                color: "#eadbd3"
                                Rectangle {
                                    width: walkingSlider.visualPosition * parent.width
                                    height: parent.height
                                    radius: parent.radius
                                    color: "#cf8c88"
                                }
                            }
                            handle: Rectangle {
                                x: walkingSlider.leftPadding + walkingSlider.visualPosition
                                   * (walkingSlider.availableWidth - width)
                                y: walkingSlider.topPadding + walkingSlider.availableHeight / 2 - height / 2
                                implicitWidth: 20
                                implicitHeight: 20
                                radius: width / 2
                                color: walkingSlider.down ? "#a85f5a"
                                       : walkingSlider.hovered ? "#bd7774" : "#fffaf7"
                                border.color: walkingSlider.visualFocus ? "#80504c" : "#bd7774"
                                border.width: walkingSlider.visualFocus ? 2 : 1
                                Rectangle {
                                    anchors.centerIn: parent
                                    width: 8; height: 8; radius: 4
                                    color: walkingSlider.down || walkingSlider.hovered ? "#fffaf7" : "#cf8c88"
                                }
                            }
                        }
                        Item {
                            width: parent.width; height: 16
                            Text { text: "Gentle"; anchors.left: parent.left; anchors.verticalCenter: parent.verticalCenter; color: "#90786f"; font.pixelSize: 10 }
                            Text { text: "Brisk"; anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; color: "#90786f"; font.pixelSize: 10 }
                        }
                    }
                }

                Rectangle {
                    visible: panel.activeSection === "Personality"
                    width: bodyColumn.width
                    height: personalityCardColumn.implicitHeight + 26
                    radius: 13
                    color: "#fffdfb"
                    border.color: "#eadbd3"

                    Column {
                        id: personalityCardColumn
                        anchors.fill: parent
                        anchors.margins: 13
                        spacing: 7

                        Text {
                            text: "Personality"
                            color: "#583b36"
                            font.pixelSize: 13
                            font.bold: true
                        }
                        Text {
                            width: parent.width
                            text: "Choose how Momo responds and spends quiet moments."
                            color: "#806b63"
                            font.pixelSize: 10
                            wrapMode: Text.WordWrap
                        }

                        PersonalitySettings {
                            id: personalityControls
                            width: parent.width
                            height: implicitHeight
                            reducedMotion: panel.reducedMotion
                            livingPersonalityEnabled: panel.livingPersonalityEnabled
                            pointerAwarenessEnabled: panel.pointerAwarenessEnabled
                            welcomeBackGreetingsEnabled: panel.welcomeBackGreetingsEnabled
                            personalityDialogueEnabled: panel.personalityDialogueEnabled
                            musicAwarenessEnabled: panel.musicAwarenessEnabled
                            dailyGreetingsEnabled: panel.dailyGreetingsEnabled
                            focusNudgesEnabled: panel.focusNudgesEnabled
                            dailySummaryEnabled: panel.dailySummaryEnabled
                            memoryCallbacksEnabled: panel.memoryCallbacksEnabled
                            onSettingChanged: function (key, enabled) {
                                panel.personalitySettingChanged(key, enabled)
                            }
                        }
                    }
                }
            }
        }
    }

    onScaleValueChanged: if (scaleSlider) scaleSlider.value = scaleValue
    onWalkingSpeedChanged: if (walkingSlider) walkingSlider.value = walkingSpeed
    onRoamingEnabledChanged: if (roamingSwitch) roamingSwitch.checked = roamingEnabled
    onSoundEffectsEnabledChanged: if (soundSwitch) soundSwitch.checked = soundEffectsEnabled
    onSoundEffectsVolumeChanged: if (soundVolumeSlider) soundVolumeSlider.value = soundEffectsVolume

    Shortcut { sequence: "Escape"; context: Qt.WindowShortcut; onActivated: panel.closeRequested() }
}
