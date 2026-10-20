# Momo installer architecture

## Entry point and runtime

`scripts/momo-installer` is the user-facing Bash installer for Arch Linux and
Arch-based systems, including Omarchy. It presents dependency status, asks
before package installation and application writes, and provides the confirmed
`--uninstall` flow. `--dry-run` previews without package or file changes.
`scripts/momo-installer-cli` remains as a compatibility alias.

`installer/backend.py` uses Python's standard library for package and runtime
checks, manifest-limited package installation, staged app updates, settings
migration, backups, rollback, and safe uninstall. The Bash script supplies the
human prompts; backend operations remain independently testable. There is no
Quickshell installer window or installer-specific GUI runtime.

## Dependency checks

`installer/dependencies.json` is the source of truth. It separates pet runtime,
installer runtime, optional launcher support, optional integrations, and build
tools. The backend checks installed Arch package names using `pacman -Q`, then
checks executable/module availability separately. It parses Quickshell's
numeric version and requires 0.3.2 or newer.

The installer skips satisfied packages. If required packages are missing, it
shows the names and asks before calling the backend. Only manifest-allowlisted
missing packages are sent to the resolved `pkexec` and `pacman` executables as
`pacman -S --needed <packages>`. The backend rechecks requirements after the
package command; a failed or incomplete result stops before app installation.
Optional and development packages are not installed automatically. Bash is
included only when the user selects its launcher. If Python is absent, a small
Bash preflight offers only the manifest-approved `python` package, then
continues into the full backend checks.

No repositories, mirrors, system configuration, or unrelated packages are
changed. There is no `sudo`, shell-built package command, or automatic package
authorization. `--dry-run` never calls `pkexec` or writes to install paths.

## User files and rollback

Default user-owned paths follow XDG conventions:

- App: `~/.local/share/momo/`
- Settings: `~/.config/momo/settings.ini`
- Launcher: `~/.local/bin/momo`
- Desktop entry: `~/.local/share/applications/momo.desktop`
- Optional autostart: `~/.config/autostart/momo.desktop`
- Upgrade backups: `~/.local/state/momo/install-backups/`
- Uninstall backups: `~/.local/state/momo/uninstall-backups/`

On first install, settings are copied once from the source or legacy app into
the XDG config path. Existing settings are preserved on upgrades. New app files
are staged beside the destination, unknown existing files are carried forward,
and the app tree is swapped into place. Generated launcher and desktop files
are marker-checked before replacement. A failure restores the previous app
tree and managed entries.

Uninstall first previews each manifest-owned application file and each
Momo-marked launcher/desktop entry. After explicit confirmation, the backend
uses Quickshell's instance list to identify only instances launched from the
installed app path. It asks those instances to exit through Momo's graceful
shutdown IPC and waits before removing assets. If process identity or graceful
shutdown cannot be verified, it aborts. Uninstall backs up the app, removes
only managed files/entries, preserves unknown app files and settings, and
never targets the source checkout or `/usr/share/omarchy/`.
