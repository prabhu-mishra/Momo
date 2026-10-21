import Quickshell
import QtQuick
import QtQuick.Controls
import "."

// A screen-attached layer surface gives the task window a real, independently
// movable surface. Its top/left margins are the actual Wayland layer-shell
// position, not a transform of the QML contents.
PanelWindow {
    id: taskWindow

    property var taskController
    property string activeView: "today"
    property string editingTaskId: ""
    property string selectedDate: ""
    property string dueDateKey: ""
    property string selectedPriority: "normal"
    property bool editorOpen: false
    property bool datePickerOpen: false
    property string errorMessage: ""
    property string statusMessage: ""
    property int placementX: 0
    property int placementY: 0
    property real screenPositionX: 0
    property real screenPositionY: 0
    property real workLeft: 0
    property real workTop: 0
    property real workRight: 1280
    property real workBottom: 900
    property real dragStartGlobalX: 0
    property real dragStartGlobalY: 0
    property real dragStartWindowX: 0
    property real dragStartWindowY: 0
    property bool headerDragging: false
    property bool reorderingTask: false
    property string draggedTaskId: ""
    property int dragSourceIndex: -1
    property int dropInsertIndex: -1
    readonly property var taskCounts: taskController
            ? taskController.taskCountsByDate() : ({})
    readonly property var visibleTasks: {
        if (!taskController)
            return []
        if (activeView === "upcoming")
            return taskController.tasksForDate(selectedDate)
        if (activeView === "history")
            return []
        return taskController.tasksForView(activeView)
    }

    signal closeRequested()
    signal positionCommitted(int x, int y)

    property int preferredImplicitHeight: 720
    implicitWidth: 520
    implicitHeight: workBottom > workTop
                    ? Math.min(preferredImplicitHeight, workBottom - workTop)
                    : preferredImplicitHeight
    color: "transparent"
    visible: false
    anchors {
        top: true
        left: true
    }
    margins {
        top: placementY
        left: placementX
    }
    exclusiveZone: 0
    exclusionMode: ExclusionMode.Ignore
    aboveWindows: true
    focusable: true

    function pad(value) {
        return ("0" + value).slice(-2)
    }

    function todayKey() {
        var today = new Date()
        return today.getFullYear() + "-" + pad(today.getMonth() + 1) + "-" + pad(today.getDate())
    }

    function currentTodayKey() {
        return taskController ? taskController.currentDateKey : todayKey()
    }

    function dateLabel(key) {
        if (!key || key.length < 10)
            return "No due date"
        var date = new Date(Number(key.slice(0, 4)), Number(key.slice(5, 7)) - 1,
                            Number(key.slice(8, 10)))
        return Qt.formatDate(date, "dddd, d MMMM yyyy")
    }

    function shortDateLabel(key) {
        if (!key || key.length < 10)
            return "date"
        var date = new Date(Number(key.slice(0, 4)), Number(key.slice(5, 7)) - 1,
                            Number(key.slice(8, 10)))
        return Qt.formatDate(date, "d MMM")
    }

    function showAt(x, y) {
        setPosition(x, y)
        visible = true
    }

    // x/y are output-local coordinates, separate from Momo's saved petX/petY.
    function setPosition(x, y) {
        var popupWidth = width > 0 ? width : implicitWidth
        var popupHeight = height > 0 ? height : implicitHeight
        var maxX = Math.max(workLeft, workRight - popupWidth)
        var maxY = Math.max(workTop, workBottom - popupHeight)
        screenPositionX = Math.max(workLeft, Math.min(maxX, Math.round(x)))
        screenPositionY = Math.max(workTop, Math.min(maxY, Math.round(y)))
        placementX = Math.round(screenPositionX)
        placementY = Math.round(screenPositionY)
    }

    function commitPosition() {
        positionCommitted(Math.round(screenPositionX), Math.round(screenPositionY))
    }

    function clampVisiblePosition() {
        if (visible)
            setPosition(screenPositionX, screenPositionY)
    }

    function openAddForDate(dateKey) {
        if (activeView !== "today" && activeView !== "upcoming")
            return
        var requestedDate = String(dateKey || "")
        if (requestedDate && requestedDate < currentTodayKey()) {
            errorMessage = "New tasks can be scheduled for today or a future date."
            statusMessage = ""
            return
        }
        editingTaskId = ""
        dueDateKey = requestedDate
        dueTimePicker.hasTime = false
        dueTimePicker.hour = 6
        dueTimePicker.minute = 0
        dueTimePicker.period = "PM"
        titleField.text = ""
        notesField.text = ""
        selectedPriority = "normal"
        datePickerOpen = false
        editorOpen = true
        errorMessage = ""
        statusMessage = ""
        Qt.callLater(titleField.forceActiveFocus)
    }

    function beginEdit(task) {
        editingTaskId = task.id
        dueDateKey = task.due ? task.due.slice(0, 10) : ""
        dueTimePicker.hasTime = false
        if (task.due && task.due.length > 10)
            dueTimePicker.setFrom24Hour(task.due.slice(11, 16))
        titleField.text = task.title
        notesField.text = task.notes
        selectedPriority = task.priority
        datePickerOpen = false
        editorOpen = true
        errorMessage = ""
        statusMessage = "Editing a little plan."
        Qt.callLater(titleField.forceActiveFocus)
    }

    function clearEditor() {
        editingTaskId = ""
        editorOpen = false
        datePickerOpen = false
        errorMessage = ""
        statusMessage = ""
    }

    function dueValue() {
        if (!dueDateKey)
            return ""
        var timeValue = dueTimePicker.value24Hour()
        return dueDateKey + (timeValue ? " " + timeValue : "")
    }

    function submitTask() {
        if (!taskController)
            return
        if (!editingTaskId && dueDateKey && dueDateKey < currentTodayKey()) {
            errorMessage = "New tasks can be scheduled for today or a future date."
            statusMessage = ""
            return
        }
        var result = taskController.saveTask(editingTaskId, titleField.text,
                notesField.text, selectedPriority, dueValue(), activeView)
        if (!result.ok) {
            errorMessage = result.message
            statusMessage = ""
            titleField.forceActiveFocus()
            return
        }
        statusMessage = editingTaskId ? "Task updated. Nicely done. ♡" : "Added to your cozy list. ♡"
        errorMessage = ""
        editingTaskId = ""
        editorOpen = false
        datePickerOpen = false
    }

    function priorityLabel(value) {
        return value === "high" ? "High priority"
                : value === "low" ? "Low priority" : "Normal priority"
    }

    function priorityTint(value) {
        return value === "high" ? "#bf726d"
                : value === "low" ? "#8b786f" : "#b88675"
    }

    function dueLabel(value) {
        if (!value)
            return ""
        return value.length > 10 ? dateLabel(value.slice(0, 10)) + " · "
                    + dueTimePicker.format24Hour(value.slice(11, 16))
                                 : dateLabel(value)
    }

    function switchView(viewName) {
        activeView = viewName
        if (viewName === "upcoming" && !selectedDate)
            selectedDate = todayKey()
        if (viewName === "today" && editorOpen && !editingTaskId)
            dueDateKey = todayKey()
        if (viewName === "all" || viewName === "history") {
            if (!editingTaskId)
                editorOpen = false
        }
        taskScroll.contentY = 0
        Qt.callLater(syncVisibleTaskModel)
    }

    function syncVisibleTaskModel() {
        var desired = visibleTasks
        for (var i = 0; i < desired.length; ++i) {
            var found = -1
            for (var j = i; j < visibleTaskModel.count; ++j) {
                if (visibleTaskModel.get(j).modelData.id === desired[i].id) {
                    found = j
                    break
                }
            }
            if (found >= 0 && found !== i)
                visibleTaskModel.move(found, i, 1)
            else if (found < 0)
                visibleTaskModel.insert(i, { modelData: desired[i] })
            visibleTaskModel.setProperty(i, "modelData", desired[i])
        }
        while (visibleTaskModel.count > desired.length)
            visibleTaskModel.remove(visibleTaskModel.count - 1)
    }

    function canReorderTasks() {
        return taskController && activeView !== "history"
                && visibleTaskModel.count > 1
    }

    function beginTaskReorder(index, taskId) {
        if (!canReorderTasks() || index < 0 || index >= visibleTaskModel.count
                || taskController.isExpired(visibleTaskModel.get(index).modelData))
            return false
        reorderingTask = true
        draggedTaskId = taskId
        dragSourceIndex = index
        dropInsertIndex = index
        return true
    }

    function updateTaskDropIndex(contentY) {
        if (!reorderingTask)
            return
        var insertIndex = visibleTaskModel.count
        var lastVisibleIndex = -1
        for (var i = 0; i < visibleTaskModel.count; ++i) {
            var delegate = taskListView.itemAtIndex(i)
            if (!delegate)
                continue
            lastVisibleIndex = i
            var midpoint = delegate.mapToItem(taskContent, 0, delegate.height / 2).y
            if (contentY < midpoint) {
                insertIndex = i
                break
            }
        }
        if (insertIndex === visibleTaskModel.count && lastVisibleIndex >= 0)
            insertIndex = lastVisibleIndex + 1
        dropInsertIndex = insertIndex
    }

    function finishTaskReorder(shouldCommit) {
        if (reorderingTask && shouldCommit && dropInsertIndex >= 0) {
            var ids = []
            for (var i = 0; i < visibleTaskModel.count; ++i)
                ids.push(visibleTaskModel.get(i).modelData.id)
            var oldIndex = ids.indexOf(draggedTaskId)
            if (oldIndex >= 0) {
                var movedId = ids.splice(oldIndex, 1)[0]
                var insertion = dropInsertIndex > oldIndex
                        ? dropInsertIndex - 1 : dropInsertIndex
                insertion = Math.max(0, Math.min(insertion, ids.length))
                ids.splice(insertion, 0, movedId)
                taskController.reorderTasks(ids)
            }
        }
        reorderingTask = false
        draggedTaskId = ""
        dragSourceIndex = -1
        dropInsertIndex = -1
        Qt.callLater(syncVisibleTaskModel)
    }

    onActiveViewChanged: Qt.callLater(syncVisibleTaskModel)
    onSelectedDateChanged: Qt.callLater(syncVisibleTaskModel)
    onTaskControllerChanged: Qt.callLater(syncVisibleTaskModel)
    onWidthChanged: clampVisiblePosition()
    onHeightChanged: clampVisiblePosition()

    Connections {
        target: taskWindow.taskController
        ignoreUnknownSignals: true
        function onTasksChanged() { Qt.callLater(taskWindow.syncVisibleTaskModel) }
    }

    Component.onCompleted: Qt.callLater(syncVisibleTaskModel)

    onVisibleChanged: {
        if (visible) {
            if (!selectedDate)
                selectedDate = todayKey()
        } else {
            editingTaskId = ""
            editorOpen = false
            datePickerOpen = false
            errorMessage = ""
            statusMessage = ""
        }
    }
    onWorkLeftChanged: clampVisiblePosition()
    onWorkTopChanged: clampVisiblePosition()
    onWorkRightChanged: clampVisiblePosition()
    onWorkBottomChanged: clampVisiblePosition()

    ListModel {
        id: visibleTaskModel
    }

    Rectangle {
        anchors.fill: parent
        color: "#fff7f0"
        radius: 18
        border.color: "#d9aa99"
        border.width: 1
    }

    FocusScope {
        anchors.fill: parent
        focus: true

        Shortcut {
            sequence: "Escape"
            context: Qt.WindowShortcut
            onActivated: taskWindow.closeRequested()
        }

        Column {
            anchors.fill: parent
            anchors.margins: 17
            spacing: 10

            Item {
                id: header
                width: parent.width
                height: 64

                Row {
                    id: headerContents
                    anchors.fill: parent
                    spacing: 10
                    z: 1

                    Image {
                        width: 48
                        height: 58
                        source: Qt.resolvedUrl("../assets/expressions/idle.png")
                        fillMode: Image.PreserveAspectFit
                        verticalAlignment: Image.AlignBottom
                    }

                    Column {
                        width: parent.width - 108
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 2
                        Text {
                            text: "Cozy Tasks"
                            color: "#583b36"
                            font.pixelSize: 21
                            font.bold: true
                        }
                        Text {
                            text: "A little plan for a softer day ♡   ·   Drag here to move"
                            color: "#87675e"
                            font.pixelSize: 11
                        }
                    }

                    Button {
                        width: 34
                        height: 34
                        anchors.verticalCenter: parent.verticalCenter
                        text: "×"
                        Accessible.name: "Close cozy tasks"
                        onClicked: taskWindow.closeRequested()
                        background: Rectangle {
                            radius: 10
                            color: parent.hovered ? "#f1d7ca" : "#fffaf6"
                            border.color: "#ead0c4"
                        }
                        contentItem: Text {
                            text: parent.text
                            color: "#805e55"
                            font.pixelSize: 22
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                        }
                    }
                }

                MouseArea {
                    id: headerDragArea
                    x: 0
                    y: 0
                    width: header.width - 45
                    height: header.height
                    z: 0
                    hoverEnabled: true
                    preventStealing: true
                    acceptedButtons: Qt.LeftButton
                    cursorShape: pressed || containsMouse ? Qt.SizeAllCursor : Qt.ArrowCursor
                    onPressed: function (mouse) {
                        var point = headerDragArea.mapToGlobal(mouse.x, mouse.y)
                        taskWindow.dragStartGlobalX = point.x
                        taskWindow.dragStartGlobalY = point.y
                        taskWindow.dragStartWindowX = taskWindow.screenPositionX
                        taskWindow.dragStartWindowY = taskWindow.screenPositionY
                        taskWindow.headerDragging = false
                    }
                    onPositionChanged: function (mouse) {
                        if (!pressed)
                            return
                        var point = headerDragArea.mapToGlobal(mouse.x, mouse.y)
                        var dx = point.x - taskWindow.dragStartGlobalX
                        var dy = point.y - taskWindow.dragStartGlobalY
                        if (!taskWindow.headerDragging && Math.hypot(dx, dy) < 5)
                            return
                        taskWindow.headerDragging = true
                        taskWindow.setPosition(taskWindow.dragStartWindowX + dx,
                                               taskWindow.dragStartWindowY + dy)
                    }
                    onReleased: {
                        if (taskWindow.headerDragging)
                            taskWindow.commitPosition()
                        taskWindow.headerDragging = false
                    }
                }
            }

            Flickable {
                id: taskScroll
                width: parent.width
                height: parent.height - 74
                clip: true
                contentWidth: width
                contentHeight: taskContent.implicitHeight
                boundsBehavior: Flickable.StopAtBounds
                flickableDirection: Flickable.VerticalFlick
                ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

                Column {
                    id: taskContent
                    width: taskScroll.width
                    spacing: 9

                    Text {
                        visible: taskController && taskController.storageWarning !== ""
                        width: parent.width
                        text: taskController ? taskController.storageWarning : ""
                        color: "#a55f59"
                        font.pixelSize: 11
                        wrapMode: Text.Wrap
                    }

                    Rectangle {
                        width: parent.width
                        height: 53
                        radius: 12
                        color: "#fffaf6"
                        border.color: "#ead0c4"
                        Row {
                            anchors.fill: parent
                            anchors.margins: 11
                            spacing: 12
                            Column {
                                width: parent.width - 34
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: 5
                                Text {
                                    text: (taskController ? taskController.completedCount : 0)
                                          + " of " + (taskController ? taskController.tasks.length : 0)
                                          + " tasks complete"
                                    color: "#684b43"
                                    font.pixelSize: 12
                                    font.bold: true
                                }
                                Rectangle {
                                    width: parent.width
                                    height: 7
                                    radius: 4
                                    color: "#f0e1d9"
                                    Rectangle {
                                        width: parent.width * (taskController ? taskController.progress : 0)
                                        height: parent.height
                                        radius: 4
                                        color: "#d9928b"
                                    }
                                }
                            }
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                text: taskController && taskController.activeCount === 0 ? "♡" : "✿"
                                color: "#cf827c"
                                font.pixelSize: 21
                            }
                        }
                    }

                    Row {
                        width: parent.width
                        spacing: 6
                        Repeater {
                            model: [
                                { key: "today", label: "Today" },
                                { key: "upcoming", label: "Upcoming" },
                                { key: "all", label: "All Tasks" },
                                { key: "history", label: "History" }
                            ]
                            delegate: Button {
                                required property var modelData
                                width: (taskContent.width - 18) / 4
                                height: 34
                                text: modelData.label
                                onClicked: taskWindow.switchView(modelData.key)
                                background: Rectangle {
                                    radius: 10
                                    color: taskWindow.activeView === modelData.key ? "#d9928b" : "#fffaf6"
                                    border.color: taskWindow.activeView === modelData.key ? "#d9928b" : "#ead0c4"
                                }
                                contentItem: Text {
                                    text: parent.text
                                    color: taskWindow.activeView === modelData.key ? "white" : "#684b43"
                                    font.pixelSize: 11
                                    font.bold: taskWindow.activeView === modelData.key
                                    horizontalAlignment: Text.AlignHCenter
                                    verticalAlignment: Text.AlignVCenter
                                }
                            }
                        }
                    }

                    Text {
                        visible: statusMessage !== ""
                        width: parent.width
                        text: statusMessage
                        color: "#7a7860"
                        font.pixelSize: 11
                        wrapMode: Text.Wrap
                    }

                    Rectangle {
                        visible: activeView === "upcoming"
                        width: parent.width
                        height: upcomingContent.implicitHeight + 20
                        radius: 14
                        color: "#fffaf6"
                        border.color: "#ead0c4"
                        Column {
                            id: upcomingContent
                            anchors.fill: parent
                            anchors.margins: 10
                            spacing: 5
                            TaskCalendar {
                                width: parent.width
                                selectedDate: taskWindow.selectedDate
                                taskCounts: taskWindow.taskCounts
                                showTaskMarkers: true
                                minimumDate: taskWindow.currentTodayKey()
                                disablePastDates: true
                                onDateSelected: function (dateKey) {
                                    taskWindow.selectedDate = dateKey
                                }
                            }
                            Row {
                                width: parent.width
                                height: 38
                                spacing: 8
                                Column {
                                    width: parent.width - 166
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 1
                                    Text {
                                        text: "Selected date"
                                        color: "#9a7c72"
                                        font.pixelSize: 9
                                    }
                                    Text {
                                        width: parent.width
                                        text: taskWindow.dateLabel(taskWindow.selectedDate)
                                        color: "#583b36"
                                        font.pixelSize: 11
                                        font.bold: true
                                        elide: Text.ElideRight
                                    }
                                }
                                Button {
                                    width: 158
                                    height: 34
                                    text: "Add " + taskWindow.shortDateLabel(taskWindow.selectedDate) + " +"
                                    Accessible.name: "Add task for " + taskWindow.dateLabel(taskWindow.selectedDate)
                                    enabled: taskWindow.selectedDate >= taskWindow.currentTodayKey()
                                    onClicked: taskWindow.openAddForDate(taskWindow.selectedDate)
                                    background: Rectangle {
                                        radius: 10
                                        color: !parent.enabled ? "#dec8bf"
                                              : parent.hovered ? "#c77e79" : "#d9928b"
                                    }
                                    contentItem: Text {
                                        text: parent.text
                                        color: parent.enabled ? "white" : "#f8eee9"
                                        font.pixelSize: 11
                                        font.bold: true
                                        horizontalAlignment: Text.AlignHCenter
                                        verticalAlignment: Text.AlignVCenter
                                    }
                                }
                            }
                            Text {
                                visible: taskWindow.selectedDate < taskWindow.currentTodayKey()
                                width: parent.width
                                text: "That date has passed. Choose today or a future date to add a task."
                                color: "#a55f59"
                                font.pixelSize: 10
                                wrapMode: Text.Wrap
                            }
                        }
                    }

                    Rectangle {
                        visible: activeView === "today"
                        width: parent.width
                        height: 43
                        radius: 12
                        color: "#fffaf6"
                        border.color: "#ead0c4"
                        Row {
                            anchors.fill: parent
                            anchors.margins: 6
                            spacing: 8
                            Text {
                                width: parent.width - 152
                                anchors.verticalCenter: parent.verticalCenter
                                text: taskWindow.dateLabel(taskWindow.todayKey())
                                color: "#583b36"
                                font.pixelSize: 11
                                font.bold: true
                            }
                            Button {
                                width: 144
                                height: 31
                                text: "Add task for today +"
                                onClicked: taskWindow.openAddForDate(taskWindow.todayKey())
                                background: Rectangle {
                                    radius: 9
                                    color: parent.hovered ? "#c77e79" : "#d9928b"
                                }
                                contentItem: Text {
                                    text: parent.text
                                    color: "white"
                                    font.pixelSize: 10
                                    font.bold: true
                                    horizontalAlignment: Text.AlignHCenter
                                    verticalAlignment: Text.AlignVCenter
                                }
                            }
                        }
                    }

                    Rectangle {
                        visible: editorOpen && (editingTaskId !== ""
                                 || activeView === "today" || activeView === "upcoming")
                        width: parent.width
                        height: editorContent.implicitHeight + 20
                        radius: 14
                        color: "#fffaf6"
                        border.color: "#e5c8bc"
                        Column {
                            id: editorContent
                            anchors.fill: parent
                            anchors.margins: 10
                            spacing: 7

                            Text {
                                text: editingTaskId ? "Edit a little plan" : "A little task"
                                color: "#684b43"
                                font.pixelSize: 12
                                font.bold: true
                            }
                            TextField {
                                id: titleField
                                width: parent.width
                                height: 37
                                maximumLength: 180
                                placeholderText: "What would you like to do?"
                                Accessible.name: "Task title"
                                onAccepted: taskWindow.submitTask()
                                onTextEdited: taskWindow.errorMessage = ""
                                background: Rectangle {
                                    radius: 9
                                    color: "white"
                                    border.width: titleField.activeFocus ? 2 : 1
                                    border.color: titleField.activeFocus ? "#d9928b" : "#e8d5cb"
                                }
                                color: "#583b36"
                                font.pixelSize: 13
                                leftPadding: 10
                                rightPadding: 10
                            }
                            TextArea {
                                id: notesField
                                width: parent.width
                                height: 48
                                placeholderText: "Notes, if you need them (optional)"
                                Accessible.name: "Optional task notes"
                                wrapMode: TextEdit.Wrap
                                background: Rectangle {
                                    radius: 9
                                    color: "white"
                                    border.width: notesField.activeFocus ? 2 : 1
                                    border.color: notesField.activeFocus ? "#d9928b" : "#e8d5cb"
                                }
                                color: "#583b36"
                                font.pixelSize: 12
                                padding: 8
                            }

                            Row {
                                width: parent.width
                                height: 36
                                spacing: 7
                                Button {
                                    width: parent.width - 118
                                    height: 36
                                    text: dueDateKey ? taskWindow.dateLabel(dueDateKey) : "Choose due date · optional"
                                    Accessible.name: "Choose optional due date"
                                    onClicked: {
                                        datePickerOpen = !datePickerOpen
                                        if (datePickerOpen && !dueDateKey)
                                            dueDateKey = taskWindow.activeView === "upcoming"
                                                    ? taskWindow.selectedDate : taskWindow.todayKey()
                                    }
                                    background: Rectangle {
                                        radius: 9
                                        color: datePickerOpen ? "#f8e5dd" : "white"
                                        border.color: datePickerOpen ? "#d9928b" : "#e8d5cb"
                                    }
                                    contentItem: Text {
                                        text: parent.text
                                        color: "#684b43"
                                        font.pixelSize: 10
                                        elide: Text.ElideRight
                                        leftPadding: 8
                                        verticalAlignment: Text.AlignVCenter
                                    }
                                }
                                Button {
                                    visible: dueDateKey !== ""
                                    width: 31
                                    height: 36
                                    text: "×"
                                    Accessible.name: "Clear due date"
                                    onClicked: {
                                        dueDateKey = ""
                                        dueTimePicker.hasTime = false
                                    }
                                    background: Rectangle {
                                        radius: 9
                                        color: parent.hovered ? "#f6e2dd" : "white"
                                        border.color: "#e8d5cb"
                                    }
                                    contentItem: Text {
                                        text: parent.text
                                        color: "#805e55"
                                        font.pixelSize: 17
                                        horizontalAlignment: Text.AlignHCenter
                                        verticalAlignment: Text.AlignVCenter
                                    }
                                }
                            }

                            TaskTimePicker {
                                id: dueTimePicker
                                width: parent.width
                                visible: dueDateKey !== ""
                            }

                            Text {
                                visible: dueDateKey !== ""
                                text: dueTimePicker.hasTime
                                      ? "Due time uses your local time."
                                      : "Date only · due through the end of this local day."
                                color: "#9a7c72"
                                font.pixelSize: 9
                                wrapMode: Text.Wrap
                            }

                            Rectangle {
                                visible: datePickerOpen
                                width: parent.width
                                height: dateCalendar.implicitHeight + 12
                                radius: 11
                                color: "#fff7f0"
                                border.color: "#f0dfd6"
                                TaskCalendar {
                                    id: dateCalendar
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.top: parent.top
                                    anchors.margins: 6
                                    selectedDate: taskWindow.dueDateKey
                                    minimumDate: taskWindow.currentTodayKey()
                                    disablePastDates: taskWindow.editingTaskId === ""
                                    onDateSelected: function (dateKey) {
                                        taskWindow.dueDateKey = dateKey
                                        taskWindow.datePickerOpen = false
                                        taskWindow.errorMessage = ""
                                    }
                                }
                            }

                            Column {
                                width: parent.width
                                spacing: 4
                                Text {
                                    text: "Priority"
                                    color: "#806b63"
                                    font.pixelSize: 10
                                    font.bold: true
                                }
                                Row {
                                    width: parent.width
                                    height: 34
                                    spacing: 6
                                    Repeater {
                                        model: [
                                            { key: "low", label: "Low" },
                                            { key: "normal", label: "Normal" },
                                            { key: "high", label: "High" }
                                        ]
                                        delegate: Button {
                                            required property var modelData
                                            width: (parent.width - 12) / 3
                                            height: 34
                                            text: modelData.label
                                            Accessible.name: modelData.label + " priority"
                                            Accessible.checked: taskWindow.selectedPriority === modelData.key
                                            onClicked: taskWindow.selectedPriority = modelData.key
                                            background: Rectangle {
                                                radius: 9
                                                color: taskWindow.selectedPriority === modelData.key
                                                       ? modelData.key === "high" ? "#bf726d" : "#d9928b"
                                                       : "white"
                                                border.color: taskWindow.selectedPriority === modelData.key
                                                              ? "#c77e79" : "#e8d5cb"
                                                border.width: taskWindow.selectedPriority === modelData.key ? 2 : 1
                                            }
                                            contentItem: Text {
                                                text: parent.text
                                                color: taskWindow.selectedPriority === modelData.key ? "white" : "#684b43"
                                                font.pixelSize: 11
                                                font.bold: taskWindow.selectedPriority === modelData.key
                                                horizontalAlignment: Text.AlignHCenter
                                                verticalAlignment: Text.AlignVCenter
                                            }
                                        }
                                    }
                                }
                            }

                            Row {
                                width: parent.width
                                spacing: 7
                                Button {
                                    width: editingTaskId ? parent.width / 2 - 4 : parent.width
                                    height: 36
                                    text: editingTaskId ? "Save changes" : "Add task"
                                    onClicked: taskWindow.submitTask()
                                    background: Rectangle {
                                        radius: 10
                                        color: parent.hovered ? "#c77e79" : "#d9928b"
                                    }
                                    contentItem: Text {
                                        text: parent.text
                                        color: "white"
                                        font.pixelSize: 13
                                        font.bold: true
                                        horizontalAlignment: Text.AlignHCenter
                                        verticalAlignment: Text.AlignVCenter
                                    }
                                }
                                Button {
                                    visible: editingTaskId !== ""
                                    width: parent.width / 2 - 4
                                    height: 36
                                    text: "Cancel"
                                    onClicked: taskWindow.clearEditor()
                                    background: Rectangle {
                                        radius: 9
                                        color: parent.hovered ? "#f1d7ca" : "#fff2e9"
                                        border.color: "#ead0c4"
                                    }
                                    contentItem: Text {
                                        text: parent.text
                                        color: "#684b43"
                                        font.pixelSize: 12
                                        horizontalAlignment: Text.AlignHCenter
                                        verticalAlignment: Text.AlignVCenter
                                    }
                                }
                            }
                            Text {
                                visible: errorMessage !== ""
                                width: parent.width
                                text: errorMessage
                                color: "#a54f4f"
                                font.pixelSize: 10
                                wrapMode: Text.Wrap
                            }
                        }
                    }

                    Item {
                        width: parent.width
                        height: 82
                        visible: (activeView === "all" || activeView === "today" || activeView === "upcoming")
                                 && taskWindow.visibleTasks.length === 0
                        Image {
                            width: 54
                            height: 75
                            anchors.left: parent.left
                            anchors.leftMargin: 28
                            anchors.verticalCenter: parent.verticalCenter
                            source: Qt.resolvedUrl("../assets/expressions/happy.png")
                            fillMode: Image.PreserveAspectFit
                        }
                        Column {
                            anchors.left: parent.left
                            anchors.leftMargin: 96
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 3
                            Text {
                                width: parent.width
                                text: activeView === "today" ? "Nothing due today ♡"
                                      : activeView === "upcoming" ? "No tasks for this date yet."
                                      : "Your active list is clear."
                                color: "#684b43"
                                font.pixelSize: 12
                                font.bold: true
                                wrapMode: Text.Wrap
                            }
                            Text {
                                width: parent.width
                                text: activeView === "all" ? "A little breathing room for now."
                                      : "Add a small task and Momo will keep you company."
                                color: "#87675e"
                                font.pixelSize: 10
                                wrapMode: Text.Wrap
                            }
                        }
                    }

                    ListView {
                        id: taskListView
                        width: taskContent.width
                        height: contentHeight
                        model: visibleTaskModel
                        interactive: false
                        spacing: 8
                        clip: false
                        move: Transition {
                            NumberAnimation {
                                properties: "x,y"
                                duration: 180
                                easing.type: Easing.OutCubic
                            }
                        }
                        displaced: Transition {
                            NumberAnimation {
                                properties: "x,y"
                                duration: 180
                                easing.type: Easing.OutCubic
                            }
                        }
                        delegate: Rectangle {
                            required property var modelData
                            required property int index
                            property bool isBeingDragged: taskWindow.reorderingTask
                                    && taskWindow.draggedTaskId === modelData.id
                            width: taskContent.width
                            height: taskCardContent.implicitHeight + 18
                            radius: 12
                            z: isBeingDragged ? 2 : 0
                            scale: isBeingDragged ? 0.985 : 1
                            opacity: isBeingDragged ? 0.72 : 1
                            color: isBeingDragged ? "#fff7f0" : "white"
                            border.color: isBeingDragged ? "#d9928b" : "#eadbd3"
                            Behavior on scale { NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }
                            Behavior on opacity { NumberAnimation { duration: 140 } }

                            Rectangle {
                                visible: taskWindow.reorderingTask
                                        && taskWindow.dropInsertIndex === index
                                x: 12
                                y: -2
                                width: parent.width - 24
                                height: 3
                                radius: 2
                                color: "#d9928b"
                            }
                            Rectangle {
                                visible: taskWindow.reorderingTask
                                        && taskWindow.dropInsertIndex === visibleTaskModel.count
                                        && index === visibleTaskModel.count - 1
                                x: 12
                                y: parent.height - 1
                                width: parent.width - 24
                                height: 3
                                radius: 2
                                color: "#d9928b"
                            }
                            Column {
                                id: taskCardContent
                                z: 1
                                anchors.fill: parent
                                anchors.margins: 9
                                spacing: 4
                                Row {
                                    width: parent.width
                                    spacing: 6
                                    CheckBox {
                                        id: activeTaskCheck
                                        width: 27
                                        height: 27
                                        anchors.verticalCenter: parent.verticalCenter
                                        Accessible.name: "Complete task " + modelData.title
                                        onClicked: taskController.toggleCompleted(modelData.id)
                                        indicator: Rectangle {
                                            x: (activeTaskCheck.width - width) / 2
                                            y: (activeTaskCheck.height - height) / 2
                                            width: 19
                                            height: 19
                                            radius: 6
                                            color: activeTaskCheck.checked ? "#d9928b" : "white"
                                            border.color: activeTaskCheck.checked ? "#d9928b" : "#d8b9ac"
                                            Text {
                                                anchors.centerIn: parent
                                                text: "✓"
                                                visible: activeTaskCheck.checked
                                                color: "white"
                                                font.pixelSize: 12
                                                font.bold: true
                                            }
                                        }
                                        contentItem: Item { }
                                    }
                                    Item {
                                        id: taskDragHandle
                                        width: 24
                                        height: 32
                                        anchors.verticalCenter: parent.verticalCenter
                                        Accessible.name: "Hold and drag to reorder"

                                        Text {
                                            anchors.centerIn: parent
                                            text: "⠿"
                                            color: taskDragMouseArea.pressed
                                                   || (taskWindow.reorderingTask
                                                       && taskWindow.draggedTaskId === modelData.id)
                                                   ? "#bf726d" : "#c49a8d"
                                            font.pixelSize: 17
                                        }

                                        MouseArea {
                                            id: taskDragMouseArea
                                            anchors.fill: parent
                                            acceptedButtons: Qt.LeftButton
                                            hoverEnabled: true
                                            preventStealing: false
                                            pressAndHoldInterval: 450
                                            cursorShape: taskWindow.reorderingTask
                                                         && taskWindow.draggedTaskId === modelData.id
                                                         ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                                            onPressAndHold: function (mouse) {
                                                if (!taskWindow.beginTaskReorder(index, modelData.id))
                                                    return
                                                preventStealing = true
                                                var point = taskDragMouseArea.mapToItem(
                                                            taskContent, mouse.x, mouse.y)
                                                taskWindow.updateTaskDropIndex(point.y)
                                            }
                                            onPositionChanged: function (mouse) {
                                                if (!taskWindow.reorderingTask
                                                        || taskWindow.draggedTaskId !== modelData.id)
                                                    return
                                                var point = taskDragMouseArea.mapToItem(
                                                            taskContent, mouse.x, mouse.y)
                                                taskWindow.updateTaskDropIndex(point.y)
                                            }
                                            onReleased: {
                                                if (taskWindow.reorderingTask
                                                        && taskWindow.draggedTaskId === modelData.id)
                                                    taskWindow.finishTaskReorder(true)
                                                preventStealing = false
                                            }
                                            onCanceled: {
                                                if (taskWindow.reorderingTask
                                                        && taskWindow.draggedTaskId === modelData.id)
                                                    taskWindow.finishTaskReorder(false)
                                                preventStealing = false
                                            }
                                        }
                                    }
                                    Text {
                                        width: parent.width - 27 - 24 - 122 - 24
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: modelData.title
                                        color: "#583b36"
                                        font.pixelSize: 12
                                        font.bold: true
                                        wrapMode: Text.Wrap
                                    }
                                    Button {
                                        width: 54
                                        height: 27
                                        text: "Edit"
                                        onClicked: taskWindow.beginEdit(modelData)
                                        background: Rectangle {
                                            radius: 7
                                            color: parent.hovered ? "#f1d7ca" : "#fff7f0"
                                            border.color: "#ead0c4"
                                        }
                                        contentItem: Text {
                                            text: parent.text
                                            color: "#684b43"
                                            font.pixelSize: 10
                                            horizontalAlignment: Text.AlignHCenter
                                            verticalAlignment: Text.AlignVCenter
                                        }
                                    }
                                    Button {
                                        width: 54
                                        height: 27
                                        text: "Delete"
                                        Accessible.name: "Delete task " + modelData.title
                                        onClicked: taskController.deleteTask(modelData.id)
                                        background: Rectangle {
                                            radius: 7
                                            color: parent.hovered ? "#f6e2dd" : "#fff7f4"
                                            border.color: "#eed5ce"
                                        }
                                        contentItem: Text {
                                            text: parent.text
                                            color: "#a55f59"
                                            font.pixelSize: 10
                                            horizontalAlignment: Text.AlignHCenter
                                            verticalAlignment: Text.AlignVCenter
                                        }
                                    }
                                }
                                Text {
                                    visible: modelData.notes !== ""
                                    width: parent.width - 33
                                    x: 33
                                    text: modelData.notes
                                    color: "#87675e"
                                    font.pixelSize: 10
                                    wrapMode: Text.Wrap
                                    maximumLineCount: 2
                                    elide: Text.ElideRight
                                }
                                Row {
                                    x: 33
                                    width: parent.width - 33
                                    spacing: 11
                                    Text {
                                        text: taskWindow.priorityLabel(modelData.priority)
                                        color: taskWindow.priorityTint(modelData.priority)
                                        font.pixelSize: 9
                                        font.bold: true
                                    }
                                    Text {
                                        visible: modelData.due !== ""
                                        text: "Due " + taskWindow.dueLabel(modelData.due)
                                        color: "#806b63"
                                        font.pixelSize: 9
                                        elide: Text.ElideRight
                                    }
                                }
                            }
                        }
                    }

                    Column {
                        visible: activeView === "history"
                        width: parent.width
                        spacing: 8
                        Text {
                            text: "Completed · " + (taskController ? taskController.completedTasks.length : 0)
                            color: "#684b43"
                            font.pixelSize: 13
                            font.bold: true
                        }
                        Item {
                            visible: !taskController || taskController.completedTasks.length === 0
                            width: parent.width
                            height: 44
                            Text {
                                anchors.centerIn: parent
                                text: "No completed tasks yet. Every little win counts. ♡"
                                color: "#9a7c72"
                                font.pixelSize: 10
                                horizontalAlignment: Text.AlignHCenter
                            }
                        }
                        Repeater {
                            model: taskController ? taskController.completedTasks : []
                            delegate: HistoryTaskCard {
                                required property var modelData
                                width: taskContent.width
                                task: modelData
                                statusText: "Completed " + Qt.formatDateTime(new Date(modelData.completedAt), "d MMM yyyy · h:mm ap")
                                statusColor: "#8d8067"
                                primaryLabel: "Restore"
                                onPrimaryRequested: taskController.toggleCompleted(modelData.id)
                                onDeleteRequested: taskController.deleteTask(modelData.id)
                            }
                        }
                        Rectangle { width: parent.width; height: 1; color: "#ead0c4" }
                        Text {
                            text: "Expired · " + (taskController ? taskController.expiredTasks.length : 0)
                            color: "#684b43"
                            font.pixelSize: 13
                            font.bold: true
                        }
                        Item {
                            visible: !taskController || taskController.expiredTasks.length === 0
                            width: parent.width
                            height: 44
                            Text {
                                anchors.centerIn: parent
                                text: "No overdue tasks. Momo is proud of you. ✿"
                                color: "#9a7c72"
                                font.pixelSize: 10
                                horizontalAlignment: Text.AlignHCenter
                            }
                        }
                        Repeater {
                            model: taskController ? taskController.expiredTasks : []
                            delegate: HistoryTaskCard {
                                required property var modelData
                                width: taskContent.width
                                task: modelData
                                statusText: "Expired · due " + taskWindow.dueLabel(modelData.due)
                                statusColor: "#b56d66"
                                primaryLabel: "Reschedule"
                                onPrimaryRequested: taskWindow.beginEdit(modelData)
                                onDeleteRequested: taskController.deleteTask(modelData.id)
                            }
                        }
                    }
                }
            }
        }
    }

}
