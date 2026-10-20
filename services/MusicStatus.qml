import QtQuick
import Quickshell.Services.Mpris

// Read-only MPRIS view. Selection is sticky while the selected player keeps
// playing, so browser media sessions cannot displace one another on updates.
Item {
    id: status

    visible: false
    width: 0
    height: 0

    property var activePlayer: null
    property var currentTrack: ({
        playerName: "",
        playerService: "",
        trackId: "",
        title: "",
        artist: "",
        playbackStatus: "Stopped"
    })

    readonly property bool playing: activePlayer !== null
            && activePlayer.playbackState === MprisPlaybackState.Playing

    function cleanText(value) {
        return String(value === undefined || value === null ? "" : value).trim()
    }

    function hasUsefulTitle(player) {
        if (!player)
            return false
        var title = cleanText(player.trackTitle)
        var normalized = title.toLowerCase()
        return title.length > 0 && normalized !== "unknown track"
                && normalized !== "no title"
    }

    function candidateOrder(left, right) {
        // Metadata provides a stable tie-break before the bus name. The bus
        // name is only the final deterministic choice; MPRIS has no
        // foreground-player property that can identify the audible session.
        var leftKey = [cleanText(left.identity).toLowerCase(),
                       cleanText(left.trackTitle).toLowerCase(),
                       cleanText(left.trackArtist).toLowerCase(),
                       String(left.dbusName)].join("\u001f")
        var rightKey = [cleanText(right.identity).toLowerCase(),
                        cleanText(right.trackTitle).toLowerCase(),
                        cleanText(right.trackArtist).toLowerCase(),
                        String(right.dbusName)].join("\u001f")
        return leftKey < rightKey ? -1 : leftKey > rightKey ? 1 : 0
    }

    function refreshPlayers() {
        var playingPlayers = []
        for (var i = 0; i < playerRepeater.count; ++i) {
            var entry = playerRepeater.itemAt(i)
            var player = entry ? entry.player : null
            if (player && player.playbackState === MprisPlaybackState.Playing)
                playingPlayers.push(player)
        }

        var selected = null
        // Keep a still-playing player even when its metadata briefly clears.
        // The bubble hides for empty titles, and the next metadata notification
        // refreshes this same player instead of jumping to another browser tab.
        if (activePlayer && playingPlayers.indexOf(activePlayer) >= 0) {
            selected = activePlayer
        } else if (playingPlayers.length > 0) {
            playingPlayers.sort(candidateOrder)
            for (var candidateIndex = 0; candidateIndex < playingPlayers.length;
                 ++candidateIndex) {
                if (hasUsefulTitle(playingPlayers[candidateIndex])) {
                    selected = playingPlayers[candidateIndex]
                    break
                }
            }
        }

        activePlayer = selected

        var snapshot = {
            playerName: selected ? cleanText(selected.identity) : "",
            playerService: selected ? String(selected.dbusName) : "",
            trackId: selected && selected.metadata
                    ? cleanText(selected.metadata["mpris:trackid"]) : "",
            title: selected && hasUsefulTitle(selected)
                    ? cleanText(selected.trackTitle) : "",
            artist: selected ? cleanText(selected.trackArtist) : "",
            playbackStatus: selected ? "Playing" : "Stopped"
        }

        // One object assignment publishes a coherent title/artist/player view
        // after MPRIS's separate property notifications have settled.
        if (currentTrack.playerName !== snapshot.playerName
                || currentTrack.playerService !== snapshot.playerService
                || currentTrack.trackId !== snapshot.trackId
                || currentTrack.title !== snapshot.title
                || currentTrack.artist !== snapshot.artist
                || currentTrack.playbackStatus !== snapshot.playbackStatus)
            currentTrack = snapshot
    }

    Repeater {
        id: playerRepeater
        model: Mpris.players

        delegate: Item {
            id: playerEntry
            required property var modelData
            property var player: modelData

            width: 0
            height: 0
            visible: false

            Connections {
                target: playerEntry.player
                function onPlaybackStateChanged() {
                    Qt.callLater(status.refreshPlayers)
                }
                function onMetadataChanged() {
                    Qt.callLater(status.refreshPlayers)
                }
            }

            Component.onCompleted: Qt.callLater(status.refreshPlayers)
        }

        onItemAdded: Qt.callLater(status.refreshPlayers)
        onItemRemoved: Qt.callLater(status.refreshPlayers)
    }

    Component.onCompleted: Qt.callLater(status.refreshPlayers)
}
