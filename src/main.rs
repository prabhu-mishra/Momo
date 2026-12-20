//! Momo — a cozy desktop companion for Wayland.
//!
//! Native Rust rewrite of the original Quickshell/QML app: one small binary,
//! GTK 4 + wlr-layer-shell surfaces, event-driven timers and no idle polling.

mod battery;
mod brain;
mod calendar;
mod clock;
mod dialogue;
mod idle;
mod link;
mod memories;
mod mpris;
mod settings;
mod sound;
mod stats;
mod sysinfo;
mod status;
mod tasks;
mod timer;
mod ui;

use crate::brain::Brain;
use gtk::gio;
use gtk::glib;
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

const APP_ID: &str = "io.github.prabhu_mishra.Momo";

fn print_help() {
    println!(
        "Momo {} — a cozy desktop companion\n\n\
         Usage: momo [OPTION]\n       \
         momo status [--watch]     JSON for Waybar or any status bar\n       \
         momo link pair            Pair the Momo Link app (shows a QR code)\n       \
         momo link devices         List paired phones and tablets\n       \
         momo link remove ID       Unpair a device\n\n\
         Options (sent to the running Momo, which starts if needed):\n  \
         --quit                 Ask a running Momo to say goodbye and exit\n  \
         --open PANEL           Open menu, settings, tasks, timer, memories, health or alarms\n  \
         --quick-add            Pop up a one-line box to add a task\n  \
         --add TEXT             Add a task, e.g. --add \"Gym kal 7pm !\"\n  \
         --done ID              Tick off (or untick) the task with this id\n  \
         --timer                Start, pause or resume the timer\n  \
         --alarm TIME [LABEL]   Set a one-off alarm, e.g. --alarm 7:30 Gym\n  \
         --stop-alarm, --snooze Stop or snooze a ringing alarm\n  \
         --say TEXT             Momo says TEXT in a speech bubble\n  \
         --react EXPRESSION     headpat, happy, pout, curious, sleepy or idle\n  \
         --import-ics SOURCE    Follow a calendar: an .ics file or an http(s)/webcal link\n  \
         --sync-calendars       Re-read every calendar now\n  \
         --settings-file PATH   Use PATH instead of $XDG_CONFIG_HOME/momo/settings.ini\n  \
         --version              Print the version\n\n\
         Environment: MOMO_SETTINGS_FILE, MOMO_ASSETS, MOMO_MONITOR (connector, e.g. eDP-1)",
        env!("CARGO_PKG_VERSION")
    );
}

fn main() -> glib::ExitCode {
    // `momo status [--watch]` is a plain CLI: no GTK, no display needed.
    let argv: Vec<String> = std::env::args().collect();
    if argv.get(1).map(String::as_str) == Some("status") {
        let mut watch = false;
        let mut rest = argv[2..].iter();
        while let Some(a) = rest.next() {
            match a.as_str() {
                "--watch" | "-w" => watch = true,
                "--settings-file" => {
                    if let Some(p) = rest.next() {
                        std::env::set_var("MOMO_SETTINGS_FILE", p);
                    }
                }
                other => {
                    eprintln!("momo status: unknown option {other}");
                    return glib::ExitCode::FAILURE;
                }
            }
        }
        return glib::ExitCode::from(status::run(watch) as u8);
    }

    // `momo link …` talks to the running Momo, like the options below.
    let argv: Vec<String> = if argv.get(1).map(String::as_str) == Some("link") {
        match argv.get(2).map(String::as_str) {
            Some("pair") | Some("devices") => vec![argv[0].clone(), "--link".into(), argv[2].clone()],
            Some("remove") if argv.len() > 3 => vec![argv[0].clone(), "--link".into(), "remove".into(), argv[3].clone()],
            _ => {
                eprintln!("momo link: use `momo link pair`, `momo link devices` or `momo link remove ID`");
                return glib::ExitCode::FAILURE;
            }
        }
    } else {
        argv
    };
    let mut quit_request = false;
    // Requests forwarded to the primary instance through the command line.
    let mut forwarded: Vec<String> = vec!["momo".into()];
    let mut args = argv.iter().skip(1).cloned();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--quit" => quit_request = true,
            "--quick-add" => forwarded.extend(["--open".into(), "quickadd".into()]),
            "--open" => match args.next() {
                Some(p) if matches!(p.as_str(), "settings" | "tasks" | "timer" | "memories" | "menu" | "quickadd" | "health" | "alarms") => {
                    forwarded.extend(["--open".into(), p])
                }
                _ => {
                    eprintln!("momo: --open needs one of: menu, settings, tasks, timer, memories, health, alarms");
                    return glib::ExitCode::FAILURE;
                }
            },
            "--timer" | "--sync-calendars" | "--stop-alarm" | "--snooze" => forwarded.push(arg),
            "--link" => {
                forwarded.push(arg);
                forwarded.extend(args.by_ref());
            }
            "--alarm" => {
                let rest: Vec<String> = args.by_ref().collect();
                if rest.is_empty() {
                    eprintln!("momo: --alarm needs a time, e.g. --alarm 7:30 Gym");
                    return glib::ExitCode::FAILURE;
                }
                forwarded.extend(["--alarm".into(), rest.join(" ")]);
            }
            "--say" => {
                let rest: Vec<String> = args.by_ref().collect();
                let text = rest.join(" ");
                if text.trim().is_empty() {
                    eprintln!("momo: --say needs some text, e.g. --say Build done!");
                    return glib::ExitCode::FAILURE;
                }
                forwarded.extend(["--say".into(), text]);
            }
            "--react" => match args.next() {
                Some(e) if crate::brain::Expr::from_key(&e).is_some_and(|e| e != crate::brain::Expr::Blink) => {
                    forwarded.extend(["--react".into(), e])
                }
                _ => {
                    eprintln!("momo: --react needs one of: headpat, happy, pout, curious, sleepy, idle");
                    return glib::ExitCode::FAILURE;
                }
            },
            "--add" | "--done" | "--import-ics" => match args.next() {
                Some(value) if !value.trim().is_empty() => {
                    // Paths are resolved here: the running Momo has its own working directory.
                    let value = if arg == "--import-ics" && !calendar::is_url(&value) && !value.starts_with("~/") {
                        std::fs::canonicalize(&value)
                            .map(|p| p.to_string_lossy().into_owned())
                            .unwrap_or(value)
                    } else {
                        value
                    };
                    forwarded.extend([arg, value]);
                }
                _ => {
                    eprintln!("momo: {arg} needs a value (see --help)");
                    return glib::ExitCode::FAILURE;
                }
            },
            "--settings-file" => match args.next() {
                Some(path) => std::env::set_var("MOMO_SETTINGS_FILE", path),
                None => {
                    eprintln!("momo: --settings-file needs a path");
                    return glib::ExitCode::FAILURE;
                }
            },
            "--version" | "-V" => {
                println!("momo {}", env!("CARGO_PKG_VERSION"));
                return glib::ExitCode::SUCCESS;
            }
            "--help" | "-h" => {
                print_help();
                return glib::ExitCode::SUCCESS;
            }
            other => {
                eprintln!("momo: unknown option {other} (see --help)");
                return glib::ExitCode::FAILURE;
            }
        }
    }

    // The software renderer keeps memory low for a handful of small surfaces
    // and avoids initialising a GPU context; respect an explicit choice.
    if std::env::var_os("GSK_RENDERER").is_none() {
        std::env::set_var("GSK_RENDERER", "cairo");
    }

    let app = gtk::Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();

    let ctx_slot: Rc<RefCell<Option<Rc<ui::Ctx>>>> = Rc::new(RefCell::new(None));

    // "quit" action: used by `momo --quit` from a second process and by signals.
    let quit_action = gio::SimpleAction::new("quit", None);
    {
        let slot = ctx_slot.clone();
        let app2 = app.clone();
        quit_action.connect_activate(move |_, _| match slot.borrow().clone() {
            Some(ctx) => ctx.act(|b| b.begin_goodbye()),
            None => app2.quit(),
        });
    }
    app.add_action(&quit_action);

    // "open" action: `momo --open settings|tasks|timer|memories` (handy for keybinds).
    let open_action = gio::SimpleAction::new("open", Some(glib::VariantTy::STRING));
    {
        let slot = ctx_slot.clone();
        open_action.connect_activate(move |_, param| {
            let Some(ctx) = slot.borrow().clone() else { return };
            let Some(which) = param.and_then(|p| p.str().map(str::to_owned)) else { return };
            ctx.act(move |b| {
                b.set_panel(|p| match which.as_str() {
                    "settings" => p.settings = true,
                    "tasks" => p.tasks = true,
                    "timer" => p.timer = true,
                    "memories" => {
                        p.settings = true;
                        p.memories = true;
                    }
                    "menu" => p.menu = true,
                    "quickadd" => p.quick_add = true,
                    "health" => p.system = true,
                    "alarms" => p.alarms = true,
                    _ => {}
                })
            });
        });
    }
    app.add_action(&open_action);

    // "phone-reply": the Reply button on a phone notification.
    let reply_action = gio::SimpleAction::new("phone-reply", Some(glib::VariantTy::STRING));
    {
        let slot = ctx_slot.clone();
        reply_action.connect_activate(move |_, param| {
            let Some(ctx) = slot.borrow().clone() else { return };
            let Some(id) = param.and_then(|p| p.str().map(str::to_owned)) else { return };
            ctx.act(move |b| b.open_phone_reply(&id));
        });
    }
    app.add_action(&reply_action);

    {
        let slot = ctx_slot.clone();
        app.connect_command_line(move |app, cmd| {
            let args: Vec<String> = cmd.arguments().iter().filter_map(|a| a.to_str().map(str::to_owned)).collect();
            if args.iter().any(|a| a == "--quit") {
                app.activate_action("quit", None);
                return glib::ExitCode::SUCCESS;
            }
            if slot.borrow().is_none() {
                app.activate();
            }
            let Some(ctx) = slot.borrow().clone() else { return glib::ExitCode::FAILURE };
            let mut code = glib::ExitCode::SUCCESS;
            let mut rest = args.iter().skip(1);
            while let Some(arg) = rest.next() {
                match arg.as_str() {
                    "--open" => {
                        if let Some(which) = rest.next() {
                            app.activate_action("open", Some(&which.to_variant()));
                        }
                    }
                    "--stop-alarm" => ctx.act(|b| b.stop_alarm()),
                    "--snooze" => ctx.act(|b| b.snooze_alarm(crate::brain::alarm::SNOOZE_MIN)),
                    "--alarm" => {
                        let text = rest.next().cloned().unwrap_or_default();
                        let result = ctx.act_now(|b| b.add_alarm_from_text(&text)).unwrap_or_else(|| Err("Momo is busy, try again".into()));
                        match result {
                            Ok(msg) => cmd.print_literal(&format!("{msg}\n")),
                            Err(e) => {
                                cmd.printerr_literal(&format!("momo: {e}\n"));
                                code = glib::ExitCode::FAILURE;
                            }
                        }
                    }
                    "--say" => {
                        let text = rest.next().cloned().unwrap_or_default();
                        ctx.act(move |b| b.say(&text));
                    }
                    "--react" => {
                        if let Some(e) = rest.next().and_then(|k| crate::brain::Expr::from_key(k)) {
                            ctx.act(move |b| b.menu_expression(e));
                        }
                    }
                    "--add" => {
                        let text = rest.next().cloned().unwrap_or_default();
                        let result = ctx.act_now(|b| b.quick_add(&text)).unwrap_or_else(|| Err("Momo is busy, try again".into()));
                        match result {
                            Ok(label) => cmd.print_literal(&format!("Added: {label}\n")),
                            Err(e) => {
                                cmd.printerr_literal(&format!("momo: {e}\n"));
                                code = glib::ExitCode::FAILURE;
                            }
                        }
                    }
                    "--done" => {
                        let id = rest.next().cloned().unwrap_or_default();
                        let found = ctx.act_now(|b| {
                            let found = b.tasks.tasks.iter().any(|t| t.id == id);
                            if found {
                                b.toggle_task(&id);
                            }
                            found
                        });
                        if found != Some(true) {
                            cmd.printerr_literal(&format!("momo: no task with id {id}\n"));
                            code = glib::ExitCode::FAILURE;
                        }
                    }
                    "--timer" => ctx.act(Brain::toggle_timer),
                    "--link" => {
                        let sub = rest.next().cloned().unwrap_or_default();
                        let (text, ok) = link_command(&ctx, &sub, rest.next().map(String::as_str));
                        if ok {
                            cmd.print_literal(&text);
                        } else {
                            cmd.printerr_literal(&text);
                            code = glib::ExitCode::FAILURE;
                        }
                    }
                    "--sync-calendars" => ctx.act(|b| b.request_calendar_sync(true)),
                    "--import-ics" => {
                        let source = rest.next().cloned().unwrap_or_default();
                        let result = ctx.act_now(|b| b.add_calendar_source(&source)).unwrap_or_else(|| Err("Momo is busy, try again".into()));
                        match result {
                            Ok(()) => cmd.print_literal("Following this calendar; Momo is reading it now.\n"),
                            Err(e) => {
                                cmd.printerr_literal(&format!("momo: {e}\n"));
                                code = glib::ExitCode::FAILURE;
                            }
                        }
                    }
                    _ => {}
                }
            }
            code
        });
    }

    {
        let slot = ctx_slot.clone();
        app.connect_activate(move |app| {
            if slot.borrow().is_some() {
                return;
            }
            if !gtk4_layer_shell::is_supported() {
                eprintln!("momo: this compositor does not support wlr-layer-shell (Wayland required)");
                app.quit();
                return;
            }
            ui::load_css();
            let settings = settings::Settings::load(settings::default_path());
            let brain = brain::Brain::new(settings);
            let ctx = ui::Ctx::new(app, brain);
            *slot.borrow_mut() = Some(ctx.clone());
            ctx.start();
        });
    }

    {
        let slot = ctx_slot.clone();
        app.connect_shutdown(move |_| {
            if let Some(ctx) = slot.borrow_mut().take() {
                ctx.shutdown();
            }
        });
    }

    // Graceful goodbye on SIGTERM/SIGINT (logout, uninstall, Ctrl+C).
    for signal in [libc_sigterm(), libc_sigint()] {
        let app = app.clone();
        glib_unix::unix_signal_add_local(signal, move || {
            app.activate_action("quit", None);
            glib::ControlFlow::Continue
        });
    }

    if quit_request {
        // A second process forwards --quit through the command line handler.
        return app.run_with_args(&["momo", "--quit"]);
    }
    // Forward requests to the primary instance (or handle them after startup).
    app.run_with_args(&forwarded)
}

/// `momo link pair|devices|remove ID`, run inside the primary instance.
fn link_command(ctx: &Rc<ui::Ctx>, sub: &str, arg: Option<&str>) -> (String, bool) {
    match sub {
        "pair" => {
            if let Some(Err(e)) = ctx.act_now(|b| b.link_start_pairing().map(|_| ())) {
                return (format!("momo: {e}\n"), false);
            }
            match ctx.link_pairing_uri() {
                Some(uri) => (
                    format!(
                        "{}\nScan this with the Momo Link app (or open the link on the phone).\n\
                         It works once and expires in 5 minutes.\n\n{uri}\n",
                        link::qr_terminal(&uri)
                    ),
                    true,
                ),
                None => {
                    let why = ctx.link_error();
                    (format!("momo: the link isn't running{}\n", if why.is_empty() { String::new() } else { format!(": {why}") }), false)
                }
            }
        }
        "devices" => {
            let b = ctx.brain.borrow();
            let devices = b.link_devices();
            if devices.is_empty() {
                return ("No paired devices. Run `momo link pair` to add one.\n".into(), true);
            }
            let mut out = String::new();
            for d in devices {
                let online = if b.link_online.contains(&d.id) { "online " } else { "offline" };
                let battery = d.battery.map(|p| format!("  🔋 {p}%{}", if d.charging { "⚡" } else { "" })).unwrap_or_default();
                out.push_str(&format!("{}  {online}  {} ({}), alerts: {}{battery}\n", d.id, d.name, d.kind, d.alerts));
            }
            (out, true)
        }
        "remove" => {
            let id = arg.unwrap_or("").to_string();
            match ctx.act_now(|b| b.remove_link_device(&id)) {
                Some(true) => (format!("Removed {id}. It can't connect any more.\n"), true),
                _ => (format!("momo: no paired device with id {id}\n"), false),
            }
        }
        _ => ("momo link: use pair, devices or remove ID\n".into(), false),
    }
}

const fn libc_sigterm() -> i32 {
    15
}
const fn libc_sigint() -> i32 {
    2
}
