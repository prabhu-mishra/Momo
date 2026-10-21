# Changelog

Notable changes included in the first public preview are recorded here.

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
