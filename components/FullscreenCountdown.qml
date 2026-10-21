import Quickshell
import Quickshell.Wayland
import QtQuick
import QtQuick.Controls

// Fullscreen view over the existing controller state; it does not own a timer.
PanelWindow {
    id: root

    property var timerController
    property var targetScreen
    property bool open: false
    property bool reducedMotion: false
    property string timerMode: "countdown"
    property string breakText: "Take a Brake!"

    readonly property bool brakeTimeMode: timerMode === "pomodoro"
    readonly property bool isRunning: !timerController ? false
            : brakeTimeMode ? timerController.pomodoroRunState === "running"
                            : timerController.phase === "running"
    readonly property bool isPaused: !timerController ? false
            : brakeTimeMode ? timerController.pomodoroRunState === "paused"
                            : timerController.phase === "paused"
    readonly property real currentConfiguredDurationMs: !timerController ? 0
            : brakeTimeMode ? timerController.pomodoroPhaseDurationMs : timerController.durationMs
    readonly property bool breakMessageVisible: timerController
            && (brakeTimeMode ? timerController.pomodoroPhase !== "focus"
                              : timerController.phase === "completed")
    readonly property real countdownProgress: {
        if (!timerController || currentConfiguredDurationMs <= 0)
            return 0
        if (brakeTimeMode)
            return timerController.pomodoroProgress
        if (timerController.phase === "completed")
            return 1
        if (timerController.phase === "running" || timerController.phase === "paused")
            return Math.max(0, Math.min(1,
                1 - timerController.remainingMs / timerController.durationMs))
        return 0
    }
    readonly property string displayedTime: !timerController ? "05:00"
            : brakeTimeMode ? timerController.formatTime(timerController.pomodoroRemainingMs)
                            : timerController.formatTime(timerController.remainingMs)

    signal closeRequested()

    screen: targetScreen
    visible: open
    focusable: open
    // This is a display-covering surface, not a transparent overlay over the
    // desktop. PanelWindow's opposing edge anchors size it to the full screen.
    color: "#302321"
    surfaceFormat.opaque: true
    WlrLayershell.namespace: "momo-fullscreen-countdown"
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: open ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
    exclusiveZone: 0
    exclusionMode: ExclusionMode.Ignore
    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }
    margins {
        top: 0
        bottom: 0
        left: 0
        right: 0
    }

    onOpenChanged: {
        if (open) {
            Qt.callLater(function() {
                if (root.open)
                    keyCatcher.forceActiveFocus()
            })
        } else {
            keyCatcher.focus = false
        }
    }

    function toggleTimer() {
        if (!timerController)
            return
        if (isRunning) {
            if (brakeTimeMode)
                timerController.pausePomodoro()
            else
                timerController.pause()
            return
        }
        if (brakeTimeMode)
            timerController.startPomodoro()
        else
            timerController.start()
    }

    function resetTimer() {
        if (!timerController)
            return
        if (brakeTimeMode)
            timerController.resetPomodoroPhase()
        else
            timerController.reset()
    }

    FocusScope {
        id: keyCatcher
        anchors.fill: parent
        focus: root.open

        Keys.onPressed: function(event) {
            if (event.key === Qt.Key_Escape) {
                root.closeRequested()
                event.accepted = true
            } else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                root.closeRequested()
                event.accepted = true
            } else if (event.key === Qt.Key_Space) {
                root.toggleTimer()
                event.accepted = true
            } else if (event.key === Qt.Key_R) {
                root.resetTimer()
                event.accepted = true
            }
        }

        Flickable {
            id: viewport
            anchors.fill: parent
            clip: true
            contentWidth: width
            contentHeight: Math.max(height, content.y + content.implicitHeight + 24)
            boundsBehavior: Flickable.StopAtBounds
            flickableDirection: Flickable.VerticalFlick

            Column {
                id: content
                x: Math.max(0, (viewport.width - width) / 2)
                y: Math.max(24, (viewport.height - implicitHeight) / 2)
                width: Math.max(1, Math.min(viewport.width - 48, 760))
                spacing: Math.max(18, Math.min(30, viewport.height * 0.035))

                Text {
                    width: parent.width
                    text: "MOMO TIMER"
                    color: "#A9958D"
                    font.pixelSize: 11
                    font.weight: Font.Medium
                    font.letterSpacing: 2.2
                    horizontalAlignment: Text.AlignHCenter
                }

                Text {
                    width: parent.width
                    text: root.brakeTimeMode
                          ? "BRAKE TIME · " + (timerController
                              ? timerController.pomodoroPhaseLabel(timerController.pomodoroPhase).toUpperCase()
                              : "FOCUS")
                          : timerController && timerController.phase === "completed"
                            ? "TIME IS UP" : "COUNTDOWN"
                    color: timerController && (root.brakeTimeMode
                           ? timerController.pomodoroPhase !== "focus"
                           : timerController.phase === "completed")
                           ? "#D9928B" : "#D6C2B9"
                    font.pixelSize: 13
                    font.weight: Font.DemiBold
                    font.letterSpacing: 2.2
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.Wrap
                }

                Text {
                    width: parent.width
                    text: root.displayedTime
                    color: "#FFF9F5"
                    font.family: "monospace"
                    font.pixelSize: Math.max(44, Math.min(144,
                        Math.min(root.width * 0.09, root.height * 0.18)))
                    font.weight: Font.Light
                    horizontalAlignment: Text.AlignHCenter
                    elide: Text.ElideRight
                }

                Text {
                    width: Math.min(parent.width, 560)
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: String(root.breakText).trim().length > 0
                          ? root.breakText : "Take a Brake!"
                    color: "#E4C6BC"
                    font.pixelSize: 18
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.Wrap
                    visible: root.breakMessageVisible
                }

                Rectangle {
                    width: Math.min(parent.width, 540)
                    height: 8
                    anchors.horizontalCenter: parent.horizontalCenter
                    radius: height / 2
                    color: "#35FFF9F5"

                    Rectangle {
                        width: parent.width * root.countdownProgress
                        height: parent.height
                        radius: parent.radius
                        color: "#D9928B"
                        Behavior on width {
                            NumberAnimation { duration: root.reducedMotion ? 0 : 120 }
                        }
                    }
                }

                Text {
                    width: parent.width
                    text: root.brakeTimeMode && timerController
                          ? "Completed focus sessions: "
                                + timerController.pomodoroCompletedFocusSessions
                          : ""
                    color: "#C6B2AA"
                    font.pixelSize: 12
                    horizontalAlignment: Text.AlignHCenter
                    visible: root.brakeTimeMode
                }

                Row {
                    anchors.horizontalCenter: parent.horizontalCenter
                    spacing: 10

                    FullscreenActionButton {
                        text: root.isRunning ? "Pause" : root.isPaused ? "Resume"
                              : timerController && (root.brakeTimeMode
                                  ? timerController.pomodoroRunState === "idle"
                                  : timerController.phase === "completed")
                                ? "Start again" : "Start"
                        primary: true
                        Accessible.name: text
                        onClicked: root.toggleTimer()
                    }

                    FullscreenActionButton {
                        text: root.brakeTimeMode ? "Reset phase" : "Reset"
                        Accessible.name: root.brakeTimeMode ? "Reset Brake Time phase" : "Reset countdown"
                        onClicked: root.resetTimer()
                    }

                    FullscreenActionButton {
                        text: "Return"
                        Accessible.name: "Return to Momo timer panel"
                        onClicked: root.closeRequested()
                    }
                }
            }
        }
    }

    Timer {
        interval: 250
        repeat: true
        running: root.open && timerController
        onTriggered: {
            if (root.brakeTimeMode)
                timerController.refreshPomodoro()
            else
                timerController.refresh()
        }
    }

    component FullscreenActionButton: Button {
        id: action
        property bool primary: false
        implicitWidth: action.primary ? 132 : 108
        implicitHeight: 42
        hoverEnabled: true
        background: Rectangle {
            radius: 12
            color: !action.enabled ? "#50776B68"
                  : action.down ? "#D9827772"
                  : action.primary ? action.hovered ? "#E7A39B" : "#D9928B"
                  : action.hovered ? "#45FFF9F5" : "#25FFF9F5"
            border.color: action.visualFocus ? "#FFD6B6AD"
                          : action.primary ? "#A16F68" : "#66D9AA99"
            border.width: action.visualFocus ? 2 : 1
        }
        contentItem: Text {
            text: action.text
            color: action.primary ? "#402B27" : "#FFF9F5"
            font.pixelSize: 14
            font.weight: action.primary ? Font.DemiBold : Font.Medium
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
        }
    }
}
