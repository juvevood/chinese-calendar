pub mod app;
pub mod config;
pub mod data;
pub mod error;
pub mod font;
pub mod ics;
pub mod lunar;
pub mod ui;

use error::Result;

/// Boot the eframe window with the 万年历 app. Blocking until the window
/// closes; surfaces I/O / DB failures from `App::new`, while runtime paint
/// errors are reported in-window via `App::status`.
pub fn run() -> Result<()> {
    let app = app::App::new()?;
    let viewport = egui::viewport::ViewportBuilder::default().with_title("万年历");
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "万年历",
        options,
        Box::new(|cc| {
            // Register a CJK-capable font before the first `update` so
            // Chinese characters render. See `crate::font` for path probing.
            crate::font::install_into(&cc.egui_ctx);
            Ok(Box::new(app) as Box<dyn eframe::App>)
        }),
    )?;
    Ok(())
}
