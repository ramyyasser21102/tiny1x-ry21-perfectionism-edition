pub mod build_image;
pub mod powershell;
pub mod restart;
pub mod source_image;

use std::path::{Path, PathBuf};

use build_image::{BuildError, BuildReport, BuildRequest, BuildStep, StepStatus};
use powershell::PowerShellImageService;
use source_image::{IdentifyError, ImageServiceError, SourceImage, identify};
use tauri::{AppHandle, Manager, State, ipc::Channel, path::BaseDirectory};

#[tauri::command(async)]
fn identify_source(
    service: State<PowerShellImageService>,
    path: &Path,
) -> Result<SourceImage, IdentifyError> {
    identify(service.inner(), path)
}

#[derive(Clone, serde::Serialize)]
struct StepProgress {
    step: BuildStep,
    status: StepStatus,
}

#[tauri::command(async)]
fn build_image(
    service: State<PowerShellImageService>,
    request: BuildRequest,
    on_progress: Channel<StepProgress>,
) -> Result<BuildReport, BuildError> {
    if !restart::is_administrator() {
        return Err(ImageServiceError::NeedsAdministrator.into());
    }
    build_image::build_image(service.inner(), &request, |step, status| {
        if let Err(error) = on_progress.send(StepProgress { step, status }) {
            eprintln!("The build progress could not be shown: {error}");
        }
    })
}

#[tauri::command]
fn is_administrator() -> bool {
    restart::is_administrator()
}

#[tauri::command(async)]
fn restart_as_administrator(app: AppHandle, path: &Path) -> Result<(), ImageServiceError> {
    let executable = std::env::current_exe().map_err(|error| ImageServiceError::Failed {
        message: error.to_string(),
    })?;
    restart::restart_as_administrator(&executable, path)?;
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
            build_image,
            is_administrator,
            restart_as_administrator,
            source_from_restart
        ])
        .run(tauri::generate_context!())
        .expect("the app could not start");
}
