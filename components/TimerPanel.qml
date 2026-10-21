import Quickshell
import QtQuick
import QtQuick.Controls

// Separate, translucent timer surface. Its controller lives under ShellRoot.
PanelWindow {
    id: panel

    property var timerController
    property var referenceScreen
    property bool reducedMotion: false
    property string breakText: "Take a Brake!"
    property string breakDraft: "Take a Brake!"
    property string lastSyncedBreakText: "Take a Brake!"
    property string selectedBrakeDurationPhase: "focus"
    property int brakeDurationDraftMs: 25 * 60 * 1000
    readonly property string effectiveBreakText: String(breakText).trim().length > 0
            ? breakText : "Take a Brake!"
    readonly property bool breakDraftDirty: breakDraft.trim() !== effectiveBreakText.trim()
    readonly property bool brakeDurationDraftDirty: timerController
            ? brakeDurationDraftMs !== timerController.pomodoroDurationForPhaseMs(
                  selectedBrakeDurationPhase) : false
    signal closeRequested()
    signal fullscreenRequested(string timerMode)
    signal breakTextSaveRequested(string value)

    screen: referenceScreen
    implicitWidth: screen && screen.width > 0
            ? Math.max(1, Math.min(348, screen.width - 56)) : 348
    implicitHeight: {
        var naturalHeight = content.implicitHeight + 32
        var availableHeight = screen && screen.height > 0 ? screen.height - 56 : naturalHeight
        return Math.max(1, Math.min(naturalHeight, availableHeight))
    }
    color: "transparent"
    surfaceFormat.opaque: false
    visible: false
    focusable: true
    aboveWindows: true
    exclusiveZone: 0
    exclusionMode: ExclusionMode.Ignore

    anchors {
        top: true
        right: true
    }
    margins {
        top: 28
        right: 28
    }

    function commitCountdownParts() {
        if (!timerController || !timerController.canEditDuration)
            return
        var totalMs = compactHours.value * 60 * 60 * 1000
                + compactMinutes.value * 60 * 1000
                + compactSeconds.value * 1000
        timerController.setDuration(totalMs)
    }

    function syncBreakTextFromSettings() {
        if (!breakField || breakField.activeFocus
                || breakDraft.trim() !== lastSyncedBreakText.trim())
            return
        breakDraft = effectiveBreakText
        lastSyncedBreakText = effectiveBreakText
        breakField.text = effectiveBreakText
    }

    function saveBreakDraft() {
        var savedText = String(breakDraft).trim()
        if (savedText.length === 0 || savedText === effectiveBreakText.trim())
            return
        breakDraft = savedText
        lastSyncedBreakText = savedText
        breakField.text = savedText
        breakTextSaveRequested(savedText)
    }

    function loadBrakeDurationDraft() {
        if (!timerController)
            return
        brakeDurationDraftMs = timerController.pomodoroDurationForPhaseMs(
                    selectedBrakeDurationPhase)
    }

    function updateBrakeDurationDraft() {
        if (!timerController)
            return
        var requested = brakeHours.value * 3600000
                + brakeMinutes.value * 60000 + brakeSeconds.value * 1000
        brakeDurationDraftMs = Math.max(0, Math.min(timerController.maximumDurationMs, requested))
    }

    function saveBrakeDurationDraft() {
        if (!timerController || brakeDurationDraftMs < 1000
                || brakeDurationDraftDirty === false)
            return
        if (timerController.setPomodoroDurationForPhaseMs(
                    selectedBrakeDurationPhase, brakeDurationDraftMs))
            brakeDurationDraftMs = timerController.pomodoroDurationForPhaseMs(
                        selectedBrakeDurationPhase)
    }

    onBreakTextChanged: syncBreakTextFromSettings()
    onSelectedBrakeDurationPhaseChanged: loadBrakeDurationDraft()

    Component.onCompleted: {
        breakDraft = effectiveBreakText
        lastSyncedBreakText = effectiveBreakText
        breakField.text = effectiveBreakText
        loadBrakeDurationDraft()
    }

    Item {
        id: panelVisuals
        anchors.fill: parent
        opacity: panel.visible ? 1 : 0

        Behavior on opacity {
            NumberAnimation { duration: panel.reducedMotion ? 0 : 120 }
        }

        Rectangle {
            anchors.fill: parent
            radius: 16
            color: "#8CFDF7F3"
            border.color: "#70D9AA99"
            border.width: 1
        }

        Flickable {
            id: contentViewport
            anchors.fill: parent
            anchors.margins: 16
            clip: true
            contentWidth: width
            contentHeight: content.implicitHeight
            boundsBehavior: Flickable.StopAtBounds
            flickableDirection: Flickable.VerticalFlick

        Column {
            id: content
            width: contentViewport.width
            spacing: 8

            Item {
                width: content.width
                height: 26

                Text {
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    text: "Momo Timer"
                    color: "#583B36"
                    font.pixelSize: 16
                    font.weight: Font.DemiBold
                }

                Button {
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    width: 28
                    height: 26
                    padding: 0
                    text: "×"
                    hoverEnabled: true
                    onClicked: panel.closeRequested()
                    background: Rectangle {
                        radius: 8
                        color: parent.down ? "#68D9928B"
                              : parent.hovered ? "#58FFF9F5" : "transparent"
                    }
                    contentItem: Text {
                        text: parent.text
                        color: "#684B43"
                        font.pixelSize: 19
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                    }
                }
            }

            Row {
                width: content.width
                height: 30
                spacing: 6

                ModeButton {
                    width: (parent.width - parent.spacing * 2) / 3
                    height: parent.height
                    text: "Countdown"
                    selected: timerController ? timerController.mode === "countdown" : true
                    onClicked: if (timerController) timerController.selectMode("countdown")
                }

                ModeButton {
                    width: (parent.width - parent.spacing * 2) / 3
                    height: parent.height
                    text: "Stopwatch"
                    selected: timerController ? timerController.mode === "stopwatch" : false
                    onClicked: if (timerController) timerController.selectMode("stopwatch")
                }

                ModeButton {
                    width: (parent.width - parent.spacing * 2) / 3
                    height: parent.height
                    text: "Brake Time"
                    selected: timerController ? timerController.mode === "pomodoro" : false
                    onClicked: if (timerController) timerController.selectMode("pomodoro")
                }
            }

            Text {
                width: content.width
                text: timerController ? timerController.statusText : "Ready when you are"
                color: "#806B63"
                font.pixelSize: 11
                horizontalAlignment: Text.AlignHCenter
            }

            Text {
                width: content.width
                text: timerController ? timerController.timeText : "05:00"
                color: "#583B36"
                font.pixelSize: timerController && timerController.mode === "stopwatch" ? 22 : 38
                font.weight: Font.Light
                font.family: "monospace"
                font.features: { "tnum": 1 }
                horizontalAlignment: Text.AlignHCenter
            }

            Text {
                width: content.width
                text: panel.effectiveBreakText
                color: "#806B63"
                font.pixelSize: 12
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                visible: timerController && timerController.breakMessageVisible
            }

            Rectangle {
                width: content.width
                height: 6
                radius: 3
                color: "#30D9AA99"
                visible: timerController && timerController.mode === "pomodoro"

                Rectangle {
                    width: parent.width * (timerController ? timerController.pomodoroProgress : 0)
                    height: parent.height
                    radius: parent.radius
                    color: "#C9827B"
                    Behavior on width {
                        NumberAnimation { duration: panel.reducedMotion ? 0 : 160 }
                    }
                }
            }

            Text {
                width: content.width
                text: timerController
                      ? "Completed focus sessions: " + timerController.pomodoroCompletedFocusSessions
                      : "Completed focus sessions: 0"
                color: "#806B63"
                font.pixelSize: 11
                horizontalAlignment: Text.AlignHCenter
                visible: timerController && timerController.mode === "pomodoro"
            }

            Rectangle {
                width: content.width
                height: 1
                color: "#40D9AA99"
            }

            Row {
                width: content.width
                height: 52
                spacing: 4
                visible: !timerController || timerController.mode === "countdown"

                Column {
                    width: (parent.width - parent.spacing * 4 - 22) / 3
                    spacing: 3
                    CountdownTimeField {
                        id: compactHours
                        width: parent.width
                        compact: true
                        from: 0
                        to: 24
                        Accessible.name: "Countdown hours"
                        value: timerController
                               ? Math.floor(timerController.durationMs / 3600000) : 0
                        enabled: timerController ? timerController.canEditDuration : false
                        onValueEdited: panel.commitCountdownParts()
                    }
                    Text {
                        width: parent.width
                        text: "HOURS"
                        color: "#806B63"
                        font.pixelSize: 8
                        font.letterSpacing: 0.8
                        horizontalAlignment: Text.AlignHCenter
                    }
                }

                Text {
                    height: 38
                    text: ":"
                    color: "#A9877E"
                    font.pixelSize: 17
                    font.family: "monospace"
                    verticalAlignment: Text.AlignVCenter
                }

                Column {
                    width: (parent.width - parent.spacing * 4 - 22) / 3
                    spacing: 3
                    CountdownTimeField {
                        id: compactMinutes
                        width: parent.width
                        compact: true
                        from: 0
                        to: 59
                        Accessible.name: "Countdown minutes"
                        value: timerController
                               ? Math.floor(timerController.durationMs / 60000) % 60 : 5
                        enabled: timerController ? timerController.canEditDuration : false
                        onValueEdited: panel.commitCountdownParts()
                    }
                    Text {
                        width: parent.width
                        text: "MINUTES"
                        color: "#806B63"
                        font.pixelSize: 8
                        font.letterSpacing: 0.8
                        horizontalAlignment: Text.AlignHCenter
                    }
                }

                Text {
                    height: 38
                    text: ":"
                    color: "#A9877E"
                    font.pixelSize: 17
                    font.family: "monospace"
                    verticalAlignment: Text.AlignVCenter
                }

                Column {
                    width: (parent.width - parent.spacing * 4 - 22) / 3
                    spacing: 3
                    CountdownTimeField {
                        id: compactSeconds
                        width: parent.width
                        compact: true
                        from: 0
                        to: 59
                        Accessible.name: "Countdown seconds"
                        value: timerController
                               ? Math.floor(timerController.durationMs / 1000) % 60 : 0
                        enabled: timerController ? timerController.canEditDuration : false
                        onValueEdited: panel.commitCountdownParts()
                    }
                    Text {
                        width: parent.width
                        text: "SECONDS"
                        color: "#806B63"
                        font.pixelSize: 8
                        font.letterSpacing: 0.8
                        horizontalAlignment: Text.AlignHCenter
                    }
                }
            }

            Text {
                width: content.width
                text: "BRAKE TIME PHASE LENGTH · H:M:S"
                color: "#806B63"
                font.pixelSize: 9
                font.weight: Font.DemiBold
                visible: timerController && timerController.mode === "pomodoro"
            }

            Row {
                width: content.width
                height: 27
                spacing: 5
                visible: timerController && timerController.mode === "pomodoro"

                ModeButton {
                    width: (parent.width - parent.spacing * 2) / 3
                    height: parent.height
                    text: "Focus"
                    selected: panel.selectedBrakeDurationPhase === "focus"
                    Accessible.name: "Configure Brake Time focus duration"
                    onClicked: panel.selectedBrakeDurationPhase = "focus"
                }

                ModeButton {
                    width: (parent.width - parent.spacing * 2) / 3
                    height: parent.height
                    text: "Short break"
                    selected: panel.selectedBrakeDurationPhase === "shortBreak"
                    Accessible.name: "Configure Brake Time short break duration"
                    onClicked: panel.selectedBrakeDurationPhase = "shortBreak"
                }

                ModeButton {
                    width: (parent.width - parent.spacing * 2) / 3
                    height: parent.height
                    text: "Long break"
                    selected: panel.selectedBrakeDurationPhase === "longBreak"
                    Accessible.name: "Configure Brake Time long break duration"
                    onClicked: panel.selectedBrakeDurationPhase = "longBreak"
                }
            }

            Row {
                width: content.width
                height: 49
                spacing: 4
                visible: timerController && timerController.mode === "pomodoro"

                Column {
                    width: (parent.width - parent.spacing * 4 - 22) / 3
                    spacing: 3
                    CountdownTimeField {
                        id: brakeHours
                        width: parent.width
                        compact: true
                        from: 0
                        to: 24
                        Accessible.name: "Brake Time hours"
                        value: Math.floor(panel.brakeDurationDraftMs / 3600000)
                        enabled: timerController
                                 && timerController.pomodoroRunState !== "running"
                        onValueEdited: panel.updateBrakeDurationDraft()
                    }
                    Text {
                        width: parent.width
                        text: "HOURS"
                        color: "#806B63"
                        font.pixelSize: 8
                        horizontalAlignment: Text.AlignHCenter
                    }
                }

                Text {
                    height: 38
                    text: ":"
                    color: "#A9877E"
                    font.pixelSize: 17
                    font.family: "monospace"
                    verticalAlignment: Text.AlignVCenter
                }

                Column {
                    width: (parent.width - parent.spacing * 4 - 22) / 3
                    spacing: 3
                    CountdownTimeField {
                        id: brakeMinutes
                        width: parent.width
                        compact: true
                        from: 0
                        to: 59
                        Accessible.name: "Brake Time minutes"
                        value: Math.floor(panel.brakeDurationDraftMs / 60000) % 60
                        enabled: timerController
                                 && timerController.pomodoroRunState !== "running"
                        onValueEdited: panel.updateBrakeDurationDraft()
                    }
                    Text {
                        width: parent.width
                        text: "MINUTES"
                        color: "#806B63"
                        font.pixelSize: 8
                        horizontalAlignment: Text.AlignHCenter
                    }
                }

                Text {
                    height: 38
                    text: ":"
                    color: "#A9877E"
                    font.pixelSize: 17
                    font.family: "monospace"
                    verticalAlignment: Text.AlignVCenter
                }

                Column {
                    width: (parent.width - parent.spacing * 4 - 22) / 3
                    spacing: 3
                    CountdownTimeField {
                        id: brakeSeconds
                        width: parent.width
                        compact: true
                        from: 0
                        to: 59
                        Accessible.name: "Brake Time seconds"
                        value: Math.floor(panel.brakeDurationDraftMs / 1000) % 60
                        enabled: timerController
                                 && timerController.pomodoroRunState !== "running"
                        onValueEdited: panel.updateBrakeDurationDraft()
                    }
                    Text {
                        width: parent.width
                        text: "SECONDS"
                        color: "#806B63"
                        font.pixelSize: 8
                        horizontalAlignment: Text.AlignHCenter
                    }
                }
            }

            Row {
                width: content.width
                height: 28
                spacing: 6
                visible: timerController && timerController.mode === "pomodoro"

                Text {
                    width: parent.width - 74
                    height: parent.height
                    text: "LONG BREAK AFTER FOCUS SESSIONS"
                    color: "#806B63"
                    font.pixelSize: 8
                    font.weight: Font.DemiBold
                    verticalAlignment: Text.AlignVCenter
                    elide: Text.ElideRight
                }

                DurationButton {
                    width: 22
                    height: parent.height
                    text: "−"
                    Accessible.name: "Decrease focus sessions before a long break"
                    enabled: timerController && timerController.pomodoroLongBreakInterval > 1
                    onClicked: timerController.adjustPomodoroLongBreakInterval(-1)
                }

                Text {
                    width: 24
                    height: parent.height
                    text: timerController ? String(timerController.pomodoroLongBreakInterval) : "4"
                    color: "#684B43"
                    font.pixelSize: 11
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }

                DurationButton {
                    width: 22
                    height: parent.height
                    text: "+"
                    Accessible.name: "Increase focus sessions before a long break"
                    enabled: timerController && timerController.pomodoroLongBreakInterval < 12
                    onClicked: timerController.adjustPomodoroLongBreakInterval(1)
                }
            }

            Row {
                width: content.width
                height: 28
                spacing: 6
                visible: timerController && timerController.mode === "pomodoro"

                Text {
                    width: parent.width - 84
                    height: parent.height
                    text: timerController
                          ? timerController.pomodoroPhaseLabel(panel.selectedBrakeDurationPhase)
                                + " duration"
                          : "Phase duration"
                    color: "#806B63"
                    font.pixelSize: 9
                    verticalAlignment: Text.AlignVCenter
                    elide: Text.ElideRight
                }

                ActionButton {
                    width: 78
                    height: parent.height
                    text: panel.brakeDurationDraftDirty ? "Save" : "Saved"
                    enabled: panel.brakeDurationDraftDirty
                             && panel.brakeDurationDraftMs >= 1000
                             && panel.brakeDurationDraftMs <= timerController.maximumDurationMs
                    Accessible.name: "Save Brake Time phase duration"
                    onClicked: panel.saveBrakeDurationDraft()
                }
            }

            Row {
                width: content.width
                height: 26
                spacing: 6
                visible: !timerController || timerController.mode === "countdown"

                Repeater {
                    model: [{ minutes: 1, label: "1m" }, { minutes: 5, label: "5m" },
                        { minutes: 10, label: "10m" }, { minutes: 25, label: "25m" }]
                    delegate: DurationButton {
                        required property var modelData
                        width: (parent.width - 18) / 4
                        height: parent.height
                        text: modelData.label
                        Accessible.name: modelData.minutes + " minute preset"
                        enabled: timerController ? timerController.canEditDuration : false
                        selected: timerController
                                ? timerController.durationMs === modelData.minutes * 60 * 1000 : false
                        onClicked: timerController.usePreset(modelData.minutes)
                    }
                }
            }

            Column {
                width: content.width
                spacing: 5

                Text {
                    width: parent.width
                    text: "BREAK MESSAGE"
                    color: "#806B63"
                    font.pixelSize: 9
                    font.weight: Font.DemiBold
                    font.letterSpacing: 0.8
                }

                Row {
                    width: parent.width
                    height: 34
                    spacing: 7

                    TextField {
                        id: breakField
                        width: parent.width - saveBreakButton.width - parent.spacing
                        height: parent.height
                        Accessible.name: "Break text"
                        placeholderText: "Take a Brake!"
                        selectByMouse: true
                        hoverEnabled: true
                        font.pixelSize: 12
                        color: "#583B36"
                        selectionColor: "#C9827B"
                        selectedTextColor: "#FFF9F5"
                        leftPadding: 9
                        rightPadding: 8
                        onTextEdited: panel.breakDraft = text
                        Keys.onReturnPressed: panel.saveBreakDraft()
                        Keys.onEnterPressed: panel.saveBreakDraft()
                        background: Rectangle {
                            radius: 9
                            color: breakField.activeFocus ? "#DDFDF7F3" : "#BDFDF7F3"
                            border.color: breakField.activeFocus ? "#C9827B"
                                          : breakField.hovered ? "#80D9AA99" : "#55D9AA99"
                            border.width: breakField.activeFocus ? 1.5 : 1
                        }
                    }

                    ActionButton {
                        id: saveBreakButton
                        width: 61
                        height: parent.height
                        text: panel.breakDraftDirty ? "Save" : "Saved"
                        enabled: panel.breakDraft.trim().length > 0 && panel.breakDraftDirty
                        Accessible.name: "Save Break Message"
                        onClicked: panel.saveBreakDraft()
                    }
                }
            }

            Row {
                width: content.width
                height: 36
                spacing: 7

                ActionButton {
                    width: content.width - resetButton.width
                          - (fullscreenButton.visible ? fullscreenButton.width + parent.spacing : 0)
                          - parent.spacing
                    height: parent.height
                    text: timerController && timerController.mode === "pomodoro"
                          ? timerController.pomodoroRunState === "running" ? "Pause"
                            : timerController.pomodoroRunState === "paused" ? "Resume" : "Start"
                          : timerController && timerController.mode === "stopwatch"
                          ? timerController.stopwatchPhase === "running" ? "Pause"
                            : timerController.stopwatchPhase === "paused" ? "Resume" : "Start"
                          : timerController && timerController.phase === "running" ? "Pause"
                            : timerController && timerController.phase === "paused" ? "Resume"
                              : timerController && timerController.phase === "completed" ? "Start again"
                                : "Start"
                    primary: true
                    Accessible.name: text
                    onClicked: {
                        if (!timerController)
                            return
                        if (timerController.mode === "pomodoro") {
                            if (timerController.pomodoroRunState === "running")
                                timerController.pausePomodoro()
                            else
                                timerController.startPomodoro()
                        } else if (timerController.mode === "stopwatch") {
                            if (timerController.stopwatchPhase === "running")
                                timerController.pauseStopwatch()
                            else
                                timerController.startStopwatch()
                        } else if (timerController.phase === "running") {
                            timerController.pause()
                        } else {
                            timerController.start()
                        }
                    }
                }

                ActionButton {
                    id: resetButton
                    width: 56
                    height: parent.height
                    text: "Reset"
                    onClicked: {
                        if (!timerController)
                            return
                        if (timerController.mode === "pomodoro")
                            timerController.resetPomodoroPhase()
                        else if (timerController.mode === "stopwatch")
                            timerController.resetStopwatch()
                        else
                            timerController.reset()
                    }
                }

                ActionButton {
                    id: fullscreenButton
                    width: 88
                    height: parent.height
                    text: "Fullscreen"
                    visible: timerController
                             && (timerController.mode === "countdown"
                                 || timerController.mode === "pomodoro")
                    Accessible.name: timerController && timerController.mode === "pomodoro"
                                     ? "Open fullscreen Brake Time" : "Open fullscreen countdown"
                    onClicked: panel.fullscreenRequested(timerController.mode)
                }
            }
        }
        }
    }

    Timer {
        interval: 1000
        repeat: true
        running: panel.visible && timerController && timerController.running
        onTriggered: timerController.refresh()
    }

    Timer {
        interval: 100
        repeat: true
        running: panel.visible && timerController
                 && timerController.stopwatchPhase === "running"
        onTriggered: timerController.refreshStopwatch()
    }

    Timer {
        interval: 1000
        repeat: true
        running: panel.visible && timerController && timerController.mode === "pomodoro"
                 && timerController.pomodoroRunState === "running"
        onTriggered: timerController.refreshPomodoro()
    }

    component ModeButton: Button {
        id: modeButton
        property bool selected: false
        padding: 6
        hoverEnabled: true
        background: Rectangle {
            radius: 9
            color: !modeButton.enabled ? "#48BBA29A"
                  : modeButton.down ? "#88D9928B"
                  : modeButton.selected ? "#64D9928B"
                  : modeButton.hovered ? "#50FFF9F5" : "#28FFF9F5"
            border.color: modeButton.visualFocus ? "#D9827772"
                          : modeButton.selected ? "#70C9827B" : "#28D9AA99"
            border.width: modeButton.visualFocus || modeButton.selected ? 1.5 : 1
        }
        contentItem: Text {
            text: modeButton.text
            color: modeButton.enabled ? "#583B36" : "#A8948C"
            font.pixelSize: 11
            font.weight: modeButton.selected ? Font.DemiBold : Font.Medium
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
        }
    }

    component DurationButton: Button {
        id: durationButton
        property bool selected: false
        implicitHeight: 28
        padding: 2
        hoverEnabled: true
        background: Rectangle {
            radius: 8
            color: !durationButton.enabled ? "#289B8178"
                  : durationButton.down ? "#78D9928B"
                  : durationButton.selected ? "#58D9928B"
                  : durationButton.hovered ? "#58FFF9F5" : "#34FFF9F5"
            border.color: durationButton.selected ? "#80C9827B"
                          : durationButton.hovered ? "#60D9AA99" : "#28D9AA99"
            border.width: 1
        }
        contentItem: Text {
            text: durationButton.text
            color: durationButton.enabled ? "#684B43" : "#A8948C"
            font.pixelSize: 11
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
        }
    }

    component ActionButton: Button {
        id: actionButton
        property bool primary: false
        implicitHeight: 36
        padding: 8
        hoverEnabled: true
        background: Rectangle {
            radius: 10
            color: !actionButton.enabled ? "#68BBA29A"
                  : actionButton.down ? "#D9827772"
                  : actionButton.primary
                    ? actionButton.hovered ? "#E3A09A" : "#D9928B"
                    : actionButton.hovered ? "#64FFF9F5" : "#40FFF9F5"
            border.color: actionButton.primary ? "#80C9827B" : "#38D9AA99"
            border.width: 1
        }
        contentItem: Text {
            text: actionButton.text
            color: actionButton.enabled ? "#583B36" : "#A8948C"
            font.pixelSize: 12
            font.weight: actionButton.primary ? Font.DemiBold : Font.Medium
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
        }
    }
}
