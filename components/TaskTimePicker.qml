import QtQuick
import QtQuick.Controls

// Optional, exact-minute 12-hour selector. Task data remains stored as local
// 24-hour HH:MM, so existing records need no migration.
Item {
    id: picker

    property int hour: 6
    property int minute: 0
    property string period: "PM"
    property bool hasTime: false

    implicitHeight: hasTime ? 145 : 34

    function pad(value) {
        return ("0" + value).slice(-2)
    }

    function to24Hour(hourValue, minuteValue, periodValue) {
        var h = Number(hourValue)
        var m = Number(minuteValue)
        var meridiem = String(periodValue || "").toUpperCase()
        if (h < 1 || h > 12 || Math.floor(h) !== h || m < 0 || m > 59
                || Math.floor(m) !== m || (meridiem !== "AM" && meridiem !== "PM"))
            return ""
        var convertedHour = (h % 12) + (meridiem === "PM" ? 12 : 0)
        return pad(convertedHour) + ":" + pad(m)
    }

    function format24Hour(value) {
        var match = /^(\d{2}):(\d{2})$/.exec(String(value || ""))
        if (!match)
            return ""
        var h = Number(match[1])
        var m = Number(match[2])
        if (h > 23 || m > 59)
            return ""
        return pad((h % 12) || 12) + ":" + pad(m) + " " + (h < 12 ? "AM" : "PM")
    }

    function setFrom24Hour(value) {
        var match = /^(\d{2}):(\d{2})$/.exec(String(value || ""))
        if (!match)
            return false
        var h = Number(match[1])
        var m = Number(match[2])
        if (h > 23 || m > 59)
            return false
        hour = (h % 12) || 12
        minute = m
        period = h < 12 ? "AM" : "PM"
        hasTime = true
        return true
    }

    function value24Hour() {
        return hasTime ? to24Hour(hour, minute, period) : ""
    }

    Row {
        anchors.fill: parent
        spacing: 8

        Button {
            visible: !picker.hasTime
            width: parent.width
            height: 34
            text: "+ Add a specific time"
            Accessible.name: "Add optional due time"
            onClicked: picker.hasTime = true
            background: Rectangle {
                radius: 9
                color: parent.hovered ? "#f8e5dd" : "#fffaf6"
                border.color: parent.activeFocus ? "#d9928b" : "#e8d5cb"
            }
            contentItem: Text {
                text: parent.text
                color: "#805e55"
                font.pixelSize: 10
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
            }
        }

        Column {
            visible: picker.hasTime
            width: parent.width
            spacing: 5

            Row {
                width: parent.width
                height: 26
                Text {
                    text: "Due time"
                    color: "#806b63"
                    font.pixelSize: 10
                    font.bold: true
                    anchors.verticalCenter: parent.verticalCenter
                }
                Item { width: 8; height: 1 }
                Text {
                    text: picker.pad(picker.hour) + ":" + picker.pad(picker.minute)
                          + " " + picker.period
                    color: "#583b36"
                    font.pixelSize: 16
                    font.bold: true
                    font.family: "monospace"
                    anchors.verticalCenter: parent.verticalCenter
                }
                Item { width: 8; height: 1 }
                Button {
                    width: 24
                    height: 24
                    text: "×"
                    Accessible.name: "Remove due time"
                    onClicked: picker.hasTime = false
                    background: Rectangle {
                        radius: 7
                        color: parent.hovered ? "#f6e2dd" : "transparent"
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

            Row {
                width: parent.width
                height: 107
                spacing: 8

                Column {
                    width: (parent.width - 16) * 0.34
                    spacing: 3
                    Text {
                        width: parent.width
                        text: "Hour"
                        color: "#9a7c72"
                        font.pixelSize: 9
                        horizontalAlignment: Text.AlignHCenter
                    }
                    SpinBox {
                        id: hourControl
                        width: parent.width
                        height: 82
                        from: 1
                        to: 12
                        value: picker.hour
                        editable: true
                        activeFocusOnTab: true
                        Accessible.name: "Hour, 1 to 12"
                        font.family: "monospace"
                        font.pixelSize: 17
                        onValueModified: picker.hour = value
                        background: Rectangle {
                            radius: 9
                            color: "#fffaf6"
                            border.width: hourControl.activeFocus ? 2 : 1
                            border.color: hourControl.activeFocus ? "#d9928b" : "#e8d5cb"
                        }
                        contentItem: TextInput {
                            text: hourControl.displayText
                            font: hourControl.font
                            color: "#583b36"
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                            readOnly: !hourControl.editable
                            validator: hourControl.validator
                            inputMethodHints: Qt.ImhDigitsOnly
                            activeFocusOnTab: true
                        }
                    }
                }

                Column {
                    width: (parent.width - 16) * 0.34
                    spacing: 3
                    Text {
                        width: parent.width
                        text: "Minute"
                        color: "#9a7c72"
                        font.pixelSize: 9
                        horizontalAlignment: Text.AlignHCenter
                    }
                    SpinBox {
                        id: minuteControl
                        width: parent.width
                        height: 82
                        from: 0
                        to: 59
                        value: picker.minute
                        editable: true
                        activeFocusOnTab: true
                        Accessible.name: "Minute, 00 to 59"
                        font.family: "monospace"
                        font.pixelSize: 17
                        textFromValue: function(value, locale) { return picker.pad(value) }
                        valueFromText: function(text, locale) {
                            var parsed = parseInt(String(text), 10)
                            return isNaN(parsed) ? minuteControl.value : Math.max(0, Math.min(59, parsed))
                        }
                        onValueModified: picker.minute = value
                        background: Rectangle {
                            radius: 9
                            color: "#fffaf6"
                            border.width: minuteControl.activeFocus ? 2 : 1
                            border.color: minuteControl.activeFocus ? "#d9928b" : "#e8d5cb"
                        }
                        contentItem: TextInput {
                            text: minuteControl.displayText
                            font: minuteControl.font
                            color: "#583b36"
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                            readOnly: !minuteControl.editable
                            validator: minuteControl.validator
                            inputMethodHints: Qt.ImhDigitsOnly
                            activeFocusOnTab: true
                        }
                    }
                }

                Column {
                    width: (parent.width - 16) * 0.32
                    spacing: 3
                    Text {
                        width: parent.width
                        text: "AM/PM"
                        color: "#9a7c72"
                        font.pixelSize: 9
                        horizontalAlignment: Text.AlignHCenter
                    }
                    Column {
                        width: parent.width
                        height: 82
                        spacing: 4
                        Repeater {
                            model: ["AM", "PM"]
                            delegate: Button {
                                required property string modelData
                                width: parent.width
                                height: 39
                                text: modelData
                                Accessible.name: modelData
                                checkable: true
                                checked: picker.period === modelData
                                onClicked: picker.period = modelData
                                background: Rectangle {
                                    radius: 8
                                    color: parent.checked ? "#d9928b" : "#fffaf6"
                                    border.color: parent.checked ? "#c77e79" : "#e8d5cb"
                                }
                                contentItem: Text {
                                    text: parent.text
                                    color: parent.checked ? "white" : "#684b43"
                                    font.pixelSize: 11
                                    font.bold: true
                                    horizontalAlignment: Text.AlignHCenter
                                    verticalAlignment: Text.AlignVCenter
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
