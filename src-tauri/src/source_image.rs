use std::{ops::RangeInclusive, path::Path};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditionFacts {
    pub index: u32,
    pub name: String,
    pub edition_id: String,
    pub installation_type: String,
    pub architecture: u32,
    pub build: u32,
    pub revision: u32,
    pub language: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ImageServiceError {
    #[error("administrator rights are needed")]
    NeedsAdministrator,
    #[error("the user refused administrator rights")]
    AdministratorRefused,
    #[error("no Windows installation image was found")]
    NotInstallationMedia,
    #[error("{message}")]
    Failed { message: String },
}

pub trait ImageService {
    fn read_editions(&self, source: &Path) -> Result<Vec<EditionFacts>, ImageServiceError>;
    fn read_installed_build(&self, source: &Path, index: u32) -> Result<u32, ImageServiceError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum WindowsVersion {
    #[serde(rename = "10")]
    Windows10,
    #[serde(rename = "11")]
    Windows11,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Architecture {
    X64,
    Arm64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Notice {
    Windows10SupportEnded,
    Arm64Untested,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Edition {
    pub index: u32,
    pub name: String,
    pub language: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceImage {
    pub windows: WindowsVersion,
    pub architecture: Architecture,
    pub build: u32,
    pub revision: u32,
    pub editions: Vec<Edition>,
    pub preselected_edition: u32,
    pub notices: Vec<Notice>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Unsupported {
    #[error("Windows Server and other non-client images are not supported")]
    NotClient,
    #[error("build {build} is older than the supported Windows releases")]
    TooOld { build: u32 },
    #[error("this processor architecture is not supported")]
    Architecture,
    #[error("the editions do not share one Windows version")]
    MixedEditions,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize)]
#[serde(untagged)]
pub enum IdentifyError {
    #[error(transparent)]
    Unsupported(#[from] Unsupported),
    #[error(transparent)]
    Service(#[from] ImageServiceError),
}

const X64: u32 = 9;
const ARM64: u32 = 12;
const WINDOWS_10_22H2: u32 = 19045;
const WINDOWS_11_22H2: u32 = 22621;
const BUILDS_SHARING_WINDOWS_10_METADATA: RangeInclusive<u32> = 19041..=WINDOWS_10_22H2;

pub fn identify(service: &impl ImageService, source: &Path) -> Result<SourceImage, IdentifyError> {
    let editions = service.read_editions(source)?;
    let first = editions
        .first()
        .ok_or(ImageServiceError::NotInstallationMedia)?;
    if editions
        .iter()
        .any(|edition| edition.installation_type != "Client")
    {
        return Err(Unsupported::NotClient.into());
    }
    if editions
        .iter()
        .any(|edition| (edition.architecture, edition.build) != (first.architecture, first.build))
    {
        return Err(Unsupported::MixedEditions.into());
    }
    let preselected = editions
        .iter()
        .find(|edition| edition.edition_id == "Professional")
        .unwrap_or(first);

    let needs_installed_build =
        first.architecture == X64 && BUILDS_SHARING_WINDOWS_10_METADATA.contains(&first.build);
    let build = if needs_installed_build {
        service.read_installed_build(source, preselected.index)?
    } else {
        first.build
    };
    let (windows, architecture) = supported_version(build, first.architecture)?;

    Ok(SourceImage {
        windows,
        architecture,
        build,
        revision: first.revision,
        preselected_edition: preselected.index,
        notices: notices(windows, architecture),
        editions: editions
            .iter()
            .map(|edition| Edition {
                index: edition.index,
                name: edition.name.clone(),
                language: edition.language.clone(),
            })
            .collect(),
    })
}

fn supported_version(
    build: u32,
    architecture: u32,
) -> Result<(WindowsVersion, Architecture), Unsupported> {
    match (architecture, build) {
        (X64, WINDOWS_10_22H2) => Ok((WindowsVersion::Windows10, Architecture::X64)),
        (X64, WINDOWS_11_22H2..) => Ok((WindowsVersion::Windows11, Architecture::X64)),
        (ARM64, WINDOWS_11_22H2..) => Ok((WindowsVersion::Windows11, Architecture::Arm64)),
        (X64, _) => Err(Unsupported::TooOld { build }),
        (ARM64, 22000..) => Err(Unsupported::TooOld { build }),
        _ => Err(Unsupported::Architecture),
    }
}

fn notices(windows: WindowsVersion, architecture: Architecture) -> Vec<Notice> {
    let mut notices = Vec::new();
    if windows == WindowsVersion::Windows10 {
        notices.push(Notice::Windows10SupportEnded);
    }
    if architecture == Architecture::Arm64 {
        notices.push(Notice::Arm64Untested);
    }
    notices
}
