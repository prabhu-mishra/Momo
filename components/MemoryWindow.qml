import Quickshell
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// A compact, inspectable journal surface following the task window's real
// screen-attached PanelWindow positioning approach.
PanelWindow {
    id: journal

    property var memoryController
    property int placementX: 0
    property int placementY: 0
    property real screenPositionX: 0
    property real screenPositionY: 0
    property real dragStartGlobalX: 0
    property real dragStartGlobalY: 0
    property real dragStartWindowX: 0
    property real dragStartWindowY: 0
    property bool headerDragging: false
    property real workLeft: 0
    property real workTop: 0
    property real workRight: 1280
    property real workBottom: 900
    property string pendingDeleteId: ""
    property string pendingDeleteTitle: ""
    property bool pendingClearAll: false
    property string editorMessage: ""

    signal closeRequested()
    signal positionCommitted(int x, int y)

    implicitWidth: 500
    implicitHeight: workBottom > workTop
                    ? Math.min(690, workBottom - workTop) : 690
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

    function showAt(x, y) {
        setPosition(x, y)
        visible = true
    }

    function setPosition(x, y) {
        var widthValue = width > 0 ? width : implicitWidth
        var heightValue = height > 0 ? height : implicitHeight
        var maxX = Math.max(workLeft, workRight - widthValue)
        var maxY = Math.max(workTop, workBottom - heightValue)
        screenPositionX = Math.round(Math.max(workLeft, Math.min(maxX, x)))
        screenPositionY = Math.round(Math.max(workTop, Math.min(maxY, y)))
        placementX = Math.round(screenPositionX)
        placementY = Math.round(screenPositionY)
    }

    function commitPosition() {
        positionCommitted(Math.round(screenPositionX), Math.round(screenPositionY))
    }

    function categoryLabel(category) {
        if (category === "productivity") return "PRODUCTIVITY"
        if (category === "focus") return "FOCUS MILESTONE"
        if (category === "bond") return "OUR BOND"
        return "PERSONAL MOMENT"
    }

    function requestDelete(memoryId) {
        pendingDeleteId = String(memoryId)
        pendingDeleteTitle = ""
        if (memoryController) {
            for (var i = 0; i < memoryController.records.length; ++i) {
                if (String(memoryController.records[i].id) === pendingDeleteId) {
                    pendingDeleteTitle = String(memoryController.records[i].title)
                    break
                }
            }
        }
        pendingClearAll = false
        confirmDialog.open()
    }

    function requestClearAll() {
        pendingDeleteId = ""
        pendingDeleteTitle = ""
        pendingClearAll = true
        confirmDialog.open()
    }

    onWidthChanged: setPosition(screenPositionX, screenPositionY)
    onHeightChanged: setPosition(screenPositionX, screenPositionY)
    onWorkLeftChanged: setPosition(screenPositionX, screenPositionY)
    onWorkTopChanged: setPosition(screenPositionX, screenPositionY)
    onWorkRightChanged: setPosition(screenPositionX, screenPositionY)
    onWorkBottomChanged: setPosition(screenPositionX, screenPositionY)

    Shortcut {
        sequence: "Escape"
        context: Qt.WindowShortcut
        onActivated: journal.closeRequested()
    }

    Rectangle {
        anchors.fill: parent
        color: "#fff7f0"
        radius: 18
        border.color: "#d9aa99"
        border.width: 1
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 17
        spacing: 10

        Item {
            id: memoryHeader
            Layout.fillWidth: true
            Layout.preferredHeight: 62

            RowLayout {
                anchors.fill: parent
                spacing: 12
                z: 1

                Image {
                    Layout.preferredWidth: 48
                    Layout.preferredHeight: 58
                    source: Qt.resolvedUrl("../assets/expressions/idle.png")
                    fillMode: Image.PreserveAspectFit
                    verticalAlignment: Image.AlignBottom
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 2
                    Text {
                        text: "Our Moments"
                        color: "#583b36"
                        font.pixelSize: 21
                        font.bold: true
                    }
                    Text {
                        text: "Little things worth keeping close ♡   ·   Drag here to move"
                        color: "#87675e"
                        font.pixelSize: 11
                    }
                }

                // Reserve the close button's space so the title stays clear.
                Item {
                    Layout.preferredWidth: 34
                    Layout.preferredHeight: 34
                }
            }

            Button {
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                width: 34
                height: 34
                text: "×"
                Accessible.name: "Close Our Moments"
                onClicked: journal.closeRequested()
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

            MouseArea {
                id: headerDragArea
                x: 0
                y: 0
                width: memoryHeader.width - 45
                height: memoryHeader.height
                z: 0
                hoverEnabled: true
                preventStealing: true
                acceptedButtons: Qt.LeftButton
                cursorShape: pressed || containsMouse ? Qt.SizeAllCursor : Qt.ArrowCursor
                onPressed: function (mouse) {
                    var point = headerDragArea.mapToGlobal(mouse.x, mouse.y)
                    journal.dragStartGlobalX = point.x
                    journal.dragStartGlobalY = point.y
                    journal.dragStartWindowX = journal.screenPositionX
                    journal.dragStartWindowY = journal.screenPositionY
                    journal.headerDragging = false
                }
                onPositionChanged: function (mouse) {
                    if (!pressed)
                        return
                    var point = headerDragArea.mapToGlobal(mouse.x, mouse.y)
                    var dx = point.x - journal.dragStartGlobalX
                    var dy = point.y - journal.dragStartGlobalY
                    if (!journal.headerDragging && Math.hypot(dx, dy) < 5)
                        return
                    journal.headerDragging = true
                    journal.setPosition(journal.dragStartWindowX + dx,
                                        journal.dragStartWindowY + dy)
                }
                onReleased: {
                    if (journal.headerDragging)
                        journal.commitPosition()
                    journal.headerDragging = false
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            Layout.preferredHeight: 30
            Text {
                Layout.fillWidth: true
                text: (journal.memoryController ? journal.memoryController.records.length : 0)
                      + " saved moment"
                      + ((journal.memoryController
                          && journal.memoryController.records.length === 1) ? "" : "s")
                color: "#805e55"
                font.pixelSize: 12
                font.bold: true
            }
            Button {
                visible: journal.memoryController
                        && journal.memoryController.storageAvailable
                        && journal.memoryController.records.length > 0
                text: "Clear all"
                onClicked: journal.requestClearAll()
                background: Rectangle {
                    radius: 8
                    color: parent.hovered ? "#f4d9ca" : "#fffaf6"
                    border.color: "#ead0c4"
                }
                contentItem: Text {
                    text: parent.text
                    color: "#946963"
                    font.pixelSize: 11
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                    leftPadding: 10
                    rightPadding: 10
                }
            }
        }

        Text {
            Layout.fillWidth: true
            visible: journal.memoryController
                    && Boolean(journal.memoryController.storageWarning)
            text: journal.memoryController ? journal.memoryController.storageWarning : ""
            color: "#9a625c"
            font.pixelSize: 11
            wrapMode: Text.Wrap
        }

        ListView {
            id: momentList
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            spacing: 8
            model: journal.memoryController ? journal.memoryController.newestFirst : []

            delegate: Item {
                required property var modelData
                width: momentList.width
                height: momentCard.implicitHeight + 8

                Rectangle {
                    id: momentCard
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    implicitHeight: Math.max(102, momentContent.implicitHeight + 22)
                    radius: 12
                    color: "#fffaf6"
                    border.color: "#ead0c4"

                    ColumnLayout {
                        id: momentContent
                        anchors.left: parent.left
                        anchors.right: deleteButton.left
                        anchors.top: parent.top
                        anchors.margins: 11
                        anchors.rightMargin: 8
                        spacing: 4

                        RowLayout {
                            Layout.fillWidth: true
                            Text {
                                Layout.fillWidth: true
                                text: journal.categoryLabel(modelData.category)
                                color: "#b16f69"
                                font.pixelSize: 9
                                font.bold: true
                                font.letterSpacing: 1
                            }
                            Text {
                                text: Qt.formatDateTime(new Date(modelData.createdAt),
                                                       "d MMM yyyy · h:mm ap")
                                color: "#9b8178"
                                font.pixelSize: 9
                            }
                        }

                        Text {
                            Layout.fillWidth: true
                            text: modelData.title
                            color: "#583b36"
                            font.pixelSize: 14
                            font.bold: true
                            wrapMode: Text.Wrap
                        }

                        Text {
                            Layout.fillWidth: true
                            visible: Boolean(modelData.description)
                            text: modelData.description
                            color: "#806b63"
                            font.pixelSize: 11
                            wrapMode: Text.Wrap
                        }
                    }

                    Button {
                        id: deleteButton
                        anchors.right: parent.right
                        anchors.top: parent.top
                        anchors.margins: 8
                        width: 28
                        height: 28
                        text: "⌫"
                        Accessible.name: "Delete " + modelData.title
                        onClicked: journal.requestDelete(modelData.id)
                        background: Rectangle {
                            radius: 8
                            color: parent.hovered ? "#f4d9ca" : "transparent"
                        }
                        contentItem: Text {
                            text: parent.text
                            color: "#9a625c"
                            font.pixelSize: 15
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                        }
                    }
                }
            }

            Column {
                anchors.centerIn: parent
                width: parent.width - 48
                visible: journal.memoryController
                        && journal.memoryController.records.length === 0
                        && !journal.memoryController.storageWarning
                spacing: 8
                Text {
                    width: parent.width
                    text: "No moments saved just yet ♡"
                    color: "#684b43"
                    font.pixelSize: 15
                    font.bold: true
                    horizontalAlignment: Text.AlignHCenter
                }
                Text {
                    width: parent.width
                    text: "Little milestones and personal memories will find a cozy home here."
                    color: "#8b746b"
                    font.pixelSize: 11
                    wrapMode: Text.Wrap
                    horizontalAlignment: Text.AlignHCenter
                }
            }
        }

        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 1
            color: "#e3c3b7"
        }

        ColumnLayout {
            Layout.fillWidth: true
            Layout.preferredHeight: 143
            spacing: 7

            Text {
                text: "Save a personal moment"
                color: "#684b43"
                font.pixelSize: 13
                font.bold: true
            }

            TextField {
                id: titleInput
                Layout.fillWidth: true
                Layout.preferredHeight: 34
                placeholderText: "A short title"
                maximumLength: 90
                color: "#583b36"
                leftPadding: 11
                background: Rectangle {
                    radius: 9
                    color: "#fffaf6"
                    border.color: titleInput.activeFocus ? "#c77f78" : "#e1c7bc"
                }
            }

            TextField {
                id: descriptionInput
                Layout.fillWidth: true
                Layout.preferredHeight: 34
                placeholderText: "A little note (optional)"
                maximumLength: 240
                color: "#583b36"
                leftPadding: 11
                background: Rectangle {
                    radius: 9
                    color: "#fffaf6"
                    border.color: descriptionInput.activeFocus ? "#c77f78" : "#e1c7bc"
                }
            }

            RowLayout {
                Layout.fillWidth: true
                Text {
                    Layout.fillWidth: true
                    text: journal.editorMessage
                    color: "#9a625c"
                    font.pixelSize: 10
                    elide: Text.ElideRight
                }
                Button {
                    text: "Save moment ♡"
                    enabled: journal.memoryController
                             && journal.memoryController.storageAvailable
                    onClicked: {
                        var result = journal.memoryController.addMemory(
                                    "personal", titleInput.text,
                                    descriptionInput.text, "")
                        journal.editorMessage = result.ok
                                ? "A little moment saved. ♡" : result.message
                        if (result.ok) {
                            titleInput.clear()
                            descriptionInput.clear()
                        }
                    }
                    background: Rectangle {
                        radius: 9
                        color: parent.enabled
                               ? parent.hovered ? "#d9928b" : "#e2aaa0"
                               : "#dfd0c9"
                    }
                    contentItem: Text {
                        text: parent.text
                        color: parent.enabled ? "#fffaf6" : "#8b746b"
                        font.pixelSize: 11
                        font.bold: true
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                        leftPadding: 12
                        rightPadding: 12
                    }
                }
            }
        }
    }

    Dialog {
        id: confirmDialog
        parent: Overlay.overlay
        modal: true
        title: journal.pendingClearAll ? "Clear every moment?" : "Delete this moment?"
        standardButtons: Dialog.NoButton
        anchors.centerIn: parent
        width: Math.max(1, Math.min(380,
                                    (parent ? parent.width : journal.width) - 32))
        padding: 14
        spacing: 8

        background: Rectangle {
            radius: 16
            color: "#fff7f0"
            border.color: "#d9aa99"
            border.width: 1
        }

        header: Item {
            implicitHeight: 26
            Text {
                anchors.fill: parent
                text: confirmDialog.title
                color: "#583b36"
                font.pixelSize: 17
                font.bold: true
                wrapMode: Text.Wrap
                verticalAlignment: Text.AlignVCenter
            }
        }

        contentItem: Text {
            id: confirmationText
            text: journal.pendingClearAll
                  ? "Remove all " + (journal.memoryController
                                      ? journal.memoryController.records.length : 0)
                    + " saved memories from this device?"
                  : "Delete “" + (journal.pendingDeleteTitle || "this memory")
                    + "” from Our Moments?"
            color: "#684b43"
            font.pixelSize: 13
            wrapMode: Text.Wrap
        }

        footer: GridLayout {
            columns: confirmDialog.width >= 360 ? 2 : 1
            columnSpacing: 10
            rowSpacing: 6

            Button {
                Layout.fillWidth: true
                Layout.preferredHeight: 36
                text: "Cancel"
                onClicked: confirmDialog.reject()
                background: Rectangle {
                    radius: 9
                    color: parent.hovered ? "#f1d7ca" : "#fffaf6"
                    border.color: "#e5c9bd"
                }
                contentItem: Text {
                    text: parent.text
                    color: "#805e55"
                    font.pixelSize: 12
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
            }

            Button {
                Layout.fillWidth: true
                Layout.preferredHeight: 36
                text: journal.pendingClearAll ? "Clear all memories" : "Delete moment"
                onClicked: confirmDialog.accept()
                background: Rectangle {
                    radius: 9
                    color: parent.hovered ? "#c77f78" : "#d9928b"
                    border.color: "#c77f78"
                }
                contentItem: Text {
                    text: parent.text
                    color: "#fffaf6"
                    font.pixelSize: 12
                    font.bold: true
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
            }
        }

        onAccepted: {
            if (!journal.memoryController)
                return
            var changed = false
            if (journal.pendingClearAll)
                changed = journal.memoryController.clearAll()
            else
                changed = journal.memoryController.removeMemory(journal.pendingDeleteId)
            journal.editorMessage = changed
                    ? journal.pendingClearAll ? "All saved moments were cleared."
                                              : "Moment deleted."
                    : journal.memoryController.storageWarning
                      || "That moment could not be changed. Please try again."
            journal.pendingDeleteId = ""
            journal.pendingDeleteTitle = ""
            journal.pendingClearAll = false
        }
        onRejected: {
            journal.pendingDeleteId = ""
            journal.pendingDeleteTitle = ""
            journal.pendingClearAll = false
        }
    }

    onVisibleChanged: {
        if (!visible)
            editorMessage = ""
    }

}
