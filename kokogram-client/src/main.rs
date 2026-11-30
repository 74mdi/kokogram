// A Windows release build is a GUI program, so it opens no console window behind the app.
#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() {
    if let Err(e) = kokogram_ui::run() {
        eprintln!("kokogram: {e}");
        std::process::exit(1);
    }
}
