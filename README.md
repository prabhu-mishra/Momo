# Momo — Your Desktop Companion

Momo is a small, local desktop pet built with Quickshell 0.3.2 and QML. It runs
as a transparent, frameless layer window on the desktop. It uses no browser,
network service, backend, or added package. Expressions with validated artwork
use transparent PNG sprites; the Canvas remains as a fallback for states that
do not have a dedicated image. A separate eight-frame walk sheet drives the
manual walk preview.

## Project files

```text
Momo/
├── shell.qml
├── README.md
├── settings.ini.example (first-run defaults; local settings.ini is ignored)
├── assets/
│   ├── README.md
│   ├── expressions/
│   │   ├── idle.png, happy.png, pout.png
│   │   ├── sleepy.png, curious.png, affectionate.png
│   ├── source/ (original artwork, including momo-walk-sheet.png)
│   └── walk/
│       ├── frames/frame_00.png … frame_07.png
│       └── preview.png
├── components/
│   ├── MomoCharacter.qml
│   ├── PetMenu.qml
│   └── PersonalitySettings.qml
├── logic/
│   └── ExpressionController.qml
├── scripts/
│   ├── prepare_walk_sprites.py
│   ├── momo-installer
│   └── momo-installer-cli
├── installer/
│   ├── backend.py
│   └── dependencies.json
├── services/
│   ├── SettingsStore.qml
│   └── MusicStatus.qml
└── docs/
    └── INSTALLER_ARCHITECTURE.md
```

- `shell.qml` creates the window and connects the other components.
- `components/MomoCharacter.qml` selects expression PNGs, keeps the Canvas
  fallback and walk renderer, animates the body, and handles pointer input.
- `components/PetMenu.qml` shows the expression preview, Reduced Motion toggle,
  live affection summary, Personality Settings entry, and quit action. It asks
  the shell to perform menu actions.
- `components/PersonalitySettings.qml` is the compact native settings popup. It
  presents the personality toggles and emits changes to the shell.
- `logic/ExpressionController.qml` validates expression names and owns the
  temporary headpat and automatic blink timers.
- `services/SettingsStore.qml` loads and saves the current expression, motion
  preference, personality toggles, window margins, and one local session
  timestamp using Qt's local settings API.
- `services/MusicStatus.qml` reads the current playing MPRIS player through
  Quickshell's built-in MPRIS service. It does not issue playback commands.
- `settings.ini.example` contains first-run defaults. A local `settings.ini`
  stores checkout preferences and is intentionally not tracked.
- `assets/README.md` documents expression and walk assets.
- `assets/source/` preserves the original expression artwork and untouched
  `momo-walk-sheet.png` source.
- `assets/expressions/` holds canonical runtime expression PNGs.
- `assets/walk/frames/` contains eight cropped frames; `assets/walk/preview.png`
  is a checkerboard contact sheet.
- `scripts/prepare_walk_sprites.py` repeats the crop and preview generation
  with the already installed ImageMagick command-line tool.
- `scripts/momo-installer` provides the terminal installer and confirmed
  uninstall flow for supported Arch-based systems.
- `installer/backend.py` checks requirements and performs staged user-scoped
  install, upgrade, rollback, and uninstall operations with Python's standard
  library. The Bash script owns prompts; the backend owns safe file operations.
- `installer/dependencies.json` is the source of dependency requirements and
  Arch package mappings. Optional integrations and development tools are never
  installed automatically.
- `scripts/momo-installer-cli` remains as a compatibility alias for
  `scripts/momo-installer`.

Each QML file with a reusable root type is a QML **Component**. For example,
`MomoCharacter.qml` defines a type that `shell.qml` creates with
`MomoCharacter { ... }`. This keeps rendering details out of the window file.

## Startup and component connections

Launch Momo with:

```sh
cd /path/to/Momo
quickshell --path .
```

Quickshell loads `shell.qml`. The root imports the folders and creates a
`SettingsStore`, an `ExpressionController`, a `PanelWindow`, a `MomoCharacter`,
and a `PetMenu`. The window is anchored near the upper-left of the active
monitor. Dragging changes its top and left layer-shell margins; the final
position is saved when the drag ends instead of writing the INI file for every
pointer movement.

The character's `MouseArea` is limited to the visible figure bounds. It accepts
left and right buttons explicitly. A left release without a drag emits
`clicked`; a right release opens the menu beside Momo, preferring the right and
flipping left when that side has room. The menu is clamped to the active
screen's available geometry. Only left button movement can emit drag deltas.
The window movement uses global pointer coordinates because the panel itself
moves as its layer margins change.

The same hit area observes pointer entry without polling. Once the startup
session-gap check has completed, an entry has a 35% chance to request the
existing temporary Curious reaction, provided the normal idle eligibility
checks pass. It shares Curious's existing reaction cooldown, never shows a
separate dialogue bubble, and cannot start during walking, dragging, Sleepy,
other reactions, visible bubbles, milestones, or shutdown. Hover only uses
`MouseArea.onEntered`; it does not change the button handling or drag path.

The connections in `shell.qml` are the small bridge between components:

```qml
MomoCharacter {
    expression: expressionController.expression
    reducedMotion: settingsStore.reducedMotion
    onClicked: expressionController.setExpression("headpat")
}
```

Here, `expression` and `reducedMotion` are **properties**: named values on a
QML object. The character values above are property **bindings**. They stay in
sync with their source properties, so the shell does not manually copy the
current expression into the drawing.

Components communicate with **signals**, which announce that something
happened without directly depending on the listener. For example, the character
declares `signal clicked()`. The menu declares
`signal expressionRequested(string expressionName)`. The shell handles these
signals and decides what the request should do.

The shell uses a `Connections` object to save expression changes:

```qml
Connections {
    target: expressionController
    function onSelectedExpressionChanged() {
        settingsStore.expression = expressionController.selectedExpression
    }
}
```

`Connections` is useful when the object being observed is selected by its
`target` property. Here the controller's automatically generated
`selectedExpressionChanged` signal triggers the settings write. Temporary
blink and headpat poses therefore do not replace the stable menu selection.

## How an expression reaches the drawing

For a click, the flow is:

1. The character's `MouseArea` recognizes a click and emits `clicked()`.
2. `shell.qml` calls `expressionController.setExpression("headpat")`.
3. The controller updates the visual `expression`, increments `reactionId` so
   the bounce restarts on repeated clicks, and restarts the headpat timer. The
   character's single left-click (without a drag) is the existing headpat
   gesture; a drag release does not trigger it.
4. The bound `MomoCharacter.expression` changes. Its expression-to-image map
   selects the matching PNG. `blink` uses the closed-eye Idle sprite;
   `headpat` uses `affectionate.png`. During walk preview, the walk
   renderer temporarily takes over and the current expression is retained.
5. `Connections` stores `selectedExpression`, the last stable menu choice.
   When headpat finishes, Momo returns to that choice. A pending blink reset is
   canceled so it cannot overwrite a newer action.

Repeated headpats restart both the timer and the reaction animation using
`reactionId`, even when the visual expression was already headpat. Selecting a
stable menu expression cancels any pending headpat or blink reset.

The right-click menu follows the same path: `PetMenu` emits
`expressionRequested(name)`, then the shell passes the name to the controller.
The controller accepts `idle`, `blink`, `happy`, `pout`, `sleepy`, `curious`,
and `headpat`; unknown names are ignored with a warning.

The menu's **Personality Settings** item opens `PersonalitySettings.qml` beside
Momo using the same `PopupWindow` placement and screen-clamping helper as the
right-click menu. Its values bind to `ExpressionController`; changes emit a
single setting signal and the shell writes only the matching key in
`settings.ini`. All five controls default to enabled, preserving behavior for
existing installations. String values are validated as `true`/`false` (or
`1`/`0`); missing or malformed values safely behave as enabled.

| Setting | What it controls |
| --- | --- |
| Living Personality | Enables or suppresses autonomous Curious/Playful idle reactions. It does not affect manual expressions, pointer-triggered reactions, or automatic Sleepy. |
| Pointer Awareness | Enables or suppresses the probabilistic Curious reaction on pointer entry. It has its own toggle and cooldown. |
| Welcome-back Greetings | Enables or suppresses the gap-based welcome-back greeting at startup. A change affects the next launch; the goodbye bubble is unchanged. |
| Personality Dialogue | Enables or suppresses ordinary idle-reaction and completed-headpat dialogue. Milestone celebration and welcome-back text remain available. |
| Music Awareness | Enables or suppresses MPRIS monitoring, floating notes, and the Now Playing bubble. Defaults to on and applies live. |

All five switches save in the existing `[Momo]` INI section. Runtime controls
apply immediately; the welcome-back switch takes effect on the next launch.
They do not modify affinity, milestones, dialogue sequence, selected
expression, position, or session timestamps. Reduced Motion remains the existing
separate menu preference; the settings panel does not add a duplicate control.

## Music awareness

Music Awareness uses Quickshell 0.3.2's installed
`Quickshell.Services.Mpris` module to read session D-Bus MPRIS playback state,
track title, and artist. There is no polling timer. The module's reactive player
model and player property-change signals update the view when playback, track
metadata, or player availability changes. Momo represents only `Playing` as
active; Paused and Stopped hide the music effect and Now Playing bubble.

Momo selects only players that report `Playing`; paused and stopped players
clear the selected track and hide the music UI. A playing player must publish a
non-empty title before it can be selected. When several players report
`Playing`, Momo keeps its currently selected player while that player continues
playing, including during brief metadata gaps. On initial selection it chooses
the first valid candidate after a stable ordering by player identity, title,
artist, and finally D-Bus service name. Quickshell's installed MPRIS API does
not expose which browser media session is in the foreground or actually
audible, so this deterministic policy cannot always infer which of multiple
simultaneously playing sessions the user hears. Empty titles hide the bubble;
an absent artist is shown as an empty subtitle. Long values are truncated to
fit the face-anchored popup. MPRIS title and artist are published together as
one snapshot, and duplicate notifications with unchanged displayed text do not
restart the bubble.

Three small QML music-note glyphs float near Momo while music visuals are
eligible. They remain static under Reduced Motion. Momo's existing Idle
breathing and float remain the only character-body motion; music does not
change expressions or affinity. Notes and the shared Now Playing bubble pause
for Sleepy, walking, dragging, temporary reactions, welcome-back, dialogue,
milestones, and shutdown. A higher-priority bubble is never replaced by track
metadata. Turning Music Awareness off immediately hides the effect and unloads
the QML-side player monitor and its signal handlers; enabling it loads them
again. The MPRIS singleton is owned by Quickshell's QML engine and has no
per-feature disable API, so its player discovery may remain active for the
application lifetime. The bubble reuses the existing face anchor and styling.

The `musicAwarenessEnabled=true` key lives in the existing `[Momo]` section and
is validated like the other personality booleans. Older settings files default
to enabled. MPRIS reads only information that supported media players publish
on the user's session bus. Momo does not access microphone input, capture the
screen, inspect keyboard input or active-window titles, or control playback.
Players that do not export MPRIS metadata are not supported. No additional
system package or external service was added.

`Component.onCompleted` is an attached lifecycle handler used by the controller
after its properties have loaded. It restores the saved expression, except
transient `blink` and `headpat` states, which start as idle so they cannot get
stuck after a restart.

## Animation and Reduced Motion

`MomoCharacter.qml` owns visual movement. While the expression is Idle, a slow
two-pixel vertical float runs alongside a breathing scale that changes the
character's height by at most 0.6%. A `Scale` transform pivots at the bottom of
the character, keeping its feet anchored. Both use slow `NumberAnimation`s
with `Easing.InOutSine`. The animation stops while walking, dragging, or in
another expression; it resumes from the held pose after a drag. Happy and
headpat still use the four-hop reaction, and the happy/headpat scale transition
remains separate from breathing.

The expression controller starts a blink only when the selected expression is
Idle and Reduced Motion, walking, and dragging are all off. A randomized
one-shot timer waits 3–6 seconds between blinks; the expression becomes `blink`
for 130 ms, then returns to Idle. This is a temporary visual state, so it does
not change the saved menu selection. Changing expression, starting a walk,
beginning a drag, or enabling Reduced Motion cancels a pending blink and
restores the selected expression. The closed-eye sprite is a complete image
matching the normal Idle sprite, so QML swaps the whole image instead of
drawing over the eyes.

Walking or beginning a drag also cancels a pending Headpat completion and
returns to the last persistent menu selection. Selecting another expression
stops the Headpat timer before changing the selection, so an old timeout cannot
replace a newer choice. Headpat itself restarts its timer when triggered again.

Reduced Motion stops the idle float, breathing, automatic blinking, happy
bounce, and walk preview.
It also makes the happy/headpat `Behavior` transition immediate. Expressions
and the temporary headpat return still work, without continuous movement.

The walk cycle is a separate, deliberately started preview. Right-click Momo
and choose **Start Walk Preview**. A QML `Timer` advances through the eight
same-sized PNG frames every 120 ms, then wraps from frame 7 to frame 0. Choosing
Stop, dragging, clicking Momo, selecting an expression, or turning Reduced
Motion on stops the preview and restores the currently selected expression renderer (PNG when available, otherwise Canvas).
Reduced Motion also disables the preview menu item. Momo does not move across
the screen.

## Settings and position

`SettingsStore.qml` uses `QtCore.Settings`, with its location set to the
project's `settings.ini` in a development checkout. Copy
`settings.ini.example` to `settings.ini` to start with the documented defaults.
An installed copy has a
`settings.ini` symlink to `~/.config/momo/settings.ini`, so installed settings
are outside the application directory. Its launcher passes `MOMO_SETTINGS_FILE`
so Qt writes directly to that XDG file; the symlink remains a fallback for
direct Quickshell launches. The current keys are:

```ini
[Momo]
expression=idle
petX=32
petY=32
reducedMotion=false
lastSessionTimestampMs=
affinityPoints=0
completedHeadpatCount=0
dialogueSequence=0
unlockedAffinityMilestones=
lastAffinityAwardTimestampMs=
livingPersonalityEnabled=true
pointerAwarenessEnabled=true
welcomeBackGreetingsEnabled=true
personalityDialogueEnabled=true
musicAwarenessEnabled=true
```

These are the initial defaults. Your local `settings.ini` keeps its current
values and is excluded from Git.
Expression and Reduced Motion are preserved. Dragging updates live top/left
margins and saves them once on release. Position is relative to the active
monitor and Hyprland can constrain where a layer window appears.

## Install Momo

Run the simple Bash installer from the project checkout:

```sh
./scripts/momo-installer
```

The installer supports Arch Linux and Arch-based systems such as Omarchy. It
uses the manifest in [`installer/dependencies.json`](installer/dependencies.json)
and checks installed Arch package names with `pacman`, then verifies important
runtime details separately. Quickshell must be version 0.3.2 or newer and its
required Qt QML modules must be present. Python 3 runs the safe file-operation
backend; when Python itself is absent, the Bash preflight can offer the single
manifest-approved `python` package before continuing. A compatible MPRIS
player, ImageMagick, and development tools are optional and are not installed
automatically. Bash is included only when the user selects its optional
launcher.

The script lists dependency status and missing required packages, then asks
before any package operation. When needed, it requests only approved missing
packages through `pkexec` and `pacman -S --needed`, and verifies dependencies
again before proceeding. It does not change repositories or mirrors, install
optional/development packages, or update unrelated packages. If authorization,
network access, or post-install verification fails, it stops before copying
Momo files.

The installer asks whether to create the user-local launcher and applications
menu entry. Login autostart is optional and defaults off on a fresh install;
an existing Momo-managed autostart choice is offered as the default on upgrade.
Before writing files, it asks `Install Momo now?`. Application updates are
staged and backed up; failed writes restore the previous application. Existing
settings, affinity, and other configuration values are preserved. Unrecognized
files in an existing app directory are carried through upgrades.

The default user-owned targets are:

| Item | Path |
| --- | --- |
| Application files | `~/.local/share/momo/` |
| Settings and affinity | `~/.config/momo/settings.ini` |
| Launcher | `~/.local/bin/momo` |
| Applications menu entry | `~/.local/share/applications/momo.desktop` |
| Optional autostart | `~/.config/autostart/momo.desktop` |

On first install, an existing checkout `settings.ini` is copied once into the
user config directory; a clean clone uses the tracked `settings.ini.example`
defaults instead. Existing user settings are never overwritten. Upgrade
backups are kept under `~/.local/state/momo/install-backups/`.

To preview and confirm an uninstall:

```sh
./scripts/momo-installer --uninstall
```

The preview lists every managed application file and Momo-marked launcher or
desktop entry that would be removed. After explicit confirmation, the backend
asks only matching installed Momo instances to close gracefully and waits for
them to exit. If it cannot verify or stop an instance, uninstall aborts before
removing files. User settings, unrecognized app files, and the source checkout
are preserved. Uninstall backups are stored under
`~/.local/state/momo/uninstall-backups/`.

For a non-mutating installation preview use `./scripts/momo-installer
--dry-run`; for an uninstall preview use
`./scripts/momo-installer --uninstall --dry-run`. The older
`scripts/momo-installer-cli` path forwards to the same prompts.

See [`docs/INSTALLER_ARCHITECTURE.md`](docs/INSTALLER_ARCHITECTURE.md) for the
Bash/backend boundary, dependency checks, and file safety behavior.

## Launch, stop, and debug

Launch:

```sh
cd /path/to/Momo
quickshell --path .
```

List running Quickshell instances and their IDs:

```sh
quickshell list --all
```

Stop Momo with its instance ID from that list:

```sh
quickshell kill --id <momo-instance-id>
```

For more startup detail, add `-v`:

```sh
cd /path/to/Momo
quickshell -v --path .
```

Quickshell writes the active instance log under its runtime directory shown by
the launch output. If QML fails to load, check that log for the first `ERROR`
and check that the component file paths and property names match their uses in
`shell.qml`.

## Expression image mapping and adding an expression

The mapping lives in `expressionImagePaths` in
`components/MomoCharacter.qml`:

| Expression state | Runtime image | Original source |
|---|---|---|
| `idle` | `assets/expressions/idle.png` | `Pastel Cat-Eared Hoodie Chibi Girl.png` |
| `happy` | `assets/expressions/happy.png` | `Cheerful Cat-Eared Chibi Girl.png` |
| `pout` | `assets/expressions/pout.png` | `Pouty Cat-Eared Hoodie Girl.png` |
| `sleepy` | `assets/expressions/sleepy.png` | `Sleepy Cat Hoodie Chibi Girl.png` |
| `curious` | `assets/expressions/curious.png` | `Chibi Cat-Eared Hoodie Girl.png` |
| `headpat` | `assets/expressions/affectionate.png` | `Blushing Cat-Ear Hoodie Chibi.png` |
| `blink` | `assets/expressions/idle-blink.png` | `closed eyesHappy Cat-Eared Hoodie Chibi Girl.png` |

To add a future PNG-backed expression such as `excited`:

1. Put the original image in `assets/source/` and inspect that it shows one
   complete character with real transparency. Keep the original untouched.
2. Copy it to `assets/expressions/excited.png`. Keep its canvas and character
   alignment consistent with the other expression images; do not resize or
   remove a background unless there is a clear, reviewed need.
3. Add `excited: Qt.resolvedUrl("../assets/expressions/excited.png")` to
   `expressionImagePaths` in `MomoCharacter.qml`.
4. Add `excited` to `isKnownExpression()` and `persistentExpressions` in
   `logic/ExpressionController.qml` if it should be selectable and restored.
5. Add an `Excited` menu item in `components/PetMenu.qml` that requests
   `expressionRequested("excited")`.
6. Launch Momo, choose the menu item, and check the Quickshell log for missing
   images or QML errors.

Keep the same lowercase state name in the menu, controller, and image map.
States without an image use the Canvas renderer automatically. Headpat is a
temporary controller state mapped to the affectionate PNG, then returns to the
last stable selected expression.

## Walk sheet and character artwork

The six expression PNGs are complete character images, not separate rig
layers. Blink and any future expression without a PNG still use the Canvas
fallback. The walk preview is a separate sprite animation. Its eight 384×512
PNGs retain the source alpha channel and share a consistent canvas and foot
alignment.

To recrop the untouched source after updating the sheet, run:

```sh
python3 scripts/prepare_walk_sprites.py
```

The script verifies the inspected source hash and 1536×1024 dimensions, crops
fixed 384×512 cells, preserves source alpha, applies small lossless integer
offsets to align the soles, and rebuilds the checkerboard preview. It never
tries to remove a background by color. If you replace the source sheet, inspect
it and update the documented hash and alignment offsets in the script first.

Add future expression sprites to `assets/expressions/` and add their mappings
to `MomoCharacter.qml` as described above. Keep original artwork under
`assets/source/`; the runtime copies and mapping stay separate from those
originals.

## Current limitations

- Expression PNGs are flattened character images, not a layered source rig.
- Automatic blinking swaps to a complete closed-eye Idle sprite. Future
  expression artwork should continue to use matching canvas size and anchor.
- There is no game or AI chat. Affinity is a small local counter with a few
  milestone reactions and dialogue packs.
- Dragging updates layer-shell margins. Hyprland controls layer placement and
  stacking, and click-through is not implemented.
- Settings are local to this project path; moving the project can move the
  settings file with it.

## Offline session and inactivity behavior

`SettingsStore.qml` stores `lastSessionTimestampMs` as a decimal Unix epoch
timestamp in milliseconds in the existing `[Momo]` section. At startup,
`shell.qml` reads and validates the previous value before recording the new
session time. It checkpoints every five minutes and tries to record once more
when the QML root is destroyed. This is local state only; a forced power-off
cannot guarantee an exact final timestamp.

Gaps under five minutes get no welcome reaction. Gaps from five minutes to
under one hour briefly show Happy; gaps of an hour or more briefly show the
Affectionate/Headpat pose. The controller returns to the previously selected
expression. Missing, malformed, future-dated, and older-than-ten-years values
are ignored safely. A QML reload records the current time during teardown, so
the replacement root sees a recent session and does not repeat the greeting.

When an existing welcome-back greeting is eligible, its bubble text is
contextualized using the computer's local time: morning is 05:00–11:59,
afternoon 12:00–16:59, evening 17:00–21:59, and late night 22:00–04:59. This
changes only the welcome bubble's wording; it does not add another greeting,
change the five-minute gap threshold, or change the Happy/Affectionate reaction.
Shutdown, walking, dragging, automatic Sleepy, an active expression reaction,
an existing dialogue bubble, or active/pending milestone activity suppresses
the welcome. No greeting history or additional settings are stored.

The controller also starts a 15-minute local inactivity timer while the
selected and visible expressions are both Idle, and Momo is not walking or
being dragged. It then displays the existing Sleepy sprite as a temporary mood.
The next interaction with Momo or its menu returns auto-Sleepy to Idle and
starts the interval again. Inactivity means no local interaction with Momo; it
does not infer whether the rest of the desktop is being used. Manually selected
expressions, including Sleepy, are never changed by this timer. The delay is
the public `sleepyAfterMs` property in `ExpressionController.qml`.
While the displayed expression is Sleepy, three small `Z z z` text glyphs
float above Momo's head and recycle in a gentle loop. Walking, dragging,
expression changes, and shutdown hide the effect. Reduced Motion keeps the
glyphs static without running their floating animations.

Choosing **Quit Momo** shows a short goodbye using the same face-anchored bubble
as the welcome message, then exits after 1.8 seconds. The shell stops the
expression and session timers first, saves the current position and final
session timestamp, and leaves the saved menu expression unchanged. Reduced
Motion removes the bubble fade and character movement while keeping the brief
goodbye delay. Forced termination cannot show the message reliably.

## Affinity and interaction dialogue

Affinity is offline and stored in the existing `[Momo]` settings group. A
completed headpat (the 1.5-second headpat reaction timer finishes without being
interrupted) earns one point, at most once every 30 seconds. Opening the menu,
moving the pointer, starting a drag, or launching/quitting Momo earns nothing.
The stored `completedHeadpatCount` counts qualifying point-earning headpats.

`affinityPoints`, `completedHeadpatCount`, `dialogueSequence`,
`unlockedAffinityMilestones`, and `lastAffinityAwardTimestampMs` are stored as
validated strings so missing or malformed values safely default. The controller
loads and normalizes them without awarding points. Milestones at 10, 25, 50,
and 100 points unlock once; already reached milestones are marked quietly on
load so celebrations do not replay. A new milestone gets a short bubble when
Momo is otherwise free. Other qualifying headpats rotate through a small,
family-friendly set of lines in a saved deterministic order. New activity hides
that interaction bubble, and walking, dragging, welcome reactions, and shutdown
take priority over showing it. All bubble text uses the same face anchor and
visibility behavior as welcome and goodbye messages.

Milestones have one-time celebrations at 10, 25, 50, and 100 points: Happy for
First Bond, Pout for Playful Buddy, Affectionate/Headpat for Close Companion,
and a Curious-to-Happy sequence for Best Buddies. The controller records the
milestone as unlocked before presenting its reaction, so loading saved data
never replays a past celebration. If another reaction or walking/dragging is
active, a newly earned celebration waits in an in-memory queue and starts when
the controller becomes available. Shutdown clears that queue; unlocked
milestones remain saved and are not replayed on the next launch.

Dialogue packs build on the current unlock list: base lines are always
available, playful lines unlock at 25, affectionate lines at 50, and special
celebration lines at 100. The existing `dialogueSequence` setting selects lines
deterministically across the pools. No new settings keys are required.

The right-click menu's Affection card binds directly to the controller's live
`affinityPoints`, `completedHeadpatCount`, and `unlockedAffinityMilestones`.
Its bar measures progress within the current interval: 0–10, 10–25, 25–50, or
50–100 points. At 100 points it shows the completed label and a full bar.

### Living personality

Momo also has a small in-memory behavior state, separate from the menu-selected
expression. `behaviorState` is `chill` during ordinary idle time, temporarily
`curious` or `playful` during a reaction, and `sleepy` while the existing
inactivity mood is active. These reactions never change `selectedExpression`,
so the saved manual choice remains the source of truth.

After becoming eligible for ordinary Idle, one single-shot timer waits a random
90–180 seconds before trying a Curious or Playful reaction. Each type has a
four-minute cooldown, and user activity adds a 45-second quiet period. A
reaction lasts 1.8 seconds and restores the selected expression. If the
dialogue bubble is already visible, Momo waits; the controller does not stack a
new bubble over it. Playful dialogue prefers the unlocked playful pack at 25
points; Curious and fallback reactions use the currently unlocked dialogue
pools, with the same 45-second dialogue cooldown as the idle scheduler.

Reaction choice also uses short-lived, in-memory context. A completed headpat
within four minutes favors Playful; waking after automatic Sleepy within ten
minutes favors Curious. If neither cue applies, the controller chooses the
eligible reaction that has been absent longer, using a random tie-break only
when both have the same history. These timestamps are not saved, do not affect
affinity scoring, and naturally expire from consideration.

Personality reactions pause for walking, dragging, manually selected
expressions, Sleepy, headpat and other temporary reactions, welcome-back and
milestone messages, an active dialogue bubble, and shutdown. User interaction
wakes automatic Sleepy using the existing activity path. Reduced Motion keeps
the brief expression and optional dialogue but does not add a new movement
animation; the existing Happy bounce remains governed by its existing Reduced
Motion behavior. Idle reaction cooldowns are session-local, while affinity and
dialogue unlock state continue using the existing persisted keys. The
Personality Settings popup can independently
disable ordinary autonomous idle reactions, pointer-entry reactions,
welcome-back greetings, and ordinary personality dialogue. Each setting is
stored in the `[Momo]` group; all default to enabled, so older settings files
retain current behavior. Automatic Sleepy, milestone dialogue, welcome-back
text when greetings are enabled, and goodbye are not controlled by these
switches.

For development, `shell.qml` exposes a temporary `personalityTestMode` flag in
the `ExpressionController` instance. Change `personalityTestMode: false` to
`personalityTestMode: true`, reload Momo, and idle reactions will be scheduled
after 10–15 seconds. Test mode uses 15-second reaction, dialogue, and
post-interaction cooldowns, keeps each reaction visible for 3.5 seconds, and
keeps interaction dialogue bubbles visible for 5 seconds. It is an in-memory
QML property, not a setting, so it resets to the code's value on restart. Set
it back to `false` and reload to restore the production 90–180 second delay,
four-minute per-reaction cooldown, 45-second dialogue/quiet periods, 1.8-second
reaction, and 2.8-second interaction bubble. Test mode does not bypass the
normal expression, activity, bubble, Reduced Motion, or shutdown checks.

For a quick manual welcome test, temporarily set `lastSessionTimestampMs` to a
valid millisecond timestamp five minutes or an hour in the past, then launch
Momo and restore the value if desired. To test malformed data, set it to text;
the next launch should simply start without a greeting and replace it with a
valid timestamp. The production inactivity delay remains 15 minutes; a test
instance can override `sleepyAfterMs` without changing that default.
