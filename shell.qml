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

    property int windowX: settingsStore.petX
    property int windowY: settingsStore.petY
    property real menuAnchorY: 28
    property bool shuttingDown: false
    property bool goodbyeBubbleVisible: false
    property bool interactionBubbleVisible: false
    property bool musicBubbleVisible: false
    property string musicBubbleContentKey: ""
    readonly property int bubbleGap: 12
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
            && !petMenu.visible && !personalitySettings.visible
            && expressionController.activeMilestone === 0
            && !expressionController.personalityReactionActive

    function placePetMenu(openMenu, popupTarget) {
        var targetPopup = popupTarget || petMenu
        var gap = 12
        var menuWidth = targetPopup.implicitWidth
        var menuHeight = targetPopup.implicitHeight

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
            var fallbackX = momo.x + 243 + gap - root.windowX
            var fallbackY = momo.y + menuAnchorY - root.windowY
            if (openMenu)
                targetPopup.showAt(fallbackX, fallbackY)
            else
                targetPopup.setPosition(fallbackX, fallbackY)
            return
        }

        var artLeft = root.windowX + momo.x + 27
        var artRight = root.windowX + momo.x + 243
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
        var menuScreenY = root.windowY + momo.y + menuAnchorY
        var maxScreenX = screenRight - menuWidth
        menuScreenX = Math.max(screenLeft, Math.min(maxScreenX, menuScreenX))
        if (menuHeight > 0) {
            var maxScreenY = screenBottom - menuHeight
            menuScreenY = Math.max(screenTop, Math.min(maxScreenY, menuScreenY))
        }

        // PopupWindow's anchor rectangle is relative to petWindow's content
        // area, unlike Menu.popup(parent, x, y)'s item-local coordinates.
        var menuX = menuScreenX - root.windowX
        var menuY = menuScreenY - root.windowY

        if (openMenu)
            targetPopup.showAt(menuX, menuY)
        else
            targetPopup.setPosition(menuX, menuY)
    }

    function openPetMenu(clickY) {
        menuAnchorY = isFinite(clickY) && clickY >= 0 ? clickY : 28
        // PopupWindow's native position is the explicit offset from petWindow.
        placePetMenu(true)
    }

    function openPersonalitySettings() {
        petMenu.visible = false
        placePetMenu(true, personalitySettings)
    }

    function repositionOpenPetMenu() {
        if (petMenu.visible)
            placePetMenu(false)
        if (personalitySettings.visible)
            placePetMenu(false, personalitySettings)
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
        // PopupWindow.anchor.rect uses parent-window content coordinates.
        // Convert QScreen's desktop coordinates into that same coordinate frame.
        var screenLeft = -root.windowX
        var screenTop = -root.windowY
        var screenRight = petWindow.screen ? petWindow.screen.width - root.windowX : width
        var screenBottom = petWindow.screen ? petWindow.screen.height - root.windowY : height
        var hasScreenGeometry = false

        if (screenGeometry && availableGeometry
                && availableGeometry.width > 0 && availableGeometry.height > 0) {
            screenLeft = availableGeometry.x - screenGeometry.x - root.windowX
            screenTop = availableGeometry.y - screenGeometry.y - root.windowY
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

    function showInteractionDialogue(title, subtitle) {
        if (shuttingDown || momo.walking || momo.dragging
                || expressionController.welcomeBackActive
                || expressionController.welcomeBubbleActive)
            return

        welcomeBubble.nowPlayingMode = false
        welcomeBubble.titleText = title
        welcomeBubble.subtitleText = subtitle
        positionWelcomeBubble()
        interactionBubbleVisible = true
        interactionBubbleTimer.restart()
    }

    function hideInteractionDialogue() {
        interactionBubbleTimer.stop()
        interactionBubbleVisible = false
    }

    function beginGoodbye() {
        if (shuttingDown)
            return

        shuttingDown = true
        hideInteractionDialogue()
        petMenu.visible = false
        personalitySettings.visible = false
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
        settingsStore.savePosition(root.windowX, root.windowY)
        settingsStore.recordSessionTimestamp(Date.now())
        Qt.quit()
    }

    onWindowXChanged: {
        Qt.callLater(root.repositionOpenPetMenu)
        Qt.callLater(root.repositionWelcomeBubble)
    }
    onWindowYChanged: {
        Qt.callLater(root.repositionOpenPetMenu)
        Qt.callLater(root.repositionWelcomeBubble)
    }

    function movePetBy(deltaX, deltaY) {
        var screenWidth = petWindow.screen ? petWindow.screen.width : 0
        var screenHeight = petWindow.screen ? petWindow.screen.height : 0
        var maxX = screenWidth > 0 ? Math.max(0, screenWidth - petWindow.width) : 100000
        var maxY = screenHeight > 0 ? Math.max(0, screenHeight - petWindow.height) : 100000

        windowX = Math.max(0, Math.min(maxX, windowX + Math.round(deltaX)))
        windowY = Math.max(0, Math.min(maxY, windowY + Math.round(deltaY)))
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

    // Defer until the controller and its saved initial expression have both
    // completed setup; otherwise its onCompleted handler can reset the greeting.
    Component.onCompleted: Qt.callLater(root.beginSession)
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
        interval: expressionController.personalityTestMode ? 5000 : 2800
        repeat: false
        onTriggered: root.interactionBubbleVisible = false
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
            welcomeBubble.nowPlayingMode = false
            welcomeBubble.titleText = title
            welcomeBubble.subtitleText = subtitle
            root.positionWelcomeBubble()
            expressionController.welcomeBubbleActive = true
        }
        function onAffinityStateChanged(points, completedHeadpats, sequence,
                                        milestones, lastAwardTimestampMs) {
            settingsStore.saveAffinityState(points, completedHeadpats, sequence,
                                            milestones, lastAwardTimestampMs)
        }
        function onDialogueRequested(title, subtitle) {
            root.showInteractionDialogue(title, subtitle)
        }
        function onActivityNoted() {
            root.hideInteractionDialogue()
        }
    }

    PanelWindow {
        id: petWindow
        color: "transparent"
        implicitWidth: 300
        implicitHeight: 340
        visible: true
        anchors {
            top: true
            left: true
        }
        margins {
            left: root.windowX
            top: root.windowY
        }
        exclusiveZone: 0
        exclusionMode: ExclusionMode.Ignore
        aboveWindows: true
        focusable: false

        MomoCharacter {
            id: momo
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
            onClicked: expressionController.setExpression("headpat")
            onContextRequested: function (x, y) {
                expressionController.noteActivity("context menu opened")
                root.openPetMenu(y)
            }
            onDragDelta: function (deltaX, deltaY) {
                momo.walking = false
                root.movePetBy(deltaX, deltaY)
            }
            onDragFinished: settingsStore.savePosition(root.windowX, root.windowY)
        }

        Connections {
            target: momo
            function onVisualOffsetYChanged() {
                root.repositionWelcomeBubble()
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

            onExpressionRequested: function (expressionName) {
                momo.walking = false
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
            onPersonalitySettingsRequested: root.openPersonalitySettings()
            onQuitRequested: root.beginGoodbye()
        }

        PersonalitySettings {
            id: personalitySettings
            anchor.window: petWindow
            reducedMotion: settingsStore.reducedMotion
            livingPersonalityEnabled: expressionController.livingPersonalityEnabled
            pointerAwarenessEnabled: expressionController.pointerAwarenessEnabled
            welcomeBackGreetingsEnabled: expressionController.welcomeBackGreetingsEnabled
            personalityDialogueEnabled: expressionController.personalityDialogueEnabled
            musicAwarenessEnabled: root.musicAwarenessEnabled

            onSettingChanged: function (key, enabled) {
                root.savePersonalitySetting(key, enabled)
            }
            onCloseRequested: personalitySettings.visible = false
        }

        WelcomeBubble {
            id: welcomeBubble
            anchor.window: petWindow
            active: expressionController.welcomeBubbleActive
                    || root.interactionBubbleVisible || root.musicBubbleVisible
                    || root.goodbyeBubbleVisible
            reducedMotion: settingsStore.reducedMotion
        }
    }
}
