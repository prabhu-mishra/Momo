# Changelog

Notable changes included in the first public preview are recorded here.

## Unreleased — Momo Link notifications and clipboard

- **Cute effects on the desktop:** hearts and a squish on a headpat, sparkles when Momo is happy, an anger mark when she pouts, and a "?" when she's curious. No CPU is used while nothing plays, and Reduced Motion turns them off.
- **Real blinks and a talking mouth:** new blink frames (half and fully closed eyes) and two mouth frames, painted onto the idle art so they line up exactly. Momo now blinks half → closed → half and moves her mouth when she talks.
- **Ready for new art:** a chibi art set (`assets/chibi/`), three-step blinks (`blink-half.png`, `blink-closed.png`) and a moving mouth while Momo talks (`talk-1.png`, `talk-2.png`). Each works as soon as its picture is installed; `assets/chibi/README.md` has the rules and prompts.
- **`momo --say TEXT`:** Momo says TEXT in a speech bubble, handy at the end of a script (`make && momo --say "Build done!"`).
- **Big head when small:** below 100% size Momo's head is drawn bigger (up to 1.35× at 60%), chibi style, so her face stays easy to see.
- **Livelier blinking:** blinks last a little longer, come at random 2–6 s gaps, and are sometimes a quick double blink.
- **Extra poses, ready for art:** wave, wink, sit (during focus), fan (hot PC), alarm, deep sleep (away) and think (Quick Add). Each appears once its picture is in `assets/poses/`; `assets/poses/README.md` has the picture rules and prompts.
- **Alarms:** a live clock and alarms that ring once or on chosen weekdays (right-click → Alarms, `momo --open alarms`, `momo --alarm 7:30 Gym`). A ringing alarm shows Snooze and Stop, chimes until answered, and also notifies your desktop and Momo Link devices. `momo --stop-alarm` and `momo --snooze` work from a keybind.
- **PC health:** a card with CPU, memory, temperature, disk, fans and uptime (right-click → PC Health, or `momo --open health`). Momo speaks up when the PC runs hot or memory or the disk is nearly full. Settings → Care → PC health switches it off.
- `momo --react EXPRESSION` gives Momo a headpat (or another expression) from a keybind or script.

- **Phone notifications on the PC:** every app's notifications show up as desktop notifications (silent and system ones stay on the phone), plus a short Momo bubble. Turn off "All apps" in Momo Link to pick apps instead. A notification cleared on the phone goes away on the PC too.
- **Reply from the PC:** chats that can be answered from the phone's notification (WhatsApp, Telegram, Messages…) get a Reply button on the desktop. Type, press Enter, and the phone sends it.
- **Shared clipboard:** text copied on the PC lands on your devices. A device sends its clipboard with the "Send clipboard" Quick Settings tile, the button on the Momo Link notification, or Share → Send to PC, and Momo passes it on to your other devices. Copies that password managers mark as secret are never sent.
- Switches for both in Settings → Devices and in the app.
- **Day and night theme in Momo Link:** a sun/moon button on the home screen, and Auto / Day / Night in Settings (Auto follows the phone). Momo's pictures no longer show a faint box behind them on the light theme.
- **Widget in sync with the app:** it follows the app's theme, shows the same face and line as the app (sleepy while the PC is out of reach or you're away), and has its own stats line. A paused timer no longer drifts on the widget.

## v0.5.0 — Momo Link (PC side)

- **Momo Link server** for the upcoming Android app. Settings → Devices (new tab) or `momo link pair` pairs a phone or tablet with a QR code that works once and expires in 5 minutes. Several devices can be paired at once.
- **Encrypted:** TLS 1.3 with a self-signed certificate that the app pins (its fingerprint is in the QR). Each device gets a 256-bit token, and Momo stores only its hash. Failed attempts are rate-limited, and removing a device disconnects it right away.
- **Per device:** Momo's reminders, finished timers, and breaks go to the device never, only when you're away from the PC, or always. Devices can add and tick tasks, start or pause the timer, and send their battery level and incoming calls, which show up as bubbles on the PC.
- **No polling:** each device thread sleeps until something happens, with a ping every 30 seconds. The server runs only while the link is switched on (off by default).
- `momo link devices` and `momo link remove ID`.
- The `momo status` timer also includes `ms` and `running`.

## v0.4.0 — Calendars and the bar

- **Calendar import:** follow .ics files or links (Settings → Care → Calendar, or `momo --import-ics`). The next 7 days of events (1–30, adjustable) become tasks with reminders, re-read every 30 minutes. It handles repeating events (daily, weekly, monthly, yearly with INTERVAL, COUNT, UNTIL, EXDATE), moved and cancelled instances, all-day events, and UTC times. Moved events are updated, cancelled ones removed, and tasks you delete stay deleted.
- **New commands** sent to the running Momo: `--add TEXT`, `--done ID`, `--timer`, `--import-ics SOURCE`, `--sync-calendars`. `--add` prints what it added, or the reason it couldn't.
- **`momo status`** also includes a `momo` object with the timer, today's tasks (with ids), upcoming tasks, and stats.
- **NullRoot-Shell plugin** (`integrations/nullroot/momo-desktop`): a bar island with the timer or tasks left, a popup to tick tasks off, add tasks, and start or pause the timer, plus `+` in the launcher.
- Momo now needs GLib 2.80 or newer.

## v0.3.0 — Helpful Momo

- **Task reminders** 15 minutes before and when a timed task is due, shown in a bubble and as a desktop notification. Reminders are shown only once, and long-missed ones are skipped.
- **Quick add** (`momo --quick-add`, also in the menu): a one-line box that understands dates, weekdays, times, and `!` for priority.
- **Care tab:** water, stretch, and 20-20-20 eye-break reminders (active time only), a bedtime nudge, and low-battery warnings via UPower signals.
- **Away detection** with the Wayland ext-idle-notify protocol: Momo naps, pauses Brake Time focus, restarts break timers, and welcomes you back.
- **Rhythm stats:** per-day focus minutes and finished tasks, streaks, a weekly chart in Our Moments, and an automatic weekly recap moment.
- **Deadline countdowns** on every task ("in 3h", "tomorrow"). The next deadline appears in Cozy Tasks and in the daily greeting.
- **`momo status [--watch]`:** JSON for Waybar or any status bar, with no GUI needed.
- The desktop entry is now `io.github.prabhu_mishra.Momo.desktop`, so notifications match the app.

## v0.2.0 — Rust rewrite

- Rewrote Momo as a single native Rust binary on GTK 4 and gtk4-layer-shell, replacing Quickshell/QML. The features, dialogue, and the QSettings-compatible `settings.ini` format are all kept.
- The pet now uses a small surface the size of the pet, moved by layer margins, instead of a full-screen overlay. Input is limited to her body.
- Idle CPU is now 0%: every timer is driven by deadlines from a single GLib timeout, and animations run only while something moves. Floating notes repaint only their own layer.
- Art is decoded lazily and downscaled to display size. Walk frames are released when Momo isn't walking. Panels are created when opened and destroyed when closed.
- Music Awareness uses MPRIS D-Bus signals (debounced) instead of polling.
- Sound effects are played with `pw-play`/`paplay` instead of Qt Multimedia.
- Added `momo --quit`, `--settings-file`, a single-instance guard, and a graceful goodbye on SIGTERM/SIGINT.
- Replaced the Python installer with `scripts/install.sh` and `scripts/uninstall.sh` (user-local, no root).
- Our Moments is now a tab inside the Settings Center instead of a separate window.
- Added unit tests for the brain, timers, tasks, memories, settings, and dialogue.

## v0.1.x (QML)

### Sound effects

- Added original offline chimes and soft pops for headpats, deliberate expression choices, happy/playful and milestone reactions, welcome-back greetings, graceful goodbye, task completion, countdown completion, and completed focus sessions.
- Added compact mono WAV effects synthesized from scratch with the included Python standard-library generator; no spoken audio, downloaded sound pack, or runtime network access is used.
- Added Sound Effects and Volume controls in Settings → General. Effects default to enabled at 45% volume; both settings persist in the existing Momo settings file and take effect live.
- Added Qt Multimedia module detection and the `qt6-multimedia` package to the installer’s existing explicit allowlist.
- Documented supported sound events, the settings defaults and persistence, dependency requirements, and the reproducible asset workflow in the README and asset guide.

## v0.1.0 — First Public Preview

### Desktop pet and interaction

- Added the Momo desktop companion with selectable expressions, click and headpat reactions, context menu, and welcome/dialogue bubble.
- Kept the pet surface stationary in a transparent full-screen overlay; pet movement happens within that surface and the Region mask allows click-through outside interactive areas.
- Added a floating Settings Center with General, Appearance, Behaviour, and Personality sections, plus an Our Moments action.

### Animation and roaming

- Added idle and walk animation states, a walk preview, optional autonomous roaming, and adjustable walking speed.
- Added Reduced Motion support and bounded, persisted character scaling.

### Personality and dialogue

- Added configurable pointer awareness, living-personality reactions, welcome-back and daily greetings, dialogue, focus nudges, daily summaries, and optional memory callbacks.
- Added affinity points, completed-headpat tracking, and milestone reactions.

### Tasks and memories

- Added Cozy Tasks with Today, Upcoming, All Tasks, and History views; tasks support notes, priorities, optional due dates/times, editing, completion, reordering, and deletion.
- Added the local Our Moments journal for personal entries and selected task, focus, and affinity milestones, with deletion controls and optional callbacks.

### Timers and music

- Added Countdown, Stopwatch, and Brake Time focus/break modes, persistent timer state, and a fullscreen timer view.
- Added optional MPRIS track and artist awareness for music notes and a now-playing bubble.

### Installer and data

- Added an Arch-based installer with dependency checks, an explicit package allowlist and consent prompts, staged user-local installation, optional launcher/menu/autostart entries, and upgrade backups.
- Added a confirmed uninstaller with a dry-run preview, manifest-limited application removal, graceful shutdown handoff, and preservation of user settings and unknown app files.
- Kept installed settings and persistent task, timer, affinity, and journal data in the user configuration directory; checkout runs use a local settings file.

### Documentation

- Added user-facing installation, configuration, update, troubleshooting, and uninstall guidance, with a collapsible gallery of application screenshots.
- Clarified that the walk preview is character artwork rather than an application screenshot.
