# Changelog

Notable changes included in the first public preview are recorded here.

## Unreleased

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
