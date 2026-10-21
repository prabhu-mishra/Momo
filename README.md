# Momo — a cozy desktop companion

[Momo](https://github.com/Monkey-D-Drag0n/Momo) is a cozy, anime-inspired desktop companion built with QML and [Quickshell](https://quickshell.org/). She lives on your desktop, reacts to clicks and headpats, and can keep you company with gentle dialogue, tasks, timers, and a local journal.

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

- **A desktop companion:** expressive character art, click and headpat reactions, a context menu, and a welcome bubble. Drag Momo around the selected screen; the transparent overlay lets desktop clicks pass through outside her interactive area.
- **Offline sound effects:** original short chimes and soft pops for headpats, deliberate expression choices, happy and playful reactions, welcome-back greetings, graceful goodbye, task completion, and countdown or focus-session completion. Sound Effects are enabled by default at 45% volume; turn them off or adjust volume in Settings → General. Both preferences are saved in the existing settings file and persist across restarts. Audio is bundled locally: there are no voice clips, network requests, or playback loops.
- **Animation and roaming:** idle and walk animations, a walk preview, optional autonomous roaming, adjustable walking speed, and Reduced Motion.
- **Personality and dialogue:** optional pointer-aware reactions, daily and welcome-back greetings, dialogue, focus nudges, and music notes or now-playing text. Personality options are grouped in Settings.
- **Settings Center:** a compact floating window with General, Appearance, Behaviour, and Personality sections. General includes sound enable/volume controls; Appearance controls Momo’s scale; Behaviour controls roaming and walking speed. Choose **Our Moments** there to open the journal.
- **Cozy Tasks:** Today, Upcoming, All Tasks, and History views. Tasks can include notes, priorities, and optional due dates and times; active tasks can be completed, edited, reordered, or deleted.
- **Timers:** Countdown, Stopwatch, and Brake Time focus/break modes, plus a fullscreen timer view. Hiding the timer panel does not stop a running timer.
- **Our Moments:** a local journal for personal notes and selected task, focus, and affinity milestones. Memory callbacks are optional; turning them off does not remove saved entries.
- **Music Awareness:** optional display of track and artist metadata exposed by an MPRIS-compatible player. Momo does not control playback or capture audio.

## Requirements and support

- Arch Linux or an Arch-based distribution with `pacman`.
- Quickshell 0.3.2 or newer and the Qt QML modules provided by Arch’s `qt6-declarative` package.
- Qt Multimedia’s `QtMultimedia` QML module from `qt6-multimedia` for bundled WAV sound effects. Audio playback uses the session’s available Qt audio output; Momo remains usable if audio is unavailable.
- Bash and Python 3 for the installer. If Python is missing, the installer can offer the approved Arch package after asking.
- A Wayland session is expected. The project has been exercised on Arch Linux with Hyprland and Quickshell 0.3.2. Other distributions, compositors, and X11 are not verified.

The installer checks the required packages, executables, QML modules, and Quickshell version. It uses `pacman` and may request authorization through `pkexec` if required packages are missing. Package installation and application-file changes require confirmation. Autostart is optional and off by default.

## Install

Clone the repository and run the installer:

```sh
git clone https://github.com/Monkey-D-Drag0n/Momo.git
cd Momo
./scripts/momo-installer --check
./scripts/momo-installer --dry-run
./scripts/momo-installer
```

Review the dependency report and installation plan before confirming. The installer can create a user-local launcher and an applications-menu entry; login autostart is a separate optional choice. It does not change system repositories or install an optional media player.

The installer places application files in `~/.local/share/momo` and keeps settings in the user configuration directory. No prebuilt package is currently provided. GitHub may generate source archives for repository revisions; these are not separately packaged builds.

## Launch and use

After installation, launch Momo from the applications menu or run:

```sh
~/.local/bin/momo
```

To run directly from a checkout:

```sh
quickshell --path .
```

Right-click Momo to open the menu. It includes expressions, **Settings**, **Cozy Tasks**, **Timer**, roaming and Reduced Motion toggles, and **Quit Momo**. **Today's Rhythm** appears when its summary option is enabled. In Settings, use General for sound effects and volume, Appearance for scale, Behaviour for roaming and speed, Personality for reaction and dialogue options, and **Our Moments** to open the journal.

## Updating

For an installation made from a Git checkout, update that checkout to the desired revision and rerun the installer:

```sh
cd Momo
git pull --ff-only
./scripts/momo-installer
```

The installer stages application updates and keeps the existing settings file. Review and confirm the update plan as usual. If you installed from a copied source tree rather than a Git checkout, obtain the updated source before running the installer again.

## Settings and local data

Settings, character position, tasks, timer state, affinity, and journal entries are stored locally in an INI file. Momo does not use an account, cloud sync, telemetry, or a network service.

- An installed copy uses `$XDG_CONFIG_HOME/momo/settings.ini` when `XDG_CONFIG_HOME` is set, otherwise `~/.config/momo/settings.ini`.
- A checkout launched with `quickshell --path .` uses `settings.ini` beside the project. [`settings.ini.example`](settings.ini.example) provides defaults; the local settings file is ignored by Git.
- Sound Effects enabled state and volume are stored in the same settings file and loaded at startup. The default volume is 45% when the keys are missing or invalid.
- On first install, the installer copies an existing source settings file when present, or seeds settings from the example. Later upgrades preserve the installed settings.
- Installer backups are kept under `$XDG_STATE_HOME/momo` (default `~/.local/state/momo`).

Uninstall preserves the settings file, including tasks and journal entries. To remove personal data too, delete the settings file yourself after uninstalling. Deleting a manually run checkout also deletes its adjacent settings file, so copy it elsewhere first if you want to keep it.

## Uninstall

From the source checkout, preview the removal plan, then run the confirmed uninstall:

```sh
./scripts/momo-uninstall --dry-run
./scripts/momo-uninstall
```

The uninstaller removes manifest-owned application files (or recognized files from a legacy install without a manifest) and installer-managed launcher, desktop, or autostart entries. It preserves settings and unknown files in the installed application directory, backs up the installed application, and leaves the source checkout untouched. If installed Momo is running, it requests a graceful shutdown from the matching Quickshell instance; it stops without removing files if it cannot verify or close that instance.

If Momo was only run from a checkout and never installed, the uninstaller has no installed app files to remove. Keep or remove the checkout yourself.

## Troubleshooting

- Run `./scripts/momo-installer --check` to see missing packages or QML modules. If Quickshell is below 0.3.2, update it before installing Momo.
- If the installer cannot install a missing package, check that `pacman`, `pkexec`, and a working polkit authentication agent are available. You can install required packages yourself from trusted Arch repositories, then rerun `--check`.
- If Momo does not appear or a window is misplaced, confirm Quickshell is running in your Wayland session. Layer-window behavior varies by compositor.
- For QML load errors when running from a checkout, try `quickshell -v --path .` and inspect the log path Quickshell prints.
- If Momo is quiet, check Settings → General and confirm that the session has a working Qt audio output. Audio failure does not disable Momo's visual interactions.
- Music details require a player that publishes metadata over MPRIS and Music Awareness enabled in Settings → Personality.
- If uninstall stops because it cannot close Momo, quit the installed instance from its menu and retry.

## Limitations and project maturity

Sound effects are short local WAV cues. They can be disabled in Settings; when enabled they use the current Qt audio output and remain silent if that output is unavailable. Timer recovery after a restart uses saved wall-clock timestamps; a system clock change while Momo is closed can affect the recovered time. When several media players are active, Momo cannot reliably identify which one is audible or in the foreground. Compatibility outside the tested Arch/Hyprland/Quickshell environment remains unverified.

Screenshots show the application running on a desktop with a decorative wallpaper. The wallpaper appears in the captures and may have separate rights from Momo's code and character assets.

## Contributing

[Open an issue](https://github.com/Monkey-D-Drag0n/Momo/issues) or send a focused pull request. Please describe the environment and reproduction steps for behavior changes, especially those involving Quickshell, Wayland input, or window placement. No automated test suite is currently included; validate QML loading and relevant interactions in a disposable user account or test environment before proposing a release.

The original synthesized sound files can be regenerated from the repository root with `python3 scripts/generate_sound_effects.py`. The script uses only the Python standard library; see [`assets/README.md`](assets/README.md) for the cue list and asset details.

## License and artwork

The original Momo code and the sound effects generated specifically for this project are licensed under the GNU General Public License, version 3 only (`GPL-3.0-only`). See [`LICENSE`](LICENSE) for the complete license text.

The code license does not automatically grant rights to third-party character artwork, pre-existing bundled images, or wallpaper shown in screenshots. Their provenance and reuse terms are not established here; check with the applicable rights holders before reusing or redistributing those materials.
