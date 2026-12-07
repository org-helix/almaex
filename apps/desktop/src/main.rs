//! almaex for the desktop: notes, planning and study systems, on the user's own server.
// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod admin;
mod api;
mod app;
mod brand;
mod cache;
mod devscript;
mod drawing;
mod editor;
mod focus;
mod graph;
mod i18n;
mod media;
mod model;
mod motion;
mod note_list;
mod notes;
mod onboarding;
mod pdf;
mod planning;
mod rules;
mod secrets;
mod settings;
mod sunset;
mod systems;
mod theme;
mod titlebar;
mod ui;
mod update;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: titlebar::viewport(eframe::egui::ViewportBuilder::default())
            .with_title("almaex")
            .with_app_id("helix-study")
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([900.0, 560.0])
            .with_icon(std::sync::Arc::new(
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon/helix-study.png"))
                    .expect("bundled icon is a valid PNG"),
            )),
        ..Default::default()
    };
    eframe::run_native(
        "helix-study",
        options,
        Box::new(|cc| {
            egui_extras::install_image_loaders(&cc.egui_ctx);
            Ok(Box::new(app::App::new(cc)))
        }),
    )
}
