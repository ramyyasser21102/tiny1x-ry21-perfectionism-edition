use std::{
    fs,
    path::{Path, PathBuf},
};

use tiny1x::{
    build_image::BuildService,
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

#[test]
fn the_iso_choices_reach_the_script() {
    let service = service_running(
        "echo-iso.ps1",
        "param($Operation, $Path, $Destination, $Tool, $LogFolder, [switch]$HasBiosBoot)
        $message = \"$Operation|$Path|$Destination|$Tool|$LogFolder|$HasBiosBoot\"
        ConvertTo-Json @{ error = @{ kind = 'failed'; message = $message } }",
    );
    let create = |has_bios_boot| {
        service.create_iso(
            Path::new(r"C:\kits\oscdimg.exe"),
            Path::new(r"C:\my media"),
            Path::new(r"C:\new.iso"),
            has_bios_boot,
            Path::new(r"C:\logs"),
        )
    };

    for (has_bios_boot, flag) in [(true, "True"), (false, "False")] {
        let message =
            format!(r"CreateIso|C:\my media|C:\new.iso|C:\kits\oscdimg.exe|C:\logs|{flag}");
        assert_eq!(
            create(has_bios_boot),
            Err(ImageServiceError::Failed { message })
        );
    }
}

#[test]
fn the_real_script_finishes_an_iso() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let unfinished = folder.join("unfinished.iso");
    let output = folder.join("finished by script.iso");
    fs::write(&unfinished, "abc").unwrap();
    if output.exists() {
        fs::remove_file(&output).unwrap();
    }

    let finished = real_service().finish_iso(&unfinished, &output).unwrap();

    assert_eq!(finished.bytes, 3);
    assert!(finished.sha256.starts_with("ba7816bf"));
    assert!(output.exists());
}

#[test]
fn the_real_script_copies_media() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("copy by script");
    if folder.exists() {
        fs::remove_dir_all(&folder).unwrap();
    }
    let source = folder.join("source");
    let media = folder.join("media");
    fs::create_dir_all(source.join("sources")).unwrap();
    fs::write(source.join(r"sources\install.wim"), "image").unwrap();
    fs::write(source.join("setup.exe"), "setup").unwrap();

    assert_eq!(real_service().copy_media(&source, &media, &folder), Ok(()));
    assert!(media.join("setup.exe").exists());

    let facts = real_service().read_build_facts(&source, &folder).unwrap();
    assert_eq!((facts.media_bytes, facts.installation_image_bytes), (5, 5));
}
