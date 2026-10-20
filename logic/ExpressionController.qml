import QtQuick

// Owns persistent expression choices and temporary, low-priority reactions.
Item {
    id: controller

    // This invisible Item provides a parent for the controller's QML Timers.
    visible: false
    width: 0
    height: 0

    property string expression: "idle"
    // The menu-selected expression is stable; blink and headpat are temporary.
    property string selectedExpression: "idle"
    property string initialExpression: "idle"
    property bool reducedMotion: false
    property bool livingPersonalityEnabled: true
    property bool pointerAwarenessEnabled: true
    property bool welcomeBackGreetingsEnabled: true
    property bool personalityDialogueEnabled: true
    property bool walking: false
    property bool dragging: false
    property int reactionId: 0
    property string returnExpression: "idle"
    property int nextBlinkDelay: 3000 + Math.floor(Math.random() * 3000)
    property int sleepyAfterMs: 15 * 60 * 1000
    property bool automaticSleepy: false
    property bool welcomeBackActive: false
    property bool welcomeBackChecked: false
    property string welcomeBackExpression: ""
    property string welcomeBackReturnExpression: "idle"
    property bool welcomeBubbleActive: false
    property bool shuttingDown: false
    // Temporary developer switch. Kept in memory only; do not add to SettingsStore.
    property bool personalityTestMode: false
    property bool dialogueBubbleVisible: false
    property bool interactionCooldownActive: false
    property bool personalityReactionActive: false
    property string behaviorState: "chill"
    property string personalityReactionKind: ""
    property string personalityReactionExpression: ""
    property bool personalityReactionFromPointer: false
    property int nextPersonalityDelayMs: 90000 + Math.floor(Math.random() * 90001)
    property real lastCuriousReactionTimestampMs: 0
    property real lastPlayfulReactionTimestampMs: 0
    property real lastDialogueTimestampMs: 0
    // Session-local cues used to make the next idle reaction fit recent events.
    property real lastCompletedHeadpatTimestampMs: 0
    property real lastAutomaticSleepyTimestampMs: 0
    readonly property int personalityReactionCooldownMs: 4 * 60 * 1000
    readonly property int personalityDialogueCooldownMs: 45 * 1000
    readonly property int recentHeadpatInfluenceMs: 4 * 60 * 1000
    readonly property int recentSleepyInfluenceMs: 10 * 60 * 1000
    readonly property int personalityQuietPeriodMs: personalityTestMode ? 15000 : 45000
    readonly property int effectiveReactionCooldownMs: personalityTestMode
            ? 15000 : personalityReactionCooldownMs
    readonly property int effectiveDialogueCooldownMs: personalityTestMode
            ? 15000 : personalityDialogueCooldownMs
    readonly property int effectiveReactionDurationMs: personalityTestMode ? 3500 : 1800
    property int affinityPoints: 0
    property int completedHeadpatCount: 0
    property int dialogueSequence: 0
    property string unlockedAffinityMilestones: ""
    property real lastAffinityAwardTimestampMs: 0
    property int initialAffinityPoints: 0
    property int initialCompletedHeadpatCount: 0
    property int initialDialogueSequence: 0
    property string initialUnlockedAffinityMilestones: ""
    property real initialLastAffinityAwardTimestampMs: 0
    readonly property int affinityCooldownMs: 30 * 1000
    property var pendingMilestoneQueue: []
    property int activeMilestone: 0
    property string activeMilestoneExpression: ""
    property string milestoneReturnExpression: "idle"
    property int specialMilestonePhase: 0

    signal welcomeBubbleRequested(string title, string subtitle)
    signal affinityStateChanged(int points, int completedHeadpats,
                                int dialogueSequence, string unlockedMilestones,
                                double lastAwardTimestampMs)
    signal dialogueRequested(string title, string subtitle)
    signal activityNoted()

    readonly property var persistentExpressions: ["idle", "happy", "pout", "sleepy", "curious"]
    readonly property bool blinkingAllowed: !reducedMotion && !walking && !dragging
    readonly property bool canBecomeSleepy: selectedExpression === "idle"
            && expression === "idle" && !walking && !dragging && !automaticSleepy
            && !welcomeBackActive
    readonly property bool personalityReactionEligible: behaviorState === "chill"
            && selectedExpression === "idle" && expression === "idle"
            && !walking && !dragging && !automaticSleepy && !welcomeBackActive
            && !welcomeBubbleActive && !dialogueBubbleVisible && !shuttingDown
            && !interactionCooldownActive && !personalityReactionActive
            && activeMilestone === 0 && pendingMilestoneQueue.length === 0
            && !headpatTimer.running
    readonly property bool idlePersonalityEligible: livingPersonalityEnabled
            && personalityReactionEligible

    onLivingPersonalityEnabledChanged: {
        if (!livingPersonalityEnabled && personalityReactionActive
                && !personalityReactionFromPointer)
            cancelPersonalityReaction()
        else
            scheduleIdlePersonality()
    }

    onPointerAwarenessEnabledChanged: {
        if (!pointerAwarenessEnabled && personalityReactionActive
                && personalityReactionFromPointer)
            cancelPersonalityReaction()
    }

    function setExpression(name) {
        if (!isKnownExpression(name)) {
            console.warn("Momo: ignoring unknown expression", name)
            return
        }

        noteActivity("expression selected: " + name)

        if (name === "headpat") {
            personalityStateFromSelection()
            if (expression !== "headpat")
                returnExpression = selectedExpression
            expression = "headpat"
            reactionId += 1
            headpatTimer.restart()
            return
        }

        if (name === "blink") {
            startBlink()
            return
        }

        // A new user choice cancels any pending temporary-expression reset.
        selectedExpression = name
        returnExpression = name
        expression = name
        behaviorState = name === "sleepy" ? "sleepy" : "chill"
        if (name === "happy")
            reactionId += 1
    }

    function startBlink() {
        if (!blinkingAllowed || expression !== "idle"
                || selectedExpression !== "idle")
            return

        expression = "blink"
        blinkResetTimer.restart()
    }

    function finishBlink() {
        if (expression === "blink" && blinkingAllowed
                && selectedExpression === "idle")
            expression = selectedExpression
        else
            cancelBlink()
    }

    function cancelBlink() {
        blinkResetTimer.stop()
        if (expression === "blink")
            expression = selectedExpression
    }

    function finishHeadpat() {
        if (expression === "headpat") {
            headpatTimer.stop()
            expression = returnExpression
            recordCompletedHeadpat()
            processPendingMilestones()
        }
    }

    function personalityStateFromSelection() {
        behaviorState = selectedExpression === "sleepy" ? "sleepy" : "chill"
    }

    function randomPersonalityDelay() {
        return personalityTestMode
                ? 10000 + Math.floor(Math.random() * 5001)
                : 90000 + Math.floor(Math.random() * 90001)
    }

    function applyPersonalityTimingMode() {
        nextPersonalityDelayMs = randomPersonalityDelay()
        if (idlePersonalityTimer.running && idlePersonalityEligible) {
            idlePersonalityTimer.interval = nextPersonalityDelayMs
            idlePersonalityTimer.restart()
        }
        if (interactionCooldownActive)
            interactionCooldownTimer.restart()
        if (personalityReactionActive) {
            personalityReactionTimer.interval = effectiveReactionDurationMs
            personalityReactionTimer.restart()
        }
    }

    function scheduleIdlePersonality() {
        if (!idlePersonalityEligible) {
            idlePersonalityTimer.stop()
            return
        }
        if (!idlePersonalityTimer.running) {
            idlePersonalityTimer.interval = nextPersonalityDelayMs
            idlePersonalityTimer.start()
        }
    }

    function triggerIdlePersonality() {
        if (!idlePersonalityEligible)
            return

        var nowMs = Date.now()
        if (nowMs - lastDialogueTimestampMs < effectiveDialogueCooldownMs) {
            nextPersonalityDelayMs = Math.max(10000,
                    effectiveDialogueCooldownMs - (nowMs - lastDialogueTimestampMs))
            scheduleIdlePersonality()
            return
        }

        var choices = []
        if (nowMs - lastCuriousReactionTimestampMs >= effectiveReactionCooldownMs)
            choices.push("curious")
        if (nowMs - lastPlayfulReactionTimestampMs >= effectiveReactionCooldownMs)
            choices.push("playful")
        if (choices.length === 0) {
            nextPersonalityDelayMs = personalityTestMode ? randomPersonalityDelay() : 60000
            scheduleIdlePersonality()
            return
        }

        var kind = selectIdlePersonalityKind(nowMs, choices)
        startPersonalityReaction(kind, nowMs)
    }

    function selectIdlePersonalityKind(nowMs, availableChoices) {
        var headpatAge = nowMs - lastCompletedHeadpatTimestampMs
        var sleepyAge = nowMs - lastAutomaticSleepyTimestampMs
        var recentHeadpat = lastCompletedHeadpatTimestampMs > 0
                && headpatAge >= 0 && headpatAge <= recentHeadpatInfluenceMs
        var recentSleepy = lastAutomaticSleepyTimestampMs > 0
                && sleepyAge >= 0 && sleepyAge <= recentSleepyInfluenceMs

        // A recent deliberate pat feels playful; a recent wake after inactivity
        // leans curious. If both cues apply, the more recent one wins.
        if (recentHeadpat && availableChoices.indexOf("playful") >= 0
                && (!recentSleepy || headpatAge <= sleepyAge))
            return "playful"
        if (recentSleepy && availableChoices.indexOf("curious") >= 0)
            return "curious"
        if (recentHeadpat && availableChoices.indexOf("playful") >= 0)
            return "playful"

        if (availableChoices.length === 1)
            return availableChoices[0]

        // Otherwise prefer the reaction that has been absent longest. Random
        // choice is only needed on a fresh session when both have equal history.
        if (lastCuriousReactionTimestampMs !== lastPlayfulReactionTimestampMs)
            return lastCuriousReactionTimestampMs < lastPlayfulReactionTimestampMs
                    ? "curious" : "playful"
        return availableChoices[Math.floor(Math.random() * availableChoices.length)]
    }

    function startPersonalityReaction(kind, nowMs, includeDialogue, pointerTriggered) {
        if (pointerTriggered ? !personalityReactionEligible : !idlePersonalityEligible)
            return

        personalityReactionActive = true
        personalityReactionFromPointer = pointerTriggered === true
        personalityReactionKind = kind
        personalityReactionExpression = kind === "curious" ? "curious" : "happy"
        behaviorState = kind
        expression = personalityReactionExpression
        if (personalityReactionExpression === "happy")
            reactionId += 1

        if (kind === "curious")
            lastCuriousReactionTimestampMs = nowMs
        else
            lastPlayfulReactionTimestampMs = nowMs

        if (includeDialogue !== false && !dialogueBubbleVisible
                && nowMs - lastDialogueTimestampMs >= effectiveDialogueCooldownMs) {
            showDialogueLine(selectDialogueLine(kind))
        }
        personalityReactionTimer.interval = effectiveReactionDurationMs
        personalityReactionTimer.restart()
    }

    function handlePointerEntry() {
        // Wait until startup has checked the session gap, so an initial hover
        // cannot replace or suppress a welcome-back reaction.
        if (!pointerAwarenessEnabled || !welcomeBackChecked
                || !personalityReactionEligible)
            return

        var nowMs = Date.now()
        if (nowMs - lastCuriousReactionTimestampMs < effectiveReactionCooldownMs)
            return

        // Entries are event-based, but a chance gate keeps brief re-entries
        // from feeling like a hover-triggered expression switch.
        if (Math.random() >= 0.35)
            return

        startPersonalityReaction("curious", nowMs, false, true)
    }

    function finishPersonalityReaction() {
        if (!personalityReactionActive)
            return

        if (expression === personalityReactionExpression)
            expression = selectedExpression
        behaviorState = selectedExpression === "sleepy" ? "sleepy" : "chill"
        nextPersonalityDelayMs = randomPersonalityDelay()
        personalityReactionKind = ""
        personalityReactionExpression = ""
        personalityReactionFromPointer = false
        // Clear this last so the eligibility handler sees the new delay and
        // stable expression when it schedules the next idle check.
        personalityReactionActive = false
        scheduleIdlePersonality()
    }

    function cancelPersonalityReaction() {
        idlePersonalityTimer.stop()
        personalityReactionTimer.stop()
        if (!personalityReactionActive)
            return

        if (expression === personalityReactionExpression)
            expression = selectedExpression
        behaviorState = automaticSleepy || selectedExpression === "sleepy" ? "sleepy" : "chill"
        personalityReactionKind = ""
        personalityReactionExpression = ""
        personalityReactionFromPointer = false
        personalityReactionActive = false
    }

    function recordCompletedHeadpat() {
        if (shuttingDown)
            return

        var nowMs = Date.now()
        lastCompletedHeadpatTimestampMs = nowMs
        if (lastAffinityAwardTimestampMs > 0
                && (nowMs < lastAffinityAwardTimestampMs
                    || nowMs - lastAffinityAwardTimestampMs < affinityCooldownMs))
            return

        var previousPoints = affinityPoints
        affinityPoints += 1
        completedHeadpatCount += 1
        lastAffinityAwardTimestampMs = nowMs

        var unlocked = unlockedAffinityMilestones.length
                ? unlockedAffinityMilestones.split(",").map(Number) : []
        var newlyReached = []
        var thresholds = [10, 25, 50, 100]
        for (var i = 0; i < thresholds.length; ++i) {
            var milestone = thresholds[i]
            if (previousPoints < milestone && affinityPoints >= milestone
                    && unlocked.indexOf(milestone) < 0) {
                unlocked.push(milestone)
                newlyReached.push(milestone)
            }
        }
        unlocked.sort(function (a, b) { return a - b })
        unlockedAffinityMilestones = unlocked.join(",")
        affinityStateChanged(affinityPoints, completedHeadpatCount, dialogueSequence,
                             unlockedAffinityMilestones, lastAffinityAwardTimestampMs)

        if (newlyReached.length > 0) {
            for (var j = 0; j < newlyReached.length; ++j)
                enqueueMilestone(newlyReached[j])
        } else if (pendingMilestoneQueue.length === 0 && activeMilestone === 0) {
            showHeadpatDialogue()
        }

        processPendingMilestones()
    }

    function mayShowInteractionDialogue() {
        return !shuttingDown && !walking && !dragging
                && !welcomeBackActive && !welcomeBubbleActive
                && expression === selectedExpression
    }

    function showHeadpatDialogue() {
        if (!mayShowInteractionDialogue())
            return

        showDialogueLine(selectDialogueLine("friendly"))
    }

    // Every dialogue style is filtered through the saved milestone unlocks.
    // The style only changes which already-unlocked pool is preferred.
    function selectDialogueLine(style) {
        var baseLines = [
            ["Hehe, that was cozy~ ♡", "You found my soft spot!"],
            ["A very good headpat!", "My ears approve~"],
            ["That made me smile! ♡", "Thanks for the gentle pat~"]
        ]
        var playfulLines = []
        var affectionateLines = []
        var specialLines = []
        if (isMilestoneUnlocked(25)) {
            playfulLines = [
                ["Bet you can't out-cuddle me~", "Just kidding, you're pretty good."],
                ["Race you to the comfiest spot!", "Winner gets the sunny cushion~"]
            ]
        }
        if (isMilestoneUnlocked(50)) {
            affectionateLines = [
                ["I'm glad you're here, friend. ♡", "This is a lovely little routine."],
                ["You're one of my favorite pals.", "Let's enjoy a quiet moment~"]
            ]
        }
        if (isMilestoneUnlocked(100)) {
            specialLines = [
                ["Best-buddy bonus line! ♡", "Cozy days are better together."],
                ["Our friendship has a gold star!", "Thanks for being so kind~"]
            ]
        }

        var preferredLines = style === "playful" ? playfulLines
                : style === "affectionate" ? affectionateLines
                  : style === "special" ? specialLines : []
        var eligibleLines = baseLines.concat(playfulLines, affectionateLines, specialLines)
        var lines = preferredLines.length > 0 ? preferredLines : eligibleLines
        return lines[dialogueSequence % lines.length]
    }

    function showDialogueLine(line) {
        if (!personalityDialogueEnabled || !line || line.length < 2 || shuttingDown)
            return

        dialogueSequence += 1
        lastDialogueTimestampMs = Date.now()
        affinityStateChanged(affinityPoints, completedHeadpatCount, dialogueSequence,
                             unlockedAffinityMilestones, lastAffinityAwardTimestampMs)
        dialogueRequested(line[0], line[1])
    }

    function isMilestoneUnlocked(milestone) {
        return unlockedAffinityMilestones.split(",").indexOf(String(milestone)) >= 0
    }

    function enqueueMilestone(milestone) {
        if (pendingMilestoneQueue.indexOf(milestone) < 0 && activeMilestone !== milestone)
            pendingMilestoneQueue.push(milestone)
        pendingMilestoneQueue.sort(function (a, b) { return a - b })
    }

    function canPresentMilestone() {
        return !shuttingDown && !walking && !dragging && !automaticSleepy
                && !welcomeBackActive && !welcomeBubbleActive
                && activeMilestone === 0 && expression === selectedExpression
    }

    function processPendingMilestones() {
        if (pendingMilestoneQueue.length === 0 || !canPresentMilestone())
            return

        var milestone = pendingMilestoneQueue.shift()
        var celebration = {
            10: { expression: "happy", title: "First Bond! ♡",
                  subtitle: "Our first 10 cozy moments!" },
            25: { expression: "pout", title: "Playful buddies!",
                  subtitle: "I think you can keep up~" },
            50: { expression: "headpat", title: "Close companions ♡",
                  subtitle: "I'm glad we're pals." },
            100: { expression: "curious", title: "Best Buddies!",
                   subtitle: "A special cozy surprise is unlocked ♡" }
        }

        activeMilestone = milestone
        milestoneReturnExpression = selectedExpression
        activeMilestoneExpression = celebration[milestone].expression
        specialMilestonePhase = 0
        expression = activeMilestoneExpression
        if (activeMilestoneExpression === "happy" || activeMilestoneExpression === "headpat")
            reactionId += 1
        lastDialogueTimestampMs = Date.now()
        dialogueRequested(celebration[milestone].title, celebration[milestone].subtitle)

        if (milestone === 100 && !reducedMotion) {
            milestoneReactionTimer.interval = 500
            milestoneReactionTimer.restart()
        } else {
            milestoneReactionTimer.interval = milestone === 100 ? 1800 : 1600
            milestoneReactionTimer.restart()
        }
    }

    function finishMilestoneReaction() {
        if (activeMilestone === 100 && specialMilestonePhase === 0 && !reducedMotion) {
            specialMilestonePhase = 1
            activeMilestoneExpression = "happy"
            expression = activeMilestoneExpression
            reactionId += 1
            milestoneReactionTimer.interval = 1400
            milestoneReactionTimer.restart()
            return
        }

        if (expression === activeMilestoneExpression && !walking && !dragging)
            expression = milestoneReturnExpression
        activeMilestone = 0
        activeMilestoneExpression = ""
        specialMilestonePhase = 0
        processPendingMilestones()
    }

    function cancelMilestoneReaction() {
        if (activeMilestone === 0)
            return

        milestoneReactionTimer.stop()
        if (expression === activeMilestoneExpression)
            expression = selectedExpression
        // It has already been presented once; user activity ends it without
        // replaying the milestone celebration later in this session.
        activeMilestone = 0
        activeMilestoneExpression = ""
        specialMilestonePhase = 0
        Qt.callLater(controller.processPendingMilestones)
    }

    function cancelTemporaryReactions(reason) {
        headpatTimer.stop()
        blinkResetTimer.stop()
        cancelWelcomeBack(reason)
        cancelMilestoneReaction()
        cancelPersonalityReaction()
        if (expression === "headpat" || expression === "blink")
            expression = selectedExpression
    }

    // Stop every controller timer before the shell shows its final message.
    // The selected expression stays unchanged, so shutdown cannot persist a
    // temporary goodbye pose over the user's last menu selection.
    function prepareForGoodbye() {
        headpatTimer.stop()
        welcomeBackTimer.stop()
        welcomeBubbleTimer.stop()
        inactivityTimer.stop()
        automaticBlinkTimer.stop()
        blinkResetTimer.stop()
        milestoneReactionTimer.stop()
        idlePersonalityTimer.stop()
        personalityReactionTimer.stop()
        interactionCooldownTimer.stop()
        pendingMilestoneQueue = []
        activeMilestone = 0
        activeMilestoneExpression = ""
        welcomeBackActive = false
        welcomeBackExpression = ""
        welcomeBubbleActive = false
        automaticSleepy = false
        expression = "headpat"
    }

    function noteActivity(reason) {
        activityNoted()
        interactionCooldownActive = true
        interactionCooldownTimer.restart()
        cancelPersonalityReaction()
        cancelMilestoneReaction()
        if (automaticSleepy) {
            automaticSleepy = false
            if (expression === "sleepy" && selectedExpression === "idle")
                expression = "idle"
        }
        behaviorState = selectedExpression === "sleepy" ? "sleepy" : "chill"

        cancelTemporaryReactions(reason || "Momo activity")
        if (canBecomeSleepy)
            inactivityTimer.restart()
        Qt.callLater(controller.processPendingMilestones)
    }

    function enterAutomaticSleepy() {
        if (!canBecomeSleepy)
            return

        automaticSleepy = true
        lastAutomaticSleepyTimestampMs = Date.now()
        behaviorState = "sleepy"
        expression = "sleepy"
    }

    // JavaScript Date uses the system's local timezone unless UTC accessors
    // such as getUTCHours() are requested.
    function localTimeWelcomeText() {
        var localHour = new Date().getHours()
        if (localHour >= 5 && localHour < 12) {
            return { title: "Good morning! ♡",
                     subtitle: "Welcome back, I missed you~" }
        }
        if (localHour >= 12 && localHour < 17) {
            return { title: "Hey there! ♡",
                     subtitle: "Taking a little break together?" }
        }
        if (localHour >= 17 && localHour < 22) {
            return { title: "Good evening! ♡",
                     subtitle: "Let's relax a bit~" }
        }
        return { title: "Still up? ♡",
                 subtitle: "Let's keep things cozy." }
    }

    function showWelcomeBack(elapsedMs) {
        welcomeBackChecked = true
        if (!welcomeBackGreetingsEnabled) {
            console.info("Momo: welcome-back greetings are disabled")
            return false
        }
        var fiveMinutesMs = 5 * 60 * 1000
        var oneHourMs = 60 * 60 * 1000
        if (!isFinite(elapsedMs) || elapsedMs < fiveMinutesMs) {
            console.info("Momo: no welcome-back greeting; elapsed time is below five minutes or invalid")
            return false
        }

        if (shuttingDown || walking || dragging || expression !== selectedExpression
                || automaticSleepy || welcomeBackActive || welcomeBubbleActive
                || dialogueBubbleVisible || activeMilestone !== 0
                || pendingMilestoneQueue.length > 0) {
            console.info("Momo: welcome-back greeting skipped; controller is not in a stable state",
                         "walking:", walking, "dragging:", dragging,
                         "expression:", expression, "selected:", selectedExpression,
                         "automaticSleepy:", automaticSleepy,
                         "shuttingDown:", shuttingDown,
                         "dialogueVisible:", dialogueBubbleVisible,
                         "activeMilestone:", activeMilestone)
            return false
        }

        cancelTemporaryReactions("new welcome-back greeting")
        // Keep the return target private to this reaction. returnExpression is
        // also used by ordinary headpats, so sharing it can restore stale state.
        welcomeBackReturnExpression = selectedExpression
        welcomeBackExpression = elapsedMs >= oneHourMs ? "headpat" : "happy"
        welcomeBackActive = true
        expression = welcomeBackExpression
        reactionId += 1
        welcomeBackTimer.interval = 1500
        welcomeBackTimer.restart()
        welcomeBubbleTimer.restart()
        console.info("Momo: welcome-back greeting selected:", welcomeBackExpression,
                     "after", elapsedMs, "ms; will return to", welcomeBackReturnExpression)
        var greeting = localTimeWelcomeText()
        welcomeBubbleRequested(greeting.title, greeting.subtitle)
        return true
    }

    function finishWelcomeBack() {
        if (!welcomeBackActive)
            return

        var completedExpression = welcomeBackExpression
        welcomeBackActive = false
        welcomeBackExpression = ""
        if (expression === completedExpression && !walking && !dragging)
            expression = welcomeBackReturnExpression
        console.info("Momo: welcome-back greeting finished; current expression:", expression)
        processPendingMilestones()
    }

    function cancelWelcomeBack(reason) {
        welcomeBackTimer.stop()
        welcomeBubbleTimer.stop()
        var wasActive = welcomeBackActive || welcomeBubbleActive
        if (!wasActive)
            return

        var cancelledExpression = welcomeBackExpression
        welcomeBackActive = false
        welcomeBackExpression = ""
        welcomeBubbleActive = false
        if (expression === cancelledExpression)
            expression = selectedExpression
        console.info("Momo: welcome-back greeting cancelled:", reason || "unspecified state change",
                     "(", cancelledExpression, "->", expression, ")")
        Qt.callLater(controller.processPendingMilestones)
    }

    function isKnownExpression(name) {
        return name === "idle" || name === "blink" || name === "happy"
                || name === "pout" || name === "sleepy" || name === "curious"
                || name === "headpat"
    }

    function expressionToRestore(name) {
        // Blink and headpat are brief reactions. Restart in idle if the app
        // closed during one of them rather than leaving a transient pose stuck.
        return persistentExpressions.indexOf(name) >= 0 ? name : "idle"
    }

    Component.onCompleted: {
        selectedExpression = expressionToRestore(initialExpression)
        returnExpression = selectedExpression
        expression = selectedExpression
        affinityPoints = initialAffinityPoints
        completedHeadpatCount = initialCompletedHeadpatCount
        dialogueSequence = initialDialogueSequence
        lastAffinityAwardTimestampMs = initialLastAffinityAwardTimestampMs

        var loadedMilestones = initialUnlockedAffinityMilestones.length
                ? initialUnlockedAffinityMilestones.split(",").map(Number) : []
        // Mark already-earned thresholds quietly during migration; never replay
        // a celebration or add points merely because saved data was loaded.
        var thresholds = [10, 25, 50, 100]
        for (var i = 0; i < thresholds.length; ++i) {
            if (affinityPoints >= thresholds[i] && loadedMilestones.indexOf(thresholds[i]) < 0)
                loadedMilestones.push(thresholds[i])
        }
        loadedMilestones = loadedMilestones.filter(function (milestone) {
            return thresholds.indexOf(milestone) >= 0 && affinityPoints >= milestone
        })
        loadedMilestones.sort(function (a, b) { return a - b })
        unlockedAffinityMilestones = loadedMilestones.join(",")
        if (unlockedAffinityMilestones !== initialUnlockedAffinityMilestones)
            affinityStateChanged(affinityPoints, completedHeadpatCount, dialogueSequence,
                                 unlockedAffinityMilestones, lastAffinityAwardTimestampMs)
        behaviorState = selectedExpression === "sleepy" ? "sleepy" : "chill"
        Qt.callLater(controller.scheduleIdlePersonality)
    }

    Component.onDestruction: {
        welcomeBackTimer.stop()
        welcomeBubbleTimer.stop()
        milestoneReactionTimer.stop()
        idlePersonalityTimer.stop()
        personalityReactionTimer.stop()
        interactionCooldownTimer.stop()
        pendingMilestoneQueue = []
        activeMilestone = 0
    }

    onIdlePersonalityEligibleChanged: scheduleIdlePersonality()
    onPersonalityTestModeChanged: Qt.callLater(controller.applyPersonalityTimingMode)

    onReducedMotionChanged: {
        if (reducedMotion)
            cancelBlink()
    }
    onWalkingChanged: {
        noteActivity("walking state changed")
        if (!walking)
            Qt.callLater(controller.processPendingMilestones)
    }
    onDraggingChanged: {
        noteActivity("dragging state changed")
        if (!dragging)
            Qt.callLater(controller.processPendingMilestones)
    }

    Timer {
        id: headpatTimer
        interval: 1500
        repeat: false
        onTriggered: controller.finishHeadpat()
    }

    Timer {
        id: welcomeBackTimer
        interval: 1500
        repeat: false
        onTriggered: controller.finishWelcomeBack()
    }

    Timer {
        id: welcomeBubbleTimer
        interval: 3600
        repeat: false
        onTriggered: {
            controller.welcomeBubbleActive = false
            controller.processPendingMilestones()
        }
    }

    Timer {
        id: inactivityTimer
        interval: controller.sleepyAfterMs
        repeat: false
        running: controller.canBecomeSleepy
        onTriggered: controller.enterAutomaticSleepy()
    }

    Timer {
        id: automaticBlinkTimer
        interval: controller.nextBlinkDelay
        repeat: false
        running: controller.blinkingAllowed && controller.expression === "idle"
        onTriggered: {
            controller.nextBlinkDelay = 3000 + Math.floor(Math.random() * 3000)
            controller.startBlink()
        }
    }

    Timer {
        id: blinkResetTimer
        interval: 130
        repeat: false
        onTriggered: controller.finishBlink()
    }

    Timer {
        id: milestoneReactionTimer
        interval: 1600
        repeat: false
        onTriggered: controller.finishMilestoneReaction()
    }

    Timer {
        id: idlePersonalityTimer
        interval: controller.nextPersonalityDelayMs
        repeat: false
        onTriggered: controller.triggerIdlePersonality()
    }

    Timer {
        id: personalityReactionTimer
        interval: controller.effectiveReactionDurationMs
        repeat: false
        onTriggered: controller.finishPersonalityReaction()
    }

    Timer {
        id: interactionCooldownTimer
        interval: controller.personalityQuietPeriodMs
        repeat: false
        onTriggered: controller.interactionCooldownActive = false
    }
}
