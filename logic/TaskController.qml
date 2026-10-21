import QtQuick

// Local task data is serialized through the existing QtCore.Settings store.
// Every read is validated before it reaches the UI.
Item {
    id: controller

    visible: false
    width: 0
    height: 0

    property var settingsStore
    property var tasks: []
    property string storageWarning: ""
    property int idCounter: 0
    property int clockRevision: 0
    readonly property string currentDateKey: {
        var revision = clockRevision
        return todayKey()
    }

    readonly property int completedCount: {
        var count = 0
        for (var i = 0; i < tasks.length; ++i) {
            if (tasks[i].completed)
                count += 1
        }
        return count
    }
    readonly property int activeCount: tasks.length - completedCount
    readonly property real progress: tasks.length > 0 ? completedCount / tasks.length : 0
    readonly property var completedTasks: tasks.filter(function (task) {
        return task.completed
    }).sort(function (a, b) { return b.completedAt - a.completedAt })
    readonly property var expiredTasks: {
        var revision = clockRevision
        return tasks.filter(function (task) {
            return !task.completed && controller.isExpired(task)
        }).sort(function (a, b) {
            return controller.expirationTime(b) - controller.expirationTime(a)
        })
    }

    signal taskCompleted(string title)

    function normalizeDueInput(value) {
        var text = String(value || "").trim()
        if (!text)
            return { valid: true, value: "" }

        var match = /^(\d{4})-(\d{2})-(\d{2})(?:[ T](\d{2}):(\d{2}))?$/.exec(text)
        if (!match)
            return { valid: false, value: "" }

        var year = Number(match[1])
        var month = Number(match[2])
        var day = Number(match[3])
        var hour = match[4] === undefined ? 0 : Number(match[4])
        var minute = match[5] === undefined ? 0 : Number(match[5])
        if (month < 1 || month > 12 || day < 1 || day > 31
                || hour > 23 || minute > 59)
            return { valid: false, value: "" }

        var date = new Date(year, month - 1, day, hour, minute)
        if (date.getFullYear() !== year || date.getMonth() !== month - 1
                || date.getDate() !== day || date.getHours() !== hour
                || date.getMinutes() !== minute)
            return { valid: false, value: "" }

        var normalized = match[1] + "-" + match[2] + "-" + match[3]
        if (match[4] !== undefined)
            normalized += " " + match[4] + ":" + match[5]
        return { valid: true, value: normalized }
    }

    function sanitizeTask(raw, index) {
        if (!raw || typeof raw !== "object" || Array.isArray(raw))
            return null
        var title = String(raw.title || "").trim().slice(0, 180)
        if (!title)
            return null
        var priority = String(raw.priority || "normal").toLowerCase()
        if (["low", "normal", "high"].indexOf(priority) < 0)
            priority = "normal"
        var due = normalizeDueInput(raw.due || "")
        var createdAt = Number(raw.createdAt)
        var completedAt = Number(raw.completedAt)
        var parsedOrder = raw.order === undefined || raw.order === null
                || String(raw.order).trim() === "" ? NaN : Number(raw.order)
        return {
            id: String(raw.id || ("legacy-" + index)).slice(0, 80),
            title: title,
            notes: String(raw.notes || "").slice(0, 2000),
            priority: priority,
            due: due.valid ? due.value : "",
            completed: raw.completed === true,
            createdAt: isFinite(createdAt) && createdAt > 0 ? createdAt : Date.now(),
            completedAt: isFinite(completedAt) && completedAt > 0 ? completedAt : 0,
            // Legacy records inherit their existing JSON-array position.
            order: isFinite(parsedOrder) && parsedOrder >= 0 && parsedOrder <= 1000000
                    ? Math.floor(parsedOrder) : index
        }
    }

    function load() {
        var parsed
        try {
            parsed = JSON.parse(String(settingsStore ? settingsStore.tasksJson : "[]"))
        } catch (error) {
            storageWarning = "Saved tasks could not be read. A fresh list is ready."
            tasks = []
            return
        }

        if (!Array.isArray(parsed)) {
            storageWarning = "Saved tasks had an unexpected format. A fresh list is ready."
            tasks = []
            return
        }

        var restoredEntries = []
        var seenIds = ({})
        for (var i = 0; i < parsed.length && restoredEntries.length < 500; ++i) {
            var task = sanitizeTask(parsed[i], i)
            if (!task || seenIds[task.id])
                continue
            seenIds[task.id] = true
            restoredEntries.push({ task: task, sourceIndex: i })
        }
        restoredEntries.sort(function (a, b) {
            return a.task.order - b.task.order || a.sourceIndex - b.sourceIndex
        })
        var restored = []
        for (var restoredIndex = 0; restoredIndex < restoredEntries.length; ++restoredIndex) {
            var restoredTask = restoredEntries[restoredIndex].task
            restoredTask.order = restoredIndex
            restored.push(restoredTask)
        }
        tasks = restored
        idCounter = restored.length
    }

    function save() {
        if (settingsStore)
            settingsStore.tasksJson = JSON.stringify(tasks)
        storageWarning = ""
    }

    function findIndex(taskId) {
        for (var i = 0; i < tasks.length; ++i) {
            if (tasks[i].id === String(taskId))
                return i
        }
        return -1
    }

    function nextTaskOrder() {
        var nextOrder = -1
        for (var i = 0; i < tasks.length; ++i)
            nextOrder = Math.max(nextOrder, Number(tasks[i].order) || 0)
        return nextOrder + 1
    }

    function reorderTasks(orderedTaskIds) {
        if (!Array.isArray(orderedTaskIds) || orderedTaskIds.length < 2)
            return false

        var selected = Object.create(null)
        var byId = Object.create(null)
        for (var i = 0; i < tasks.length; ++i) {
            var task = tasks[i]
            if (!task.completed && !isExpired(task))
                byId[task.id] = task
        }
        for (var requestedIndex = 0; requestedIndex < orderedTaskIds.length; ++requestedIndex) {
            var requestedId = String(orderedTaskIds[requestedIndex])
            if (!byId[requestedId] || selected[requestedId])
                return false
            selected[requestedId] = true
        }

        var slots = []
        for (var slotIndex = 0; slotIndex < tasks.length; ++slotIndex) {
            if (selected[tasks[slotIndex].id])
                slots.push(slotIndex)
        }
        if (slots.length !== orderedTaskIds.length)
            return false

        var reordered = tasks.slice()
        for (var orderIndex = 0; orderIndex < slots.length; ++orderIndex)
            reordered[slots[orderIndex]] = byId[String(orderedTaskIds[orderIndex])]

        for (var index = 0; index < reordered.length; ++index) {
            var previous = reordered[index]
            if (previous.order === index)
                continue
            reordered[index] = {
                id: previous.id,
                title: previous.title,
                notes: previous.notes,
                priority: previous.priority,
                due: previous.due,
                completed: previous.completed,
                createdAt: previous.createdAt,
                completedAt: previous.completedAt,
                order: index
            }
        }
        tasks = reordered
        save()
        return true
    }

    function saveTask(taskId, titleValue, notesValue, priorityValue, dueValue, creationView) {
        // View context is checked here as well as in the UI so All Tasks and
        // History cannot accidentally create a new task through another path.
        if (!taskId && creationView !== "today" && creationView !== "upcoming")
            return { ok: false, message: "Open Today or Upcoming to add a task." }

        var title = String(titleValue || "").trim()
        if (!title)
            return { ok: false, message: "Give this task a little name first." }
        if (title.length > 180)
            return { ok: false, message: "Keep the title under 180 characters." }

        var due = normalizeDueInput(dueValue)
        if (!due.valid)
            return { ok: false, message: "Use YYYY-MM-DD or YYYY-MM-DD HH:MM for the due date." }
        // Existing tasks retain their original identity and history when edited.
        // The past-date rule applies only to new records.
        if (!taskId && due.value && due.value.slice(0, 10) < todayKey())
            return { ok: false, message: "New tasks can be scheduled for today or a future date." }

        var priority = String(priorityValue || "normal").toLowerCase()
        if (["low", "normal", "high"].indexOf(priority) < 0)
            priority = "normal"

        var updated = tasks.slice()
        var index = taskId ? findIndex(taskId) : -1
        if (taskId && index < 0)
            return { ok: false, message: "That task is no longer in the list." }
        if (!taskId && tasks.length >= 500)
            return { ok: false, message: "This cozy list is full. Finish or remove a task first." }

        if (index >= 0) {
            var previous = updated[index]
            updated[index] = {
                id: previous.id,
                title: title,
                notes: String(notesValue || "").slice(0, 2000),
                priority: priority,
                due: due.value,
                completed: previous.completed,
                createdAt: previous.createdAt,
                completedAt: previous.completedAt,
                order: previous.order
            }
        } else {
            updated.push({
                id: Date.now() + "-" + idCounter++,
                title: title,
                notes: String(notesValue || "").slice(0, 2000),
                priority: priority,
                due: due.value,
                completed: false,
                createdAt: Date.now(),
                completedAt: 0,
                order: nextTaskOrder()
            })
        }

        tasks = updated
        save()
        return { ok: true, message: "" }
    }

    function toggleCompleted(taskId) {
        var index = findIndex(taskId)
        if (index < 0)
            return
        var updated = tasks.slice()
        var task = updated[index]
        var completed = !task.completed
        updated[index] = {
            id: task.id,
            title: task.title,
            notes: task.notes,
            priority: task.priority,
            due: task.due,
            completed: completed,
            createdAt: task.createdAt,
            completedAt: completed ? Date.now() : 0,
            order: task.order
        }
        tasks = updated
        save()
        if (completed)
            taskCompleted(task.title)
    }

    function deleteTask(taskId) {
        var index = findIndex(taskId)
        if (index < 0)
            return
        var updated = tasks.slice()
        updated.splice(index, 1)
        tasks = updated
        save()
    }

    function tasksForView(viewName) {
        var revision = clockRevision
        var active = tasks.filter(function (task) {
            return !task.completed && !controller.isExpired(task)
        })
        if (viewName === "all")
            return active

        var today = controller.todayKey()
        if (viewName === "today") {
            return active.filter(function (task) {
                return !task.due || task.due.slice(0, 10) === today
            })
        }
        return active.filter(function (task) {
            return task.due && task.due.slice(0, 10) > today
        })
    }

    function todayKey() {
        var now = new Date()
        return now.getFullYear() + "-"
                + ("0" + (now.getMonth() + 1)).slice(-2) + "-"
                + ("0" + now.getDate()).slice(-2)
    }

    function expirationTime(task) {
        if (!task || !task.due)
            return 0
        var value = task.due
        var year = Number(value.slice(0, 4))
        var month = Number(value.slice(5, 7)) - 1
        var day = Number(value.slice(8, 10))
        if (value.length > 10)
            return new Date(year, month, day, Number(value.slice(11, 13)),
                            Number(value.slice(14, 16))).getTime()
        // Date-only tasks expire after their local calendar day has ended.
        return new Date(year, month, day + 1, 0, 0, 0, 0).getTime()
    }

    function isExpired(task, nowMs) {
        if (!task || task.completed || !task.due)
            return false
        var now = nowMs === undefined ? Date.now() : Number(nowMs)
        return now >= expirationTime(task)
    }

    function tasksForDate(dateKey) {
        return tasks.filter(function (task) {
            return !task.completed && !controller.isExpired(task)
                    && task.due && task.due.slice(0, 10) === dateKey
        }).sort(function (a, b) {
            return a.order - b.order
        })
    }

    function taskCountsByDate() {
        var revision = clockRevision
        var counts = ({})
        for (var i = 0; i < tasks.length; ++i) {
            var task = tasks[i]
            if (!task.completed && task.due) {
                var key = task.due.slice(0, 10)
                counts[key] = (counts[key] || 0) + 1
            }
        }
        return counts
    }

    Timer {
        interval: 60000
        repeat: true
        running: true
        onTriggered: controller.clockRevision += 1
    }

    Component.onCompleted: load()
}
