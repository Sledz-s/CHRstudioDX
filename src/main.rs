mod app;
mod document;
mod formats;
mod i18n;
mod nes;
mod palette_io;
mod operations;
mod palettes;
mod selection;
mod user;

fn main() -> Result<(), eframe::Error> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("CHRstudioDX")
            .with_inner_size([1500.0, 940.0])
            .with_min_inner_size([1050.0, 700.0]),
        // egui domyślnie przechwytuje Ctrl+X/C/V i zamienia je na zdarzenia
        // Event::Cut/Copy/Paste. Nasz edytor ma własny schowek CHR i obsługuje
        // te skróty w handle_shortcuts(), więc przekazujemy je jako zwykłe
        // Event::Key, tak samo jak Ctrl+Z.
        clipboard_shortcuts: false,
        ..Default::default()
    };

    eframe::run_native(
        "CHRstudioDX",
        options,
        Box::new(|cc| Ok(Box::new(app::ChrApp::new(cc)))),
    )
}
