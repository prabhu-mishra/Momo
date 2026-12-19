import QtQuick
import Quickshell
import Quickshell.Io

// Follows `momo status --watch` (one JSON line per change; it sleeps while
// nothing happens) and runs Momo's commands. Other parts read plugin.daemon.
Scope {
    id: root
    property var plugin

    readonly property string bin: plugin?.get("binary", "momo") || "momo"
    property bool ok: false            // got at least one good line
    property string error: ""
    property string text: ""
    property var timer: null           // { kind, time, paused } or null
    property var today: []             // [{ id, title, time, priority, overdue }]
    property var upcoming: []          // [{ id, title, when }]
    property int doneToday: 0
    property int focusMin: 0
    property int streak: 0

    // Runs momo with these arguments. Quickshell's PATH often lacks
    // ~/.local/bin (where scripts/install.sh puts it), so look there too.
    readonly property string finder: 'b="$1"; shift; if [ "$b" = momo ] && ! command -v momo >/dev/null 2>&1 '
        + '&& [ -x "$HOME/.local/bin/momo" ]; then b="$HOME/.local/bin/momo"; fi; exec "$b" "$@"'
    function cmd(args) { return ["sh", "-c", finder, "sh", root.bin].concat(args) }
    function run(args) {
        Quickshell.execDetached(cmd(args))
    }
    function add(text) { if (text.trim()) run(["--add", text.trim()]) }
    function done(id) { run(["--done", id]) }
    function toggleTimer() { run(["--timer"]) }
    function open(panel) { run(["--open", panel]) }

    function focusLabel(min) {
        return min >= 60 ? Math.floor(min / 60) + "h " + (min % 60) + "m" : min + "m"
    }

    Process {
        id: watch
        command: root.cmd(["status", "--watch"])
        running: !!root.plugin
        stdout: SplitParser {
            onRead: line => {
                try {
                    const d = JSON.parse(line)
                    const m = d.momo ?? {}
                    root.text = d.text ?? ""
                    root.timer = m.timer ?? null
                    root.today = m.today ?? []
                    root.upcoming = m.upcoming ?? []
                    root.doneToday = m.doneToday ?? 0
                    root.focusMin = m.focusMin ?? 0
                    root.streak = m.streak ?? 0
                    root.ok = true
                    root.error = ""
                } catch (e) {
                    console.warn("momo-desktop: bad status line", e)
                }
            }
        }
        stderr: StdioCollector { id: err }
        onExited: code => {
            root.ok = false
            root.error = code === 127 || code === -2 ? "Can't find “" + root.bin + "”. Set its path in the plugin's settings."
                       : (err.text.trim() || "momo status stopped (" + code + ")")
            retry.restart()
        }
    }
    // The watcher only stops if Momo was uninstalled or upgraded; try again later.
    Timer { id: retry; interval: 15000; onTriggered: watch.running = true }
    onBinChanged: { watch.running = false; watch.running = true }
}
