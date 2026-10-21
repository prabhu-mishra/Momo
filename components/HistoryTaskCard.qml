import QtQuick
import QtQuick.Controls

Rectangle {
    id: card

    property var task
    property string statusText: ""
    property color statusColor: "#806b63"
    property string primaryLabel: "Edit"

    signal primaryRequested()
    signal deleteRequested()

    implicitHeight: content.implicitHeight + 18
    height: implicitHeight
    radius: 11
    color: "#fbf3ed"
    border.color: "#eadbd3"

    Column {
        id: content
        anchors.fill: parent
        anchors.margins: 9
        spacing: 4
        Row {
            width: parent.width
            spacing: 6
            Text {
                width: parent.width - 124
                anchors.verticalCenter: parent.verticalCenter
                text: card.task ? card.task.title : ""
                color: "#583b36"
                font.pixelSize: 12
                font.bold: true
                wrapMode: Text.Wrap
            }
            Button {
                width: 56
                height: 27
                text: card.primaryLabel
                Accessible.name: card.primaryLabel + " " + (card.task ? card.task.title : "task")
                onClicked: card.primaryRequested()
                background: Rectangle {
                    radius: 7
                    color: parent.hovered ? "#f1d7ca" : "#fff7f0"
                    border.color: "#ead0c4"
                }
                contentItem: Text {
                    text: parent.text
                    color: "#684b43"
                    font.pixelSize: 9
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
            }
            Button {
                width: 56
                height: 27
                text: "Delete"
                Accessible.name: "Delete " + (card.task ? card.task.title : "task")
                onClicked: card.deleteRequested()
                background: Rectangle {
                    radius: 7
                    color: parent.hovered ? "#f6e2dd" : "#fff7f4"
                    border.color: "#eed5ce"
                }
                contentItem: Text {
                    text: parent.text
                    color: "#a55f59"
                    font.pixelSize: 9
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
            }
        }
        Text {
            visible: card.task && card.task.notes !== ""
            width: parent.width
            text: card.task ? card.task.notes : ""
            color: "#87675e"
            font.pixelSize: 10
            wrapMode: Text.Wrap
            maximumLineCount: 2
            elide: Text.ElideRight
        }
        Row {
            width: parent.width
            spacing: 10
            Text {
                text: card.statusText
                color: card.statusColor
                font.pixelSize: 9
                font.bold: true
                elide: Text.ElideRight
            }
            Text {
                text: card.task ? card.task.priority.toUpperCase() : ""
                color: "#8b786f"
                font.pixelSize: 9
                font.bold: true
            }
        }
    }
}
