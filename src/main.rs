mod app;
mod editor;
mod editor_search;
mod language;
mod minimap;
mod quick_open;
mod runner;
mod terminal;
mod theme;
mod workspace;
mod workspace_view;

use std::{path::PathBuf, process::ExitCode};

use eframe::egui;

fn main() -> ExitCode {
    if let Some(code) = runner::worker(std::env::args_os().skip(1)) {
        return code.into();
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1210.0, 790.0])
            .with_min_inner_size([720.0, 490.0]),
        ..Default::default()
    };
    let paths = std::env::args_os().skip(1).map(PathBuf::from);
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
