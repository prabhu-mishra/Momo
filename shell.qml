import Quickshell
import Quickshell.Io
import QtQuick
import QtQuick.Window

import "components"
import "logic"
import "services"

ShellRoot {
    id: root

    IpcHandler {
        target: "momoLifecycle"

        function requestUninstallShutdown(): void {
            root.beginGoodbye()
        }
    }

    property int petX: settingsStore.petX
    property int petY: settingsStore.petY
    property int dragStartPetX: 0
    property int dragStartPetY: 0
    property string petSize: settingsStore.validatedPetSize(settingsStore.petSize)
    property real petScale: settingsStore.validatedPetScale(
                                settingsStore.petScale,
                                petSize === "small" ? 0.6 : petSize === "medium" ? 0.8 : 1.0)
    property rect petInputRect: Qt.rect(0, 0, 0, 0)
    property rect bubbleDismissInputRect: Qt.rect(0, 0, 0, 0)
    property real walkingSpeed: settingsStore.validatedWalkingSpeed(settingsStore.walkingSpeed)
    property bool roamingEnabled: settingsStore.validatedBoolean(
                                      settingsStore.roamingEnabled, false)
    readonly property bool soundEffectsEnabled: settingsStore.validatedBoolean(
                settingsStore.soundEffectsEnabled, true)
    readonly property real soundEffectsVolume: settingsStore.validatedSoundEffectsVolume(
                settingsStore.soundEffectsVolume)
    property real menuAnchorY: 28
    property bool shuttingDown: false
    property bool timerPanelVisible: false
    property bool pendingTaskPraise: false
    property bool fullscreenCountdownOpen: false
    property string fullscreenTimerMode: "countdown"
    property var fallbackPetScreen: null
    property bool goodbyeBubbleVisible: false
    property bool interactionBubbleVisible: false
    property bool interactionBubbleDismissible: false
    property int interactionBubblePriority: 99
    property string interactionBubbleCategory: ""
    property bool musicBubbleVisible: false
    property string musicBubbleContentKey: ""
    property string welcomeBackDialogueLine: ""
    readonly property int bubbleGap: 12
    readonly property var petScreen: root.resolvePetScreen()
    readonly property var roamingBounds: root.availableRoamingBounds()
    readonly property rect taskWindowBounds: root.availableTaskWindowBounds()
    readonly property bool personalityPageActive: settingsPanel.visible
            && settingsPanel.activeSection === "Personality"

    onPetSizeChanged: settingsStore.petSize = settingsStore.validatedPetSize(petSize)
    onPetScreenChanged: Qt.callLater(root.clampPetPosition)
    onRoamingEnabledChanged:
        settingsStore.roamingEnabled = roamingEnabled ? "true" : "false"

    readonly property bool roamingInteractionBlocked: shuttingDown
            || momo.walking || momo.dragging || momo.pointerHovered
            || petMenu.visible || root.personalityPageActive
            || taskWindow.visible || memoryWindow.visible
            || timerPanel.visible || fullscreenCountdown.open
            || welcomeBubble.active || interactionBubbleVisible || musicBubbleVisible
            || goodbyeBubbleVisible
            || expressionController.automaticSleepy
            || expressionController.selectedExpression === "sleepy"
            || (expressionController.expression !== expressionController.selectedExpression
                && expressionController.expression !== "blink")
            || expressionController.welcomeBackActive || expressionController.welcomeBubbleActive
            || expressionController.dialogueBubbleVisible
            || expressionController.personalityReactionActive
            || expressionController.activeMilestone !== 0
            || expressionController.pendingMilestoneQueue.length > 0

    readonly property bool ambientDialogueEligible: !shuttingDown
            && !momo.dragging && !momo.walkAnimationActive && !momo.pointerHovered
            && !petMenu.visible && !root.personalityPageActive
            && !taskWindow.visible && !memoryWindow.visible
            && !timerPanel.visible && !fullscreenCountdown.open
            && !welcomeBubble.active && !interactionBubbleVisible
            && !musicBubbleVisible && !goodbyeBubbleVisible
            && !expressionController.automaticSleepy
            && expressionController.selectedExpression === "idle"
            && (expressionController.expression === "idle"
                || expressionController.expression === "blink")
            && !expressionController.welcomeBackActive
            && !expressionController.personalityReactionActive
            && expressionController.activeMilestone === 0
            && expressionController.pendingMilestoneQueue.length === 0
    readonly property string localDateKey: {
        var revision = taskController.clockRevision
        var date = new Date()
        var month = date.getMonth() + 1
        var day = date.getDate()
        return date.getFullYear() + "-" + (month < 10 ? "0" : "") + month
                + "-" + (day < 10 ? "0" : "") + day
    }
    readonly property bool focusNudgeEligible: settingsStore.validatedBoolean(
                settingsStore.focusNudgesEnabled, false)
            && (taskController.tasksForView("today").length
                + taskController.tasksForView("upcoming").length) > 0
            && settingsStore.lastFocusNudgeDate !== root.localDateKey
            && root.ambientDialogueEligible

    onAmbientDialogueEligibleChanged: scheduleFocusNudge()
    onFocusNudgeEligibleChanged: scheduleFocusNudge()

    function resolvePetScreen() {
        var screens = Quickshell.screens
        for (var i = 0; i < screens.length; ++i) {
            if (screens[i].name === "eDP-2")
                return screens[i]
        }
        if (root.fallbackPetScreen) {
            for (var fallbackIndex = 0; fallbackIndex < screens.length; ++fallbackIndex) {
                if (screens[fallbackIndex] === root.fallbackPetScreen)
                    return root.fallbackPetScreen
            }
        }
        return screens.length > 0 ? screens[0] : null
    }

    function availableRoamingBounds() {
        var screenInfo = petWindow.screen
        if (!screenInfo)
            return Qt.rect(0, 0, 0, 0)

        var screenLeft = screenInfo.x
        var screenTop = screenInfo.y
        var screenRight = screenLeft + screenInfo.width
        var screenBottom = screenTop + screenInfo.height
        var qmlWindow = momo.Window.window
        var qScreen = qmlWindow ? qmlWindow.screen : null
        var availableGeometry = qScreen ? qScreen.availableGeometry : null
        if (availableGeometry
                && availableGeometry.width > 0 && availableGeometry.height > 0) {
            var left = Math.max(screenLeft, availableGeometry.x)
            var top = Math.max(screenTop, availableGeometry.y)
            var right = Math.min(screenRight, availableGeometry.x + availableGeometry.width)
            var bottom = Math.min(screenBottom, availableGeometry.y + availableGeometry.height)
            if (right > left && bottom > top) {
                // Pet-item coordinates are output-local; intersect the live
                // QScreen work area in that same coordinate system.
                return Qt.rect(left - screenLeft, top - screenTop,
                               right - left, bottom - top)
            }
        }
        return Qt.rect(0, 0, screenInfo.width, screenInfo.height)
    }

    function availableTaskWindowBounds() {
        var screenInfo = petWindow.screen
        if (!screenInfo)
            return Qt.rect(0, 0, 1280, 900)
        var qmlWindow = momo.Window.window
        var qScreen = qmlWindow ? qmlWindow.screen : null
        var geometry = qScreen ? qScreen.geometry : null
        var available = qScreen ? qScreen.availableGeometry : null
        if (geometry && available && available.width > 0 && available.height > 0) {
            return Qt.rect(available.x - geometry.x, available.y - geometry.y,
                           available.width, available.height)
        }
        return Qt.rect(0, 0, screenInfo.width, screenInfo.height)
    }

    function setPetScale(nextScale) {
        nextScale = Math.max(0.6, Math.min(1.25, Number(nextScale)))
        if (!isFinite(nextScale) || Math.abs(nextScale - petScale) < 0.001)
            return

        petSize = Math.abs(nextScale - 0.6) < Math.abs(nextScale - 0.8)
                ? "small" : Math.abs(nextScale - 1.0) <= Math.abs(nextScale - 0.8)
                  ? "large" : "medium"

        var oldWidth = 300 * petScale
        var oldHeight = 340 * petScale
        var centerX = petX + oldWidth / 2
        var bottomY = petY + oldHeight
        petScale = nextScale
        settingsStore.petScale = nextScale

        var newWidth = 300 * petScale
        var newHeight = 340 * petScale
        var screenWidth = petWindow.screen ? petWindow.screen.width : 0
        var screenHeight = petWindow.screen ? petWindow.screen.height : 0
        var nextX = Math.round(centerX - newWidth / 2)
        var nextY = Math.round(bottomY - newHeight)
        if (screenWidth > 0)
            nextX = Math.max(0, Math.min(Math.max(0, screenWidth - newWidth), nextX))
        if (screenHeight > 0)
            nextY = Math.max(0, Math.min(Math.max(0, screenHeight - newHeight), nextY))
        petX = nextX
        petY = nextY
        settingsStore.savePosition(petX, petY)
        Qt.callLater(root.repositionOpenPetMenu)
        Qt.callLater(root.repositionWelcomeBubble)
    }

    function setWalkingSpeed(nextSpeed) {
        var validated = settingsStore.validatedWalkingSpeed(nextSpeed)
        walkingSpeed = validated
        settingsStore.walkingSpeed = validated
    }

    // Region.item can miss ancestor translations/transforms. Keep the idle
    // Wayland input region in explicit overlay-local coordinates instead.
    function updatePetInputRegion() {
        if (!petWindow || !momo || !momo.pointerHitArea)
            return

        var area = momo.pointerHitArea
        var bounds = area.mapToItem(petWindow.contentItem, 0, 0,
                                    area.width, area.height)
        var left = Math.floor(bounds.x)
        var top = Math.floor(bounds.y)
        var right = Math.ceil(bounds.x + bounds.width)
        var bottom = Math.ceil(bounds.y + bounds.height)
        petInputRect = Qt.rect(left, top, Math.max(0, right - left),
                               Math.max(0, bottom - top))

        if (welcomeBubble.dismissible) {
            var dismissArea = welcomeBubble.dismissHitArea
            var dismissBounds = dismissArea.mapToItem(petWindow.contentItem, 0, 0,
                                                       dismissArea.width, dismissArea.height)
            var dismissLeft = Math.floor(dismissBounds.x)
            var dismissTop = Math.floor(dismissBounds.y)
            var dismissRight = Math.ceil(dismissBounds.x + dismissBounds.width)
            var dismissBottom = Math.ceil(dismissBounds.y + dismissBounds.height)
            bubbleDismissInputRect = Qt.rect(dismissLeft, dismissTop,
                    Math.max(0, dismissRight - dismissLeft),
                    Math.max(0, dismissBottom - dismissTop))
        } else {
            bubbleDismissInputRect = Qt.rect(0, 0, 0, 0)
        }
    }

    readonly property bool musicAwarenessEnabled: settingsStore.validatedBoolean(
                                                       settingsStore.musicAwarenessEnabled,
                                                       true)
    readonly property bool musicPlayerPlaying: musicStatusLoader.item
            ? musicStatusLoader.item.playing : false
    readonly property var musicTrack: musicStatusLoader.item
            ? musicStatusLoader.item.currentTrack : null
    readonly property string musicTrackTitle: musicTrack ? musicTrack.title : ""
    readonly property string musicTrackArtist: musicTrack ? musicTrack.artist : ""
    readonly property bool musicPresentationAllowed: musicAwarenessEnabled
            && musicPlayerPlaying && !shuttingDown && !momo.walking && !momo.dragging
            && !expressionController.automaticSleepy
            && expressionController.expression !== "sleepy"
            && expressionController.expression === expressionController.selectedExpression
            && !expressionController.welcomeBackActive
            && !expressionController.welcomeBubbleActive
            && !interactionBubbleVisible && !goodbyeBubbleVisible
            && !petMenu.visible && !root.personalityPageActive
            && !taskWindow.visible
            && expressionController.activeMilestone === 0
            && !expressionController.personalityReactionActive

    function placePetMenu(openMenu) {
        var gap = 12
        var menuWidth = petMenu.implicitWidth
        var menuHeight = petMenu.implicitHeight
        var artLeftLocal = momo.mapToItem(petWindow.contentItem, 27,
                                          36 + momo.visualOffsetY)
        var artRightLocal = momo.mapToItem(petWindow.contentItem, 243,
                                           36 + momo.visualOffsetY)
        var menuAnchorPoint = momo.mapToItem(petWindow.contentItem, 0, menuAnchorY)

        // Keep all calculations in output-local coordinates. The popup itself
        // is positioned relative to petWindow, so subtract its panel margins
        // only when assigning the final relativeX/relativeY values.
        var qmlWindow = momo.Window.window
        var qScreen = qmlWindow ? qmlWindow.screen : null
        var screenGeometry = qScreen ? qScreen.geometry : null
        var availableGeometry = qScreen ? qScreen.availableGeometry : null
        var screenLeft
        var screenTop
        var screenRight
        var screenBottom

        if (screenGeometry && availableGeometry
                && availableGeometry.width > 0 && availableGeometry.height > 0) {
            // Margins and item coordinates are local to this output; convert
            // QScreen's desktop-wide rectangle to output-local coordinates.
            screenLeft = availableGeometry.x - screenGeometry.x
            screenTop = availableGeometry.y - screenGeometry.y
            screenRight = screenLeft + availableGeometry.width
            screenBottom = screenTop + availableGeometry.height
        } else if (petWindow.screen) {
            // Quickshell's screen wrapper always provides output dimensions.
            // Use the full output if Qt's work-area metadata is not ready.
            screenLeft = 0
            screenTop = 0
            screenRight = petWindow.screen.width
            screenBottom = petWindow.screen.height
        } else {
            // Without screen metadata use safe window-local placement beside
            // Momo. This still opens the popup instead of waiting for a screen.
            var fallbackX = artRightLocal.x + gap
            var fallbackY = menuAnchorPoint.y
            if (openMenu)
                petMenu.showAt(fallbackX, fallbackY)
            else
                petMenu.setPosition(fallbackX, fallbackY)
            return
        }

        var artLeft = artLeftLocal.x
        var artRight = artRightLocal.x
        var rightSpace = screenRight - artRight
        var leftSpace = artLeft - screenLeft
        var menuScreenX = rightSpace >= menuWidth + gap
                ? artRight + gap
                : leftSpace >= menuWidth + gap
                  ? artLeft - menuWidth - gap
                  : rightSpace >= leftSpace
                    ? artRight + gap
                    : artLeft - menuWidth - gap

        // The right-click Y was captured in Momo-local coordinates. Convert it
        // to output-local space, then clamp only if the menu would leave the
        // available work area.
        var menuScreenY = menuAnchorPoint.y
        var maxScreenX = screenRight - menuWidth
        menuScreenX = Math.max(screenLeft, Math.min(maxScreenX, menuScreenX))
        if (menuHeight > 0) {
            var maxScreenY = screenBottom - menuHeight
            menuScreenY = Math.max(screenTop, Math.min(maxScreenY, menuScreenY))
        }

        // PopupWindow is anchored to the full-screen pet surface, so output-
        // local placement is already in the popup's parent coordinate system.
        var menuX = menuScreenX
        var menuY = menuScreenY

        if (openMenu)
            petMenu.showAt(menuX, menuY)
        else
            petMenu.setPosition(menuX, menuY)
    }

    function openPetMenu(clickY) {
        menuAnchorY = isFinite(clickY) && clickY >= 0 ? clickY : 28
        // PopupWindow's native position is the explicit offset from petWindow.
        placePetMenu(true)
    }

    function openSettingsWindow() {
        var bounds = root.taskWindowBounds
        var x = settingsStore.settingsWindowX >= 0
                ? settingsStore.settingsWindowX : root.petX + 230
        var y = settingsStore.settingsWindowY >= 0
                ? settingsStore.settingsWindowY : root.petY + 24
        if (settingsStore.settingsWindowX < 0
                && x + settingsPanel.width > bounds.x + bounds.width)
            x = root.petX - settingsPanel.width - 12
        settingsPanel.showAt(x, y)
    }

    function openTaskWindow() {
        petMenu.visible = false
        var bounds = root.taskWindowBounds
        var savedX = settingsStore.taskWindowX
        var savedY = settingsStore.taskWindowY
        if (savedX >= 0 && savedY >= 0) {
            taskWindow.showAt(savedX, savedY)
            return
        }

        var panelWidth = taskWindow.width > 0 ? taskWindow.width : taskWindow.implicitWidth
        var panelHeight = taskWindow.height > 0 ? taskWindow.height : taskWindow.implicitHeight
        var nextX = root.petX + 260
        if (nextX + panelWidth > bounds.x + bounds.width)
            nextX = root.petX - panelWidth - 12
        var nextY = root.petY + 20
        nextX = Math.max(bounds.x, Math.min(bounds.x + bounds.width - panelWidth, nextX))
        nextY = Math.max(bounds.y, Math.min(bounds.y + bounds.height - panelHeight, nextY))
        taskWindow.showAt(nextX, nextY)
    }

    function openMemoryWindow() {
        petMenu.visible = false
        var bounds = root.taskWindowBounds
        var savedX = settingsStore.memoryWindowX
        var savedY = settingsStore.memoryWindowY
        if (savedX >= 0 && savedY >= 0) {
            memoryWindow.showAt(savedX, savedY)
            return
        }

        var panelWidth = memoryWindow.width > 0
                ? memoryWindow.width : memoryWindow.implicitWidth
        var panelHeight = memoryWindow.height > 0
                ? memoryWindow.height : memoryWindow.implicitHeight
        var nextX = root.petX + 260
        if (nextX + panelWidth > bounds.x + bounds.width)
            nextX = root.petX - panelWidth - 12
        var nextY = root.petY + 20
        nextX = Math.max(bounds.x, Math.min(bounds.x + bounds.width - panelWidth, nextX))
        nextY = Math.max(bounds.y, Math.min(bounds.y + bounds.height - panelHeight, nextY))
        memoryWindow.showAt(nextX, nextY)
    }

    function closeTaskWindow() {
        taskWindow.visible = false
        if (!pendingTaskPraise)
            return
        pendingTaskPraise = false
        Qt.callLater(function () { dialogueController.request("taskPraise") })
    }

    function repositionOpenPetMenu() {
        if (petMenu.visible)
            placePetMenu(false)
    }

    function positionWelcomeBubble() {
        var width = welcomeBubble.implicitWidth
        var height = welcomeBubble.implicitHeight
        var face = momo.faceBounds
        var faceTopLeft = momo.mapToItem(petWindow.contentItem, face.x,
                                         face.y + momo.visualOffsetY)
        var faceBottomRight = momo.mapToItem(petWindow.contentItem,
                                             face.x + face.width,
                                             face.y + face.height + momo.visualOffsetY)
        var faceLeft = faceTopLeft.x
        var faceRight = faceBottomRight.x
        var faceTop = faceTopLeft.y
        var faceBottom = faceBottomRight.y
        var qmlWindow = momo.Window.window
        var qScreen = qmlWindow ? qmlWindow.screen : null
        var screenGeometry = qScreen ? qScreen.geometry : null
        var availableGeometry = qScreen ? qScreen.availableGeometry : null
        // The bubble item uses the full-screen surface's output-local
        // coordinates. Convert QScreen's desktop work area to that frame.
        var screenLeft = 0
        var screenTop = 0
        var screenRight = petWindow.screen ? petWindow.screen.width : width
        var screenBottom = petWindow.screen ? petWindow.screen.height : height
        var hasScreenGeometry = false

        if (screenGeometry && availableGeometry
                && availableGeometry.width > 0 && availableGeometry.height > 0) {
            screenLeft = availableGeometry.x - screenGeometry.x
            screenTop = availableGeometry.y - screenGeometry.y
            screenRight = screenLeft + availableGeometry.width
            screenBottom = screenTop + availableGeometry.height
            hasScreenGeometry = true
        } else if (petWindow.screen) {
            hasScreenGeometry = petWindow.screen.width > 0
                    && petWindow.screen.height > 0
        }

        var anchorLeft = faceLeft
        var anchorRight = faceRight
        if (welcomeBubble.nowPlayingMode) {
            // Keep Now Playing outside the full sprite hit area so it does not
            // cover the edges used to start a drag. The vertical anchor stays
            // tied to the face below.
            var artworkLeft = momo.mapToItem(petWindow.contentItem, 27,
                                             36 + momo.visualOffsetY)
            var artworkRight = momo.mapToItem(petWindow.contentItem, 243,
                                              36 + momo.visualOffsetY)
            anchorLeft = artworkLeft.x
            anchorRight = artworkRight.x
        }

        var rightX = anchorRight + bubbleGap + welcomeBubble.tailExtent
        var leftX = anchorLeft - bubbleGap - welcomeBubble.tailExtent - width
        var rightSpace = screenRight - rightX
        var leftSpace = leftX - screenLeft
        var x
        if (!hasScreenGeometry || rightSpace >= width) {
            welcomeBubble.tailOnLeft = true
            x = rightX
        } else if (leftSpace >= width) {
            welcomeBubble.tailOnLeft = false
            x = leftX
        } else if (rightSpace >= leftSpace) {
            welcomeBubble.tailOnLeft = true
            x = Math.max(screenLeft + welcomeBubble.tailExtent,
                         Math.min(screenRight - width, rightX))
        } else {
            welcomeBubble.tailOnLeft = false
            x = Math.max(screenLeft,
                         Math.min(screenRight - width - welcomeBubble.tailExtent, leftX))
        }

        // Place the tail tip close to the upper face; clamp only vertically so
        // the bubble cannot drift away from its character anchor.
        var tailCenterY = 27
        var targetTailY = faceTop + Math.min(18, (faceBottom - faceTop) * 0.25)
        var y = targetTailY - tailCenterY
        if (hasScreenGeometry)
            y = Math.max(screenTop, Math.min(screenBottom - height, y))

        welcomeBubble.setPosition(x, y)
        Qt.callLater(root.updatePetInputRegion)
    }

    function repositionWelcomeBubble() {
        if (expressionController.welcomeBubbleActive || interactionBubbleVisible
                || musicBubbleVisible || shuttingDown)
            positionWelcomeBubble()
    }

    function syncMusicBubble() {
        var title = String(musicTrackTitle).trim()
        if (!musicAwarenessEnabled || !title) {
            musicBubbleTimeout.stop()
            musicBubbleVisible = false
            musicBubbleContentKey = ""
            return
        }

        if (!musicPresentationAllowed) {
            musicBubbleTimeout.stop()
            musicBubbleVisible = false
            return
        }

        var artist = String(musicTrackArtist).trim()
        var displayTitle = "♫ " + title
        var contentKey = JSON.stringify([displayTitle, artist])
        // Presentation is once per displayed track metadata. A priority event
        // may hide the bubble; clearing that event must not replay the same
        // song's entrance animation. A new title/artist presents it once.
        if (contentKey === musicBubbleContentKey)
            return

        welcomeBubble.titleText = displayTitle
        welcomeBubble.subtitleText = artist
        welcomeBubble.nowPlayingMode = true
        musicBubbleContentKey = contentKey
        positionWelcomeBubble()
        musicBubbleVisible = true
        musicBubbleTimeout.restart()
    }

    onMusicPresentationAllowedChanged: {
        if (!musicPresentationAllowed) {
            musicBubbleTimeout.stop()
            musicBubbleVisible = false
            if (!musicAwarenessEnabled || !String(musicTrackTitle).trim())
                musicBubbleContentKey = ""
            return
        }
        Qt.callLater(root.syncMusicBubble)
    }
    onMusicTrackChanged: Qt.callLater(root.syncMusicBubble)

    function showInteractionDialogue(title, subtitle, priority, category, duration, isDialogue,
                                     dismissible) {
        if (shuttingDown)
            return false

        var requestedPriority = priority === undefined ? 4 : priority
        var currentPriority = interactionBubbleVisible ? interactionBubblePriority
                : expressionController.welcomeBubbleActive ? 5
                  : musicBubbleVisible ? 7 : 99
        if (requestedPriority >= currentPriority)
            return false

        welcomeBubble.nowPlayingMode = false
        welcomeBubble.dialogueMode = isDialogue === true
        welcomeBubble.titleText = title
        welcomeBubble.subtitleText = subtitle
        interactionBubblePriority = requestedPriority
        interactionBubbleCategory = category || "explicit"
        interactionBubbleDismissible = dismissible === true
        welcomeBubble.dismissible = interactionBubbleDismissible
        positionWelcomeBubble()
        interactionBubbleVisible = true
        if (duration > 0)
            interactionBubbleTimer.interval = duration
        else
            interactionBubbleTimer.interval = expressionController.personalityTestMode ? 5000 : 3600
        interactionBubbleTimer.restart()
        return true
    }

    function hideInteractionDialogue() {
        interactionBubbleTimer.stop()
        interactionBubbleVisible = false
        interactionBubblePriority = 99
        interactionBubbleCategory = ""
        interactionBubbleDismissible = false
        welcomeBubble.dismissible = false
        if (expressionController.welcomeBubbleActive && welcomeBackDialogueLine) {
            welcomeBubble.nowPlayingMode = false
            welcomeBubble.dialogueMode = true
            welcomeBubble.titleText = "Momo"
            welcomeBubble.subtitleText = welcomeBackDialogueLine
            positionWelcomeBubble()
        } else if (musicBubbleVisible) {
            welcomeBubble.nowPlayingMode = true
            welcomeBubble.dialogueMode = false
            welcomeBubble.titleText = "♫ " + musicTrackTitle
            welcomeBubble.subtitleText = musicTrackArtist
            positionWelcomeBubble()
        } else {
            welcomeBubble.dialogueMode = false
        }
    }

    function beginGoodbye() {
        if (shuttingDown)
            return

        soundEffects.play("goodbye")
        shuttingDown = true
        hideInteractionDialogue()
        petMenu.visible = false
        settingsPanel.visible = false
        taskWindow.visible = false
        pendingTaskPraise = false
        musicBubbleTimeout.stop()
        musicBubbleVisible = false
        momo.walking = false
        expressionController.prepareForGoodbye()
        welcomeBubble.nowPlayingMode = false
        welcomeBubble.titleText = "Bye-bye! ♡"
        welcomeBubble.subtitleText = "See you soon, okay?"
        positionWelcomeBubble()
        goodbyeBubbleVisible = true
        goodbyeFadeTimer.start()
        goodbyeTimer.start()
    }

    function finishGoodbye() {
        if (!shuttingDown)
            return

        // QtCore.Settings commits property changes locally as they are set.
        // Save the final position and session time before asking Quickshell to exit.
        settingsStore.savePosition(root.petX, root.petY)
        settingsStore.recordSessionTimestamp(Date.now())
        Qt.quit()
    }

    onPetXChanged: {
        if (!momo.pointerPressed)
            root.updatePetInputRegion()
        if (!desktopRoaming.moving) {
            if (!momo.dragging)
                Qt.callLater(root.repositionOpenPetMenu)
            Qt.callLater(root.repositionWelcomeBubble)
        }
    }
    onPetYChanged: {
        if (!momo.pointerPressed)
            root.updatePetInputRegion()
        if (!desktopRoaming.moving) {
            if (!momo.dragging)
                Qt.callLater(root.repositionOpenPetMenu)
            Qt.callLater(root.repositionWelcomeBubble)
        }
    }

    function movePetToDragOffset(offsetX, offsetY) {
        var screenWidth = petWindow.screen ? petWindow.screen.width : 0
        var screenHeight = petWindow.screen ? petWindow.screen.height : 0
        var maxX = screenWidth > 0 ? Math.max(0, screenWidth - petItem.width) : 100000
        var maxY = screenHeight > 0 ? Math.max(0, screenHeight - petItem.height) : 100000

        petX = Math.max(0, Math.min(maxX, dragStartPetX + Math.round(offsetX)))
        petY = Math.max(0, Math.min(maxY, dragStartPetY + Math.round(offsetY)))
    }

    function clampPetPosition() {
        var screenWidth = petWindow.screen ? petWindow.screen.width : petWindow.width
        var screenHeight = petWindow.screen ? petWindow.screen.height : petWindow.height
        if (screenWidth <= 0 || screenHeight <= 0 || petItem.width <= 0 || petItem.height <= 0)
            return
        petX = Math.max(0, Math.min(Math.max(0, screenWidth - petItem.width), petX))
        petY = Math.max(0, Math.min(Math.max(0, screenHeight - petItem.height), petY))
    }

    function beginSession() {
        var nowMs = Date.now()
        var previousGapMs = settingsStore.elapsedSincePreviousSession(nowMs)
        console.info("Momo: previous session timestamp ms:",
                     settingsStore.lastSessionTimestampMs,
                     "elapsed ms:", previousGapMs)
        // Read the previous value first, then persist this session's start.
        settingsStore.recordSessionTimestamp(nowMs)
        expressionController.showWelcomeBack(previousGapMs)
    }

    function scheduleFocusNudge() {
        if (!root.focusNudgeEligible) {
            focusNudgeTimer.stop()
            return
        }
        if (!focusNudgeTimer.running) {
            focusNudgeTimer.interval = 45 * 60 * 1000
            focusNudgeTimer.start()
        }
    }

    function todayCompletedTaskCount() {
        var count = 0
        var today = new Date().toDateString()
        for (var i = 0; i < taskController.tasks.length; ++i) {
            var task = taskController.tasks[i]
            if (task.completed && task.completedAt > 0
                    && new Date(task.completedAt).toDateString() === today)
                count += 1
        }
        return count
    }

    function showDailySummary() {
        if (!settingsStore.validatedBoolean(settingsStore.dailySummaryEnabled, false))
            return
        dialogueController.request("dailySummary")
    }

    function captureTaskMilestone() {
        var completed = taskController.completedCount
        if (completed !== 1 && (completed < 5 || completed % 5 !== 0))
            return
        var title = completed === 1 ? "Our first little task win! ♡"
                : completed + " tasks completed together ♡"
        var description = completed === 1
                ? "One small thing finished, and a lovely start to our list."
                : "A growing list of little wins, one step at a time."
        memoryController.addMemory("productivity", title, description,
                                   "completed-tasks-" + completed)
    }

    function captureFocusMilestone() {
        var completed = countdownController.pomodoroCompletedFocusSessions
        if (completed < 4 || completed % 4 !== 0)
            return
        memoryController.addMemory("focus", completed + " cozy focus sessions",
                                   "You made room for focused work, one session at a time.",
                                   "focus-sessions-" + completed)
    }

    // Defer until the controller and its saved initial expression have both
    // completed setup; otherwise its onCompleted handler can reset the greeting.
    Component.onCompleted: {
        settingsStore.petScale = petScale
        settingsStore.walkingSpeed = walkingSpeed
        if (!root.fallbackPetScreen)
            root.fallbackPetScreen = petWindow.screen
        Qt.callLater(root.beginSession)
    }
    Component.onDestruction: settingsStore.recordSessionTimestamp(Date.now())

    // A low-frequency checkpoint helps recover an approximate session time
    // after a crash or power loss. No animation frame writes reach disk.
    Timer {
        interval: 5 * 60 * 1000
        repeat: true
        running: !root.shuttingDown
        onTriggered: settingsStore.recordSessionTimestamp(Date.now())
    }

    Timer {
        id: goodbyeTimer
        interval: 1800
        repeat: false
        onTriggered: root.finishGoodbye()
    }

    Timer {
        id: goodbyeFadeTimer
        interval: 1650
        repeat: false
        onTriggered: root.goodbyeBubbleVisible = false
    }

    Timer {
        id: interactionBubbleTimer
        interval: 3600
        repeat: false
        onTriggered: root.hideInteractionDialogue()
    }

    Timer {
        id: focusNudgeTimer
        repeat: false
        onTriggered: {
            if (!root.focusNudgeEligible)
                return
            if (dialogueController.request("focusNudge"))
                settingsStore.lastFocusNudgeDate = root.localDateKey
            else
                root.scheduleFocusNudge()
        }
    }

    Timer {
        id: musicBubbleTimeout
        interval: 6000
        repeat: false
        onTriggered: root.musicBubbleVisible = false
    }

    SettingsStore {
        id: settingsStore
    }

    SoundEffects {
        id: soundEffects
        effectsEnabled: root.soundEffectsEnabled
        effectsVolume: root.soundEffectsVolume
    }

    TaskController {
        id: taskController
        settingsStore: settingsStore
    }

    MemoryController {
        id: memoryController
        settingsStore: settingsStore
        callbacksEnabled: settingsStore.validatedBoolean(
                              settingsStore.memoryCallbacksEnabled, false)
        callbackEligible: root.ambientDialogueEligible
        onCallbackRequested: function (memory) {
            var detail = "“" + memory.title + "”"
            if (dialogueController.request("memoryCallback", detail))
                memoryController.markCallbackShown(memory.id)
            else
                memoryController.retryCallback()
        }
    }

    TimerController {
        id: countdownController
        store: settingsStore
    }

    DialogueController {
        id: dialogueController
        interactionEnabled: expressionController.personalityDialogueEnabled
        welcomeEnabled: expressionController.welcomeBackGreetingsEnabled
        memoryCallbacksEnabled: memoryController.callbacksEnabled
        ambientEligible: root.ambientDialogueEligible
    }

    Connections {
        target: taskController
        function onActiveCountChanged() { root.scheduleFocusNudge() }
    }

    function savePersonalitySetting(key, enabled) {
        var serialized = enabled ? "true" : "false"
        if (key === "livingPersonalityEnabled")
            settingsStore.livingPersonalityEnabled = serialized
        else if (key === "pointerAwarenessEnabled")
            settingsStore.pointerAwarenessEnabled = serialized
        else if (key === "welcomeBackGreetingsEnabled")
            settingsStore.welcomeBackGreetingsEnabled = serialized
        else if (key === "personalityDialogueEnabled")
            settingsStore.personalityDialogueEnabled = serialized
        else if (key === "musicAwarenessEnabled")
            settingsStore.musicAwarenessEnabled = serialized
        else if (key === "dailyGreetingsEnabled")
            settingsStore.dailyGreetingsEnabled = serialized
        else if (key === "focusNudgesEnabled")
            settingsStore.focusNudgesEnabled = serialized
        else if (key === "dailySummaryEnabled")
            settingsStore.dailySummaryEnabled = serialized
        else if (key === "memoryCallbacksEnabled")
            settingsStore.memoryCallbacksEnabled = serialized
    }

    ExpressionController {
        id: expressionController
        // Set true temporarily while developing personality reactions; never persisted.
        personalityTestMode: false
        initialExpression: settingsStore.expression
        reducedMotion: settingsStore.reducedMotion
        livingPersonalityEnabled: settingsStore.validatedBoolean(
                                      settingsStore.livingPersonalityEnabled, true)
        pointerAwarenessEnabled: settingsStore.validatedBoolean(
                                     settingsStore.pointerAwarenessEnabled, true)
        welcomeBackGreetingsEnabled: settingsStore.validatedBoolean(
                                         settingsStore.welcomeBackGreetingsEnabled, true)
        personalityDialogueEnabled: settingsStore.validatedBoolean(
                                        settingsStore.personalityDialogueEnabled, true)
        walking: momo.walking
        dragging: momo.dragging
        shuttingDown: root.shuttingDown
        dialogueBubbleVisible: root.interactionBubbleVisible
        initialAffinityPoints: settingsStore.validatedCount(settingsStore.affinityPoints, 1000000)
        initialCompletedHeadpatCount: settingsStore.validatedCount(settingsStore.completedHeadpatCount, 1000000)
        initialDialogueSequence: settingsStore.validatedCount(settingsStore.dialogueSequence, 1000000)
        initialUnlockedAffinityMilestones: settingsStore.validatedMilestones(
                                                  settingsStore.unlockedAffinityMilestones)
        initialLastAffinityAwardTimestampMs: settingsStore.validatedPastTimestamp(
                                                  settingsStore.lastAffinityAwardTimestampMs,
                                                  Date.now())
    }

    Loader {
        id: musicStatusLoader
        active: root.musicAwarenessEnabled && !root.shuttingDown
        sourceComponent: Component {
            MusicStatus { }
        }
    }

    // Settings are written whenever the controller changes expression. This
    // keeps persistence outside both the character drawing and the menu.
    Connections {
        target: expressionController
        function onSelectedExpressionChanged() {
            settingsStore.expression = expressionController.selectedExpression
        }
        function onWelcomeBubbleRequested(title, subtitle) {
            soundEffects.play("welcome")
            var greetingDate = root.localDateKey
            var useDailyGreeting = settingsStore.validatedBoolean(
                        settingsStore.dailyGreetingsEnabled, true)
                    && settingsStore.lastDailyGreetingDate !== greetingDate
            var greetingCategory = useDailyGreeting ? "dailyGreeting" : "welcomeBack"
            root.welcomeBackDialogueLine = dialogueController.chooseLine(greetingCategory)
            if (useDailyGreeting && root.welcomeBackDialogueLine) {
                var remainingToday = taskController.tasksForView("today").length
                root.welcomeBackDialogueLine += "\n" + (remainingToday > 0
                        ? "You have " + remainingToday + " task"
                          + (remainingToday === 1 ? "" : "s") + " on today's list."
                        : "Your task list is clear for today.")
                settingsStore.lastDailyGreetingDate = greetingDate
            }
            if (root.welcomeBackDialogueLine) {
                welcomeBubble.nowPlayingMode = false
                welcomeBubble.dialogueMode = true
                welcomeBubble.titleText = "Momo"
                welcomeBubble.subtitleText = root.welcomeBackDialogueLine
                if (!root.interactionBubbleVisible
                        || root.interactionBubblePriority >= 5)
                    root.positionWelcomeBubble()
            } else {
                welcomeBubble.dialogueMode = false
                welcomeBubble.titleText = title
                welcomeBubble.subtitleText = subtitle
                root.positionWelcomeBubble()
            }
            expressionController.welcomeBubbleActive = true
        }
        function onAffinityStateChanged(points, completedHeadpats, sequence,
                                        milestones, lastAwardTimestampMs) {
            settingsStore.saveAffinityState(points, completedHeadpats, sequence,
                                            milestones, lastAwardTimestampMs)
        }
        function onDialogueRequested(title, subtitle) {
            var milestone = expressionController.activeMilestone
            if (milestone > 0) {
                memoryController.addMemory("bond", title, subtitle,
                                           "affinity-" + milestone)
            }
            root.showInteractionDialogue(title, subtitle, 4, "explicit", 2800, false)
        }
        function onActivityNoted() {
            if (root.interactionBubbleCategory !== "dragHold"
                    && root.interactionBubbleCategory !== "shake"
                    && root.interactionBubbleCategory !== "upwardRelease")
                root.hideInteractionDialogue()
            focusNudgeTimer.stop()
            Qt.callLater(root.scheduleFocusNudge)
        }
        function onPersonalityReactionKindChanged() {
            if (expressionController.personalityReactionActive
                    && expressionController.personalityReactionKind === "playful")
                soundEffects.play("happy")
        }
        function onActiveMilestoneExpressionChanged() {
            if (expressionController.activeMilestone === 0)
                return
            if (expressionController.activeMilestoneExpression === "happy")
                soundEffects.play("happy")
            else if (expressionController.activeMilestoneExpression === "pout")
                soundEffects.play("pout")
            else if (expressionController.activeMilestoneExpression === "headpat")
                soundEffects.play("headpat")
        }
    }

    Connections {
        target: dialogueController
        function onLineRequested(category, line, priority) {
            if (category === "welcomeBack") {
                root.welcomeBackDialogueLine = line
                if (!root.interactionBubbleVisible
                        || root.interactionBubblePriority >= priority) {
                    welcomeBubble.dialogueMode = true
                    welcomeBubble.nowPlayingMode = false
                    welcomeBubble.titleText = "Momo"
                    welcomeBubble.subtitleText = line
                    root.positionWelcomeBubble()
                }
                return
            }
            if (category === "dailySummary") {
                line += "\n" + root.todayCompletedTaskCount() + " completed · "
                        + taskController.tasksForView("today").length + " still open"
            }
            root.showInteractionDialogue("Momo", line, priority, category, 0, true,
                                         category === "focusNudge"
                                         || category === "dailySummary")
        }
    }

    Connections {
        target: countdownController
        function onCompleted() {
            soundEffects.play("timer")
            dialogueController.request("timerComplete")
        }
        function onFocusSessionCompleted() {
            soundEffects.play("timer")
            dialogueController.request("timerComplete")
            root.captureFocusMilestone()
        }
    }

    Connections {
        target: taskController
        function onTaskCompleted(title) {
            soundEffects.play("task")
            root.pendingTaskPraise = true
            focusNudgeTimer.stop()
            root.captureTaskMilestone()
        }
    }

    PanelWindow {
        id: petWindow
        screen: root.petScreen
        color: "transparent"
        implicitWidth: screen ? screen.width : 1024
        implicitHeight: screen ? screen.height : 768
        visible: true
        Component.onCompleted: {
            Qt.callLater(root.clampPetPosition)
            Qt.callLater(root.updatePetInputRegion)
        }
        onWidthChanged: Qt.callLater(root.clampPetPosition)
        onHeightChanged: Qt.callLater(root.clampPetPosition)
        anchors {
            left: true
            right: true
            top: true
            bottom: true
        }
        exclusiveZone: 0
        exclusionMode: ExclusionMode.Ignore
        aboveWindows: true
        focusable: false
        mask: Region {
            x: root.petInputRect.x
            y: root.petInputRect.y
            width: root.petInputRect.width
            height: root.petInputRect.height
            Region {
                item: momo.pointerPressed ? petWindow.contentItem : null
            }
            Region {
                x: root.bubbleDismissInputRect.x
                y: root.bubbleDismissInputRect.y
                width: root.bubbleDismissInputRect.width
                height: root.bubbleDismissInputRect.height
            }
        }

        Item {
            id: petItem
            x: root.petX
            y: root.petY
            width: 300 * root.petScale
            height: 340 * root.petScale

            MomoCharacter {
                id: momo
                sizeScale: root.petScale
                roamingWalking: desktopRoaming.moving
                walkDirection: desktopRoaming.walkDirection
                roamingSpeed: desktopRoaming.walkingSpeed
                dragItemOffsetX: root.petX - root.dragStartPetX
                dragItemOffsetY: root.petY - root.dragStartPetY
                enabled: !root.shuttingDown
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.bottom: parent.bottom
                anchors.bottomMargin: 8
                expression: expressionController.expression
                reducedMotion: settingsStore.reducedMotion
                reactionId: expressionController.reactionId
                shuttingDown: root.shuttingDown
                musicActive: root.musicPresentationAllowed

                onPointerEntered: expressionController.handlePointerEntry()
                onClicked: {
                    soundEffects.play("headpat")
                    expressionController.setExpression("headpat")
                }
                onContextRequested: function (x, y) {
                    soundEffects.play("pop")
                    root.hideInteractionDialogue()
                    expressionController.noteActivity("context menu opened")
                    root.openPetMenu(y)
                }
                onDragOffsetChanged: function (offsetX, offsetY) {
                    momo.walking = false
                    root.movePetToDragOffset(offsetX, offsetY)
                }
                onDragStarted: {
                    root.dragStartPetX = root.petX
                    root.dragStartPetY = root.petY
                    dialogueController.request("dragHold")
                }
                onShakeDetected: dialogueController.request("shake")
                onUpwardDragReleased: dialogueController.request("upwardRelease")
                onDragFinished: settingsStore.savePosition(root.petX, root.petY)
            }
        }

        Connections {
            target: momo
            function onPointerPressedChanged() {
                if (!momo.pointerPressed)
                    Qt.callLater(root.updatePetInputRegion)
            }
            function onVisualOffsetYChanged() {
                root.repositionWelcomeBubble()
            }
            function onScaleChanged() {
                root.updatePetInputRegion()
                Qt.callLater(root.repositionOpenPetMenu)
                Qt.callLater(root.repositionWelcomeBubble)
            }
            function onReactionScaleChanged() {
                root.updatePetInputRegion()
            }
            function onDraggingChanged() {
                if (!momo.dragging) {
                    Qt.callLater(root.repositionOpenPetMenu)
                    Qt.callLater(root.repositionWelcomeBubble)
                }
            }
        }

        Connections {
            target: welcomeBubble
            function onDismissibleChanged() {
                Qt.callLater(root.updatePetInputRegion)
            }
        }

        // Parent the popup to the pet window so it has the correct Wayland
        // surface and opens at the right-click location.
        PetMenu {
            id: petMenu
            anchor.window: petWindow
            reducedMotion: settingsStore.reducedMotion
            affinityPoints: expressionController.affinityPoints
            completedHeadpatCount: expressionController.completedHeadpatCount
            unlockedAffinityMilestones: expressionController.unlockedAffinityMilestones
            timerPanelVisible: root.timerPanelVisible
            roamingEnabled: root.roamingEnabled

            onExpressionRequested: function (expressionName) {
                momo.walking = false
                if (expressionName === "headpat")
                    soundEffects.play("headpat")
                else if (expressionName === "happy")
                    soundEffects.play("happy")
                else if (expressionName === "pout")
                    soundEffects.play("pout")
                else
                    soundEffects.play("pop")
                expressionController.setExpression(expressionName)
            }
            walkPreviewActive: momo.walking
            onWalkPreviewToggleRequested: {
                momo.walking = !momo.walking
            }
            onReducedMotionToggleRequested: {
                expressionController.noteActivity("Reduced Motion toggled")
                settingsStore.reducedMotion = !settingsStore.reducedMotion
            }
            onSettingsRequested: root.openSettingsWindow()
            onTasksRequested: root.openTaskWindow()
            onDailySummaryRequested: root.showDailySummary()
            dailySummaryEnabled: settingsStore.validatedBoolean(
                                     settingsStore.dailySummaryEnabled, false)
            onRoamingToggleRequested: root.roamingEnabled = !root.roamingEnabled
            onTimerPanelToggleRequested: root.timerPanelVisible = !root.timerPanelVisible
            onQuitRequested: root.beginGoodbye()
        }

        SettingsWindow {
            id: settingsPanel
            targetScreen: root.petScreen
            scaleValue: root.petScale
            walkingSpeed: root.walkingSpeed
            roamingEnabled: root.roamingEnabled
            soundEffectsEnabled: root.soundEffectsEnabled
            soundEffectsVolume: root.soundEffectsVolume
            reducedMotion: settingsStore.reducedMotion
            livingPersonalityEnabled: expressionController.livingPersonalityEnabled
            pointerAwarenessEnabled: expressionController.pointerAwarenessEnabled
            welcomeBackGreetingsEnabled: expressionController.welcomeBackGreetingsEnabled
            personalityDialogueEnabled: expressionController.personalityDialogueEnabled
            musicAwarenessEnabled: root.musicAwarenessEnabled
            dailyGreetingsEnabled: settingsStore.validatedBoolean(
                                       settingsStore.dailyGreetingsEnabled, true)
            focusNudgesEnabled: settingsStore.validatedBoolean(
                                    settingsStore.focusNudgesEnabled, false)
            dailySummaryEnabled: settingsStore.validatedBoolean(
                                     settingsStore.dailySummaryEnabled, false)
            memoryCallbacksEnabled: settingsStore.validatedBoolean(
                                        settingsStore.memoryCallbacksEnabled, false)
            availableWidth: petWindow.screen ? petWindow.screen.width : 1024
            availableHeight: root.taskWindowBounds.height
            availableLeft: root.taskWindowBounds.x
            availableTop: root.taskWindowBounds.y
            availableRight: root.taskWindowBounds.x + root.taskWindowBounds.width
            availableBottom: root.taskWindowBounds.y + root.taskWindowBounds.height
            placementX: settingsStore.settingsWindowX >= 0 ? settingsStore.settingsWindowX : root.petX + 230
            placementY: settingsStore.settingsWindowY >= 0 ? settingsStore.settingsWindowY : root.petY + 24
            onScaleValueEdited: function (value) { root.setPetScale(value) }
            onWalkingSpeedEdited: function (value) { root.setWalkingSpeed(value) }
            onRoamingEnabledEdited: function (enabled) { root.roamingEnabled = enabled }
            onSoundEffectsEnabledEdited: function (enabled) {
                settingsStore.soundEffectsEnabled = enabled ? "true" : "false"
            }
            onSoundEffectsVolumeEdited: function (value) {
                settingsStore.soundEffectsVolume = String(settingsStore.validatedSoundEffectsVolume(value))
            }
            onPersonalitySettingChanged: function (key, enabled) {
                root.savePersonalitySetting(key, enabled)
            }
            onOurMomentsRequested: root.openMemoryWindow()
            onPositionCommitted: function (x, y) {
                settingsStore.saveSettingsWindowPosition(x, y)
            }
            onCloseRequested: visible = false
        }

        TaskWindow {
            id: taskWindow
            screen: root.petScreen
            taskController: taskController
            workLeft: root.taskWindowBounds.x
            workTop: root.taskWindowBounds.y
            workRight: root.taskWindowBounds.x + root.taskWindowBounds.width
            workBottom: root.taskWindowBounds.y + root.taskWindowBounds.height
            onPositionCommitted: function (x, y) {
                settingsStore.saveTaskWindowPosition(x, y)
            }
            onCloseRequested: root.closeTaskWindow()
        }

        MemoryWindow {
            id: memoryWindow
            screen: root.petScreen
            memoryController: memoryController
            workLeft: root.taskWindowBounds.x
            workTop: root.taskWindowBounds.y
            workRight: root.taskWindowBounds.x + root.taskWindowBounds.width
            workBottom: root.taskWindowBounds.y + root.taskWindowBounds.height
            onPositionCommitted: function (x, y) {
                settingsStore.saveMemoryWindowPosition(x, y)
            }
            onCloseRequested: memoryWindow.visible = false
        }

        WelcomeBubble {
            id: welcomeBubble
            active: expressionController.welcomeBubbleActive
                    || root.interactionBubbleVisible || root.musicBubbleVisible
                    || root.goodbyeBubbleVisible
            reducedMotion: settingsStore.reducedMotion
            onDismissed: root.hideInteractionDialogue()
        }
    }

    DesktopRoaming {
        id: desktopRoaming
        roamingEnabled: root.roamingEnabled
        reducedMotion: settingsStore.reducedMotion
        interactionBlocked: root.roamingInteractionBlocked
        dragging: momo.dragging
        sizeScale: root.petScale
        walkingSpeed: root.walkingSpeed
        positionTarget: root
        screenWidth: petWindow.screen ? petWindow.screen.width : 0
        screenHeight: petWindow.screen ? petWindow.screen.height : 0
        screenX: petWindow.screen ? petWindow.screen.x : 0
        screenY: petWindow.screen ? petWindow.screen.y : 0
        usableLeft: root.roamingBounds.x
        usableTop: root.roamingBounds.y
        usableRight: root.roamingBounds.x + root.roamingBounds.width
        usableBottom: root.roamingBounds.y + root.roamingBounds.height
        petWidth: petItem.width
        petHeight: petItem.height
    }

    TimerPanel {
        id: timerPanel
        timerController: countdownController
        referenceScreen: petWindow.screen
        reducedMotion: settingsStore.reducedMotion
        breakText: settingsStore.breakText
        // Keep the mapped compact surface out of the way while fullscreen is
        // active. The panel and controller remain alive, so timer state is untouched.
        visible: root.timerPanelVisible && !root.fullscreenCountdownOpen
        onCloseRequested: root.timerPanelVisible = false
        onFullscreenRequested: function (timerMode) {
            if (root.fullscreenCountdownOpen)
                return
            root.fullscreenTimerMode = timerMode
            root.fullscreenCountdownOpen = true
        }
        onBreakTextSaveRequested: function (value) {
            settingsStore.breakText = value
        }
    }

    FullscreenCountdown {
        id: fullscreenCountdown
        timerController: countdownController
        targetScreen: petWindow.screen
        reducedMotion: settingsStore.reducedMotion
        timerMode: root.fullscreenTimerMode
        breakText: settingsStore.breakText
        open: root.fullscreenCountdownOpen
        onCloseRequested: root.fullscreenCountdownOpen = false
    }
}
