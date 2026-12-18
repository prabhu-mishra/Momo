//! Momo — a cozy desktop companion for Wayland.
//!
//! Native Rust rewrite of the original Quickshell/QML app: one small binary,
//! GTK 4 + wlr-layer-shell surfaces, event-driven timers and no idle polling.

mod brain;
mod clock;
mod dialogue;
mod memories;
mod mpris;
mod settings;
mod sound;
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
         Usage: momo [--quit] [--settings-file PATH] [--version]\n\n\
         Options:\n  \
         --quit                 Ask a running Momo to say goodbye and exit\n  \
         --settings-file PATH   Use PATH instead of $XDG_CONFIG_HOME/momo/settings.ini\n  \
         --version              Print the version\n\n\
         Environment: MOMO_SETTINGS_FILE, MOMO_ASSETS, MOMO_MONITOR (connector, e.g. eDP-1)",
        env!("CARGO_PKG_VERSION")
    );
}

fn main() -> glib::ExitCode {
    let mut quit_request = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--quit" => quit_request = true,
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

    {
        let slot = ctx_slot.clone();
        app.connect_command_line(move |app, cmd| {
            let wants_quit = cmd.arguments().iter().any(|a| a.to_str() == Some("--quit"));
            if wants_quit {
                app.activate_action("quit", None);
                return glib::ExitCode::SUCCESS;
            }
            if slot.borrow().is_none() {
                app.activate();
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
    app.run_with_args(&["momo"])
}

const fn libc_sigterm() -> i32 {
    15
}
const fn libc_sigint() -> i32 {
    2
}
