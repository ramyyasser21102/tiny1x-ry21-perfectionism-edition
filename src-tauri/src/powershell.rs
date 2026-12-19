use std::{
    ffi::OsStr,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
};

use serde::{Deserialize, de::DeserializeOwned};

use crate::{
    build_image::{BuildFacts, BuildService, FinishedIso},
    source_image::{EditionFacts, ImageService, ImageServiceError},
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct PowerShellImageService {
    script: PathBuf,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Reply<T> {
    Ok(T),
    Error(ImageServiceError),
}

impl PowerShellImageService {
    pub fn new(script: PathBuf) -> Self {
        Self { script }
    }

    fn run<T: DeserializeOwned>(
        &self,
        operation: &str,
        source: &Path,
        arguments: &[&OsStr],
    ) -> Result<T, ImageServiceError> {
        if !source.is_absolute() {
            return Err(failed("The source must be a full path."));
        }
        let windows =
            std::env::var_os("SystemRoot").ok_or_else(|| failed("SystemRoot is not set."))?;
        let powershell =
            Path::new(&windows).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
        let output = Command::new(powershell)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
            ])
            .arg(&self.script)
            .args(["-Operation", operation, "-Path"])
            .arg(source)
            .args(arguments)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(failed)?;

        match serde_json::from_slice(&output.stdout) {
            Ok(Reply::Ok(value)) => Ok(value),
            Ok(Reply::Error(error)) => Err(error),
            Err(error) => Err(failed(format!(
                "PowerShell gave an unreadable answer ({}, {error}). {}",
                output.status,
                String::from_utf8_lossy(&output.stderr).trim()
            ))),
        }
    }
}

impl ImageService for PowerShellImageService {
    fn read_editions(&self, source: &Path) -> Result<Vec<EditionFacts>, ImageServiceError> {
        self.run("ReadEditions", source, &[])
    }

    fn read_installed_build(&self, source: &Path, index: u32) -> Result<u32, ImageServiceError> {
        self.run(
            "ReadInstalledBuild",
            source,
            &["-Index".as_ref(), index.to_string().as_ref()],
        )
    }
}

impl BuildService for PowerShellImageService {
    fn read_build_facts(
        &self,
        source: &Path,
        output_folder: &Path,
    ) -> Result<BuildFacts, ImageServiceError> {
        self.run(
            "ReadBuildFacts",
            source,
            &["-Destination".as_ref(), output_folder.as_ref()],
        )
    }

    fn copy_media(
        &self,
        source: &Path,
        media: &Path,
        logs: &Path,
    ) -> Result<(), ImageServiceError> {
        self.run(
            "CopyMedia",
            source,
            &[
                "-Destination".as_ref(),
                media.as_ref(),
                "-LogFolder".as_ref(),
                logs.as_ref(),
            ],
        )
    }

    fn export_edition(
        &self,
        source: &Path,
        edition: u32,
        media: &Path,
        logs: &Path,
    ) -> Result<(), ImageServiceError> {
        self.run(
            "ExportEdition",
            source,
            &[
                "-Index".as_ref(),
                edition.to_string().as_ref(),
                "-Destination".as_ref(),
                media.as_ref(),
                "-LogFolder".as_ref(),
                logs.as_ref(),
            ],
        )
    }

    fn create_iso(
        &self,
        tool: &Path,
        media: &Path,
        iso: &Path,
        has_bios_boot: bool,
        logs: &Path,
    ) -> Result<(), ImageServiceError> {
        let mut arguments: Vec<&OsStr> = vec![
            "-Destination".as_ref(),
            iso.as_ref(),
            "-Tool".as_ref(),
            tool.as_ref(),
            "-LogFolder".as_ref(),
            logs.as_ref(),
        ];
        if has_bios_boot {
            arguments.push("-HasBiosBoot".as_ref());
        }
        self.run("CreateIso", media, &arguments)
    }

    fn finish_iso(&self, iso: &Path, output: &Path) -> Result<FinishedIso, ImageServiceError> {
        self.run(
            "FinishIso",
            iso,
            &["-Destination".as_ref(), output.as_ref()],
        )
    }
}

fn failed(message: impl ToString) -> ImageServiceError {
    ImageServiceError::Failed {
        message: message.to_string(),
    }
}
