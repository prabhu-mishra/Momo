import QtQuick
import qs.config
import qs.components
import qs.modules.settings.parts

// Settings → Plugins → Momo Desktop
SettingGroup {
    id: root
    property var plugin
    readonly property var d: plugin?.daemon ?? null
    title: "Momo Desktop"

    Column {
        width: parent.width
        spacing: 8
        leftPadding: 4

        StyledText {
            width: parent.width - 8
            wrapMode: Text.WordWrap
            text: root.d?.ok ? "Connected to Momo." : (root.d?.error || "Waiting for Momo…")
            color: root.d?.ok ? Theme.colOnSurfaceVariant : Theme.errorColor
            font.pixelSize: 12
        }
        StyledText {
            width: parent.width - 8
            wrapMode: Text.WordWrap
            text: "Click the island for today's list, right-click for Cozy Tasks, middle-click to start or pause the timer. "
                  + "In the launcher, type + and a task."
            color: Theme.colOnSurfaceVariant
            font.pixelSize: 12
        }
        StyledText { text: "Path to momo"; font.pixelSize: 13 }
        TextBox {
            width: Math.min(parent.width - 8, 360)
            text: root.plugin?.get("binary", "momo") ?? "momo"
            placeholderText: "momo"
            onEditingFinished: root.plugin.set("binary", text.trim() || "momo")
        }
    }
}
