import QtQuick
import QtQuick.Controls

// Editable numeric part for the fullscreen countdown duration.
SpinBox {
    id: field

    property bool compact: false
    property bool pointerHovered: false
    readonly property bool inputFocused: activeFocus || editor.activeFocus
    signal valueEdited(int value)

    implicitWidth: compact ? 78 : 104
    implicitHeight: compact ? 38 : 58
    editable: true
    activeFocusOnTab: true
    hoverEnabled: true
    font.family: "monospace"
    font.pixelSize: compact ? 18 : 27

    textFromValue: function(value, locale) {
        return value < 10 ? "0" + value : String(value)
    }
    valueFromText: function(text, locale) {
        var parsed = parseInt(String(text), 10)
        if (isNaN(parsed))
            return field.value
        return Math.max(field.from, Math.min(field.to, parsed))
    }
    onValueModified: valueEdited(value)

    background: Rectangle {
        radius: field.compact ? 8 : 12
        color: !field.enabled ? "#22FFF9F5"
              : field.down ? "#60D9928B"
              : field.activeFocus ? "#35FFF9F5"
              : field.pointerHovered ? "#2CFFF9F5" : "#1FFFF9F5"
        border.color: field.activeFocus ? "#D9D9928B"
                      : field.pointerHovered ? "#88D9AA99" : "#50D9AA99"
        border.width: field.activeFocus ? 2 : 1

        HoverHandler {
            onHoveredChanged: field.pointerHovered = hovered
        }
    }

    contentItem: TextInput {
        id: editor
        text: field.displayText
        font: field.font
        color: field.enabled ? "#FFF9F5" : "#AFA19B"
        selectionColor: "#C9827B"
        selectedTextColor: "#FFF9F5"
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
        readOnly: !field.editable
        validator: field.validator
        inputMethodHints: Qt.ImhDigitsOnly
        selectByMouse: true
        activeFocusOnTab: true
    }
}
