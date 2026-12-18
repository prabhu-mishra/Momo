//! Momo — a cozy desktop companion for Wayland.
//!
//! Native Rust rewrite of the original Quickshell/QML app: one small binary,
//! GTK 4 + wlr-layer-shell surfaces, event-driven timers and no idle polling.

mod battery;
mod brain;
mod clock;
mod dialogue;
mod idle;
mod memories;
mod mpris;
mod settings;
mod sound;
mod stats;
mod status;
mod tasks;
mod timer;
mod ui;

use gtk::gio;
use gtk::glib;
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

const APP_ID: &str = "io.github.prabhu_mishra.Momo";

fn print_help() {
    println!(
        "Momo {} — a cozy desktop companion\n\n\
         Usage: momo [--quit] [--open PANEL] [--quick-add] [--settings-file PATH] [--version]\n       \
         momo status [--watch]     JSON for Waybar or any status bar\n\n\
         Options:\n  \
         --quit                 Ask a running Momo to say goodbye and exit\n  \
         --open PANEL           Open menu, settings, tasks, timer or memories\n  \
         --quick-add            Pop up a one-line box to add a task\n  \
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

    let mut quit_request = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--quit" => quit_request = true,
            "--quick-add" => {}
            "--open" => match args.next().as_deref() {
                Some("settings" | "tasks" | "timer" | "memories" | "menu") => {}
                _ => {
                    eprintln!("momo: --open needs one of: menu, settings, tasks, timer, memories");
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
                    _ => {}
                })
            });
        });
    }
    app.add_action(&open_action);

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
            if let Some(i) = args.iter().position(|a| a == "--open") {
                if let Some(which) = args.get(i + 1) {
                    app.activate_action("open", Some(&which.to_variant()));
                }
            }
            glib::ExitCode::SUCCESS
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
    // Forward --open to the primary instance (or handle it after startup).
    let forwarded: Vec<String> = if argv.iter().any(|a| a == "--quick-add") {
        vec!["momo".into(), "--open".into(), "quickadd".into()]
    } else {
        argv.windows(2)
            .find(|w| w[0] == "--open")
            .map(|w| vec!["momo".to_string(), "--open".to_string(), w[1].clone()])
            .unwrap_or_else(|| vec!["momo".to_string()])
    };
    app.run_with_args(&forwarded)
}

const fn libc_sigterm() -> i32 {
    15
}
const fn libc_sigint() -> i32 {
    2
}
