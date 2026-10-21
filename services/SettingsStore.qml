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
    property string dailyGreetingsEnabled: "true"
    property string focusNudgesEnabled: "false"
    property string dailySummaryEnabled: "false"
    property string lastDailyGreetingDate: ""
    property string lastFocusNudgeDate: ""
    property string memoriesJson: "{\"version\":1,\"records\":[]}"
    property string memoryCallbacksEnabled: "false"
    property string lastMemoryCallbackAtMs: ""
    property string lastMemoryCallbackId: ""
    property int petX: 32
    property int petY: 32
    property string petSize: "large"
    // Zero marks an older settings file without this key; shell.qml then
    // migrates the existing Small/Medium/Large choice in memory.
    property real petScale: 0.0
    property real walkingSpeed: 80
    property int settingsWindowX: -1
    property int settingsWindowY: -1
    property string roamingEnabled: "false"
    // Sound settings remain string-backed so malformed INI values can fall
    // back safely without changing any existing user's unrelated settings.
    property string soundEffectsEnabled: "true"
    property string soundEffectsVolume: "0.45"
    // Unix epoch milliseconds as a decimal string, stored locally in settings.ini.
    property string lastSessionTimestampMs: ""
    // String-backed counters let the app validate malformed older/manual INI values.
    property string affinityPoints: "0"
    property string completedHeadpatCount: "0"
    property string dialogueSequence: "0"
    property string unlockedAffinityMilestones: ""
    property string lastAffinityAwardTimestampMs: ""
    // Timer modes are separate from the welcome-back session timestamp.
    property string countdownDurationMs: "300000"
    property string countdownPhase: "idle"
    property string countdownPausedRemainingMs: "300000"
    property string countdownDeadlineEpochMs: ""
    property string breakText: "Take a Brake!"
    // Offline task data is stored as a validated JSON string in this local INI.
    property string tasksJson: "[]"
    // Output-local task-window position; -1 means no user-chosen position yet.
    property int taskWindowX: -1
    property int taskWindowY: -1
    // Our Moments keeps a separate output-local position from Cozy Tasks.
    property int memoryWindowX: -1
    property int memoryWindowY: -1
    // Stopwatch state is independent from the countdown and session greeting.
    property string timerMode: "countdown"
    property string stopwatchPhase: "idle"
    property string stopwatchElapsedMs: "0"
    property string stopwatchStartedEpochMs: ""
    // Pomodoro phases and settings are stored independently from other modes.
    property string pomodoroFocusMinutes: "25"
    property string pomodoroShortBreakMinutes: "5"
    property string pomodoroLongBreakMinutes: "15"
    // Millisecond durations supersede the legacy whole-minute values when set.
    property string brakeFocusDurationMs: ""
    property string brakeShortBreakDurationMs: ""
    property string brakeLongBreakDurationMs: ""
    property string pomodoroLongBreakInterval: "4"
    property string pomodoroPhase: "focus"
    property string pomodoroRunState: "idle"
    property string pomodoroCompletedFocusSessions: "0"
    property string pomodoroFocusSessionsSinceLongBreak: "0"
    property string pomodoroPausedRemainingMs: "1500000"
    property string pomodoroDeadlineEpochMs: ""

    function validatedBoolean(value, fallbackValue) {
        var normalized = String(value).trim().toLowerCase()
        if (normalized === "true" || normalized === "1")
            return true
        if (normalized === "false" || normalized === "0")
            return false
        return fallbackValue
    }

    function validatedPetSize(value) {
        var normalized = String(value).trim().toLowerCase()
        return normalized === "small" || normalized === "medium" || normalized === "large"
                ? normalized : "large"
    }

    function validatedPetScale(value, fallbackValue) {
        var parsed = Number(value)
        return isFinite(parsed) && parsed >= 0.6 && parsed <= 1.25
                ? Math.round(parsed * 100) / 100
                : (fallbackValue === undefined ? 1.0 : fallbackValue)
    }

    function validatedWalkingSpeed(value) {
        var parsed = Number(value)
        return isFinite(parsed) && parsed >= 30 && parsed <= 140
                ? Math.round(parsed) : 80
    }

    function validatedSoundEffectsVolume(value) {
        var parsed = Number(value)
        return isFinite(parsed) && parsed >= 0 && parsed <= 1
                ? Math.round(parsed * 100) / 100 : 0.45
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

    function saveTaskWindowPosition(x, y) {
        taskWindowX = Math.max(0, Math.floor(x))
        taskWindowY = Math.max(0, Math.floor(y))
    }

    function saveMemoryWindowPosition(x, y) {
        memoryWindowX = Math.max(0, Math.floor(x))
        memoryWindowY = Math.max(0, Math.floor(y))
    }

    function saveSettingsWindowPosition(x, y) {
        settingsWindowX = Math.max(0, Math.floor(x))
        settingsWindowY = Math.max(0, Math.floor(y))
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
