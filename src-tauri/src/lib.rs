mod powershell;
pub mod source_image;

use std::path::{Path, PathBuf};

use powershell::PowerShellImageService;
use source_image::{IdentifyError, ImageServiceError, SourceImage, identify};
use tauri::{AppHandle, Manager, State, path::BaseDirectory};

#[tauri::command(async)]
fn identify_source(
    service: State<PowerShellImageService>,
    path: &Path,
) -> Result<SourceImage, IdentifyError> {
    identify(service.inner(), path)
}

#[tauri::command(async)]
fn restart_as_administrator(
    app: AppHandle,
    service: State<PowerShellImageService>,
    path: &Path,
) -> Result<(), ImageServiceError> {
    let executable = std::env::current_exe().map_err(|error| ImageServiceError::Failed {
        message: error.to_string(),
    })?;
    service.restart_as_administrator(&executable, path)?;
    app.exit(0);
    Ok(())
}

#[tauri::command]
fn source_from_restart() -> Option<PathBuf> {
    std::env::args_os().nth(1).map(PathBuf::from)
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let script = app
                .path()
                .resolve("powershell/ImageService.ps1", BaseDirectory::Resource)?;
            app.manage(PowerShellImageService::new(script));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            identify_source,
            restart_as_administrator,
            source_from_restart
        ])
        .run(tauri::generate_context!())
        .expect("the app could not start");
}
