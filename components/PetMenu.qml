import Quickshell
import QtQuick
import QtQuick.Controls

// A Quickshell popup window gives shell.qml explicit parent-window coordinates.
PopupWindow {
    id: menu

    property bool reducedMotion: false
    property bool walkPreviewActive: false
    property bool timerPanelVisible: false
    property bool roamingEnabled: false
    property bool dailySummaryEnabled: false
    // These values are bindings to ExpressionController, the live source of truth.
    property int affinityPoints: 0
    property int completedHeadpatCount: 0
    property string unlockedAffinityMilestones: ""
    property int placementX: 0
    property int placementY: 0

    readonly property int previousMilestone: affinityPoints < 10 ? 0
            : affinityPoints < 25 ? 10
            : affinityPoints < 50 ? 25
            : affinityPoints < 100 ? 50 : 100
    readonly property int nextMilestone: affinityPoints < 10 ? 10
            : affinityPoints < 25 ? 25
            : affinityPoints < 50 ? 50
            : 100
    readonly property real milestoneProgress: nextMilestone === previousMilestone
            ? 1
            : Math.max(0, Math.min(1, (affinityPoints - previousMilestone)
                                    / (nextMilestone - previousMilestone)))
    readonly property int unlockedMilestoneCount: {
        var milestones = unlockedAffinityMilestones.length
                ? unlockedAffinityMilestones.split(",") : []
        var count = 0
        var thresholds = [10, 25, 50, 100]
        for (var i = 0; i < thresholds.length; ++i) {
            if (milestones.indexOf(String(thresholds[i])) >= 0)
                count += 1
        }
        return count
    }

    implicitWidth: 220
    implicitHeight: contentColumn.implicitHeight + 16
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

    signal expressionRequested(string expressionName)
    signal walkPreviewToggleRequested()
    signal settingsRequested()
    signal tasksRequested()
    signal dailySummaryRequested()
    signal timerPanelToggleRequested()
    signal roamingToggleRequested()
    signal reducedMotionToggleRequested()
    signal quitRequested()

    Rectangle {
        anchors.fill: parent
        color: "#fff7f0"
        radius: 10
        border.color: "#d9aa99"
        border.width: 1
    }

    Column {
        id: contentColumn
        anchors.fill: parent
        anchors.margins: 8
        spacing: 3

        Item {
            width: contentColumn.width
            height: 82

            Rectangle {
                anchors.fill: parent
                color: "#fffaf6"
                radius: 8
                border.color: "#ead0c4"
                border.width: 1
            }

            Column {
                anchors.fill: parent
                anchors.margins: 8
                spacing: 3

                Item {
                    width: parent.width
                    height: 17

                    Text {
                        id: affectionHeart
                        text: "♡"
                        color: "#cf827c"
                        font.pixelSize: 16
                        font.bold: true
                    }

                    Text {
                        anchors.left: affectionHeart.right
                        anchors.leftMargin: 5
                        anchors.verticalCenter: parent.verticalCenter
                        text: "Affection"
                        color: "#583b36"
                        font.pixelSize: 12
                        font.bold: true
                    }

                    Text {
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        text: menu.affinityPoints + " pts"
                        color: "#805e55"
                        font.pixelSize: 12
                        font.bold: true
                    }
                }

                Text {
                    width: parent.width
                    text: menu.completedHeadpatCount + " completed headpats · "
                          + menu.unlockedMilestoneCount + "/4 unlocked"
                    color: "#806b63"
                    font.pixelSize: 10
                    elide: Text.ElideRight
                }

                Text {
                    width: parent.width
                    text: menu.affinityPoints >= 100
                          ? "All milestones unlocked! ♡"
                          : "Next milestone: " + menu.nextMilestone + " points"
                    color: "#684b43"
                    font.pixelSize: 10
                    font.bold: true
                    elide: Text.ElideRight
                }

                Rectangle {
                    width: parent.width
                    height: 5
                    radius: 3
                    color: "#f0e1d9"

                    Rectangle {
                        width: parent.width * menu.milestoneProgress
                        height: parent.height
                        radius: 3
                        color: "#d9928b"
                    }
                }
            }
        }

        MenuItem {
            text: "Idle"
            onClicked: { menu.visible = false; menu.expressionRequested("idle") }
        }
        MenuItem {
            text: "Happy"
            onClicked: { menu.visible = false; menu.expressionRequested("happy") }
        }
        MenuItem {
            text: "Pout"
            onClicked: { menu.visible = false; menu.expressionRequested("pout") }
        }
        MenuItem {
            text: "Sleepy"
            onClicked: { menu.visible = false; menu.expressionRequested("sleepy") }
        }
        MenuItem {
            text: "Curious"
            onClicked: { menu.visible = false; menu.expressionRequested("curious") }
        }
        MenuItem {
            text: "Headpat"
            onClicked: { menu.visible = false; menu.expressionRequested("headpat") }
        }
        Rectangle {
            width: contentColumn.width
            height: 1
            color: "#e3c3b7"
        }
        MenuItem {
            text: "Settings"
            onClicked: {
                menu.visible = false
                menu.settingsRequested()
            }
        }
        MenuItem {
            text: menu.timerPanelVisible ? "Hide Timer" : "Timer"
            onClicked: {
                menu.visible = false
                menu.timerPanelToggleRequested()
            }
        }
        MenuItem {
            text: "Cozy Tasks"
            onClicked: {
                menu.visible = false
                menu.tasksRequested()
            }
        }
        MenuItem {
            visible: menu.dailySummaryEnabled
            text: "Today's Rhythm"
            onClicked: {
                menu.visible = false
                menu.dailySummaryRequested()
            }
        }
        MenuItem {
            text: menu.reducedMotion
                  ? "Walk Preview (Reduced Motion on)"
                  : menu.walkPreviewActive ? "Stop Walk Preview" : "Start Walk Preview"
            enabled: !menu.reducedMotion
            onClicked: { menu.visible = false; menu.walkPreviewToggleRequested() }
        }
        Rectangle {
            width: contentColumn.width
            height: 1
            color: "#e3c3b7"
        }
        MenuItem {
            text: menu.reducedMotion ? "Reduced Motion: On" : "Reduced Motion: Off"
            onClicked: { menu.visible = false; menu.reducedMotionToggleRequested() }
        }
        MenuItem {
            text: menu.roamingEnabled ? "Roaming: On" : "Roaming: Off"
            onClicked: { menu.visible = false; menu.roamingToggleRequested() }
        }
        MenuItem {
            text: "Quit Momo"
            onClicked: { menu.visible = false; menu.quitRequested() }
        }
    }

    component MenuItem: Button {
        id: menuItem
        implicitWidth: 204
        implicitHeight: 30
        padding: 0
        hoverEnabled: true
        background: Rectangle {
            radius: 6
            color: menuItem.enabled && menuItem.hovered ? "#f4d9ca" : "transparent"
        }
        contentItem: Text {
            text: menuItem.text
            leftPadding: 10
            rightPadding: 8
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
            color: menuItem.enabled ? "#583b36" : "#a8948c"
            font.pixelSize: 13
        }
    }
}
