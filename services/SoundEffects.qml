import QtQuick
import QtMultimedia

// One low-latency Qt Multimedia player per cue. All sources are small local WAV
// files; failed audio initialization never blocks visual interaction.
Item {
    id: service

    visible: false
    width: 0
    height: 0

    property bool effectsEnabled: true
    property real effectsVolume: 0.45
    property string pendingEvent: ""
    property string lastEvent: ""
    property double lastEventAt: 0
    property double lastPlaybackAt: 0
    property var lastEventTimes: ({})
    property var players: ({})

    function playerFor(name) {
        return players[name] || null
    }

    function componentFor(name) {
        switch (name) {
        case "headpat": return headpatComponent
        case "pop": return popComponent
        case "happy": return happyComponent
        case "pout": return poutComponent
        case "welcome": return welcomeComponent
        case "goodbye": return goodbyeComponent
        case "task": return taskComponent
        case "timer": return timerComponent
        default: return null
        }
    }

    function stopAll() {
        var names = Object.keys(players)
        for (var i = 0; i < names.length; ++i)
            players[names[i]].stop()
    }

    function play(name) {
        if (!effectsEnabled || effectsVolume <= 0)
            return

        var player = playerFor(name)
        if (!player) {
            var component = componentFor(name)
            if (!component)
                return
            player = component.createObject(service)
            if (!player)
                return
            players[name] = player
        }

        if (player.status === SoundEffect.Error)
            return

        var now = Date.now()
        var previous = Number(lastEventTimes[name] || 0)
        if (now - previous < 320 || now - lastPlaybackAt < 90)
            return

        lastEventTimes[name] = now
        pendingEvent = ""
        if (player.status === SoundEffect.Error)
            return
        if (player.status !== SoundEffect.Ready) {
            pendingEvent = name
            lastEvent = name
            lastEventAt = now
            return
        }

        stopAll()
        player.play()
        lastEvent = name
        lastEventAt = now
        lastPlaybackAt = now
    }

    function handleStatus(name, player) {
        if (pendingEvent !== name)
            return
        if (player.status === SoundEffect.Error || player.status === SoundEffect.Null) {
            pendingEvent = ""
            return
        }
        if (player.status !== SoundEffect.Ready)
            return

        pendingEvent = ""
        if (!effectsEnabled || effectsVolume <= 0 || Date.now() - lastEventAt > 1200)
            return
        stopAll()
        player.play()
        lastPlaybackAt = Date.now()
    }

    onEffectsEnabledChanged: {
        if (!effectsEnabled) {
            pendingEvent = ""
            stopAll()
        }
    }

    Component {
        id: headpatComponent
        SoundEffect {
            id: effect
            source: Qt.resolvedUrl("../assets/sounds/headpat.wav")
            volume: service.effectsVolume
            onStatusChanged: service.handleStatus("headpat", effect)
        }
    }
    Component {
        id: popComponent
        SoundEffect {
            id: effect
            source: Qt.resolvedUrl("../assets/sounds/pop.wav")
            volume: service.effectsVolume
            onStatusChanged: service.handleStatus("pop", effect)
        }
    }
    Component {
        id: happyComponent
        SoundEffect {
            id: effect
            source: Qt.resolvedUrl("../assets/sounds/happy.wav")
            volume: service.effectsVolume
            onStatusChanged: service.handleStatus("happy", effect)
        }
    }
    Component {
        id: poutComponent
        SoundEffect {
            id: effect
            source: Qt.resolvedUrl("../assets/sounds/pout.wav")
            volume: service.effectsVolume
            onStatusChanged: service.handleStatus("pout", effect)
        }
    }
    Component {
        id: welcomeComponent
        SoundEffect {
            id: effect
            source: Qt.resolvedUrl("../assets/sounds/welcome.wav")
            volume: service.effectsVolume
            onStatusChanged: service.handleStatus("welcome", effect)
        }
    }
    Component {
        id: goodbyeComponent
        SoundEffect {
            id: effect
            source: Qt.resolvedUrl("../assets/sounds/goodbye.wav")
            volume: service.effectsVolume
            onStatusChanged: service.handleStatus("goodbye", effect)
        }
    }
    Component {
        id: taskComponent
        SoundEffect {
            id: effect
            source: Qt.resolvedUrl("../assets/sounds/task-complete.wav")
            volume: service.effectsVolume
            onStatusChanged: service.handleStatus("task", effect)
        }
    }
    Component {
        id: timerComponent
        SoundEffect {
            id: effect
            source: Qt.resolvedUrl("../assets/sounds/timer-complete.wav")
            volume: service.effectsVolume
            onStatusChanged: service.handleStatus("timer", effect)
        }
    }
}
