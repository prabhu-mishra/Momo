# Momo — a cozy desktop companion

[Momo](https://github.com/prabhu-mishra/Momo) is a cozy, anime-inspired desktop companion for Wayland. She lives on your desktop, reacts to clicks and headpats, and keeps you company with gentle dialogue, tasks, timers, and a local journal.

Since v0.2.0 Momo is a single native **Rust** binary (GTK 4 + wlr-layer-shell). It replaces the original QML/Quickshell version and keeps the same features and settings file.

**Website:** https://prabhu-mishra.github.io/Momo/

<p align="center">
  <img src="docs/images/momo-desktop.png" alt="Momo standing on the desktop beside her flower-and-sword wallpaper" width="100%">
</p>

## Screenshots

The desktop image above is the full-screen companion view. The rest of the gallery is grouped below to keep the project page easy to scan.

<details>
<summary>Desktop Companion &amp; Interactions</summary>

<p>
  <img src="docs/images/momo-menu.png" alt="Momo's context menu with expressions and companion actions" width="49%">
  <img src="docs/images/momo-interaction.png" alt="Momo showing a dialogue bubble after an interaction" width="49%">
  <img src="docs/images/momo-quit.png" alt="Momo's farewell bubble when quitting" width="49%">
</p>

</details>

<details>
<summary>Cozy Tasks</summary>

<p>
  <img src="docs/images/cozy-tasks-today.png" alt="Cozy Tasks showing the Today view" width="49%">
  <img src="docs/images/cozy-tasks-upcoming.png" alt="Cozy Tasks showing the Upcoming calendar view" width="49%">
  <img src="docs/images/cozy-tasks-all-tasks.png" alt="Cozy Tasks showing the All Tasks view" width="49%">
  <img src="docs/images/cozy-tasks-history.png" alt="Cozy Tasks showing completed and expired task history" width="49%">
</p>

</details>

<details>
<summary>Stopwatch &amp; Timers</summary>

<p>
  <img src="docs/images/stopwatch.png" alt="Momo's countdown timer panel showing a completed timer and break controls" width="49%">
  <img src="docs/images/timer-fullscreen.png" alt="Fullscreen countdown timer at 4 minutes and 59 seconds" width="49%">
  <img src="docs/images/timer-half-screen.png" alt="Momo's Brake Time focus and break timer panel" width="49%">
</p>

</details>

<details>
<summary>Our Moments</summary>

<p><img src="docs/images/our-moments.png" alt="Our Moments local journal window with its save-a-moment form" width="70%"></p>

</details>

<details>
<summary>Settings Center</summary>

<p>
  <img src="docs/images/settings-personality.png" alt="Settings Center Personality controls" width="49%">
  <img src="docs/images/settings-behaviour.png" alt="Settings Center Behaviour controls for roaming and walking speed" width="49%">
  <img src="docs/images/settings-appearance.png" alt="Settings Center Appearance control for Momo's scale" width="49%">
  <img src="docs/images/settings-general.png" alt="Settings Center General window behaviour information" width="49%">
</p>

</details>


## Features

- **A desktop companion:** expressive character art, click and headpat reactions, a context menu, and a speech bubble. Drag Momo anywhere on the screen. Only her body takes input, so desktop clicks pass straight through everywhere else.
- **Offline sound effects:** short original chimes and pops for headpats, expressions, greetings, goodbyes, completed tasks, and finished timers. They're on by default at 45% volume; change this in Settings → General.
- **Animation and roaming:** idle breathing, a walk cycle, a walk preview, optional autonomous roaming with adjustable speed, and Reduced Motion.
- **Say something:** `momo --say "Build done!"` shows a bubble from any script or keybind.
- **New art, when you have it:** a chibi art set, three-step blinks and a moving mouth while she talks. See [the picture rules and prompts](assets/chibi/README.md).
- **Extra poses:** waving hello and bye, a wink, sitting with you during focus, fanning a hot PC, holding a ringing alarm clock, curled up asleep while you're away, and thinking while you type a task. Each shows up once its picture is in `assets/poses/` (see [the prompts and picture rules](assets/poses/README.md)); until then Momo keeps her usual art.
- **Little effects:** hearts and a squish on a headpat, sparkles when she's happy, an anger mark 💢 when she pouts, and a "?" when she's curious. They're drawn only while they play, and Reduced Motion turns them off. `momo --react headpat` (or happy, pout, curious, sleepy, idle) triggers one from a keybind.
- **Personality and dialogue:** optional pointer awareness, daily and welcome-back greetings, Hinglish dialogue, focus nudges, a daily summary, and memory callbacks.
- **Settings Center:** General, Appearance, Behaviour, Personality, Care, and Our Moments tabs in one compact window.
- **Cozy Tasks:** Today, Upcoming (with a calendar), All Tasks, and History views. Tasks can have notes, priorities, and due dates/times, and every task shows a countdown ("in 3h", "tomorrow", "overdue"). You can drag tasks to reorder them.
- **Quick add:** `momo --quick-add` pops up a one-line box from anywhere. It understands `today`, `tomorrow`/`kal`, weekdays, times like `17:30` or `5pm`, and `!` for high priority, e.g. `Submit report fri 5pm !`.
- **Task reminders:** Momo speaks up 15 minutes before and when a timed task is due, and also sends a desktop notification.
- **Calendar import:** follow `.ics` files or calendar links (Google Calendar's secret iCal address, Outlook, Proton, college timetables). Events in the next 7 days become tasks with reminders, and Momo re-reads them every 30 minutes. Moved events are updated, cancelled ones removed, and a task you delete stays deleted. Add calendars in Settings → Care or with `momo --import-ics`.
- **Care:** water, stretch, and 20-20-20 eye-break reminders that count only active time, a bedtime nudge after the hour you choose, and low-battery warnings at 20%, 10%, and 5%. Everything is configurable in Settings → Care.
- **Away detection:** when you step away, Momo naps, pauses a Brake Time focus session, and restarts the break timers. When you're back she tells you how long you were gone. It uses the Wayland idle protocol, so a playing video doesn't count as away.
- **Your rhythm:** focus minutes and finished tasks per day, a 🔥 streak, a weekly bar chart in Our Moments, and an automatic weekly recap saved as a moment. The daily greeting mentions your next deadline.
- **Timers:** Countdown, Stopwatch, and Brake Time (pomodoro) with a fullscreen view. Timers keep running while hidden and recover from a restart using wall-clock time.
- **Our Moments:** a local journal for your notes and for task, focus, and affinity milestones. It lives in its own Settings tab; `momo --open memories` jumps straight to it.
- **Alarms:** right-click → Alarms (or `momo --open alarms`) shows a live clock and your alarms. Each rings once or on the weekdays you pick, with a label. A ringing alarm shows a card with Snooze (10 min) and Stop, chimes until you answer (it snoozes itself after 3 minutes), sends a desktop notification and alerts your Momo Link devices. From a terminal or keybind: `momo --alarm 7:30 Gym`, `momo --stop-alarm`, `momo --snooze`.
- **PC health:** right-click → PC Health (or `momo --open health`) shows CPU, memory, CPU temperature, disk, fans and uptime, read from /proc and /sys. In the background Momo looks every 30 seconds and speaks up when the PC runs hot (90 °C), the CPU is stuck at full speed for 2 minutes, or memory or the disk is nearly full, at most once every 30 minutes and never over a fullscreen app. She leaves a sleeping laptop GPU alone. Switch it off in Settings → Care.
- **Music Awareness:** shows the track and artist from any MPRIS player. Momo listens to D-Bus signals rather than polling, never controls playback, and never captures audio.

## Status bar (Waybar)

`momo status` prints one line of JSON (text, tooltip, class) and doesn't start the GUI. `momo status --watch` keeps running and prints a new line only when something changes. It works even when Momo isn't running.

- **Text:** the running timer (`🍅 18:32`, `☕ 03:10`, `⏱ 12:00`), otherwise the number of tasks open today (`✿ 3`).
- **Tooltip:** today's list, the next deadlines, and your rhythm.

```jsonc
// ~/.config/waybar/config
"custom/momo": {
  "exec": "momo status --watch",
  "return-type": "json",
  "on-click": "momo --open tasks",
  "on-click-right": "momo --quick-add"
}
```

CSS classes: `focus`, `shortBreak`, `longBreak`, `countdown`, `stopwatch`, `tasks`, `idle`.

The JSON also has a `momo` object (timer, today's tasks with ids, upcoming tasks, streak) for bars that draw their own popup.

## NullRoot-Shell plugin

`integrations/nullroot/momo-desktop` puts Momo in the [NullRoot-Shell](https://github.com/prabhu-mishra/NullRoot-Shell) bar: the running timer or the number of tasks left today. Click it for today's list (click a task to tick it off), the timer and a quick-add box. Right-click opens Cozy Tasks, and middle-click starts or pauses the timer. In the launcher, type `+` and a task.

```sh
python3 ~/.config/quickshell/nullroot/scripts/plugin.py install integrations/nullroot/momo-desktop
```

Then switch it on in NullRoot Settings → Plugins. It finds `momo` on your PATH or in `~/.local/bin`; set another path in the plugin's settings.

## Keybinds (Hyprland example)

```ini
bind = SUPER, T, exec, momo --quick-add
bind = SUPER SHIFT, T, exec, momo --open tasks
bind = SUPER, P, exec, momo --open timer
bind = SUPER, H, exec, momo --react headpat
bind = SUPER, A, exec, momo --stop-alarm
```

## Why Rust

| | QML / Quickshell (v0.1) | Rust (v0.2) |
|---|---|---|
| Runtime | Quickshell + Qt 6 QML engine + JS | one ~1.1 MB binary |
| Surfaces | full-screen transparent overlay | pet-sized layer surface, moved by margins |
| Idle CPU (static pose) | QML timers & bindings | **0%**: no polling and no wakeups |
| Memory (RSS) | Qt/QML engine + scene graph | about 40–50 MB, mostly shared GTK libs |
| Timers | many interval timers | one deadline-driven GLib timeout |

Other details:

- Art is decoded lazily, downscaled once to display size, and cached. Walk frames are freed when Momo stops walking.
- Animations only run while something is actually moving: about 8 fps for breathing, 20 fps for floating notes, and capped at 60 fps for walking. Floating notes repaint only their own small overlay layer.
- Panels (Settings, Tasks, Timer, Journal) are created when opened and destroyed when closed.
- The CPU renderer (`GSK_RENDERER=cairo`) is the default because it uses far less memory than a GL/Vulkan context for a few small surfaces. You can override it with the environment variable.

## Requirements

- A Wayland compositor with **wlr-layer-shell** (Hyprland, Sway, river, niri, Wayfire, KDE Plasma 6…). It has been tested on Arch Linux with Hyprland.
- Runtime: `gtk4` (4.12+, with GLib 2.80+), `gtk4-layer-shell`, and optionally `pw-play` (PipeWire) or `paplay` for sound, and `curl` for calendar links.
- Build: Rust 1.93+ (`cargo`) and `pkgconf`.

On Arch:

```sh
sudo pacman -S --needed rust pkgconf gtk4 gtk4-layer-shell pipewire
```

## Install

```sh
git clone https://github.com/prabhu-mishra/Momo.git
cd Momo
./scripts/install.sh              # add --autostart to start on login
```

This builds a release binary and installs:

- `~/.local/bin/momo`
- assets in `~/.local/share/momo/assets`
- a desktop entry in `~/.local/share/applications`

No root access is needed. Set `PREFIX=…` to install somewhere else.

To update, run `git pull --ff-only` and then `./scripts/install.sh` again. Your settings are kept.

## Launch and use

```sh
momo                 # start (a second launch is ignored: single instance)
momo --quit          # ask the running Momo to say goodbye and exit
momo --quick-add     # one-line box to add a task
momo --add "Gym kal 7pm !"   # add a task straight from the terminal
momo --done ID       # tick off a task (ids are in `momo status`)
momo --timer         # start, pause or resume the timer
momo --import-ics ~/exams.ics            # follow a calendar file…
momo --import-ics https://…/basic.ics    # …or a calendar link
momo --sync-calendars                    # re-read calendars now
momo status --watch  # JSON for Waybar / any bar
momo --open settings # open: menu, settings, tasks, timer, memories (bind it to a key!)
cargo run --release  # run straight from a checkout
```

Right-click Momo to open her menu: expressions, **Settings**, **Timer**, **Cozy Tasks**, **Today's Rhythm**, walk preview, Reduced Motion, Roaming, and **Quit Momo**. Left-click for a reaction. Drag to move her. Shake her while dragging, or toss her upwards, for a surprise.

## Settings and local data

Everything is stored locally in one INI file. There's no account, telemetry, or network access.

- The default location is `$XDG_CONFIG_HOME/momo/settings.ini`, or `~/.config/momo/settings.ini` if that variable isn't set. To use another file, pass `momo --settings-file PATH` or set `MOMO_SETTINGS_FILE`.
- The format is QSettings-compatible, so a `settings.ini` from the QML version keeps working. Copy it into place to keep your tasks, memories, affinity, and position. [`settings.ini.example`](settings.ini.example) lists the defaults.
- `MOMO_MONITOR=eDP-1` picks the output Momo lives on. Without it, Momo uses the built-in panel if there is one, otherwise the first monitor. `MOMO_ASSETS` overrides where the art and sounds are loaded from.

## Uninstall

```sh
./scripts/uninstall.sh           # keeps settings, tasks and memories
./scripts/uninstall.sh --purge   # also deletes ~/.config/momo
```

## Troubleshooting

- *"compositor does not support wlr-layer-shell":* GNOME/Mutter doesn't implement layer-shell. Use a compositor from the list above.
- *Momo is quiet:* check Settings → General and make sure `pw-play` or `paplay` is installed.
- *No music notes:* the player must publish MPRIS metadata, and Music Awareness must be on in Settings → Personality.
- *Wrong screen:* set `MOMO_MONITOR` to the connector name shown by `hyprctl monitors` or `wlr-randr`.

## Development

```sh
cargo test                # brain, timers, tasks, memories, settings, dialogue
cargo build --release
```

The code is organised as follows:

- `src/brain.rs` is the deterministic state machine for expressions, dialogue, affinity, roaming, and goodbye.
- `src/ui/` holds the GTK views.
- `tasks.rs`, `timer.rs`, `memories.rs`, and `settings.rs` are plain Rust with unit tests.

To regenerate the sound effects, run `python3 scripts/generate_sound_effects.py`. See [`assets/README.md`](assets/README.md) for the assets.

## Contributing

[Open an issue](https://github.com/prabhu-mishra/Momo/issues) or send a focused pull request. For behaviour changes, please describe your compositor and the steps to reproduce.

## License and artwork

The original Momo code and the sound effects generated for this project are licensed under the GNU General Public License, version 3 only (`GPL-3.0-only`). See [`LICENSE`](LICENSE).

The code license does not automatically grant rights to third-party character artwork, pre-existing bundled images, or wallpaper shown in screenshots. Their provenance and reuse terms are not established here. Check with the rights holders before reusing or redistributing those materials.
