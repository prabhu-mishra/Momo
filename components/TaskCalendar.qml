import QtQuick
import QtQuick.Controls

// Compact calendar used both by the task date picker and Upcoming view.
Item {
    id: calendar

    property string selectedDate: ""
    property var taskCounts: ({})
    property bool showTaskMarkers: false
    property string minimumDate: ""
    property bool disablePastDates: false
    property int displayedYear: new Date().getFullYear()
    property int displayedMonth: new Date().getMonth()

    signal dateSelected(string dateKey)

    implicitHeight: 238

    function pad(value) {
        return ("0" + value).slice(-2)
    }

    function dateKey(year, month, day) {
        return year + "-" + pad(month + 1) + "-" + pad(day)
    }

    function monthName(month) {
        return ["January", "February", "March", "April", "May", "June",
                "July", "August", "September", "October", "November", "December"][month]
    }

    function changeMonth(delta) {
        var next = new Date(displayedYear, displayedMonth + delta, 1)
        displayedYear = next.getFullYear()
        displayedMonth = next.getMonth()
    }

    function changeYear(delta) {
        displayedYear += delta
    }

    function dayData(index) {
        var first = new Date(displayedYear, displayedMonth, 1)
        var mondayOffset = (first.getDay() + 6) % 7
        var date = new Date(displayedYear, displayedMonth, 1 + index - mondayOffset)
        var key = dateKey(date.getFullYear(), date.getMonth(), date.getDate())
        var today = new Date()
        var currentDate = minimumDate || dateKey(today.getFullYear(), today.getMonth(), today.getDate())
        return {
            day: date.getDate(),
            key: key,
            inMonth: date.getMonth() === displayedMonth,
            isToday: key === currentDate,
            isSelected: key === selectedDate,
            count: taskCounts && taskCounts[key] ? taskCounts[key] : 0,
            isPast: minimumDate !== "" && key < minimumDate
        }
    }

    function chooseDate(key) {
        if (disablePastDates && minimumDate !== "" && key < minimumDate)
            return
        selectedDate = key
        var parts = key.split("-")
        displayedYear = Number(parts[0])
        displayedMonth = Number(parts[1]) - 1
        dateSelected(key)
    }

    Component.onCompleted: {
        if (selectedDate.length >= 10) {
            var parts = selectedDate.split("-")
            displayedYear = Number(parts[0])
            displayedMonth = Number(parts[1]) - 1
        }
    }

    Column {
        anchors.fill: parent
        spacing: 5

        Row {
            width: parent.width
            height: 32
            Button {
                width: 28
                height: parent.height
                text: "«"
                padding: 0
                Accessible.name: "Previous year"
                onClicked: calendar.changeYear(-1)
                background: Item { }
                contentItem: Text {
                    text: parent.text
                    color: parent.hovered ? "#c77e79" : "#805e55"
                    font.pixelSize: 22
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
            }
            Button {
                width: 28
                height: parent.height
                text: "‹"
                padding: 0
                Accessible.name: "Previous month"
                onClicked: calendar.changeMonth(-1)
                background: Item { }
                contentItem: Text {
                    text: parent.text
                    color: parent.hovered ? "#c77e79" : "#805e55"
                    font.pixelSize: 22
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
            }
            Text {
                width: parent.width - 112
                height: parent.height
                text: calendar.monthName(calendar.displayedMonth) + " " + calendar.displayedYear
                color: "#583b36"
                font.pixelSize: 15
                font.bold: true
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
            }
            Button {
                width: 28
                height: parent.height
                text: "›"
                padding: 0
                Accessible.name: "Next month"
                onClicked: calendar.changeMonth(1)
                background: Item { }
                contentItem: Text {
                    text: parent.text
                    color: parent.hovered ? "#c77e79" : "#805e55"
                    font.pixelSize: 22
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
            }
            Button {
                width: 28
                height: parent.height
                text: "»"
                padding: 0
                Accessible.name: "Next year"
                onClicked: calendar.changeYear(1)
                background: Item { }
                contentItem: Text {
                    text: parent.text
                    color: parent.hovered ? "#c77e79" : "#805e55"
                    font.pixelSize: 22
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
            }
        }

        Row {
            width: parent.width
            height: 20
            Repeater {
                model: ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
                delegate: Text {
                    required property string modelData
                    width: parent.width / 7
                    height: parent.height
                    text: modelData
                    color: "#9a7c72"
                    font.pixelSize: 10
                    font.bold: true
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
            }
        }

        Grid {
            width: parent.width
            height: 6 * 28
            columns: 7
            rows: 6
            Repeater {
                model: 42
                delegate: Item {
                    required property int index
                    width: parent.width / 7
                    height: 28
                    property var cell: calendar.dayData(index)

                    Button {
                        id: dayButton
                        width: 31
                        height: 28
                        anchors.centerIn: parent
                        padding: 0
                        Accessible.name: Qt.formatDate(new Date(Number(cell.key.slice(0, 4)),
                            Number(cell.key.slice(5, 7)) - 1, Number(cell.key.slice(8, 10))),
                            "dddd, d MMMM yyyy")
                        Accessible.description: calendar.disablePastDates && cell.isPast
                                ? "Past dates cannot be selected for a new task" : ""
                        enabled: !(calendar.disablePastDates && cell.isPast)
                        opacity: enabled ? 1 : 0.42
                        onClicked: calendar.chooseDate(cell.key)
                        background: Rectangle {
                            radius: 8
                            color: cell.isSelected ? "#d9928b"
                                   : cell.isToday ? "#fae6df"
                                   : dayButton.hovered ? "#fff0e9" : "transparent"
                            border.color: cell.isToday && !cell.isSelected ? "#d9928b" : "transparent"
                            border.width: 1
                        }
                        contentItem: Item {
                            Text {
                                anchors.centerIn: parent
                                anchors.verticalCenterOffset: calendar.showTaskMarkers && cell.count > 0 ? -2 : 0
                                text: cell.day
                                color: !cell.inMonth ? "#c7b7b0"
                                       : cell.isSelected ? "white" : "#684b43"
                                font.pixelSize: 11
                                font.bold: cell.isSelected || cell.isToday
                            }
                            Rectangle {
                                visible: calendar.showTaskMarkers && cell.count > 0
                                width: 5
                                height: 4
                                radius: 2
                                anchors.horizontalCenter: parent.horizontalCenter
                                anchors.bottom: parent.bottom
                                anchors.bottomMargin: 2
                                color: cell.isSelected ? "white" : "#c77e79"
                            }
                        }
                    }
                }
            }
        }
    }
}
