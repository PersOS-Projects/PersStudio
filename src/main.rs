#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

mod app;
mod editor;
mod editor_search;
mod language;
mod minimap;
mod quick_open;
#[cfg(not(windows))]
mod run_worker;
mod runner;
mod terminal;
mod theme;
mod workspace;
mod workspace_view;

use std::{path::PathBuf, process::ExitCode};

use eframe::egui;

fn main() -> ExitCode {
    let args = std::env::args_os().skip(1);
    #[cfg(not(windows))]
    let mut args = args.peekable();
    #[cfg(not(windows))]
    if args.peek().is_some_and(|arg| arg == runner::RUN_FLAG) {
        args.next();
        return run_worker::run(args).into();
    }
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/persstudio.png"))
        .expect("decode the bundled PersStudio app icon");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id("persstudio")
            .with_icon(icon)
            .with_inner_size([1210.0, 790.0])
            .with_min_inner_size([720.0, 490.0]),
        ..Default::default()
    };
    let paths = args.map(PathBuf::from);
    match eframe::run_native(
        "PersStudio",
        options,
        Box::new(move |creation| Ok(Box::new(app::Studio::new(&creation.egui_ctx, paths)))),
    ) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("PersStudio: {error}");
            ExitCode::FAILURE
        }
    }
}
