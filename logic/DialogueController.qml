import QtQuick
import "dialogueData.js" as DialogueData

// Selects contextual lines and schedules occasional ambient dialogue. The
// shell owns popup placement and priority arbitration so every message uses
// the existing anchored speech bubble.
Item {
    id: controller

    visible: false
    width: 0
    height: 0

    property bool interactionEnabled: true
    property bool welcomeEnabled: true
    property bool memoryCallbacksEnabled: false
    property bool ambientEligible: false
    property var previousIndexByCategory: ({})
    property var lastShownByCategory: ({})

    signal lineRequested(string category, string line, int priority)

    function chooseLine(category) {
        var choices = DialogueData.linesFor(category)
        if (!choices || choices.length === 0)
            return ""

        var previous = previousIndexByCategory[category]
        var selected = Math.floor(Math.random() * choices.length)
        if (choices.length > 1 && selected === previous)
            selected = (selected + 1 + Math.floor(Math.random() * (choices.length - 1)))
                    % choices.length
        var updated = Object.assign({}, previousIndexByCategory)
        updated[category] = selected
        previousIndexByCategory = updated
        return choices[selected]
    }

    function request(category, detail) {
        var independentCategory = category === "focusNudge" || category === "dailySummary"
                || category === "memoryCallback"
        if (category !== "welcomeBack" && !independentCategory && !interactionEnabled)
            return false
        if (category === "welcomeBack" && !welcomeEnabled)
            return false
        if (category === "memoryCallback"
                && (!memoryCallbacksEnabled || !ambientEligible))
            return false

        var cooldown = category === "taskPraise" ? 90000
                : category === "shake" ? 10000
                : category === "upwardRelease" ? 12000
                  : category === "dragHold" ? 18000
                    : category === "timerComplete" ? 10000
                      : category === "dailySummary" ? 5000
                        : category === "memoryCallback" ? 1800000 : 0
        var now = Date.now()
        var previousTime = lastShownByCategory[category] || 0
        if (cooldown > 0 && now - previousTime < cooldown)
            return false

        var line = chooseLine(category)
        if (line && detail)
            line += "\n" + String(detail)
        if (!line)
            return false
        var updated = Object.assign({}, lastShownByCategory)
        updated[category] = now
        lastShownByCategory = updated

        var priority = category === "shake" ? 1
                : category === "upwardRelease" ? 2
                  : category === "dragHold" ? 3
                    : category === "taskPraise" || category === "timerComplete"
                      || category === "dailySummary" ? 4
                      : category === "welcomeBack" ? 5 : 6
        lineRequested(category, line, priority)
        return true
    }

    function scheduleAmbient() {
        if (!interactionEnabled || !ambientEligible) {
            ambientTimer.stop()
            return
        }
        if (!ambientTimer.running) {
            ambientTimer.interval = 120000 + Math.floor(Math.random() * 180001)
            ambientTimer.start()
        }
    }

    onAmbientEligibleChanged: scheduleAmbient()
    onInteractionEnabledChanged: scheduleAmbient()

    Timer {
        id: ambientTimer
        repeat: false
        onTriggered: {
            if (controller.ambientEligible && controller.interactionEnabled)
                controller.request("ambient")
            controller.scheduleAmbient()
        }
    }

    Component.onCompleted: scheduleAmbient()
    Component.onDestruction: ambientTimer.stop()
}
