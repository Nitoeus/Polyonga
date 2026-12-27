#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use polyonga::app::App;
use polyonga::settings::Settings;
use polyonga_core::log;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let argument = std::env::args_os().nth(1);
    let result = match argument.as_ref().and_then(|a| a.to_str()) {
        Some("mcp") => polyonga_ai::mcp::serve(),
        Some("--version") => {
            println!("polyonga {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        _ => run_editor(argument.map(PathBuf::from)),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("polyonga: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run_editor(file: Option<PathBuf>) -> Result<(), String> {
    log::start();
    let standard = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log::write(info);
        standard(info);
    }));
    polyonga::updater::clean_up();
    // The editor reads them again and reports problems.
    let (settings, _) = Settings::load();
    let viewport = eframe::egui::ViewportBuilder::default()
        .with_title("Polyonga")
        .with_icon(polyonga::logo::window_icon()?)
        .with_inner_size(settings.window.unwrap_or([1360.0, 840.0]))
        .with_maximized(settings.maximized)
        .with_min_inner_size([760.0, 520.0]);
    let options = eframe::NativeOptions { viewport, centered: true, ..Default::default() };
    let create = move |cc: &eframe::CreationContext<'_>| {
        let mut app = App::new(cc)?;
        app.start_services(&cc.egui_ctx);
        if let Some(file) = file {
            app.open_at_start(file);
        }
        Ok(Box::new(app) as Box<dyn eframe::App>)
    };
    let result = eframe::run_native("Polyonga", options, Box::new(create)).map_err(|e| e.to_string());
    if let Err(e) = &result {
        log::write(e);
        rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("Polyonga").set_description(e).show();
    }
    result
}
