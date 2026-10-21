import QtQuick

// Owns the small, explicit local journal and its optional ambient callbacks.
// No desktop activity or raw dialogue history is collected here.
Item {
    id: controller

    visible: false
    width: 0
    height: 0

    property var settingsStore
    property var records: []
    property bool storageAvailable: true
    property string storageWarning: ""
    property bool callbacksEnabled: false
    property bool callbackEligible: false
    property int idSequence: 0
    readonly property int callbackCooldownMs: 45 * 60 * 1000
    readonly property var newestFirst: records.slice().sort(function (a, b) {
        return b.createdAt - a.createdAt || String(b.id).localeCompare(String(a.id))
    })

    signal callbackRequested(var memory)

    function allowedCategory(category) {
        return ["productivity", "focus", "bond", "personal"].indexOf(category) >= 0
    }

    function validateRecord(raw) {
        if (!raw || typeof raw !== "object" || Array.isArray(raw))
            return null
        var id = String(raw.id || "").trim()
        var category = String(raw.category || "")
        var title = String(raw.title || "").trim().slice(0, 90)
        var description = String(raw.description || "").trim().slice(0, 240)
        var createdAt = Number(raw.createdAt)
        if (!id || id.length > 100 || !allowedCategory(category) || !title
                || !isFinite(createdAt) || createdAt <= 0)
            return null
        var sourceEventId = String(raw.sourceEventId || "").trim().slice(0, 140)
        return {
            id: id,
            createdAt: Math.floor(createdAt),
            category: category,
            title: title,
            description: description,
            sourceEventId: sourceEventId
        }
    }

    function load() {
        if (!settingsStore) {
            storageAvailable = false
            storageWarning = "Memory storage is unavailable. No moments were changed."
            return false
        }

        var rawText = String(settingsStore.memoriesJson || "")
        var parsed
        try {
            parsed = JSON.parse(rawText)
        } catch (error) {
            storageAvailable = false
            storageWarning = "Saved moments could not be read. Nothing was changed."
            records = []
            return false
        }

        var sourceRecords
        if (Array.isArray(parsed)) {
            // Early development payloads used a bare array.
            sourceRecords = parsed
        } else if (parsed && typeof parsed === "object"
                   && Array.isArray(parsed.records)
                   && (parsed.version === undefined || parsed.version === 0
                       || parsed.version === 1)) {
            sourceRecords = parsed.records
        } else {
            storageAvailable = false
            storageWarning = "Saved moments use an unknown format. Nothing was changed."
            records = []
            return false
        }

        var restored = []
        var ids = Object.create(null)
        var sources = Object.create(null)
        for (var i = 0; i < sourceRecords.length; ++i) {
            var memory = validateRecord(sourceRecords[i])
            if (!memory || ids[memory.id]
                    || (memory.sourceEventId && sources[memory.sourceEventId])) {
                storageAvailable = false
                storageWarning = "Saved moments contain an invalid or duplicate record. Nothing was changed."
                records = restored
                return false
            }
            ids[memory.id] = true
            if (memory.sourceEventId)
                sources[memory.sourceEventId] = true
            restored.push(memory)
        }

        storageAvailable = true
        storageWarning = ""
        records = restored
        return true
    }

    function hasSourceEvent(sourceEventId) {
        var key = String(sourceEventId || "")
        if (!key)
            return false
        for (var i = 0; i < records.length; ++i) {
            if (records[i].sourceEventId === key)
                return true
        }
        return false
    }

    function persistRecords(nextRecords) {
        if (!storageAvailable || !settingsStore) {
            storageWarning = "Memory storage is unavailable. No moments were changed."
            return false
        }

        var payload
        var previousPayload = String(settingsStore.memoriesJson || "")
        try {
            payload = JSON.stringify({ version: 1, records: nextRecords })
            settingsStore.memoriesJson = payload
            if (String(settingsStore.memoriesJson || "") !== payload)
                throw new Error("Saved moments could not be verified.")
        } catch (error) {
            try {
                settingsStore.memoriesJson = previousPayload
            } catch (restoreError) {
                // Keep the original warning; the saved payload is never cleared intentionally.
            }
            storageWarning = "Saved moments could not be written. No moments were changed."
            return false
        }

        storageWarning = ""
        return true
    }

    function addMemory(category, titleValue, descriptionValue, sourceEventIdValue) {
        if (!storageAvailable)
            return { ok: false, message: storageWarning }
        var categoryValue = String(category || "")
        var title = String(titleValue || "").trim().slice(0, 90)
        var description = String(descriptionValue || "").trim().slice(0, 240)
        var sourceEventId = String(sourceEventIdValue || "").trim().slice(0, 140)
        if (!allowedCategory(categoryValue) || !title)
            return { ok: false, message: "Add a short title for this moment." }
        if (sourceEventId && hasSourceEvent(sourceEventId))
            return { ok: true, duplicate: true, message: "" }
        if (records.length >= 500)
            return { ok: false, message: "Your memory shelf is full. Delete a moment to make room." }

        var id = ""
        do {
            id = "memory-" + Date.now() + "-" + (++idSequence)
        } while (records.some(function (item) { return item.id === id }))
        var memory = {
            id: id,
            createdAt: Date.now(),
            category: categoryValue,
            title: title,
            description: description,
            sourceEventId: sourceEventId
        }
        var nextRecords = records.concat([memory])
        if (!persistRecords(nextRecords))
            return { ok: false, message: storageWarning }
        records = nextRecords
        return { ok: true, duplicate: false, message: "" }
    }

    function removeMemory(memoryId) {
        if (!storageAvailable)
            return false
        var next = records.filter(function (memory) {
            return memory.id !== String(memoryId)
        })
        if (next.length === records.length)
            return false
        if (!persistRecords(next))
            return false
        records = next
        return true
    }

    function clearAll() {
        if (!storageAvailable)
            return false
        if (!persistRecords([]))
            return false
        records = []
        return true
    }

    function lastCallbackAt() {
        var text = String(settingsStore ? settingsStore.lastMemoryCallbackAtMs : "")
        if (!/^[0-9]+$/.test(text))
            return 0
        var value = Number(text)
        return isFinite(value) && value > 0 ? Math.min(value, Date.now()) : 0
    }

    function scheduleCallbacks() {
        if (!callbacksEnabled || !callbackEligible || records.length === 0
                || !storageAvailable) {
            callbackTimer.stop()
            return
        }
        if (callbackTimer.running)
            return
        var remainingCooldown = lastCallbackAt() + callbackCooldownMs - Date.now()
        callbackTimer.interval = remainingCooldown > 0
                ? remainingCooldown
                : 20 * 60 * 1000 + Math.floor(Math.random() * 15 * 60 * 1000)
        callbackTimer.start()
    }

    function offerCallback() {
        if (!callbacksEnabled || !callbackEligible || records.length === 0)
            return
        var lastId = String(settingsStore.lastMemoryCallbackId || "")
        var candidates = records.filter(function (memory) {
            return records.length === 1 || memory.id !== lastId
        })
        if (candidates.length === 0) {
            callbackTimer.interval = callbackCooldownMs
            callbackTimer.start()
            return
        }
        var memory = candidates[Math.floor(Math.random() * candidates.length)]
        callbackRequested(memory)
    }

    function markCallbackShown(memoryId) {
        if (!settingsStore)
            return
        settingsStore.lastMemoryCallbackId = String(memoryId)
        settingsStore.lastMemoryCallbackAtMs = String(Date.now())
        scheduleCallbacks()
    }

    function retryCallback() {
        callbackTimer.interval = 5 * 60 * 1000
        callbackTimer.start()
    }

    onCallbacksEnabledChanged: scheduleCallbacks()
    onCallbackEligibleChanged: scheduleCallbacks()
    onRecordsChanged: scheduleCallbacks()

    Timer {
        id: callbackTimer
        repeat: false
        onTriggered: controller.offerCallback()
    }

    Component.onCompleted: {
        controller.load()
        Qt.callLater(controller.scheduleCallbacks)
    }
    Component.onDestruction: callbackTimer.stop()
}
