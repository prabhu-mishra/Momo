import QtQuick

// Session-based autonomous movement for Momo's existing pet window.
Item {
    id: controller

    visible: false
    width: 0
    height: 0

    property bool roamingEnabled: false
    property bool reducedMotion: false
    property bool interactionBlocked: true
    property bool dragging: false
    property real sizeScale: 1.0
    property real walkingSpeed: 75
    property real screenWidth: 0
    property real screenHeight: 0
    property real screenX: 0
    property real screenY: 0
    property real usableLeft: 0
    property real usableTop: 0
    property real usableRight: screenWidth
    property real usableBottom: screenHeight
    property real petWidth: 0
    property real petHeight: 0
    property var positionTarget

    property int destinationX: 0
    property int destinationY: 0
    property int moveDurationMs: 3000
    property int walkDirection: 1
    property int lastTravelDirection: 0
    property int destinationRegion: -1
    property var recentRegions: []
    property var recentDestinations: []
    property bool geometryCorrection: false
    property bool sessionActive: false
    property double sessionDeadlineMs: 0
    readonly property int sessionDurationMs: 5 * 60 * 1000

    readonly property real minX: Math.ceil(usableLeft)
    readonly property real minY: Math.ceil(usableTop)
    readonly property real maxX: Math.floor(usableRight - petWidth)
    readonly property real maxY: Math.floor(usableBottom - petHeight)
    readonly property bool moving: travelAnimation.running
    readonly property bool eligible: roamingEnabled && !reducedMotion && !interactionBlocked
            && !dragging && positionTarget && screenWidth > 0 && screenHeight > 0
            && petWidth > 0 && petHeight > 0 && maxX >= minX && maxY >= minY

    onRoamingEnabledChanged: {
        if (!roamingEnabled)
            stopRoaming()
        else
            updateSchedule()
    }
    onReducedMotionChanged: updateSchedule()
    onInteractionBlockedChanged: updateSchedule()
    onDraggingChanged: updateSchedule()
    onEligibleChanged: updateSchedule()
    onScreenWidthChanged: geometryChanged()
    onScreenHeightChanged: geometryChanged()
    onScreenXChanged: geometryChanged()
    onScreenYChanged: geometryChanged()
    onUsableLeftChanged: geometryChanged()
    onUsableTopChanged: geometryChanged()
    onUsableRightChanged: geometryChanged()
    onUsableBottomChanged: geometryChanged()
    onPetWidthChanged: geometryChanged()
    onPetHeightChanged: geometryChanged()
    onWalkingSpeedChanged: {
        if (travelAnimation.running) {
            var remaining = Math.hypot(destinationX - Number(positionTarget.petX),
                                       destinationY - Number(positionTarget.petY))
            moveDurationMs = Math.max(1, Math.round(remaining / walkingSpeed * 1000))
            travelAnimation.restart()
        }
    }

    Component.onCompleted: updateSchedule()
    Component.onDestruction: stopRoaming()

    function geometryChanged() {
        pauseTimer.stop()
        if (travelAnimation.running) {
            geometryCorrection = false
            travelAnimation.stop()
        }
        pauseTimer.stop()
        recentRegions = []
        recentDestinations = []
        lastTravelDirection = 0
        updateSchedule()
    }

    function stopRoaming() {
        sessionTimer.stop()
        cooldownTimer.stop()
        pauseTimer.stop()
        geometryCorrection = false
        travelAnimation.stop()
        sessionActive = false
    }

    function updateSchedule() {
        if (!roamingEnabled) {
            stopRoaming()
            return
        }

        if (!eligible) {
            pauseTimer.stop()
            if (travelAnimation.running)
                travelAnimation.stop()
            return
        }

        if (correctPositionIfNeeded())
            return

        if (!sessionActive && !cooldownTimer.running)
            startSession()
        else if (sessionActive && !travelAnimation.running && !pauseTimer.running)
            pauseBeforeNextMove()
    }

    function startSession() {
        if (!roamingEnabled || reducedMotion || !positionTarget || maxX < minX || maxY < minY)
            return
        sessionActive = true
        sessionDeadlineMs = Date.now() + sessionDurationMs
        sessionTimer.restart()
        pauseBeforeNextMove(true)
    }

    function pauseBeforeNextMove(firstMove) {
        if (!eligible || !sessionActive || travelAnimation.running
                || Date.now() >= sessionDeadlineMs)
            return
        pauseTimer.interval = firstMove
                ? 700 + Math.floor(Math.random() * 801)
                : 500 + Math.floor(Math.random() * 1501)
        pauseTimer.restart()
    }

    function correctPositionIfNeeded() {
        if (!positionTarget)
            return false
        var currentX = Number(positionTarget.petX)
        var currentY = Number(positionTarget.petY)
        if (!isFinite(currentX) || !isFinite(currentY))
            return false
        var safeX = Math.max(minX, Math.min(maxX, currentX))
        var safeY = Math.max(minY, Math.min(maxY, currentY))
        if (safeX === currentX && safeY === currentY)
            return false

        destinationX = Math.round(safeX)
        destinationY = Math.round(safeY)
        var deltaX = destinationX - currentX
        if (deltaX !== 0) {
            walkDirection = deltaX < 0 ? -1 : 1
            lastTravelDirection = deltaX < 0 ? -1 : 1
        }
        moveDurationMs = Math.max(1, Math.round(
            Math.hypot(deltaX, destinationY - currentY) / walkingSpeed * 1000))
        geometryCorrection = true
        travelAnimation.start()
        return true
    }

    // Exported for deterministic bounds checks as well as runtime selection.
    function chooseDestination(currentX, currentY) {
        var spanX = Math.max(0, maxX - minX)
        var spanY = Math.max(0, maxY - minY)
        var diagonal = Math.max(1, Math.hypot(spanX, spanY))
        var preferredDistance = Math.max(180, Math.min(420, diagonal * 0.22))
        var shortTrip = Math.random() < 0.18
        var minimumDistance = shortTrip ? Math.max(90, preferredDistance * 0.4)
                                        : preferredDistance
        var best = null
        var bestScore = -Infinity

        // Sample candidates inside every spatial cell. Older/unvisited cells
        // score higher, while travel distance and a small random term keep the
        // route from becoming a fixed nine-stop circuit.
        for (var region = 0; region < 9; ++region) {
            var previousVisit = recentRegions.lastIndexOf(region)
            if (!shortTrip && recentRegions.length >= 4
                    && previousVisit >= recentRegions.length - 4)
                continue
            var column = region % 3
            var row = Math.floor(region / 3)
            var cellLeft = minX + spanX * column / 3
            var cellRight = minX + spanX * (column + 1) / 3
            var cellTop = minY + spanY * row / 3
            var cellBottom = minY + spanY * (row + 1) / 3
            var ageScore = previousVisit < 0 ? recentRegions.length + 1
                                             : recentRegions.length - previousVisit

            for (var attempt = 0; attempt < 10; ++attempt) {
                var x = Math.round(cellLeft + Math.random() * (cellRight - cellLeft))
                var y = Math.round(cellTop + Math.random() * (cellBottom - cellTop))
                x = Math.max(minX, Math.min(maxX, x))
                y = Math.max(minY, Math.min(maxY, y))
                var deltaX = x - currentX
                var deltaY = y - currentY
                var distance = Math.hypot(deltaX, deltaY)
                if (distance < minimumDistance)
                    continue

                var repeatedDestination = false
                for (var recent = 0; recent < recentDestinations.length; ++recent) {
                    var oldPoint = recentDestinations[recent]
                    if (Math.hypot(x - oldPoint.x, y - oldPoint.y) < 170) {
                        repeatedDestination = true
                        break
                    }
                }
                if (repeatedDestination)
                    continue

                var reverseNearTurn = lastTravelDirection !== 0
                        && deltaX * lastTravelDirection < 0
                        && Math.abs(deltaX) < spanX * 0.42
                if (reverseNearTurn && distance < diagonal * 0.48)
                    continue

                var directionPenalty = reverseNearTurn ? 45 : 0
                var score = shortTrip
                        ? ageScore * 3 - distance / diagonal * 60 + Math.random() * 24
                        : ageScore * 28 + Math.min(2, distance / diagonal) * 28
                          + Math.random() * 50 - directionPenalty
                if (score > bestScore) {
                    bestScore = score
                    best = Qt.point(x, y)
                    destinationRegion = region
                }
            }
        }

        if (!best) {
            // Degenerate/small work areas may not satisfy route preferences.
            // Fall back to the safest far cell center that still fits Momo.
            for (var fallbackRegion = 0; fallbackRegion < 9; ++fallbackRegion) {
                var fallbackX = minX + spanX * ((fallbackRegion % 3) + 0.5) / 3
                var fallbackY = minY + spanY * (Math.floor(fallbackRegion / 3) + 0.5) / 3
                var fallbackDistance = Math.hypot(fallbackX - currentX, fallbackY - currentY)
                var fallbackScore = fallbackDistance
                        - (recentRegions.indexOf(fallbackRegion) >= 0 ? diagonal : 0)
                if (!best || fallbackScore > bestScore) {
                    best = Qt.point(fallbackX, fallbackY)
                    bestScore = fallbackScore
                    destinationRegion = fallbackRegion
                }
            }
        }

        return Qt.point(Math.max(minX, Math.min(maxX, Math.round(best.x))),
                        Math.max(minY, Math.min(maxY, Math.round(best.y))))
    }

    function beginMovement() {
        if (!eligible || !sessionActive || Date.now() >= sessionDeadlineMs) {
            updateSchedule()
            return
        }

        var currentX = Number(positionTarget.petX)
        var currentY = Number(positionTarget.petY)
        if (!isFinite(currentX) || !isFinite(currentY)) {
            pauseBeforeNextMove()
            return
        }

        if (correctPositionIfNeeded())
            return

        var destination = chooseDestination(currentX, currentY)
        destinationX = destination.x
        destinationY = destination.y
        if (Math.hypot(destinationX - currentX, destinationY - currentY) < 1) {
            pauseBeforeNextMove()
            return
        }
        var deltaX = destinationX - currentX
        if (deltaX !== 0) {
            walkDirection = deltaX < 0 ? -1 : 1
            lastTravelDirection = walkDirection
        }
        recentRegions = recentRegions.concat([destinationRegion])
        if (recentRegions.length > 9)
            recentRegions = recentRegions.slice(-9)
        recentDestinations = recentDestinations.concat([Qt.point(destinationX, destinationY)])
        if (recentDestinations.length > 5)
            recentDestinations = recentDestinations.slice(-5)

        var distance = Math.hypot(destinationX - currentX, destinationY - currentY)
        moveDurationMs = Math.max(1, Math.round(distance / walkingSpeed * 1000))
        travelAnimation.start()
    }

    Timer {
        id: sessionTimer
        interval: controller.sessionDurationMs
        repeat: false
        onTriggered: {
            controller.sessionActive = false
            pauseTimer.stop()
            travelAnimation.stop()
            cooldownTimer.interval = 30000 + Math.floor(Math.random() * 60001)
            cooldownTimer.restart()
        }
    }

    Timer {
        id: cooldownTimer
        repeat: false
        onTriggered: controller.updateSchedule()
    }

    Timer {
        id: pauseTimer
        repeat: false
        onTriggered: controller.beginMovement()
    }

    ParallelAnimation {
        id: travelAnimation

        NumberAnimation {
            target: controller.positionTarget
            property: "petX"
            to: controller.destinationX
            duration: controller.moveDurationMs
            easing.type: Easing.Linear
        }

        NumberAnimation {
            target: controller.positionTarget
            property: "petY"
            to: controller.destinationY
            duration: controller.moveDurationMs
            easing.type: Easing.Linear
        }

        onStopped: {
            if (controller.geometryCorrection) {
                controller.geometryCorrection = false
                controller.updateSchedule()
                return
            }
            if (controller.eligible && controller.sessionActive)
                controller.pauseBeforeNextMove()
        }
    }
}
