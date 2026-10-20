import Quickshell
import QtCore as QtCore

// QtCore.Settings writes changes to the existing local INI file.
QtCore.Settings {
    id: store

    // Installed launchers point directly to XDG config; development checkouts
    // keep using their adjacent settings.ini without migration.
    property string externalSettingsFile: String(Quickshell.env("MOMO_SETTINGS_FILE") || "").trim()
    location: externalSettingsFile ? Qt.resolvedUrl(externalSettingsFile)
                                   : Qt.resolvedUrl("../settings.ini")
    category: "Momo"

    property string expression: "idle"
    property bool reducedMotion: false
    // String-backed booleans let us reject malformed INI values safely.
    property string livingPersonalityEnabled: "true"
    property string pointerAwarenessEnabled: "true"
    property string welcomeBackGreetingsEnabled: "true"
    property string personalityDialogueEnabled: "true"
    property string musicAwarenessEnabled: "true"
    property int petX: 32
    property int petY: 32
    // Unix epoch milliseconds as a decimal string, stored locally in settings.ini.
    property string lastSessionTimestampMs: ""
    // String-backed counters let the app validate malformed older/manual INI values.
    property string affinityPoints: "0"
    property string completedHeadpatCount: "0"
    property string dialogueSequence: "0"
    property string unlockedAffinityMilestones: ""
    property string lastAffinityAwardTimestampMs: ""

    function validatedBoolean(value, fallbackValue) {
        var normalized = String(value).trim().toLowerCase()
        if (normalized === "true" || normalized === "1")
            return true
        if (normalized === "false" || normalized === "0")
            return false
        return fallbackValue
    }

    function validatedCount(value, maximum) {
        if (!/^[0-9]+$/.test(String(value)))
            return 0
        var parsed = Number(value)
        return isFinite(parsed) && parsed <= maximum ? Math.floor(parsed) : 0
    }

    function validatedMilestones(value) {
        var allowed = [10, 25, 50, 100]
        var result = []
        var entries = String(value).split(",")
        for (var i = 0; i < entries.length; ++i) {
            var milestone = Number(entries[i])
            if (allowed.indexOf(milestone) >= 0 && result.indexOf(milestone) < 0)
                result.push(milestone)
        }
        result.sort(function (a, b) { return a - b })
        return result.join(",")
    }

    function validatedPastTimestamp(value, nowMs) {
        if (!/^[0-9]+$/.test(String(value)))
            return 0
        var parsed = Number(value)
        return isFinite(parsed) && parsed > 0 && parsed <= nowMs ? parsed : 0
    }

    function saveAffinityState(points, headpatCount, sequence, milestones, lastAwardMs) {
        affinityPoints = String(Math.max(0, Math.floor(points)))
        completedHeadpatCount = String(Math.max(0, Math.floor(headpatCount)))
        dialogueSequence = String(Math.max(0, Math.floor(sequence)))
        unlockedAffinityMilestones = milestones
        lastAffinityAwardTimestampMs = lastAwardMs > 0 ? String(Math.floor(lastAwardMs)) : ""
    }

    // Save only after a drag completes; writing the INI file for every pointer
    // motion would make layer-shell dragging feel slow.
    function savePosition(x, y) {
        petX = x
        petY = y
    }

    function elapsedSincePreviousSession(nowMs) {
        if (!/^[0-9]+$/.test(lastSessionTimestampMs))
            return -1

        var previousMs = Number(lastSessionTimestampMs)
        if (!isFinite(previousMs) || previousMs <= 0 || previousMs > nowMs)
            return -1

        var elapsedMs = nowMs - previousMs
        var tenYearsMs = 10 * 365.25 * 24 * 60 * 60 * 1000
        return elapsedMs <= tenYearsMs ? elapsedMs : -1
    }

    function recordSessionTimestamp(nowMs) {
        lastSessionTimestampMs = String(Math.floor(nowMs))
    }
}
