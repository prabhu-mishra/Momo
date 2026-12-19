import QtQuick
import Quickshell

// Launcher: "+ Gym kal 7pm !" adds a task to Momo's list.
Scope {
    property var plugin

    function items(text) {
        if (!text)
            return [{ name: "Add a task to Momo", comment: "e.g. + Submit report fri 5pm !", icon: "add_task" }]
        return [{ name: "Add “" + text + "”", comment: "Momo understands today, kal, weekdays, 5pm and ! for priority",
                  icon: "add_task", text: text }]
    }

    function run(item) {
        if (item.text) plugin.daemon?.add(item.text)
    }
}
