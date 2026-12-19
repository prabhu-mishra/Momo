import QtQuick
import qs.config
import qs.components

// Bar: the running timer, or how many tasks are left today.
// Click: today's list, the timer and quick add. Right-click: Cozy Tasks.
Island {
    id: root
    property var plugin
    readonly property var d: plugin?.daemon ?? null
    readonly property var timer: d?.timer ?? null
    readonly property int remaining: d?.today.length ?? 0
    readonly property bool overdue: (d?.today ?? []).some(t => t.overdue)

    visible: !!d && d.ok
    interactive: true
    padding: 8
    spacing: 6
    onClicked: m => {
        if (m.button === Qt.RightButton) d.open("tasks")
        else if (m.button === Qt.MiddleButton) d.toggleTimer()
        else pop.open = !pop.open
    }

    MaterialIcon {
        text: !root.timer ? "local_florist"
            : root.timer.kind === "focus" ? "nutrition"
            : root.timer.kind === "countdown" || root.timer.kind === "stopwatch" ? "timer" : "coffee"
        size: 17
        fill: 1
        color: root.overdue && !root.timer ? Theme.errorColor : Theme.primary
    }
    StyledText {
        visible: !Theme.barVertical && (!!root.timer || root.remaining > 0)
        text: root.timer ? root.timer.time + (root.timer.paused ? " ⏸" : "") : root.remaining
        font.pixelSize: 12
        font.features: { "tnum": 1 }
    }

    BarPopup {
        id: pop
        anchorItem: root
        cardWidth: 360
        cardHeight: Math.min(560, body.implicitHeight + 28)
        onOpenChanged: if (open) { entry.text = ""; entry.forceActiveFocus() }

        Rectangle {
            anchors.fill: parent
            radius: Theme.radiusXL
            color: Theme.surfaceContainer
            border.width: 1
            border.color: Theme.withAlpha(Theme.outlineVariant, 0.7)

            Flickable {
                anchors { fill: parent; margins: 14 }
                contentHeight: body.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds

                Column {
                    id: body
                    width: parent.width
                    spacing: 12

                    // header
                    Item {
                        width: parent.width; height: 40
                        Column {
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 2
                            StyledText { text: "Momo"; font.pixelSize: 17; font.weight: Font.DemiBold }
                            StyledText {
                                text: (root.d?.doneToday ?? 0) + " done · " + (root.d?.focusLabel(root.d?.focusMin ?? 0) ?? "0m") + " focus"
                                      + ((root.d?.streak ?? 0) > 0 ? " · 🔥 " + root.d.streak : "")
                                font.pixelSize: 12
                                color: Theme.colOnSurfaceVariant
                            }
                        }
                        Row {
                            anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                            spacing: 2
                            IconButton { size: 34; icon: "checklist"; onClicked: { pop.open = false; root.d.open("tasks") } }
                            IconButton { size: 34; icon: "timer"; onClicked: { pop.open = false; root.d.open("timer") } }
                            IconButton { size: 34; icon: "settings"; onClicked: { pop.open = false; root.d.open("settings") } }
                        }
                    }

                    // timer
                    Rectangle {
                        width: parent.width
                        height: 56
                        radius: Theme.radiusLarge
                        color: Theme.surfaceContainerHigh
                        Row {
                            anchors { left: parent.left; leftMargin: 14; verticalCenter: parent.verticalCenter }
                            spacing: 10
                            MaterialIcon {
                                anchors.verticalCenter: parent.verticalCenter
                                text: root.timer ? (root.timer.kind === "focus" ? "nutrition" : root.timer.kind === "shortBreak" || root.timer.kind === "longBreak" ? "coffee" : "timer") : "timer"
                                size: 22; fill: 1; color: Theme.primary
                            }
                            Column {
                                anchors.verticalCenter: parent.verticalCenter
                                StyledText {
                                    text: root.timer ? root.timer.time : "No timer running"
                                    font.pixelSize: root.timer ? 20 : 14
                                    font.weight: Font.DemiBold
                                    font.features: { "tnum": 1 }
                                }
                                StyledText {
                                    visible: !!root.timer
                                    text: !root.timer ? "" : ({ focus: "Focus", shortBreak: "Short break", longBreak: "Long break",
                                                                countdown: "Countdown", stopwatch: "Stopwatch" })[root.timer.kind] + (root.timer.paused ? " · paused" : "")
                                    font.pixelSize: 11
                                    color: Theme.colOnSurfaceVariant
                                }
                            }
                        }
                        Chip {
                            anchors { right: parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter }
                            icon: root.timer && !root.timer.paused ? "pause" : "play_arrow"
                            text: !root.timer ? "Start" : root.timer.paused ? "Resume" : "Pause"
                            filled: true
                            onClicked: root.d.toggleTimer()
                        }
                    }

                    // quick add
                    TextBox {
                        id: entry
                        width: parent.width
                        placeholderText: "Add a task… e.g. Gym kal 7pm !"
                        onAccepted: { root.d.add(text); text = "" }
                        Keys.onEscapePressed: pop.open = false
                    }

                    // today
                    StyledText {
                        text: root.remaining ? "Today" : "Nothing left for today ♡"
                        font.pixelSize: 13; font.weight: Font.DemiBold
                        color: root.remaining ? Theme.colOnSurface : Theme.colOnSurfaceVariant
                    }
                    Column {
                        width: parent.width
                        spacing: 2
                        visible: root.remaining > 0
                        Repeater {
                            model: root.d?.today ?? []
                            delegate: Rectangle {
                                id: row
                                required property var modelData
                                width: parent.width
                                height: 40
                                radius: 12
                                color: rowMouse.containsMouse ? Theme.withAlpha(Theme.colOnSurface, 0.06) : "transparent"
                                MouseArea {
                                    id: rowMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: root.d.done(row.modelData.id)
                                }
                                MaterialIcon {
                                    id: tick
                                    anchors { left: parent.left; leftMargin: 8; verticalCenter: parent.verticalCenter }
                                    text: rowMouse.containsMouse ? "check_circle" : "radio_button_unchecked"
                                    size: 20
                                    color: row.modelData.priority === "high" ? Theme.tertiary : Theme.colOnSurfaceVariant
                                }
                                StyledText {
                                    anchors { left: tick.right; leftMargin: 10; right: when.left; rightMargin: 8; verticalCenter: parent.verticalCenter }
                                    text: row.modelData.title
                                    elide: Text.ElideRight
                                    font.pixelSize: 13
                                }
                                StyledText {
                                    id: when
                                    anchors { right: parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter }
                                    text: row.modelData.overdue ? "overdue" : row.modelData.time
                                    font.pixelSize: 12
                                    color: row.modelData.overdue ? Theme.errorColor : Theme.colOnSurfaceVariant
                                }
                            }
                        }
                    }

                    // next
                    StyledText {
                        visible: (root.d?.upcoming.length ?? 0) > 0
                        text: "Next"
                        font.pixelSize: 13; font.weight: Font.DemiBold
                    }
                    Repeater {
                        model: root.d?.upcoming ?? []
                        delegate: Item {
                            required property var modelData
                            width: body.width
                            height: 24
                            StyledText {
                                anchors { left: parent.left; leftMargin: 8; right: nextWhen.left; rightMargin: 8; verticalCenter: parent.verticalCenter }
                                text: modelData.title
                                elide: Text.ElideRight
                                font.pixelSize: 13
                                color: Theme.colOnSurfaceVariant
                            }
                            StyledText {
                                id: nextWhen
                                anchors { right: parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter }
                                text: modelData.when
                                font.pixelSize: 12
                                color: Theme.colOnSurfaceVariant
                            }
                        }
                    }
                }
            }
        }
    }
}
