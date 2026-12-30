// A release build opens no console window behind the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// `dev` is Tauri's: set unless the build carries the app's own files, as `tauri build` makes it.
#[cfg(all(feature = "dev-env", not(dev)))]
compile_error!(
    "The dev-env feature is for development runs only: it cannot be part of a build made by `tauri build`. Build without the dev-env feature."
);

mod keys;
mod log;

use std::io::{self, Write};

use tauri::Manager;

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            match app.path().app_local_data_dir() {
                Ok(folder) => log::start(&folder.join("logs")),
                // There is no log yet to say it in.
                Err(_) => {
                    let _ = writeln!(io::stderr(), "Ecta: no local data folder for the log");
                }
            }
            tracing::info!(dev_env = cfg!(feature = "dev-env"), "Ecta started");
            app.manage(keys::key_store()?);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Ecta could not start its window");
}
