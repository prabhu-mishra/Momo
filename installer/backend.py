#!/usr/bin/env python3
"""Safe, user-scoped file and package operations for Momo's Bash installer."""

from __future__ import annotations

import argparse
import json
import os
import platform
import re
import shutil
import signal
import subprocess
import sys
import time
import uuid
from pathlib import Path


PROJECT_ROOT = Path(__file__).resolve().parents[1]
MANIFEST = Path(__file__).with_name("dependencies.json")
APP_FILES = ("shell.qml", "components", "logic", "services", "assets", "README.md")
MANAGED_LAUNCHER_MARKER = "# Managed by the Momo installer"
MANAGED_DESKTOP_MARKER = "X-Momo-Managed=true"
INSTALL_MANIFEST = ".momo-install-manifest.json"
MIN_QUICKSHELL_VERSION = (0, 3, 2)


class InstallCancelled(Exception):
    pass


_last_human_stage = ""


def emit(kind: str, **values: object) -> None:
    global _last_human_stage
    if os.environ.get("MOMO_INSTALLER_HUMAN_OUTPUT") == "1":
        if kind == "progress":
            stage = str(values.get("stage", "Working"))
            if stage != _last_human_stage:
                print(stage + "…", flush=True)
                _last_human_stage = stage
        elif kind == "result":
            message = values.get("message")
            if message:
                print(str(message), flush=True)
            elif values.get("packages"):
                print("Verified packages: " + ", ".join(map(str, values["packages"])), flush=True)
            elif values.get("dryRun"):
                print("Dry run complete; no files were changed.", flush=True)
            elif values.get("ok"):
                print("Operation completed.", flush=True)
        elif kind == "error":
            print("Error: " + str(values.get("message", "The operation failed.")), file=sys.stderr, flush=True)
        return
    print(json.dumps({"type": kind, **values}, ensure_ascii=False), flush=True)


def xdg_home(variable: str, fallback: Path) -> Path:
    value = os.environ.get(variable, "").strip()
    path = Path(value).expanduser() if value else fallback
    if not path.is_absolute():
        raise ValueError(f"{variable} must be an absolute path")
    return path


def user_paths() -> dict[str, Path]:
    home = Path.home()
    data = xdg_home("XDG_DATA_HOME", home / ".local/share")
    config = xdg_home("XDG_CONFIG_HOME", home / ".config")
    state = xdg_home("XDG_STATE_HOME", home / ".local/state")
    return {
        "home": home,
        "app": data / "momo",
        "config": config / "momo",
        "settings": config / "momo/settings.ini",
        "state": state / "momo",
        "bin": home / ".local/bin",
        "launcher": home / ".local/bin/momo",
        "applications": data / "applications",
        "desktop": data / "applications/momo.desktop",
        "autostart": config / "autostart/momo.desktop",
    }


def validate_user_paths(paths: dict[str, Path], source: Path) -> str:
    home = paths["home"].resolve()
    source_path = source.resolve()
    managed = ("app", "settings", "launcher", "desktop", "autostart", "state")
    for key in managed:
        target = paths[key].resolve()
        if not target.is_relative_to(home):
            return f"Refusing a non-home user target for {key}: {target}"
        if target.is_relative_to(source_path):
            return f"Refusing to write inside the source project for {key}: {target}"
    return ""


def package_installed(package: str) -> tuple[bool, str]:
    pacman = find_executable("pacman")
    if not pacman:
        return False, "pacman is not available"
    result = subprocess.run(
        [pacman, "-Q", package], capture_output=True, text=True, check=False
    )
    return result.returncode == 0, result.stdout.strip() or result.stderr.strip()


def find_executable(command: str) -> str | None:
    candidate = shutil.which(command)
    if not candidate:
        return None
    resolved = Path(candidate).resolve()
    return str(resolved) if resolved.is_file() and os.access(resolved, os.X_OK) else None


def parse_quickshell_version(output: str) -> tuple[int, int, int] | None:
    match = re.search(r"\b(\d+)\.(\d+)\.(\d+)\b", output)
    return tuple(map(int, match.groups())) if match else None


def version_at_least(actual: tuple[int, int, int] | None,
                     minimum: tuple[int, int, int] = MIN_QUICKSHELL_VERSION) -> bool:
    return actual is not None and actual >= minimum


def module_path(module: str) -> Path:
    relative = Path(*module.split("."))
    roots = [Path("/usr/lib/qt6/qml")]
    for value in os.environ.get("QML2_IMPORT_PATH", "").split(os.pathsep):
        if value:
            roots.append(Path(value).expanduser())
    for root in roots:
        candidate = root / relative / "qmldir"
        if candidate.is_file():
            return candidate
    return roots[0] / relative / "qmldir"


def command_version(command: str, arguments: list[str]) -> str:
    executable = command if Path(command).is_absolute() else find_executable(command)
    if not executable:
        return "Not found"
    try:
        result = subprocess.run(
            [executable, *arguments], capture_output=True, text=True,
            timeout=3, check=False
        )
    except (OSError, subprocess.TimeoutExpired):
        return "Detected"
    value = (result.stdout or result.stderr).strip().splitlines()
    return value[0] if value else "Detected"


def dependency_report() -> tuple[list[dict[str, object]], list[str], list[str], list[str], list[dict[str, str]]]:
    manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
    rows: list[dict[str, object]] = []
    missing: set[str] = set()
    missing_pet_packages: set[str] = set()
    missing_installer_packages: set[str] = set()
    unrepairable: list[dict[str, str]] = []
    quickshell_version: tuple[int, int, int] | None = None
    package_cache: dict[str, tuple[bool, str]] = {}
    groups = [("pet", row) for row in manifest["pet_runtime"]] + [
        ("installer", row) for row in manifest.get("installer_runtime", [])] + [
        ("launcher", row) for row in manifest.get("launcher_support", [])]
    missing_launcher_packages: set[str] = set()
    for group, item in groups:
        package = item.get("arch_package")
        if package and package not in package_cache:
            package_cache[package] = package_installed(package)
        package_ok, package_version = package_cache.get(package, (True, "")) if package else (True, "")
        modules = item.get("qml_modules", [])
        missing_modules = [name for name in modules if not module_path(name).is_file()]
        binary = item.get("binary")
        binary_path = find_executable(binary) if binary else None
        installed = package_ok and not missing_modules and (not binary or binary_path)
        detected = package_version if package_ok else "Missing"
        if binary:
            detected = command_version(binary, ["--version"]) if binary_path else "Not found"
            if item["id"] == "quickshell":
                quickshell_version = parse_quickshell_version(detected)
                if not version_at_least(quickshell_version):
                    installed = False
                    detected = ("Version unavailable; run quickshell --version (need 0.3.2+)"
                                if quickshell_version is None else
                                f"{quickshell_version[0]}.{quickshell_version[1]}."
                                f"{quickshell_version[2]}; update to 0.3.2+")
        if modules:
            if missing_modules:
                detected = "Missing: " + ", ".join(missing_modules)
            else:
                detected = ", ".join(modules)
                if package_ok and package_version:
                    detected += " · " + package_version
        version_outdated = (item["id"] == "quickshell" and bool(binary_path)
                            and not version_at_least(quickshell_version))
        package_action_needed = bool(package and (not package_ok or version_outdated))
        if not installed and package_action_needed:
            target = (missing_pet_packages if group == "pet" else
                      missing_installer_packages if group == "installer" else
                      missing_launcher_packages)
            target.add(package)
        elif not installed:
            unrepairable.append({"name": str(item["name"]), "detected": str(detected),
                                 "package": str(package or ""), "group": group})
        rows.append({
            "id": item["id"], "name": item["name"], "purpose": item["purpose"],
            "archPackage": package or "No package required",
            "required": group != "launcher",
            "scope": {"pet": "Pet runtime", "installer": "Installer runtime",
                      "launcher": "Optional launcher support"}[group],
            "group": group,
            "packageActionNeeded": package_action_needed,
            "installed": bool(installed), "detected": detected,
        })
    return (rows, sorted(missing_pet_packages), sorted(missing_installer_packages),
            sorted(missing_launcher_packages), unrepairable)


def optional_dependency_report() -> tuple[list[dict[str, object]], list[dict[str, object]],
                                          list[dict[str, object]]]:
    manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
    optional = []
    for item in manifest["optional_features"]:
        if item["id"] == "mpris-player":
            detected = "Player-dependent; not queried"
            available = False
        else:
            binary = find_executable("magick") or find_executable("convert")
            available = bool(binary)
            detected = command_version(Path(binary).name, ["-version"]) if binary else "Not installed"
        optional.append({
            "id": item["id"], "name": item["name"], "purpose": item["purpose"],
            "archPackage": item.get("arch_package") or "No Arch package",
            "required": False, "scope": "Optional feature",
            "installed": available, "detected": detected,
        })
    development = []
    for item in manifest["build_development"]:
        binary = ("/usr/lib/qt6/bin/qmllint" if item["id"] == "qmllint"
                  and Path("/usr/lib/qt6/bin/qmllint").is_file()
                  else find_executable(item["id"]))
        available = bool(binary)
        version_args = ["--version"] if item["id"] == "qmllint" else ["--version"]
        detected = command_version(binary, version_args) if binary else "Not installed"
        development.append({
            "id": item["id"], "name": item["name"], "purpose": item["purpose"],
            "archPackage": item["arch_package"], "required": False,
            "scope": "Build / development", "installed": available,
            "detected": detected,
        })
    external = []
    for item in manifest["external_integrations"]:
        available = bool(os.environ.get("DBUS_SESSION_BUS_ADDRESS"))
        external.append({
            "id": item["id"], "name": item["name"], "purpose": item["purpose"],
            "archPackage": "Provided by the desktop session", "required": False,
            "scope": "External integration", "installed": available,
            "detected": "Session bus available" if available else "Not detected in this process",
        })
    return optional, development, external


def writable_status(path: Path) -> tuple[bool, str]:
    probe = path
    while not probe.exists() and probe != probe.parent:
        probe = probe.parent
    if not probe.exists():
        return False, "No existing parent directory"
    allowed = os.access(probe, os.W_OK | os.X_OK)
    return allowed, "Writable" if allowed else f"No write permission for {probe}"


def system_report(source: Path) -> dict[str, object]:
    paths = user_paths()
    dependencies, missing_pet, missing_installer, missing_launcher, unrepairable = dependency_report()
    optional, development, external = optional_dependency_report()
    try:
        os_info = platform.freedesktop_os_release()
    except (AttributeError, OSError):
        os_info = {}
    disk_target = paths["app"].parent
    while not disk_target.exists() and disk_target != disk_target.parent:
        disk_target = disk_target.parent
    try:
        free_bytes = shutil.disk_usage(disk_target).free
    except OSError:
        free_bytes = None
    path_error = validate_user_paths(paths, source)
    can_write, permission = writable_status(paths["app"].parent)
    if path_error:
        can_write, permission = False, path_error
    source_valid = (source / "shell.qml").is_file() and all(
        (source / name).exists() for name in ("components", "logic", "services", "assets")
    )
    return {
        "os": os_info.get("PRETTY_NAME", platform.system()),
        "architecture": platform.machine(),
        "kernel": platform.release(),
        "sourceValid": source_valid,
        "source": str(source),
        "destination": str(paths["app"]),
        "settings": str(paths["settings"]),
        "launcher": str(paths["launcher"]),
        "installedLauncher": paths["launcher"].is_file()
            and MANAGED_LAUNCHER_MARKER in paths["launcher"].read_text(
                encoding="utf-8", errors="replace"
            ),
        "desktopEntry": str(paths["desktop"]),
        "autostart": str(paths["autostart"]),
        "autostartEnabled": paths["autostart"].is_file()
            and MANAGED_DESKTOP_MARKER in paths["autostart"].read_text(
                encoding="utf-8", errors="replace"
            ),
        "dependencies": dependencies,
        "optionalDependencies": optional,
        "developmentDependencies": development,
        "externalIntegrations": external,
        "missingPackages": missing_pet,
        "missingPetPackages": missing_pet,
        "missingInstallerPackages": missing_installer,
        "missingLauncherPackages": missing_launcher,
        "missingRequiredPackages": sorted(set(missing_pet + missing_installer)),
        "unrepairableDependencies": [item for item in unrepairable if item["group"] != "launcher"],
        "unrepairableLauncherDependencies": [item for item in unrepairable if item["group"] == "launcher"],
        "installableMissingPackages": installable_missing_packages(dependencies),
        "packageReasons": package_reasons(),
        "installerReady": not missing_installer,
        "diskFreeBytes": free_bytes,
        "destinationWritable": can_write,
        "destinationPermission": permission,
        "pacman": find_executable("pacman") or "Not found",
        "pkexec": find_executable("pkexec") or "Not found",
        "sourceSettingsPresent": (source / "settings.ini").is_file()
            or (source / "settings.ini.example").is_file(),
        "installed": paths["app"].is_dir(),
    }


def installable_missing_packages(rows: list[dict[str, object]]) -> list[str]:
    manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
    allowed = set(manifest["package_allowlist"])
    return sorted({str(row["archPackage"]) for row in rows
                   if row.get("packageActionNeeded", not row["installed"])
                   and row["archPackage"] in allowed})


def package_reasons() -> dict[str, str]:
    manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
    reasons: dict[str, list[str]] = {}
    for group in ("pet_runtime", "installer_runtime", "launcher_support"):
        for item in manifest.get(group, []):
            package = item.get("arch_package")
            if package:
                reason = str(item.get("purpose", "Required by Momo"))
                if reason not in reasons.setdefault(str(package), []):
                    reasons[str(package)].append(reason)
    return {package: "; ".join(values) for package, values in reasons.items()}


def backup_existing(path: Path, backup_root: Path, label: str) -> Path | None:
    if not path.exists() and not path.is_symlink():
        return None
    backup = backup_root / label
    backup.parent.mkdir(parents=True, exist_ok=True)
    try:
        if path.is_symlink():
            backup.symlink_to(os.readlink(path))
        elif path.is_dir():
            shutil.copytree(path, backup, symlinks=True)
        else:
            shutil.copy2(path, backup)
    except BaseException:
        safe_remove(backup)
        raise
    return backup


def assert_replaceable_managed_file(path: Path, marker: str) -> None:
    if not path.exists() and not path.is_symlink():
        return
    if path.is_dir() and not path.is_symlink():
        raise RuntimeError(f"Refusing to replace a directory at managed file path: {path}")
    try:
        content = path.read_text(encoding="utf-8", errors="replace")
    except (OSError, UnicodeError) as error:
        raise RuntimeError(f"Cannot verify existing managed file {path}: {error}") from error
    if marker not in content:
        raise RuntimeError(f"Refusing to overwrite an unrecognized user file: {path}")


def safe_remove(path: Path) -> None:
    if path.is_symlink() or path.is_file():
        path.unlink(missing_ok=True)
    elif path.is_dir():
        shutil.rmtree(path)


def atomic_write(path: Path, content: str, mode: int = 0o644) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    temp_path = path.with_name(f".{path.name}.{uuid.uuid4().hex}.tmp")
    try:
        temp_path.write_text(content, encoding="utf-8")
        temp_path.chmod(mode)
        os.replace(temp_path, path)
    finally:
        temp_path.unlink(missing_ok=True)


def launcher_text(app: Path, settings: Path) -> str:
    import shlex

    return (
        "#!/usr/bin/env bash\n"
        f"{MANAGED_LAUNCHER_MARKER}\n"
        "set -euo pipefail\n"
        f"export MOMO_SETTINGS_FILE={shlex.quote(str(settings))}\n"
        f"exec /usr/bin/quickshell --path {shlex.quote(str(app))}\n"
    )


def desktop_argument(value: str) -> str:
    if not any(character.isspace() for character in value) and not any(
        character in value for character in ('"', "\\", "`", "$")
    ):
        return value
    escaped = (value.replace("\\", "\\\\").replace('"', '\\"')
               .replace("`", "\\`").replace("$", "\\$"))
    return f'"{escaped}"'


def desktop_text(name: str, executable: str, extra: str = "",
                 arguments: tuple[str, ...] = ()) -> str:
    exec_line = " ".join(desktop_argument(value) for value in (executable, *arguments))
    return (
        "[Desktop Entry]\n"
        "Type=Application\n"
        f"Name={name}\n"
        "Comment=Native Quickshell desktop companion\n"
        f"Exec={exec_line}\n"
        "Terminal=false\n"
        "Categories=Utility;\n"
        f"{MANAGED_DESKTOP_MARKER}\n"
        f"{extra}"
    )


def stage_application(source: Path, app: Path, settings: Path,
                      progress_callback) -> Path:
    stage = app.parent / f".momo-stage-{uuid.uuid4().hex}"
    stage.mkdir(parents=True)
    managed_files: set[str] = set()
    try:
        files: list[tuple[Path, Path]] = []
        for name in APP_FILES:
            item = source / name
            if item.is_file():
                files.append((item, stage / name))
            elif item.is_dir():
                for child in item.rglob("*"):
                    if child.is_file() and not child.is_symlink():
                        files.append((child, stage / child.relative_to(source)))
        total = len(files)
        if total == 0:
            raise RuntimeError("No application files were found in the source project")
        managed_destinations = {
            origin.relative_to(source).as_posix() for origin, _ in files
        }
        if app.is_dir():
            previously_managed = set(managed_application_files(app))
            for old_path in app.rglob("*"):
                if old_path.is_dir() and not old_path.is_symlink():
                    continue
                relative = old_path.relative_to(app).as_posix()
                if (relative in managed_destinations
                        and relative not in previously_managed
                        and relative != INSTALL_MANIFEST):
                    raise RuntimeError(
                        "Refusing to replace an unrecognized file in the installed app: "
                        + str(old_path)
                    )
        for index, (origin, destination) in enumerate(files, start=1):
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(origin, destination)
            relative = origin.relative_to(source).as_posix()
            managed_files.add(relative)
            progress_callback(index, total, relative)
        (stage / "settings.ini").symlink_to(settings)
        managed_files.add("settings.ini")

        # Carry files unknown to this release into the new app tree. This keeps
        # user-added notes/assets safe across upgrades without changing source files.
        if app.is_dir():
            for old_path in app.rglob("*"):
                if old_path.is_dir() and not old_path.is_symlink():
                    continue
                relative = old_path.relative_to(app).as_posix()
                if relative in managed_files or relative == INSTALL_MANIFEST:
                    continue
                destination = stage / relative
                destination.parent.mkdir(parents=True, exist_ok=True)
                if old_path.is_symlink():
                    destination.symlink_to(os.readlink(old_path))
                elif old_path.is_file():
                    shutil.copy2(old_path, destination)

        (stage / INSTALL_MANIFEST).write_text(
            json.dumps({"files": sorted(managed_files)}, indent=2) + "\n",
            encoding="utf-8"
        )
        return stage
    except BaseException:
        safe_remove(stage)
        raise


def migrate_settings(source: Path, app: Path, paths: dict[str, Path],
                     backup_root: Path) -> bool:
    target = paths["settings"]
    if target.exists():
        if not target.is_file():
            raise RuntimeError(f"The settings path is not a regular file: {target}")
        return False
    if target.is_symlink():
        raise RuntimeError(f"The settings path is a broken symlink: {target}")
    legacy = app / "settings.ini"
    origin = legacy if legacy.is_file() else source / "settings.ini"
    if not origin.is_file() and origin == source / "settings.ini":
        # Public checkouts omit the developer's local settings.ini. Seed a new
        # install from the tracked defaults template instead.
        origin = source / "settings.ini.example"
    if not origin.is_file():
        raise RuntimeError("No existing settings.ini or source settings template was found")
    if legacy.is_file():
        backup_existing(legacy, backup_root, "legacy-settings.ini")
    elif origin == source / "settings.ini":
        backup_existing(origin, backup_root, "source-settings.ini")
    target.parent.mkdir(parents=True, exist_ok=True)
    temp_path = target.with_name(f".{target.name}.{uuid.uuid4().hex}.tmp")
    try:
        shutil.copy2(origin, temp_path)
        os.replace(temp_path, target)
    finally:
        temp_path.unlink(missing_ok=True)
    return True


def install(args: argparse.Namespace) -> int:
    source = Path(args.source).expanduser().resolve()
    paths = user_paths()
    app = paths["app"]
    path_error = validate_user_paths(paths, source)
    if path_error:
        raise RuntimeError(path_error)
    if not args.application and not (app / "shell.qml").is_file():
        raise RuntimeError("A launcher cannot be installed without application files")
    report = system_report(source)
    if not report["sourceValid"]:
        raise RuntimeError("The selected Momo source directory is incomplete")
    missing_for_install = list(report["missingRequiredPackages"])
    if args.launcher:
        missing_for_install += report["missingLauncherPackages"]
    unresolved_for_install = list(report["unrepairableDependencies"])
    if args.launcher:
        unresolved_for_install += report["unrepairableLauncherDependencies"]
    if missing_for_install or unresolved_for_install:
        raise RuntimeError(
            "Required dependencies are missing or incomplete: "
            + ", ".join(missing_for_install or [item["name"] for item in unresolved_for_install])
        )
    if app.is_symlink():
        raise RuntimeError(f"Refusing to replace a symlink at the application path: {app}")
    if args.launcher:
        assert_replaceable_managed_file(paths["launcher"], MANAGED_LAUNCHER_MARKER)
    if args.desktop:
        assert_replaceable_managed_file(paths["desktop"], MANAGED_DESKTOP_MARKER)
    if args.autostart:
        assert_replaceable_managed_file(paths["autostart"], MANAGED_DESKTOP_MARKER)

    backup_root = paths["state"] / "install-backups" / (
        time.strftime("%Y%m%d-%H%M%S") + "-" + uuid.uuid4().hex[:6]
    )
    plan = [f"Install application into {app}" if args.application else "Keep current application"]
    if args.launcher:
        plan.append(f"Create launcher {paths['launcher']}")
    if args.desktop:
        plan.append(f"Create desktop entry {paths['desktop']}")
    if args.autostart:
        plan.append(f"Enable login autostart at {paths['autostart']}")
    else:
        plan.append("Leave autostart disabled")
    plan.extend([
        f"Use settings file {paths['settings']}",
        "Preserve affinity, expression, position, and other existing settings",
    ])
    if args.dry_run:
        emit("result", ok=True, dryRun=True, plan=plan,
             settingsPreserved=(paths["settings"].exists()
                                or (source / "settings.ini").exists()
                                or (source / "settings.ini.example").exists()),
             destinationWritable=report["destinationWritable"],
             destinationPermission=report["destinationPermission"])
        return 0
    if not report["destinationWritable"]:
        raise RuntimeError(str(report["destinationPermission"]))

    backup_root.mkdir(parents=True, exist_ok=True)
    migration_created = migrate_settings(source, app, paths, backup_root)
    stage = None
    previous_app = None
    saved_previous_app = None
    app_swapped = False
    target_backups: dict[Path, Path | None] = {}
    managed_targets = []
    try:
        if args.application:
            def file_progress(done: int, total: int, name: str) -> None:
                emit("progress", stage="Copying application files", completed=done,
                     total=total, fraction=done / total, detail=name)

            stage = stage_application(source, app, paths["settings"], file_progress)
            if app.exists():
                previous_app = app.parent / f".momo-previous-{uuid.uuid4().hex}"
                os.replace(app, previous_app)
            os.replace(stage, app)
            stage = None
            app_swapped = True

        targets: list[tuple[Path, str, str, int]] = []
        if args.launcher:
            targets.append((paths["launcher"], "launcher",
                            launcher_text(app, paths["settings"]), 0o755))
        if args.desktop:
            desktop_command = str(paths["launcher"]) if args.launcher else "/usr/bin/env"
            desktop_args = () if args.launcher else (
                f"MOMO_SETTINGS_FILE={paths['settings']}", "/usr/bin/quickshell",
                "--path", str(app)
            )
            targets.append((paths["desktop"], "desktop-entry",
                            desktop_text("Momo", desktop_command, arguments=desktop_args), 0o644))
        if args.autostart:
            autostart_command = str(paths["launcher"]) if args.launcher else "/usr/bin/env"
            autostart_args = () if args.launcher else (
                f"MOMO_SETTINGS_FILE={paths['settings']}", "/usr/bin/quickshell",
                "--path", str(app)
            )
            targets.append((paths["autostart"], "autostart-entry",
                            desktop_text("Momo", autostart_command,
                                         "X-GNOME-Autostart-enabled=true\n", autostart_args), 0o644))
        elif paths["autostart"].is_file() and MANAGED_DESKTOP_MARKER in paths["autostart"].read_text(
            encoding="utf-8", errors="replace"
        ):
            targets.append((paths["autostart"], "autostart-entry", "", 0))

        for target, backup_label, content, mode in targets:
            target_backups[target] = backup_existing(target, backup_root, backup_label)
            # Record immediately so a failed write also restores this target.
            managed_targets.append(target)
            if content:
                atomic_write(target, content, mode)
            else:
                target.unlink(missing_ok=True)

        if previous_app:
            saved_app = backup_root / "previous-application"
            shutil.move(str(previous_app), str(saved_app))
            saved_previous_app = saved_app
            previous_app = None
        emit("result", ok=True, dryRun=False, plan=plan,
             app=str(app), settings=str(paths["settings"]),
             launcher=str(paths["launcher"]) if args.launcher else "",
             desktopEntry=str(paths["desktop"]) if args.desktop else "",
             autostart=bool(args.autostart), settingsMigrated=migration_created,
             backup=str(backup_root) if backup_root.exists() else "")
        return 0
    except BaseException:
        for target in reversed(managed_targets):
            backup = target_backups.get(target)
            safe_remove(target)
            if backup:
                if backup.is_symlink():
                    target.symlink_to(os.readlink(backup))
                elif backup.is_file():
                    shutil.copy2(backup, target)
        if app_swapped and app.exists():
            safe_remove(app)
        if previous_app and previous_app.exists():
            os.replace(previous_app, app)
        elif saved_previous_app and saved_previous_app.exists() and not app.exists():
            shutil.move(str(saved_previous_app), str(app))
        raise
    finally:
        if stage and stage.exists():
            safe_remove(stage)


def managed_application_files(app: Path) -> list[str]:
    manifest_path = app / INSTALL_MANIFEST
    if manifest_path.is_file():
        data = json.loads(manifest_path.read_text(encoding="utf-8"))
        files = data.get("files", [])
        if not isinstance(files, list) or any(not isinstance(item, str) for item in files):
            raise RuntimeError("The installed file manifest is malformed; refusing broad removal")
        safe_files = []
        for item in files:
            relative = Path(item)
            if relative.is_absolute() or ".." in relative.parts:
                raise RuntimeError("The installed file manifest contains an unsafe path")
            safe_files.append(relative.as_posix())
        safe_files.append(INSTALL_MANIFEST)
        return sorted(set(safe_files), key=lambda name: (name.count("/"), name), reverse=True)

    # Older/manual installs have no manifest. Remove only files known in this
    # source tree and leave unrecognized files and user-added content in place.
    known = []
    for name in APP_FILES:
        item = PROJECT_ROOT / name
        if item.is_file():
            known.append(name)
        elif item.is_dir():
            known.extend(child.relative_to(PROJECT_ROOT).as_posix()
                         for child in item.rglob("*") if child.is_file())
    known.extend(["settings.ini", INSTALL_MANIFEST])
    return sorted(set(known), key=lambda name: (name.count("/"), name), reverse=True)


def remove_managed_application_files(app: Path, backup_root: Path) -> list[str]:
    if not app.exists() or app.is_symlink():
        return []
    files = managed_application_files(app)
    backup_root.mkdir(parents=True, exist_ok=True)
    backup_app = backup_root / "application-before-uninstall"
    shutil.copytree(app, backup_app, symlinks=True)
    removed = []
    try:
        for name in files:
            target = app / name
            parent = app
            for component in Path(name).parts[:-1]:
                parent = parent / component
                if parent.is_symlink():
                    raise RuntimeError(f"Refusing to follow a symlink during uninstall: {parent}")
            if target.is_symlink() or target.is_file():
                target.unlink(missing_ok=True)
                removed.append(name)
        for directory in sorted((path for path in app.rglob("*") if path.is_dir()
                                 and not path.is_symlink()),
                                key=lambda path: len(path.parts), reverse=True):
            try:
                directory.rmdir()
            except OSError:
                pass
        try:
            app.rmdir()
        except OSError:
            pass
    except BaseException:
        if app.exists() and not app.is_symlink():
            shutil.copytree(backup_app, app, symlinks=True, dirs_exist_ok=True)
        raise
    return removed


def list_momo_instances(app: Path, quickshell: str) -> list[dict[str, object]]:
    """Return only Quickshell instances launched from this installed app tree."""
    try:
        result = subprocess.run(
            [quickshell, "list", "--all", "--json"],
            capture_output=True, text=True, timeout=4, check=False
        )
    except (OSError, subprocess.TimeoutExpired) as error:
        raise RuntimeError(
            "Could not check whether the installed Momo is running. "
            "No files were removed. Close Momo and retry."
        ) from error
    if result.returncode != 0:
        detail = (result.stderr or result.stdout).strip()
        raise RuntimeError(
            "Could not check whether the installed Momo is running. "
            f"No files were removed. {detail}".strip()
        )
    try:
        instances = json.loads(result.stdout)
    except json.JSONDecodeError as error:
        raise RuntimeError(
            "Quickshell returned an unreadable instance list. No files were removed."
        ) from error
    if not isinstance(instances, list):
        raise RuntimeError(
            "Quickshell returned an invalid instance list. No files were removed."
        )

    expected_config = (app / "shell.qml").resolve()
    matches = []
    for instance in instances:
        if not isinstance(instance, dict) or not isinstance(instance.get("config_path"), str):
            raise RuntimeError(
                "Quickshell returned incomplete instance details. "
                "No files were removed."
            )
        try:
            config_path = Path(instance["config_path"]).expanduser().resolve()
        except (OSError, RuntimeError):
            continue
        if config_path == expected_config:
            if not isinstance(instance.get("id"), str) or not instance["id"]:
                raise RuntimeError(
                    "Quickshell did not provide an ID for the running Momo instance. "
                    "No files were removed."
                )
            matches.append(instance)
    return matches


def stop_installed_momo(app: Path, timeout: float = 8.0) -> None:
    """Ask matching app instances to use Momo's own goodbye-and-exit path."""
    quickshell = find_executable("quickshell")
    if not quickshell:
        raise RuntimeError(
            "Cannot verify whether the installed Momo is running because Quickshell "
            "is unavailable. No files were removed. Close Momo and retry."
        )

    requested: set[str] = set()
    deadline = time.monotonic() + timeout
    while True:
        instances = list_momo_instances(app, quickshell)
        if not instances:
            return
        for instance in instances:
            instance_id = str(instance["id"])
            if instance_id in requested:
                continue
            try:
                result = subprocess.run(
                    [quickshell, "ipc", "--id", instance_id, "call",
                     "momoLifecycle", "requestUninstallShutdown"],
                    capture_output=True, text=True, timeout=4, check=False
                )
            except (OSError, subprocess.TimeoutExpired) as error:
                raise RuntimeError(
                    "Could not request a graceful shutdown from the running Momo. "
                    "No files were removed. Quit Momo from its menu and retry."
                ) from error
            if result.returncode != 0:
                detail = (result.stderr or result.stdout).strip()
                raise RuntimeError(
                    "The running Momo could not accept a graceful shutdown request. "
                    "This installed version may not support uninstall handoff. "
                    "No files were removed. Quit Momo from its menu and retry. "
                    f"{detail}".strip()
                )
            requested.add(instance_id)
        if time.monotonic() >= deadline:
            raise RuntimeError(
                "The running Momo did not exit after its graceful shutdown request. "
                "No files were removed. Wait for Momo to close, then retry."
            )
        time.sleep(0.15)


def uninstall(args: argparse.Namespace) -> int:
    paths = user_paths()
    path_error = validate_user_paths(paths, PROJECT_ROOT)
    if path_error:
        raise RuntimeError(path_error)
    app_files = managed_application_files(paths["app"]) if paths["app"].is_dir() else []
    targets: list[Path] = []
    if app_files:
        targets.append(paths["app"])
    for path, marker in ((paths["launcher"], MANAGED_LAUNCHER_MARKER),
                         (paths["desktop"], MANAGED_DESKTOP_MARKER),
                         (paths["autostart"], MANAGED_DESKTOP_MARKER)):
        try:
            text = path.read_text(encoding="utf-8", errors="replace")
        except OSError:
            continue
        if marker in text:
            targets.append(path)
    plan: list[str] = []
    for path in targets:
        if path == paths["app"]:
            plan.extend(f"Remove {path / relative}" for relative in app_files)
            plan.append(f"Keep unrecognized files in {path}")
        else:
            plan.append(f"Remove managed entry {path}")
    if app_files:
        plan.append("Back up the installed application before removal")
    plan.append("Request a graceful shutdown and wait if an installed Momo instance is running")
    plan.append(f"Keep user settings and affinity data at {paths['settings']}")
    plan.append("Leave the original source project untouched")
    if args.dry_run:
        emit("result", ok=True, dryRun=True, plan=plan, settingsPreserved=True)
        return 0
    # Check even when the app directory is already missing: a previous or
    # interrupted uninstall may have removed the QML files but left Quickshell
    # running from that config path.
    stop_installed_momo(paths["app"])
    backup_root = paths["state"] / "uninstall-backups" / (
        time.strftime("%Y%m%d-%H%M%S") + "-" + uuid.uuid4().hex[:6]
    )
    removed_app = []
    target_backups: dict[Path, Path | None] = {}
    for path in targets:
        if path != paths["app"]:
            target_backups[path] = backup_existing(
                path, backup_root, "before-" + path.name
            )
    try:
        for index, path in enumerate(targets, start=1):
            if path == paths["app"] and path.is_symlink():
                raise RuntimeError(f"Refusing to uninstall through symlink {path}")
            if path == paths["app"]:
                removed_app = remove_managed_application_files(path, backup_root)
            else:
                safe_remove(path)
            emit("progress", stage="Removing installed files", completed=index,
                 total=len(targets), fraction=index / len(targets),
                 detail=str(path))
        emit("result", ok=True, dryRun=False, removed=[str(path) for path in targets],
             managedFilesRemoved=removed_app, backup=str(backup_root) if removed_app else "",
             settingsPreserved=str(paths["settings"]), sourcePreserved=str(PROJECT_ROOT))
        return 0
    except BaseException:
        app_backup = backup_root / "application-before-uninstall"
        if app_backup.is_dir():
            shutil.copytree(app_backup, paths["app"], symlinks=True, dirs_exist_ok=True)
        for path, backup in target_backups.items():
            if not backup:
                continue
            safe_remove(path)
            if backup.is_symlink():
                path.symlink_to(os.readlink(backup))
            elif backup.is_dir():
                shutil.copytree(backup, path, symlinks=True)
            elif backup.is_file():
                path.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(backup, path)
        raise


def run_check(args: argparse.Namespace) -> int:
    source = Path(args.source).expanduser().resolve()
    emit("result", ok=True, report=system_report(source))
    return 0


def install_packages(args: argparse.Namespace) -> int:
    _, missing_pet, missing_installer, missing_launcher, unrepairable = dependency_report()
    manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
    allowed = set(manifest["package_allowlist"])
    requested = missing_pet + missing_installer
    if getattr(args, "include_launcher_support", False):
        requested += missing_launcher
    packages = sorted(set(requested) & allowed)
    selected_unrepairable = [item for item in unrepairable if item["group"] != "launcher"
                             or getattr(args, "include_launcher_support", False)]
    if selected_unrepairable:
        names = ", ".join(item["name"] for item in selected_unrepairable)
        raise RuntimeError(
            "Some required files or modules are missing even though their Arch package is installed: "
            + names + ". No package was reinstalled; repair the installed package, then retry the check."
        )
    if not packages:
        if getattr(args, "emit_events", True):
            emit("result", ok=True, installed=True, message="No required packages are missing")
        return 0
    if args.dry_run:
        if getattr(args, "emit_events", True):
            emit("result", ok=True, dryRun=True, packages=packages)
        return 0
    if not getattr(args, "confirmed", False):
        print("The following exact package names will be requested: " + " ".join(packages))
        answer = input("Request pkexec authorization for pacman? [y/N] ").strip().lower()
        if answer != "y":
            print("Canceled. No package operation was started.")
            return 2
    if getattr(args, "emit_events", True):
        emit("progress", stage="Requesting explicit package authorization",
             detail="pkexec will display the system authorization prompt")
    pkexec = find_executable("pkexec")
    pacman = find_executable("pacman")
    if not pkexec or not pacman:
        raise RuntimeError("pkexec and pacman are both required for package installation")
    human_output = os.environ.get("MOMO_INSTALLER_HUMAN_OUTPUT") == "1"
    try:
        result = subprocess.run(
            [pkexec, pacman, "-S", "--needed", *packages],
            capture_output=not human_output, text=True, check=False
        )
    except OSError as error:
        raise RuntimeError(f"Could not start the approved package operation: {error}") from error
    if result.returncode != 0:
        output = "\n".join(part.strip() for part in
                            (getattr(result, "stdout", ""), getattr(result, "stderr", ""))
                            if part and part.strip())
        if result.returncode == 126:
            message = "The administrator authorization prompt was dismissed. No Momo files were changed."
        elif result.returncode == 127:
            message = "Administrator authorization could not be obtained, or the authorized command could not start. Check your polkit agent and package-manager setup. No Momo files were changed."
        else:
            message = (f"The package manager could not complete the request (status {result.returncode}). "
                       "Check your network or configured local package cache, then retry. No Momo files were changed.")
        if output:
            message += " Details: " + output[-1600:]
        raise RuntimeError(message)
    _, still_missing_pet, still_missing_installer, still_missing_launcher, still_unrepairable = dependency_report()
    still_missing = still_missing_pet + still_missing_installer
    if getattr(args, "include_launcher_support", False):
        still_missing += still_missing_launcher
    selected_still_unrepairable = [item for item in still_unrepairable
                                   if item["group"] != "launcher"
                                   or getattr(args, "include_launcher_support", False)]
    if still_missing or selected_still_unrepairable:
        names = ", ".join(sorted(set(still_missing)))
        if selected_still_unrepairable:
            names = ", ".join([names] + [item["name"] for item in selected_still_unrepairable if item["name"]])
        raise RuntimeError(
            "The package manager finished, but verification still finds unmet dependencies"
            + (": " + names if names else ".")
            + " Momo installation has not continued. Check the package source or retry."
        )
    if getattr(args, "emit_events", True):
        emit("result", ok=True, installed=True, verified=True, packages=packages,
             message="Required dependencies were verified after package installation")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    subparsers = parser.add_subparsers(dest="command", required=True)
    check_parser = subparsers.add_parser("check")
    check_parser.add_argument("--source", default=str(PROJECT_ROOT))
    check_parser.set_defaults(handler=run_check)

    install_parser = subparsers.add_parser("install")
    install_parser.add_argument("--source", default=str(PROJECT_ROOT))
    install_parser.add_argument("--application", action=argparse.BooleanOptionalAction, default=True)
    install_parser.add_argument("--launcher", action=argparse.BooleanOptionalAction, default=True)
    install_parser.add_argument("--desktop", action=argparse.BooleanOptionalAction, default=True)
    install_parser.add_argument("--autostart", action="store_true")
    install_parser.add_argument("--dry-run", action="store_true")
    install_parser.set_defaults(handler=install)

    uninstall_parser = subparsers.add_parser("uninstall")
    uninstall_parser.add_argument("--dry-run", action="store_true")
    uninstall_parser.set_defaults(handler=uninstall)

    packages_parser = subparsers.add_parser("install-packages")
    packages_parser.add_argument("--source", default=str(PROJECT_ROOT))
    packages_parser.add_argument("--dry-run", action="store_true")
    packages_parser.add_argument("--confirmed", action="store_true",
                                 help="Skip the terminal confirmation only when consent was obtained by another UI")
    packages_parser.add_argument("--include-launcher-support", action="store_true",
                                 help="Include Bash only when the user selected the user-local launcher")
    packages_parser.set_defaults(handler=install_packages)

    args = parser.parse_args()
    signal.signal(signal.SIGTERM, lambda *_: (_ for _ in ()).throw(InstallCancelled()))
    signal.signal(signal.SIGINT, lambda *_: (_ for _ in ()).throw(InstallCancelled()))
    try:
        return int(args.handler(args))
    except InstallCancelled:
        emit("error", message="Operation canceled; staged files were cleaned up")
        return 130
    except (OSError, ValueError, RuntimeError, json.JSONDecodeError) as error:
        emit("error", message=str(error))
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
