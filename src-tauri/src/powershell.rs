use std::{
    ffi::OsStr,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
};

use serde::{Deserialize, de::DeserializeOwned};

use crate::source_image::{EditionFacts, ImageService, ImageServiceError};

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

    pub fn restart_as_administrator(
        &self,
        executable: &Path,
        source: &Path,
    ) -> Result<(), ImageServiceError> {
        self.run(
            "RestartAsAdministrator",
            source,
            &["-Executable".as_ref(), executable.as_os_str()],
        )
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
            Err(_) => Err(failed(String::from_utf8_lossy(&output.stderr).trim())),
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

fn failed(message: impl ToString) -> ImageServiceError {
    ImageServiceError::Failed {
        message: message.to_string(),
    }
}
