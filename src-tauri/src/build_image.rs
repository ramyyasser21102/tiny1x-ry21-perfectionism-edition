use std::{
    fs, io,
    path::{Path, PathBuf},
    time::Instant,
};

use serde::{Deserialize, Serialize};

use crate::source_image::{
    Architecture, Edition, IdentifyError, ImageService, ImageServiceError, SourceImage, identify,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolFacts {
    pub name: String,
    pub path: Option<PathBuf>,
    pub version: [u32; 4],
    pub signature: String,
    pub signer: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildFacts {
    pub started_at: String,
    pub free_bytes: u64,
    pub media_bytes: u64,
    pub installation_image_bytes: u64,
    pub is_solid: bool,
    pub tools: Vec<ToolFacts>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinishedIso {
    pub sha256: String,
    pub bytes: u64,
}

pub trait BuildService {
    fn read_build_facts(
        &self,
        source: &Path,
        output_folder: &Path,
    ) -> Result<BuildFacts, ImageServiceError>;
    fn copy_media(&self, source: &Path, media: &Path, logs: &Path)
    -> Result<(), ImageServiceError>;
    fn export_edition(
        &self,
        source: &Path,
        edition: u32,
        media: &Path,
        logs: &Path,
    ) -> Result<(), ImageServiceError>;
    fn create_iso(
        &self,
        tool: &Path,
        media: &Path,
        iso: &Path,
        has_bios_boot: bool,
        logs: &Path,
    ) -> Result<(), ImageServiceError>;
    fn finish_iso(&self, iso: &Path, output: &Path) -> Result<FinishedIso, ImageServiceError>;
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct BuildRequest {
    pub source: PathBuf,
    pub edition: u32,
    pub output: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum BuildStep {
    CopyMedia,
    ExportEdition,
    CreateIso,
    FinishIso,
}

const STEPS: [BuildStep; 4] = [
    BuildStep::CopyMedia,
    BuildStep::ExportEdition,
    BuildStep::CreateIso,
    BuildStep::FinishIso,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum StepStatus {
    Pending,
    Running,
    Completed,
    Skipped,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StepReport {
    pub step: BuildStep,
    pub status: StepStatus,
    pub seconds: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BuildFailure {
    pub step: BuildStep,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildReport {
    pub builder_version: &'static str,
    pub started_at: String,
    pub source: PathBuf,
    pub source_image: SourceImage,
    pub edition: Edition,
    pub output: PathBuf,
    pub records: PathBuf,
    pub tools: Vec<ToolFacts>,
    pub steps: Vec<StepReport>,
    pub iso: Option<FinishedIso>,
    pub failure: Option<BuildFailure>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum BuildRefusal {
    #[error("the Built Image must be the full path of a new .iso file")]
    OutputInvalid,
    #[error("the Built Image already exists")]
    OutputExists,
    #[error("the Built Image is inside the source folder")]
    OutputInsideSource,
    #[error("the source does not contain the chosen edition")]
    EditionMissing,
    #[error("the build needs {needed} bytes but {free} are free")]
    NotEnoughSpace { needed: u64, free: u64 },
    #[error("{tool} was not found")]
    ToolMissing { tool: &'static str },
    #[error("{tool} has no valid Microsoft signature")]
    ToolUntrusted { tool: &'static str },
    #[error("{tool} {version} is older than {needed}")]
    ToolOutdated {
        tool: &'static str,
        version: String,
        needed: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize)]
#[serde(untagged)]
pub enum BuildError {
    #[error(transparent)]
    Refused(#[from] BuildRefusal),
    #[error(transparent)]
    Source(#[from] IdentifyError),
}

impl From<ImageServiceError> for BuildError {
    fn from(error: ImageServiceError) -> Self {
        IdentifyError::from(error).into()
    }
}

impl From<io::Error> for BuildError {
    fn from(error: io::Error) -> Self {
        ImageServiceError::Failed {
            message: error.to_string(),
        }
        .into()
    }
}

const ISO_TOOL: &str = "oscdimg";
const OLDEST_ISO_TOOL: [u32; 4] = [2, 56, 0, 0];
const EXPORT_TOOL: &str = "DISM";
const OLDEST_EXPORT_TOOL: [u32; 4] = [10, 0, 19041, 0];
const MICROSOFT: &str = ", O=Microsoft Corporation, ";
const SPARE_BYTES: u64 = 1 << 30;
const COPIES_ON_DISK: u64 = 2;
const SOLID_GROWTH: u64 = 2;

struct Preparation {
    facts: BuildFacts,
    image: SourceImage,
    edition: Edition,
    iso_tool: PathBuf,
    records: PathBuf,
}

pub fn build_image(
    service: &(impl ImageService + BuildService),
    request: &BuildRequest,
    mut on_progress: impl FnMut(BuildStep, StepStatus),
) -> Result<BuildReport, BuildError> {
    let Preparation {
        facts,
        image,
        edition,
        iso_tool,
        records,
    } = prepare(service, request)?;
    let workspace = records.join("workspace");
    fs::create_dir(&records)?;
    fs::create_dir(&workspace)?;

    let media = workspace.join("media");
    let unfinished_iso = workspace.join("image.iso");
    let has_bios_boot = image.architecture == Architecture::X64;
    let mut iso = None;
    let mut failure = None;
    let mut steps = Vec::new();
    for step in STEPS {
        on_progress(step, StepStatus::Pending);
    }
    for step in STEPS {
        let started = Instant::now();
        let status = if failure.is_some() {
            StepStatus::Skipped
        } else {
            on_progress(step, StepStatus::Running);
            let result = match step {
                BuildStep::CopyMedia => service.copy_media(&request.source, &media, &records),
                BuildStep::ExportEdition => {
                    service.export_edition(&request.source, edition.index, &media, &records)
                }
                BuildStep::CreateIso => {
                    service.create_iso(&iso_tool, &media, &unfinished_iso, has_bios_boot, &records)
                }
                BuildStep::FinishIso => service
                    .finish_iso(&unfinished_iso, &request.output)
                    .map(|finished| iso = Some(finished)),
            };
            match result {
                Ok(()) => StepStatus::Completed,
                Err(error) => {
                    failure = Some(BuildFailure {
                        step,
                        message: error.to_string(),
                    });
                    StepStatus::Failed
                }
            }
        };
        on_progress(step, status);
        steps.push(StepReport {
            step,
            status,
            seconds: started.elapsed().as_secs(),
        });
    }

    let mut report = BuildReport {
        builder_version: env!("CARGO_PKG_VERSION"),
        started_at: facts.started_at,
        source: request.source.clone(),
        source_image: image,
        edition,
        output: request.output.clone(),
        records,
        tools: facts.tools,
        steps,
        iso,
        failure,
        warnings: Vec::new(),
    };
    if let Err(error) = fs::remove_dir_all(&workspace) {
        report.warnings.push(format!(
            "The working files in {} could not be removed: {error}",
            workspace.display()
        ));
    }
    if let Err(error) = save(&report) {
        report
            .warnings
            .push(format!("The report could not be saved: {error}"));
    }
    Ok(report)
}

fn save(report: &BuildReport) -> io::Result<()> {
    fs::write(
        report.records.join("report.json"),
        serde_json::to_vec_pretty(report)?,
    )
}

fn prepare(
    service: &(impl ImageService + BuildService),
    request: &BuildRequest,
) -> Result<Preparation, BuildError> {
    let (Some(folder), Some(name)) = (request.output.parent(), request.output.file_stem()) else {
        return Err(BuildRefusal::OutputInvalid.into());
    };
    let is_iso = request
        .output
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("iso"));
    if !request.output.is_absolute() || !is_iso {
        return Err(BuildRefusal::OutputInvalid.into());
    }
    if request.output.try_exists()? {
        return Err(BuildRefusal::OutputExists.into());
    }
    if fs::canonicalize(folder)?.starts_with(fs::canonicalize(&request.source)?) {
        return Err(BuildRefusal::OutputInsideSource.into());
    }
    let facts = service.read_build_facts(&request.source, folder)?;
    let image = identify(service, &request.source)?;
    let edition = image
        .editions
        .iter()
        .find(|edition| edition.index == request.edition)
        .cloned()
        .ok_or(BuildRefusal::EditionMissing)?;
    let iso_tool = suitable_tool(&facts.tools, ISO_TOOL, OLDEST_ISO_TOOL)?;
    suitable_tool(&facts.tools, EXPORT_TOOL, OLDEST_EXPORT_TOOL)?;
    let needed = space_needed(&facts);
    if facts.free_bytes < needed {
        return Err(BuildRefusal::NotEnoughSpace {
            needed,
            free: facts.free_bytes,
        }
        .into());
    }
    let mut records_name = name.to_owned();
    records_name.push(format!(" {}", facts.started_at));
    Ok(Preparation {
        records: folder.join(records_name),
        facts,
        image,
        edition,
        iso_tool,
    })
}

fn suitable_tool(
    tools: &[ToolFacts],
    name: &'static str,
    oldest: [u32; 4],
) -> Result<PathBuf, BuildRefusal> {
    let missing = BuildRefusal::ToolMissing { tool: name };
    let Some(tool) = tools.iter().find(|tool| tool.name == name) else {
        return Err(missing);
    };
    let path = tool.path.clone().ok_or(missing)?;
    if tool.signature != "Valid" || !tool.signer.contains(MICROSOFT) {
        return Err(BuildRefusal::ToolUntrusted { tool: name });
    }
    if tool.version < oldest {
        return Err(BuildRefusal::ToolOutdated {
            tool: name,
            version: tool.version.map(|part| part.to_string()).join("."),
            needed: oldest.map(|part| part.to_string()).join("."),
        });
    }
    Ok(path)
}

fn space_needed(facts: &BuildFacts) -> u64 {
    let growth = if facts.is_solid { SOLID_GROWTH } else { 1 };
    let media = facts.media_bytes + facts.installation_image_bytes * growth;
    COPIES_ON_DISK * media + SPARE_BYTES
}
