use std::{
    fs,
    path::{Path, PathBuf},
};

use tiny1x::{
    powershell::PowerShellImageService,
    source_image::{ImageService, ImageServiceError},
};

fn real_service() -> PowerShellImageService {
    PowerShellImageService::new(
        Path::new(env!("CARGO_MANIFEST_DIR")).join(r"powershell\ImageService.ps1"),
    )
}

fn service_running(name: &str, script: &str) -> PowerShellImageService {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    fs::write(&path, script).unwrap();
    PowerShellImageService::new(path)
}

#[test]
fn the_real_script_recognizes_a_folder_without_windows() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"));

    assert_eq!(
        real_service().read_editions(folder),
        Err(ImageServiceError::NotInstallationMedia)
    );
}

#[test]
fn a_relative_path_is_refused() {
    assert!(matches!(
        real_service().read_editions(Path::new(r"isos\windows.iso")),
        Err(ImageServiceError::Failed { .. })
    ));
}

#[test]
fn the_edition_reaches_the_script() {
    let service = service_running(
        "echo-index.ps1",
        "param($Operation, $Path, $Index) \"{`\"ok`\":$Index}\"",
    );

    assert_eq!(service.read_installed_build(Path::new(r"C:\"), 6), Ok(6));
}

#[test]
fn an_unreadable_answer_says_why() {
    let service = service_running("silent.ps1", "exit 3");

    let Err(ImageServiceError::Failed { message }) = service.read_editions(Path::new(r"C:\"))
    else {
        panic!("expected a failure");
    };
    assert!(message.contains("exit code: 3"), "{message}");
}
