import QtQuick

Item {
    id: character

    width: 270
    height: 320

    property string expression: "idle"
    property real sizeScale: 1.0
    property bool reducedMotion: false
    property int reactionId: 0
    property bool walking: false
    property bool roamingWalking: false
    property int walkDirection: 1
    property real roamingSpeed: 75
    // Pointer coordinates are local to the moving pet item. The shell supplies
    // the item's displacement so the drag offset remains in screen-local units.
    property real dragItemOffsetX: 0
    property real dragItemOffsetY: 0
    property bool dragging: false
    property bool shuttingDown: false
    property bool musicActive: false
    // Face bounds are in this item's coordinates, based on the shared fitted
    // 216x288 expression sprite. They let popups attach to Momo, not the screen.
    readonly property rect faceBounds: Qt.rect(width * 0.36, height * 0.35,
                                                width * 0.28, height * 0.18)
    readonly property real visualOffsetY: bob.y
    readonly property bool pointerHovered: interactionArea.containsMouse
    readonly property bool pointerPressed: interactionArea.pressed
    readonly property Item pointerHitArea: interactionArea
    readonly property bool walkAnimationActive: walking || roamingWalking
    readonly property int walkFrameInterval: roamingWalking && roamingSpeed > 0
            ? Math.round(8500 / roamingSpeed) : 120
    property int walkFrameIndex: 0
    readonly property var expressionImagePaths: ({
        idle: Qt.resolvedUrl("../assets/expressions/idle.png"),
        blink: Qt.resolvedUrl("../assets/expressions/idle-blink.png"),
        happy: Qt.resolvedUrl("../assets/expressions/happy.png"),
        pout: Qt.resolvedUrl("../assets/expressions/pout.png"),
        sleepy: Qt.resolvedUrl("../assets/expressions/sleepy.png"),
        curious: Qt.resolvedUrl("../assets/expressions/curious.png"),
        affectionate: Qt.resolvedUrl("../assets/expressions/affectionate.png")
    })
    readonly property string expressionImageSource: expression === "headpat"
            ? expressionImagePaths.affectionate
            : expressionImagePaths[expression] || ""

    signal clicked()
    signal pointerEntered()
    signal contextRequested(real x, real y)
    signal dragOffsetChanged(real offsetX, real offsetY)
    signal dragStarted()
    signal shakeDetected()
    signal upwardDragReleased()
    signal dragFinished()

    // The existing 270x320 drawing and hit-test geometry stays fixed. Scaling
    // around the feet keeps the character grounded as its window resizes.
    transformOrigin: Item.Bottom
    scale: sizeScale
    property real reactionScale: 1.0
    Behavior on reactionScale {
        NumberAnimation {
            duration: character.reducedMotion ? 0 : 180
            easing.type: Easing.OutCubic
        }
    }
    transform: Scale {
        origin.x: character.width / 2
        origin.y: character.height / 2
        xScale: character.reactionScale
        yScale: character.reactionScale
    }

    Component.onCompleted:
        reactionScale = expression === "happy" || expression === "headpat" ? 1.025 : 1.0

    Item {
        id: bob
        width: parent.width
        height: parent.height

        // Scale only vertically, around the feet, so breathing does not move
        // the character's ground anchor or change its horizontal silhouette.
        transform: Scale {
            id: breathingScale
            origin.x: bob.width / 2
            origin.y: bob.height
            yScale: 1
        }

        ParallelAnimation {
            id: idleMotion
            loops: Animation.Infinite
            running: !character.walkAnimationActive && !character.dragging
                     && !character.reducedMotion
                     && (character.expression === "idle"
                         || character.expression === "blink")
            onStopped: {
                if (!character.dragging) {
                    bob.y = 0
                    breathingScale.yScale = 1
                }
            }

            SequentialAnimation {
                NumberAnimation {
                    target: bob
                    property: "y"
                    to: -2
                    duration: 2200
                    easing.type: Easing.InOutSine
                }
                NumberAnimation {
                    target: bob
                    property: "y"
                    to: 0
                    duration: 2200
                    easing.type: Easing.InOutSine
                }
            }

            SequentialAnimation {
                NumberAnimation {
                    target: breathingScale
                    property: "yScale"
                    to: 1.006
                    duration: 1800
                    easing.type: Easing.InOutSine
                }
                NumberAnimation {
                    target: breathingScale
                    property: "yScale"
                    to: 1
                    duration: 1800
                    easing.type: Easing.InOutSine
                }
            }
        }

        SequentialAnimation {
            id: happyBounce
            loops: 4
            running: !character.walkAnimationActive && !character.dragging
                     && !character.reducedMotion
                     && (character.expression === "happy" || character.expression === "headpat")
            onStopped: bob.y = 0
            NumberAnimation {
                target: bob
                property: "y"
                to: -9
                duration: 130
                easing.type: Easing.OutQuad
            }
            NumberAnimation {
                target: bob
                property: "y"
                to: 0
                duration: 210
                easing.type: Easing.OutBounce
            }
        }
    }

    // These decorative glyphs are independent of the expression image and
    // never write to the body bob used by breathing and reaction animations.
    Repeater {
        model: [
            { glyph: "♪", x: 205, y: 79, delay: 0 },
            { glyph: "♫", x: 31, y: 105, delay: 500 },
            { glyph: "♪", x: 220, y: 139, delay: 950 }
        ]

        delegate: Item {
            id: note
            required property var modelData
            property real homeY: modelData.y

            x: modelData.x
            y: homeY
            width: 20
            height: 22
            visible: character.musicActive
            z: 2

            Text {
                anchors.centerIn: parent
                text: note.modelData.glyph
                color: "#b87575"
                font.pixelSize: 17
                font.bold: true
            }

            SequentialAnimation {
                running: character.musicActive && !character.reducedMotion
                         && !character.walkAnimationActive && !character.dragging
                         && !character.shuttingDown
                loops: Animation.Infinite
                onStopped: {
                    note.y = note.homeY
                    note.opacity = 0.72
                }
                PauseAnimation { duration: note.modelData.delay }
                ParallelAnimation {
                    NumberAnimation {
                        target: note
                        property: "y"
                        to: note.homeY - 12
                        duration: 850
                        easing.type: Easing.InOutSine
                    }
                    NumberAnimation {
                        target: note
                        property: "opacity"
                        to: 0.25
                        duration: 850
                        easing.type: Easing.InOutSine
                    }
                }
                ParallelAnimation {
                    NumberAnimation {
                        target: note
                        property: "y"
                        to: note.homeY - 25
                        duration: 1000
                        easing.type: Easing.InOutSine
                    }
                    NumberAnimation {
                        target: note
                        property: "opacity"
                        to: 0
                        duration: 1000
                        easing.type: Easing.InOutSine
                    }
                }
                ScriptAction { script: { note.y = note.homeY; note.opacity = 0.8 } }
            }
        }
    }

    onReactionIdChanged: {
        if (!walkAnimationActive && !reducedMotion
                && (expression === "happy" || expression === "headpat"))
            happyBounce.restart()
    }

    Canvas {
        id: art
        anchors.fill: bob
        visible: !walkArt.visible && !expressionArt.visible
        renderTarget: Canvas.FramebufferObject
        antialiasing: true

        function setStyle(context, fill, stroke, lineWidth) {
            context.fillStyle = fill
            context.strokeStyle = stroke || "#633c37"
            context.lineWidth = lineWidth || 3
            context.lineJoin = "round"
            context.lineCap = "round"
        }

        function drawEllipse(context, x, y, radiusX, radiusY, fill, stroke, lineWidth) {
            context.beginPath()
            context.ellipse(x, y, radiusX, radiusY, 0, 0, Math.PI * 2)
            setStyle(context, fill, stroke, lineWidth)
            context.fill()
            if (stroke)
                context.stroke()
        }

        function drawBody(context) {
            // Soft ground shadow and tiny body.
            drawEllipse(context, 135, 302, 69, 10, "rgba(92,58,50,0.16)")

            // Sleeves and hoodie body.
            context.beginPath()
            context.moveTo(93, 205)
            context.bezierCurveTo(72, 206, 65, 222, 68, 247)
            context.lineTo(82, 260)
            context.lineTo(96, 241)
            context.lineTo(100, 224)
            setStyle(context, "#f4c8b4", "#744a41", 3)
            context.fill()
            context.stroke()

            context.beginPath()
            context.moveTo(177, 205)
            context.bezierCurveTo(198, 206, 205, 222, 202, 247)
            context.lineTo(188, 260)
            context.lineTo(174, 241)
            context.lineTo(170, 224)
            context.fill()
            context.stroke()

            context.beginPath()
            context.moveTo(94, 198)
            context.quadraticCurveTo(135, 185, 176, 198)
            context.lineTo(187, 281)
            context.quadraticCurveTo(136, 300, 83, 281)
            context.closePath()
            setStyle(context, "#ffe0ca", "#744a41", 3)
            context.fill()
            context.stroke()
        }

        function drawHood(context) {
            // Oversized hood and pointed cat ears.
            context.beginPath()
            context.moveTo(65, 118)
            context.lineTo(57, 48)
            context.quadraticCurveTo(58, 38, 69, 44)
            context.lineTo(96, 65)
            context.quadraticCurveTo(135, 50, 174, 65)
            context.lineTo(201, 44)
            context.quadraticCurveTo(212, 38, 213, 49)
            context.lineTo(205, 119)
            context.quadraticCurveTo(211, 179, 185, 210)
            context.lineTo(85, 210)
            context.quadraticCurveTo(59, 177, 65, 118)
            context.closePath()
            setStyle(context, "#ffe7d5", "#784d43", 4)
            context.fill()
            context.stroke()

            context.beginPath()
            context.moveTo(70, 55)
            context.lineTo(91, 72)
            context.lineTo(73, 103)
            context.closePath()
            context.fillStyle = "#e9a99c"
            context.fill()

            context.beginPath()
            context.moveTo(200, 55)
            context.lineTo(180, 72)
            context.lineTo(197, 103)
            context.closePath()
            context.fill()
        }

        function drawHair(context) {
            // Bob silhouette behind the face.
            context.beginPath()
            context.moveTo(76, 103)
            context.quadraticCurveTo(76, 52, 133, 55)
            context.quadraticCurveTo(193, 53, 195, 109)
            context.lineTo(190, 169)
            context.quadraticCurveTo(181, 197, 161, 179)
            context.lineTo(151, 145)
            context.quadraticCurveTo(132, 165, 115, 145)
            context.quadraticCurveTo(97, 176, 79, 179)
            context.closePath()
            setStyle(context, "#754b40", "#4d302d", 4)
            context.fill()
            context.stroke()

            // Face.
            context.beginPath()
            context.moveTo(84, 105)
            context.quadraticCurveTo(135, 77, 186, 105)
            context.lineTo(183, 153)
            context.quadraticCurveTo(177, 193, 135, 197)
            context.quadraticCurveTo(92, 193, 86, 153)
            context.closePath()
            setStyle(context, "#ffdfc9", "#543633", 2.5)
            context.fill()
            context.stroke()

            // Soft bangs and hair highlights.
            context.beginPath()
            context.moveTo(78, 107)
            context.quadraticCurveTo(96, 66, 137, 69)
            context.quadraticCurveTo(177, 69, 193, 105)
            context.quadraticCurveTo(173, 93, 157, 102)
            context.quadraticCurveTo(146, 109, 141, 122)
            context.quadraticCurveTo(127, 106, 117, 111)
            context.quadraticCurveTo(101, 116, 91, 132)
            context.lineTo(82, 151)
            context.closePath()
            setStyle(context, "#805348", "#4d302d", 3)
            context.fill()
            context.stroke()

            context.beginPath()
            context.moveTo(94, 92)
            context.quadraticCurveTo(117, 74, 137, 77)
            context.strokeStyle = "#a16e5d"
            context.lineWidth = 4
            context.stroke()

            context.beginPath()
            context.moveTo(169, 88)
            context.quadraticCurveTo(186, 110, 181, 139)
            context.strokeStyle = "#a16e5d"
            context.lineWidth = 3
            context.stroke()
        }

        function drawEye(context, x, closed) {
            if (closed) {
                context.beginPath()
                context.moveTo(x - 9, 146)
                context.quadraticCurveTo(x, 153, x + 9, 146)
                context.strokeStyle = "#503633"
                context.lineWidth = 3
                context.stroke()
                return
            }

            drawEllipse(context, x, 141, 8, 12, "#5c3b37")
            drawEllipse(context, x - 2, 136, 2.7, 4, "#fff3e7")
            drawEllipse(context, x + 3, 146, 1.8, 2.3, "#d99783")
        }

        function drawExpression(context, expressionName) {
            var blushOpacity = expressionName === "headpat" ? 0.92
                    : expressionName === "happy" ? 0.78 : 0.48
            drawEllipse(context, 101, 157, 12, 6, "rgba(236,132,129," + blushOpacity + ")")
            drawEllipse(context, 169, 157, 12, 6, "rgba(236,132,129," + blushOpacity + ")")

            var eyesClosed = expressionName === "blink" || expressionName === "sleepy"
            if (expressionName === "happy" || expressionName === "headpat") {
                [99, 171].forEach(function (x) {
                    context.beginPath()
                    context.moveTo(x - 10, 145)
                    context.quadraticCurveTo(x, 133, x + 10, 145)
                    context.strokeStyle = "#503633"
                    context.lineWidth = 3.5
                    context.stroke()
                })
            } else if (expressionName === "pout") {
                drawEye(context, 99, false)
                drawEye(context, 171, false)
                context.beginPath()
                context.moveTo(90, 129)
                context.lineTo(105, 132)
                context.moveTo(164, 132)
                context.lineTo(179, 129)
                context.strokeStyle = "#69423c"
                context.lineWidth = 3
                context.stroke()
            } else {
                drawEye(context, 99, eyesClosed)
                drawEye(context, 171, eyesClosed)
            }

            if (expressionName === "pout") {
                context.beginPath()
                context.moveTo(128, 173)
                context.quadraticCurveTo(135, 166, 142, 173)
                context.quadraticCurveTo(135, 180, 128, 173)
                context.fillStyle = "#a95f62"
                context.fill()
            } else if (expressionName === "happy" || expressionName === "headpat") {
                context.beginPath()
                context.moveTo(128, 168)
                context.quadraticCurveTo(135, 164, 142, 168)
                context.quadraticCurveTo(135, 185, 128, 168)
                context.fillStyle = "#9e5a58"
                context.fill()
            } else {
                context.beginPath()
                context.moveTo(131, 171)
                context.quadraticCurveTo(135, 175, 139, 171)
                context.strokeStyle = "#9e5a58"
                context.lineWidth = 2.5
                context.stroke()
            }

            if (expressionName === "headpat") {
                context.font = "bold 22px sans-serif"
                context.fillStyle = "#e8a56e"
                context.fillText("✦", 205, 82)
                context.fillText("♡", 42, 104)
            }
        }

        function drawHoodieDetails(context) {
            context.beginPath()
            context.moveTo(108, 239)
            context.quadraticCurveTo(135, 249, 162, 239)
            context.lineTo(166, 264)
            context.quadraticCurveTo(135, 275, 104, 264)
            context.closePath()
            context.strokeStyle = "#e5b59f"
            context.lineWidth = 2.5
            context.stroke()

            context.beginPath()
            context.moveTo(116, 205)
            context.lineTo(120, 230)
            context.moveTo(154, 205)
            context.lineTo(150, 230)
            context.strokeStyle = "#c9897d"
            context.lineWidth = 2
            context.stroke()

            drawEllipse(context, 120, 232, 4, 5, "#f4c8b4", "#c9897d", 1.5)
            drawEllipse(context, 150, 232, 4, 5, "#f4c8b4", "#c9897d", 1.5)
            drawEllipse(context, 77, 249, 12, 8, "#ffe0ca", "#744a41", 2)
            drawEllipse(context, 193, 249, 12, 8, "#ffe0ca", "#744a41", 2)
            drawEllipse(context, 116, 290, 15, 9, "#f7d2bf", "#744a41", 2)
            drawEllipse(context, 154, 290, 15, 9, "#f7d2bf", "#744a41", 2)
        }

        onPaint: {
            var context = getContext("2d")
            context.reset()
            context.clearRect(0, 0, width, height)
            context.save()
            context.scale(width / 270, height / 320)

            drawBody(context)
            drawHood(context)
            drawHair(context)
            drawExpression(context, character.expression)
            drawHoodieDetails(context)

            context.restore()
        }
    }

    // Expressions with validated PNGs use these same display bounds. States
    // without artwork, such as blink, continue to use the Canvas below/above.
    Image {
        id: expressionArt
        width: 216
        height: 288
        anchors.horizontalCenter: bob.horizontalCenter
        anchors.bottom: bob.bottom
        anchors.bottomMargin: 4
        visible: !walkArt.visible && character.expressionImageSource !== ""
        source: character.expressionImageSource
        fillMode: Image.PreserveAspectFit
        horizontalAlignment: Image.AlignHCenter
        verticalAlignment: Image.AlignBottom
        smooth: true
        cache: true
    }

    // The walk artwork is a separate renderer. The existing Canvas remains
    // responsible for the expression poses whenever the preview is stopped.
    Image {
        id: walkArt
        width: 216
        height: 288
        anchors.horizontalCenter: bob.horizontalCenter
        anchors.bottom: bob.bottom
        anchors.bottomMargin: 4
        visible: character.walkAnimationActive && !character.reducedMotion
        source: Qt.resolvedUrl("../assets/walk/frames/frame_"
                               + ("0" + character.walkFrameIndex).slice(-2) + ".png")
        mirror: character.walkDirection < 0
        fillMode: Image.PreserveAspectFit
        horizontalAlignment: Image.AlignHCenter
        verticalAlignment: Image.AlignBottom
        smooth: true
        cache: true
    }

    // Sleep glyphs share the character's local coordinates, so they follow
    // Momo when the pet window moves and disappear with higher-priority states.
    Item {
        id: sleepEffect
        anchors.fill: character
        visible: character.expression === "sleepy" && !character.walkAnimationActive
                 && !character.dragging && !character.shuttingDown

        Repeater {
            model: [
                { glyph: "Z", xFactor: 0.68, y: 22, size: 18, delay: 0 },
                { glyph: "z", xFactor: 0.77, y: 16, size: 15, delay: 700 },
                { glyph: "z", xFactor: 0.86, y: 24, size: 12, delay: 1400 }
            ]

            delegate: Text {
                id: sleepGlyph
                required property var modelData

                property real animatedOpacity: 0
                readonly property real restingY: modelData.y

                text: modelData.glyph
                x: character.width * modelData.xFactor - width / 2
                y: restingY
                opacity: character.reducedMotion ? 0.72 : animatedOpacity
                color: "#98716d"
                font.pixelSize: modelData.size
                font.bold: true
                visible: sleepEffect.visible

                SequentialAnimation {
                    id: floatGlyph
                    running: sleepEffect.visible && !character.reducedMotion
                    loops: Animation.Infinite

                    PauseAnimation { duration: sleepGlyph.modelData.delay }
                    ParallelAnimation {
                        NumberAnimation {
                            target: sleepGlyph
                            property: "y"
                            from: sleepGlyph.restingY
                            to: sleepGlyph.restingY - 18
                            duration: 1800
                            easing.type: Easing.OutSine
                        }
                        NumberAnimation {
                            target: sleepGlyph
                            property: "animatedOpacity"
                            from: 0.78
                            to: 0
                            duration: 1800
                            easing.type: Easing.InOutSine
                        }
                    }
                    PropertyAction {
                        target: sleepGlyph
                        property: "y"
                        value: sleepGlyph.restingY
                    }
                    PropertyAction {
                        target: sleepGlyph
                        property: "animatedOpacity"
                        value: 0
                    }
                    PauseAnimation { duration: 1800 - sleepGlyph.modelData.delay }

                    onStopped: {
                        sleepGlyph.y = sleepGlyph.restingY
                        sleepGlyph.animatedOpacity = 0
                    }
                }
            }
        }
    }

    Timer {
        id: walkFrameTimer
        interval: character.walkFrameInterval
        repeat: true
        running: character.walkAnimationActive && !character.reducedMotion
        onTriggered: character.walkFrameIndex = (character.walkFrameIndex + 1) % 8
    }

    onWalkAnimationActiveChanged: {
        if (!walkAnimationActive)
            walkFrameIndex = 0
    }

    onReducedMotionChanged: {
        if (reducedMotion)
            walking = false
    }

    MouseArea {
        id: interactionArea
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        hoverEnabled: true

        // The hit box follows the visible hood/body bounds instead of the
        // character's full transparent 270 by 320 drawing canvas.
        x: 53
        y: 36
        width: 166
        height: 276

        property int pressedButton: Qt.NoButton
        property real pressItemX: 0
        property real pressItemY: 0
        property real lastPointerOffsetX: 0
        property real lastPointerOffsetY: 0
        property bool dragged: false
        property real dragStartedAtMs: 0
        property real shakeDistance: 0
        property int shakeReversals: 0
        property real lastShakeUnitX: 0
        property real lastShakeUnitY: 0
        property real lastShakeDirectionAtMs: 0
        property bool hasShakeDirection: false
        property bool shakeDetectedDuringDrag: false
        property real lastShakeAtMs: 0
        property var shakeSamples: []

        function resetShakeTracking() {
            dragStartedAtMs = Date.now()
            shakeDistance = 0
            shakeReversals = 0
            lastShakeUnitX = 0
            lastShakeUnitY = 0
            lastShakeDirectionAtMs = 0
            hasShakeDirection = false
            shakeDetectedDuringDrag = false
            shakeSamples = []
        }

        function trackShakeStep(deltaX, deltaY) {
            if (!dragged || shakeDetectedDuringDrag)
                return

            var now = Date.now()
            var stepLength = Math.hypot(deltaX, deltaY)
            if (stepLength < 1)
                return

            var unitX = deltaX / stepLength
            var unitY = deltaY / stepLength
            if (hasShakeDirection && now - lastShakeDirectionAtMs > 1200) {
                hasShakeDirection = false
                shakeReversals = 0
            }
            var reversed = false
            if (stepLength >= 16) {
                if (hasShakeDirection
                        && unitX * lastShakeUnitX + unitY * lastShakeUnitY < -0.35)
                    reversed = true
                lastShakeUnitX = unitX
                lastShakeUnitY = unitY
                lastShakeDirectionAtMs = now
                hasShakeDirection = true
            }

            shakeSamples.push({ time: now, distance: stepLength, reversed: reversed })
            while (shakeSamples.length > 0 && now - shakeSamples[0].time > 1200)
                shakeSamples.shift()

            shakeDistance = 0
            shakeReversals = 0
            for (var i = 0; i < shakeSamples.length; ++i) {
                shakeDistance += shakeSamples[i].distance
                if (shakeSamples[i].reversed)
                    shakeReversals += 1
            }

            var elapsed = now - shakeSamples[0].time
            var speed = elapsed > 0 ? shakeDistance * 1000 / elapsed : 0
            if (now - lastShakeAtMs >= 10000 && shakeReversals >= 3
                    && shakeDistance >= 220 && elapsed <= 1200 && speed >= 220) {
                shakeDetectedDuringDrag = true
                lastShakeAtMs = now
                character.shakeDetected()
            }
        }

        onEntered: character.pointerEntered()

        onPressed: function (mouse) {
            if (mouse.button !== Qt.LeftButton && mouse.button !== Qt.RightButton) {
                mouse.accepted = false
                return
            }

            mouse.accepted = true
            pressedButton = mouse.button
            dragged = false
            if (mouse.button === Qt.LeftButton) {
                resetShakeTracking()
                var windowPoint = interactionArea.mapToItem(character.parent, mouse.x, mouse.y)
                pressItemX = windowPoint.x
                pressItemY = windowPoint.y
                lastPointerOffsetX = 0
                lastPointerOffsetY = 0
            }
        }

        onPositionChanged: function (mouse) {
            if (pressedButton !== Qt.LeftButton)
                return

            var windowPoint = interactionArea.mapToItem(character.parent, mouse.x, mouse.y)
            var totalX = windowPoint.x - pressItemX
            var totalY = windowPoint.y - pressItemY

            if (!dragged && Math.hypot(totalX, totalY) > 7) {
                dragged = true
                character.dragging = true
                character.dragStarted()
                totalX = windowPoint.x - pressItemX + character.dragItemOffsetX
                totalY = windowPoint.y - pressItemY + character.dragItemOffsetY
                trackShakeStep(totalX - lastPointerOffsetX,
                               totalY - lastPointerOffsetY)
                character.dragOffsetChanged(totalX, totalY)
            } else if (dragged) {
                totalX += character.dragItemOffsetX
                totalY += character.dragItemOffsetY
                trackShakeStep(totalX - lastPointerOffsetX,
                               totalY - lastPointerOffsetY)
                character.dragOffsetChanged(totalX, totalY)
            }

            lastPointerOffsetX = totalX
            lastPointerOffsetY = totalY
        }

        onReleased: function (mouse) {
            mouse.accepted = true
            if (mouse.button !== pressedButton)
                return

            if (mouse.button === Qt.RightButton && !dragged) {
                character.walking = false
                character.contextRequested(mouse.x + interactionArea.x,
                                           mouse.y + interactionArea.y)
            } else if (mouse.button === Qt.LeftButton && dragged) {
                character.walking = false
                var releasePoint = interactionArea.mapToItem(character.parent, mouse.x, mouse.y)
                var releaseOffsetY = releasePoint.y - pressItemY
                        + character.dragItemOffsetY
                character.dragOffsetChanged(releasePoint.x - pressItemX
                                            + character.dragItemOffsetX,
                                            releaseOffsetY)
                if (!shakeDetectedDuringDrag
                        && releaseOffsetY < -110)
                    character.upwardDragReleased()
                character.dragFinished()
            } else if (mouse.button === Qt.LeftButton) {
                character.walking = false
                character.clicked()
            }

            pressedButton = Qt.NoButton
            dragged = false
            character.dragging = false
            shakeSamples = []
        }

        onCanceled: {
            if (pressedButton === Qt.LeftButton && dragged)
                character.dragFinished()
            pressedButton = Qt.NoButton
            dragged = false
            character.dragging = false
        }
    }

    onExpressionChanged: {
        reactionScale = expression === "happy" || expression === "headpat" ? 1.025 : 1.0
        art.requestPaint()
    }
}
