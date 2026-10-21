import Quickshell
import QtQuick

// Owns independent countdown, stopwatch, and Brake Time state under the shell.
Item {
    id: controller

    visible: false
    width: 0
    height: 0

    property var store
    property int durationMs: 5 * 60 * 1000
    property int pausedRemainingMs: 5 * 60 * 1000
    property string phase: "idle" // idle, running, paused, completed
    property real deadlineEpochMs: 0
    property int activeBaseRemainingMs: 0
    property int refreshRevision: 0
    property string mode: "countdown" // countdown, stopwatch, pomodoro
    property string stopwatchPhase: "idle" // idle, running, paused
    property real stopwatchBaseElapsedMs: 0
    property real stopwatchStartedEpochMs: 0
    property int stopwatchRevision: 0
    property string pomodoroPhase: "focus" // focus, shortBreak, longBreak
    property string pomodoroRunState: "idle" // idle, running, paused
    property int brakeFocusDurationMs: 25 * 60 * 1000
    property int brakeShortBreakDurationMs: 5 * 60 * 1000
    property int brakeLongBreakDurationMs: 15 * 60 * 1000
    property int pomodoroLongBreakInterval: 4
    property int pomodoroCompletedFocusSessions: 0
    property int pomodoroFocusSessionsSinceLongBreak: 0
    property int pomodoroPausedRemainingMs: 25 * 60 * 1000
    property int pomodoroActiveBaseRemainingMs: 0
    property real pomodoroDeadlineEpochMs: 0
    property int pomodoroRevision: 0
    readonly property int maximumDurationMs: 24 * 60 * 60 * 1000
    readonly property bool running: phase === "running"
    readonly property bool canEditDuration: phase !== "running"
    readonly property int remainingMs: {
        var revision = refreshRevision
        if (phase === "running")
            return Math.max(0, activeBaseRemainingMs - elapsedClock.elapsedMs())
        if (phase === "paused")
            return pausedRemainingMs
        if (phase === "completed")
            return 0
        return durationMs
    }
    readonly property real stopwatchElapsedMs: {
        var revision = stopwatchRevision
        return stopwatchPhase === "running"
                ? stopwatchBaseElapsedMs + stopwatchClock.elapsedMs()
                : stopwatchBaseElapsedMs
    }
    readonly property int pomodoroPhaseDurationMs: pomodoroDurationForPhaseMs(pomodoroPhase)
    readonly property int pomodoroRemainingMs: {
        var revision = pomodoroRevision
        if (pomodoroRunState === "running")
            return Math.max(0, pomodoroActiveBaseRemainingMs - pomodoroElapsedClock.elapsedMs())
        if (pomodoroRunState === "paused")
            return pomodoroPausedRemainingMs
        return pomodoroPhaseDurationMs
    }
    readonly property real pomodoroProgress: pomodoroPhaseDurationMs > 0
            ? Math.max(0, Math.min(1, 1 - pomodoroRemainingMs / pomodoroPhaseDurationMs)) : 0
    readonly property string timeText: mode === "stopwatch" ? formatStopwatch(stopwatchElapsedMs)
            : mode === "pomodoro" ? formatTime(pomodoroRemainingMs) : formatTime(remainingMs)
    readonly property string durationText: formatTime(durationMs)
    readonly property bool breakMessageVisible: mode === "countdown" && phase === "completed"
            || mode === "pomodoro" && pomodoroPhase !== "focus"
    readonly property string statusText: mode === "stopwatch"
            ? stopwatchPhase === "running" ? "Stopwatch running"
              : stopwatchPhase === "paused" ? "Stopwatch paused" : "Stopwatch ready"
            : mode === "pomodoro" ? ("Brake Time · " + pomodoroPhaseLabel(pomodoroPhase)
              + (pomodoroRunState === "running" ? " · In progress"
                 : pomodoroRunState === "paused" ? " · Paused" : " · Ready"))
            : phase === "running" ? "Counting down"
              : phase === "paused" ? "Paused"
              : phase === "completed" ? "Time is up"
              : "Ready when you are"

    signal completed()
    signal focusSessionCompleted()

    function parseStoredInteger(value, fallbackValue, maximum) {
        var text = String(value)
        if (!/^[0-9]+$/.test(text))
            return fallbackValue
        var parsed = Number(text)
        if (!isFinite(parsed) || parsed < 0 || parsed > maximum)
            return fallbackValue
        return Math.floor(parsed)
    }

    function formatTime(milliseconds) {
        var totalSeconds = Math.max(0, Math.ceil(milliseconds / 1000))
        var hours = Math.floor(totalSeconds / 3600)
        var minutes = Math.floor((totalSeconds % 3600) / 60)
        var seconds = totalSeconds % 60
        var twoDigits = function (value) {
            return value < 10 ? "0" + value : String(value)
        }
        return hours > 0
                ? twoDigits(hours) + ":" + twoDigits(minutes) + ":" + twoDigits(seconds)
                : twoDigits(minutes) + ":" + twoDigits(seconds)
    }

    function formatStopwatch(milliseconds) {
        var totalTenths = Math.max(0, Math.floor(milliseconds / 100))
        var tenths = totalTenths % 10
        var totalSeconds = Math.floor(totalTenths / 10)
        var hours = Math.floor(totalSeconds / 3600)
        var minutes = Math.floor((totalSeconds % 3600) / 60)
        var seconds = totalSeconds % 60
        var twoDigits = function (value) {
            return value < 10 ? "0" + value : String(value)
        }
        var secondText = twoDigits(seconds) + "." + tenths
        return hours > 0
                ? String(hours) + ":" + twoDigits(minutes) + ":" + secondText
                : twoDigits(minutes) + ":" + secondText
    }

    function pomodoroDurationForPhase(phaseName) {
        return Math.ceil(pomodoroDurationForPhaseMs(phaseName) / 60000)
    }

    function pomodoroDurationForPhaseMs(phaseName) {
        if (phaseName === "shortBreak")
            return brakeShortBreakDurationMs
        if (phaseName === "longBreak")
            return brakeLongBreakDurationMs
        return brakeFocusDurationMs
    }

    function restoreBrakeDuration(newStoredValue, legacyMinutes, fallbackMs) {
        var storedMs = parseStoredInteger(newStoredValue, 0, maximumDurationMs)
        if (storedMs >= 1000)
            return storedMs
        var fallbackMinutes = Math.ceil(fallbackMs / 60000)
        var minutes = parseStoredInteger(legacyMinutes, fallbackMinutes, 24 * 60)
        if (minutes < 1)
            minutes = fallbackMinutes
        return Math.max(1000, Math.min(maximumDurationMs, minutes * 60000))
    }

    function pomodoroPhaseLabel(phaseName) {
        if (phaseName === "shortBreak")
            return "Short break"
        if (phaseName === "longBreak")
            return "Long break"
        return "Focus"
    }

    function selectMode(nextMode) {
        if (nextMode !== "countdown" && nextMode !== "stopwatch" && nextMode !== "pomodoro")
            return
        mode = nextMode
        if (store)
            store.timerMode = mode
        refreshRevision += 1
        stopwatchRevision += 1
        pomodoroRevision += 1
    }

    function persistState() {
        if (!store)
            return
        store.countdownDurationMs = String(durationMs)
        store.countdownPhase = phase
        store.countdownPausedRemainingMs = String(pausedRemainingMs)
        store.countdownDeadlineEpochMs = phase === "running"
                ? String(Math.floor(deadlineEpochMs)) : ""
        store.timerMode = mode
        store.stopwatchPhase = stopwatchPhase
        store.stopwatchElapsedMs = String(Math.floor(stopwatchBaseElapsedMs))
        store.stopwatchStartedEpochMs = stopwatchPhase === "running"
                ? String(Math.floor(stopwatchStartedEpochMs)) : ""
        store.brakeFocusDurationMs = String(brakeFocusDurationMs)
        store.brakeShortBreakDurationMs = String(brakeShortBreakDurationMs)
        store.brakeLongBreakDurationMs = String(brakeLongBreakDurationMs)
        // Keep the legacy minute keys current for older app versions.
        store.pomodoroFocusMinutes = String(Math.ceil(brakeFocusDurationMs / 60000))
        store.pomodoroShortBreakMinutes = String(Math.ceil(brakeShortBreakDurationMs / 60000))
        store.pomodoroLongBreakMinutes = String(Math.ceil(brakeLongBreakDurationMs / 60000))
        store.pomodoroLongBreakInterval = String(pomodoroLongBreakInterval)
        store.pomodoroPhase = pomodoroPhase
        store.pomodoroRunState = pomodoroRunState
        store.pomodoroCompletedFocusSessions = String(pomodoroCompletedFocusSessions)
        store.pomodoroFocusSessionsSinceLongBreak = String(pomodoroFocusSessionsSinceLongBreak)
        store.pomodoroPausedRemainingMs = String(pomodoroPausedRemainingMs)
        store.pomodoroDeadlineEpochMs = pomodoroRunState === "running"
                ? String(Math.floor(pomodoroDeadlineEpochMs)) : ""
    }

    function restoreState() {
        if (!store)
            return

        durationMs = parseStoredInteger(store.countdownDurationMs,
                                        5 * 60 * 1000, maximumDurationMs)
        var storedMode = String(store.timerMode)
        mode = storedMode === "stopwatch" || storedMode === "pomodoro"
                ? storedMode : "countdown"
        var maxStopwatchMs = 100 * 365.25 * 24 * 60 * 60 * 1000
        stopwatchBaseElapsedMs = parseStoredInteger(
                    store.stopwatchElapsedMs, 0, maxStopwatchMs)
        var storedStopwatchPhase = String(store.stopwatchPhase)
        var storedStopwatchStart = parseStoredInteger(
                    store.stopwatchStartedEpochMs, 0, 9007199254740991)
        if (storedStopwatchPhase === "running" && storedStopwatchStart > 0) {
            // Wall time recovers a run across process restarts. While running,
            // elapsed time switches back to Quickshell's monotonic clock.
            stopwatchBaseElapsedMs += Math.max(0, Date.now() - storedStopwatchStart)
            stopwatchPhase = "running"
            stopwatchStartedEpochMs = Date.now()
            stopwatchClock.restart()
        } else if (storedStopwatchPhase === "paused") {
            stopwatchPhase = "paused"
        } else {
            stopwatchPhase = "idle"
            stopwatchBaseElapsedMs = 0
        }

        brakeFocusDurationMs = restoreBrakeDuration(
                    store.brakeFocusDurationMs, store.pomodoroFocusMinutes, 25 * 60000)
        brakeShortBreakDurationMs = restoreBrakeDuration(
                    store.brakeShortBreakDurationMs, store.pomodoroShortBreakMinutes, 5 * 60000)
        brakeLongBreakDurationMs = restoreBrakeDuration(
                    store.brakeLongBreakDurationMs, store.pomodoroLongBreakMinutes, 15 * 60000)
        pomodoroLongBreakInterval = Math.max(1, parseStoredInteger(
                    store.pomodoroLongBreakInterval, 4, 12))
        var storedPomodoroPhase = String(store.pomodoroPhase)
        pomodoroPhase = storedPomodoroPhase === "shortBreak" || storedPomodoroPhase === "longBreak"
                ? storedPomodoroPhase : "focus"
        pomodoroCompletedFocusSessions = parseStoredInteger(
                    store.pomodoroCompletedFocusSessions, 0, 1000000000)
        pomodoroFocusSessionsSinceLongBreak = Math.min(
                    pomodoroLongBreakInterval, parseStoredInteger(
                        store.pomodoroFocusSessionsSinceLongBreak, 0, 1000000000))
        var storedPomodoroRunState = String(store.pomodoroRunState)
        var storedPomodoroRemaining = parseStoredInteger(
                    store.pomodoroPausedRemainingMs, pomodoroPhaseDurationMs,
                    pomodoroPhaseDurationMs)
        if (storedPomodoroRunState === "running") {
            var storedPomodoroDeadline = parseStoredInteger(
                        store.pomodoroDeadlineEpochMs, 0, 9007199254740991)
            var wallRemaining = storedPomodoroDeadline - Date.now()
            if (storedPomodoroDeadline > 0 && wallRemaining <= 0) {
                // Reconcile exactly one overdue phase; never carry excess time
                // into another phase or count multiple focus sessions.
                pomodoroRunState = "running"
                pomodoroPausedRemainingMs = 0
                completePomodoroPhase(false)
            } else if (storedPomodoroDeadline > 0) {
                // Clamp a backwards wall-clock adjustment to the saved phase
                // duration before returning to monotonic elapsed timing.
                var recoveredRemaining = Math.max(1, Math.min(storedPomodoroRemaining,
                                                               wallRemaining))
                beginPomodoroRunning(recoveredRemaining, false)
            } else {
                pomodoroRunState = "idle"
                pomodoroPausedRemainingMs = pomodoroPhaseDurationMs
            }
        } else if (storedPomodoroRunState === "paused") {
            pomodoroRunState = "paused"
            pomodoroPausedRemainingMs = Math.max(1, storedPomodoroRemaining)
        } else {
            pomodoroRunState = "idle"
            pomodoroPausedRemainingMs = pomodoroPhaseDurationMs
        }
        var storedPhase = String(store.countdownPhase)
        var storedRemaining = parseStoredInteger(
                    store.countdownPausedRemainingMs, durationMs, durationMs)

        if (storedPhase === "running") {
            var storedDeadline = parseStoredInteger(
                        store.countdownDeadlineEpochMs, 0, 9007199254740991)
            var wallRemaining = storedDeadline - Date.now()
            if (storedDeadline <= 0) {
                phase = "idle"
                pausedRemainingMs = durationMs
            } else if (wallRemaining <= 0) {
                phase = "completed"
                pausedRemainingMs = 0
            } else {
                // A backwards clock adjustment must not restore more than the
                // original duration. The live run then uses monotonic time.
                var restoredRemaining = Math.min(durationMs, wallRemaining)
                beginRunning(restoredRemaining, false)
            }
        } else if (storedPhase === "paused") {
            if (storedRemaining <= 0) {
                phase = "completed"
                pausedRemainingMs = 0
            } else {
                phase = "paused"
                pausedRemainingMs = storedRemaining
            }
        } else if (storedPhase === "completed") {
            phase = "completed"
            pausedRemainingMs = 0
        } else {
            phase = "idle"
            pausedRemainingMs = durationMs
        }

        refreshRevision += 1
        persistState()
        if (phase === "running")
            scheduleExpiry()
    }

    function beginRunning(remaining, save) {
        var safeRemaining = Math.max(0, Math.min(maximumDurationMs, Math.floor(remaining)))
        if (safeRemaining === 0) {
            phase = "running"
            markCompleted()
            return
        }

        phase = "running"
        activeBaseRemainingMs = safeRemaining
        pausedRemainingMs = safeRemaining
        deadlineEpochMs = Date.now() + safeRemaining
        elapsedClock.restart()
        refreshRevision += 1
        if (save)
            persistState()
        scheduleExpiry()
    }

    function start() {
        if (phase === "running")
            return
        if (phase === "paused") {
            beginRunning(pausedRemainingMs, true)
            return
        }
        beginRunning(durationMs, true)
    }

    function startStopwatch() {
        if (stopwatchPhase === "running")
            return
        stopwatchPhase = "running"
        stopwatchStartedEpochMs = Date.now()
        stopwatchClock.restart()
        stopwatchRevision += 1
        persistState()
    }

    function pauseStopwatch() {
        if (stopwatchPhase !== "running")
            return
        stopwatchBaseElapsedMs = stopwatchBaseElapsedMs + stopwatchClock.elapsedMs()
        stopwatchPhase = "paused"
        stopwatchStartedEpochMs = 0
        stopwatchRevision += 1
        persistState()
    }

    function resetStopwatch() {
        stopwatchPhase = "idle"
        stopwatchBaseElapsedMs = 0
        stopwatchStartedEpochMs = 0
        stopwatchRevision += 1
        persistState()
    }

    function setPomodoroDurationForPhaseMs(key, durationMs) {
        if (pomodoroRunState === "running")
            return false
        var requested = Number(durationMs)
        if (!isFinite(requested))
            return false
        var next = Math.max(1000, Math.min(maximumDurationMs, Math.floor(requested)))
        if (key === "shortBreak")
            brakeShortBreakDurationMs = next
        else if (key === "longBreak")
            brakeLongBreakDurationMs = next
        else if (key === "focus")
            brakeFocusDurationMs = next
        else
            return false

        if (key === pomodoroPhase && pomodoroRunState === "paused")
            pomodoroPausedRemainingMs = next
        pomodoroRevision += 1
        persistState()
        return true
    }

    function adjustPomodoroDuration(key, deltaMinutes) {
        var delta = Number(deltaMinutes)
        if (!isFinite(delta))
            return
        setPomodoroDurationForPhaseMs(key,
                                      pomodoroDurationForPhaseMs(key)
                                      + Math.floor(delta) * 60000)
    }

    function adjustPomodoroLongBreakInterval(delta) {
        var change = Number(delta)
        if (!isFinite(change))
            return
        pomodoroLongBreakInterval = Math.max(1, Math.min(12,
                                       pomodoroLongBreakInterval + Math.floor(change)))
        pomodoroRevision += 1
        persistState()
    }

    function beginPomodoroRunning(remaining, save) {
        var safeRemaining = Math.max(1, Math.floor(remaining))
        pomodoroRunState = "running"
        pomodoroActiveBaseRemainingMs = safeRemaining
        pomodoroPausedRemainingMs = safeRemaining
        pomodoroDeadlineEpochMs = Date.now() + safeRemaining
        pomodoroElapsedClock.restart()
        pomodoroRevision += 1
        if (save)
            persistState()
        schedulePomodoroExpiry()
    }

    function startPomodoro() {
        if (pomodoroRunState === "running")
            return
        beginPomodoroRunning(pomodoroRunState === "paused"
                             ? pomodoroPausedRemainingMs : pomodoroPhaseDurationMs, true)
    }

    function pausePomodoro() {
        if (pomodoroRunState !== "running")
            return
        refreshPomodoro()
        if (pomodoroRunState !== "running")
            return
        pomodoroPausedRemainingMs = Math.max(1, Math.ceil(pomodoroRemainingMs))
        pomodoroRunState = "paused"
        pomodoroActiveBaseRemainingMs = 0
        pomodoroDeadlineEpochMs = 0
        pomodoroExpiryTimer.stop()
        pomodoroRevision += 1
        persistState()
    }

    // Reset only the selected Pomodoro phase. It does not award focus credit.
    function resetPomodoroPhase() {
        if (pomodoroRunState === "running")
            refreshPomodoro()
        pomodoroExpiryTimer.stop()
        pomodoroRunState = "idle"
        pomodoroPausedRemainingMs = pomodoroPhaseDurationMs
        pomodoroActiveBaseRemainingMs = 0
        pomodoroDeadlineEpochMs = 0
        pomodoroRevision += 1
        persistState()
    }

    function completePomodoroPhase(save) {
        if (pomodoroRunState !== "running")
            return
        pomodoroExpiryTimer.stop()
        var completedFocus = pomodoroPhase === "focus"
        if (completedFocus) {
            pomodoroCompletedFocusSessions += 1
            pomodoroFocusSessionsSinceLongBreak += 1
            if (pomodoroFocusSessionsSinceLongBreak >= pomodoroLongBreakInterval) {
                pomodoroPhase = "longBreak"
                pomodoroFocusSessionsSinceLongBreak = 0
            } else {
                pomodoroPhase = "shortBreak"
            }
        } else {
            pomodoroPhase = "focus"
        }
        pomodoroRunState = "idle"
        pomodoroActiveBaseRemainingMs = 0
        pomodoroDeadlineEpochMs = 0
        pomodoroPausedRemainingMs = pomodoroPhaseDurationMs
        pomodoroRevision += 1
        if (save)
            persistState()
        // Restoration reconciles an overdue phase with save=false; only a live
        // runtime transition should create a dialogue event.
        if (save && completedFocus)
            focusSessionCompleted()
    }

    function refreshPomodoro() {
        if (pomodoroRunState !== "running")
            return
        pomodoroRevision += 1
        if (pomodoroRemainingMs <= 0) {
            completePomodoroPhase(true)
            return
        }
        schedulePomodoroExpiry()
    }

    function schedulePomodoroExpiry() {
        pomodoroExpiryTimer.stop()
        if (pomodoroRunState !== "running")
            return
        var waitMs = Math.ceil(pomodoroRemainingMs)
        if (waitMs <= 0) {
            completePomodoroPhase(true)
            return
        }
        pomodoroExpiryTimer.interval = Math.max(1, waitMs)
        pomodoroExpiryTimer.start()
    }

    function pause() {
        if (phase !== "running")
            return
        refresh()
        if (phase !== "running")
            return
        pausedRemainingMs = Math.max(0, Math.ceil(remainingMs))
        phase = pausedRemainingMs === 0 ? "completed" : "paused"
        expiryTimer.stop()
        refreshRevision += 1
        if (phase === "completed")
            completed()
        persistState()
    }

    function reset() {
        expiryTimer.stop()
        phase = "idle"
        pausedRemainingMs = durationMs
        activeBaseRemainingMs = 0
        deadlineEpochMs = 0
        refreshRevision += 1
        persistState()
    }

    function setDuration(value) {
        if (!canEditDuration)
            return
        var nextDuration = Math.max(0, Math.min(maximumDurationMs,
                                                Math.floor(Number(value))))
        if (!isFinite(nextDuration))
            return
        durationMs = nextDuration
        if (phase === "paused") {
            pausedRemainingMs = durationMs
        } else if (phase === "completed") {
            phase = "idle"
            pausedRemainingMs = durationMs
        } else {
            pausedRemainingMs = durationMs
        }
        refreshRevision += 1
        persistState()
    }

    function adjustDuration(deltaMs) {
        setDuration(durationMs + deltaMs)
    }

    function usePreset(minutes) {
        setDuration(minutes * 60 * 1000)
    }

    function refresh() {
        if (phase !== "running")
            return
        refreshRevision += 1
        if (remainingMs <= 0) {
            markCompleted()
            return
        }
        scheduleExpiry()
    }

    function refreshStopwatch() {
        if (stopwatchPhase === "running")
            stopwatchRevision += 1
    }

    function scheduleExpiry() {
        expiryTimer.stop()
        if (phase !== "running")
            return
        var waitMs = Math.ceil(remainingMs)
        if (waitMs <= 0) {
            markCompleted()
            return
        }
        expiryTimer.interval = Math.max(1, waitMs)
        expiryTimer.start()
    }

    function markCompleted() {
        if (phase !== "running")
            return
        expiryTimer.stop()
        phase = "completed"
        pausedRemainingMs = 0
        activeBaseRemainingMs = 0
        refreshRevision += 1
        persistState()
        completed()
    }

    Component.onCompleted: restoreState()

    ElapsedTimer {
        id: elapsedClock
    }

    ElapsedTimer {
        id: stopwatchClock
    }

    ElapsedTimer {
        id: pomodoroElapsedClock
    }

    Timer {
        id: expiryTimer
        repeat: false
        onTriggered: controller.refresh()
    }

    Timer {
        id: pomodoroExpiryTimer
        repeat: false
        onTriggered: controller.refreshPomodoro()
    }
}
