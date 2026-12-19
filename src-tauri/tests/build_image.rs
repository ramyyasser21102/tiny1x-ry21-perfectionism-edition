use std::{
    cell::RefCell,
    fs,
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

use serde_json::json;
use tiny1x::{
    build_image::{
        BuildFacts, BuildRequest, BuildService, BuildStep, FinishedIso, StepStatus, ToolFacts,
        build_image,
    },
    source_image::{EditionFacts, ImageService, ImageServiceError},
};

const X64: u32 = 9;
const ARM64: u32 = 12;
const GIB: u64 = 1 << 30;
const CHECKSUM: &str = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";

struct FakeService {
    facts: BuildFacts,
    architecture: u32,
    failing: Option<&'static str>,
    operations: RefCell<Vec<String>>,
}

impl FakeService {
    fn new() -> Self {
        Self {
            facts: BuildFacts {
                started_at: "2026-12-19 21-44-19".into(),
                free_bytes: 100 * GIB,
                media_bytes: GIB,
                installation_image_bytes: 6 * GIB,
                is_solid: false,
                tools: vec![
                    tool("oscdimg", [2, 56, 0, 1010], "CN=Microsoft Corporation"),
                    tool("DISM", [10, 0, 26100, 1], "CN=Microsoft Windows"),
                ],
            },
            architecture: X64,
            failing: None,
            operations: RefCell::default(),
        }
    }

    fn record(&self, name: &str, details: String) -> Result<(), ImageServiceError> {
        self.operations
            .borrow_mut()
            .push(format!("{name} {details}").trim().into());
        if self.failing == Some(name) {
            return Err(ImageServiceError::Failed {
                message: format!("{name} broke"),
            });
        }
        Ok(())
    }
}

fn tool(name: &str, version: [u32; 4], common_name: &str) -> ToolFacts {
    ToolFacts {
        name: name.into(),
        path: Some(format!(r"C:\tools\{name}.exe").into()),
        version,
        signature: "Valid".into(),
        signer: format!("{common_name}, O=Microsoft Corporation, L=Redmond, S=Washington, C=US"),
    }
}

impl ImageService for FakeService {
    fn read_editions(&self, _source: &Path) -> Result<Vec<EditionFacts>, ImageServiceError> {
        let edition = |index, name: &str, edition_id: &str| EditionFacts {
            index,
            name: name.into(),
            edition_id: edition_id.into(),
            installation_type: "Client".into(),
            architecture: self.architecture,
            build: 26200,
            revision: 6584,
            language: "en-US".into(),
        };
        Ok(vec![
            edition(1, "Windows 11 Home", "Core"),
            edition(6, "Windows 11 Pro", "Professional"),
        ])
    }

    fn read_installed_build(&self, _source: &Path, _index: u32) -> Result<u32, ImageServiceError> {
        unreachable!("Windows 11 metadata already tells the build")
    }
}

impl BuildService for FakeService {
    fn read_build_facts(
        &self,
        _source: &Path,
        _output_folder: &Path,
    ) -> Result<BuildFacts, ImageServiceError> {
        Ok(self.facts.clone())
    }

    fn copy_media(
        &self,
        _source: &Path,
        media: &Path,
        _logs: &Path,
    ) -> Result<(), ImageServiceError> {
        fs::create_dir(media).unwrap();
        fs::write(media.join("setup.exe"), "setup").unwrap();
        self.record("copy", String::new())
    }

    fn export_edition(
        &self,
        _source: &Path,
        edition: u32,
        _media: &Path,
        _logs: &Path,
    ) -> Result<(), ImageServiceError> {
        self.record("export", edition.to_string())
    }

    fn create_iso(
        &self,
        tool: &Path,
        _media: &Path,
        iso: &Path,
        has_bios_boot: bool,
        _logs: &Path,
    ) -> Result<(), ImageServiceError> {
        fs::write(iso, "iso").unwrap();
        self.record("iso", format!("{} bios={has_bios_boot}", tool.display()))
    }

    fn finish_iso(&self, iso: &Path, output: &Path) -> Result<FinishedIso, ImageServiceError> {
        self.record("finish", String::new())?;
        fs::rename(iso, output).unwrap();
        Ok(FinishedIso {
            sha256: CHECKSUM.into(),
            bytes: 3,
        })
    }
}

fn empty_folder(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if folder.exists() {
        fs::remove_dir_all(&folder).unwrap();
    }
    fs::create_dir(&folder).unwrap();
    folder
}

fn request(folder: &Path) -> BuildRequest {
    let source = folder.join("windows.iso");
    fs::write(&source, "source").unwrap();
    BuildRequest {
        source,
        edition: 1,
        output: folder.join("built.iso"),
    }
}

fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

const RECORDS: &str = "built 2026-12-19 21-44-19";

#[test]
fn a_build_runs_every_step_and_leaves_an_iso_and_a_report() {
    let folder = empty_folder("successful");
    let service = FakeService::new();
    let mut progress = Vec::new();

    let report = build_image(&service, &request(&folder), |step, status| {
        progress.push((step, status));
    })
    .unwrap();

    assert_eq!(
        *service.operations.borrow(),
        [
            "copy",
            "export 1",
            r"iso C:\tools\oscdimg.exe bios=true",
            "finish"
        ]
    );
    assert_eq!(
        progress,
        [
            (BuildStep::CopyMedia, StepStatus::Pending),
            (BuildStep::ExportEdition, StepStatus::Pending),
            (BuildStep::CreateIso, StepStatus::Pending),
            (BuildStep::FinishIso, StepStatus::Pending),
            (BuildStep::CopyMedia, StepStatus::Running),
            (BuildStep::CopyMedia, StepStatus::Completed),
            (BuildStep::ExportEdition, StepStatus::Running),
            (BuildStep::ExportEdition, StepStatus::Completed),
            (BuildStep::CreateIso, StepStatus::Running),
            (BuildStep::CreateIso, StepStatus::Completed),
            (BuildStep::FinishIso, StepStatus::Running),
            (BuildStep::FinishIso, StepStatus::Completed),
        ]
    );
    assert_eq!(names_in(&folder), [RECORDS, "built.iso", "windows.iso"]);
    assert_eq!(names_in(&folder.join(RECORDS)), ["report.json"]);
    let saved: serde_json::Value =
        serde_json::from_slice(&fs::read(folder.join(RECORDS).join("report.json")).unwrap())
            .unwrap();
    assert_eq!(saved, serde_json::to_value(&report).unwrap());
    assert_eq!(saved["iso"], json!({ "sha256": CHECKSUM, "bytes": 3 }));
    assert_eq!(saved["edition"]["name"], "Windows 11 Home");
    assert_eq!(saved["startedAt"], "2026-12-19 21-44-19");
    assert_eq!(saved["tools"][0]["version"], json!([2, 56, 0, 1010]));
    assert_eq!(saved["failure"], json!(null));
    assert_eq!(
        saved["records"],
        folder.join(RECORDS).to_str().unwrap().to_owned()
    );
}

#[test]
fn an_arm64_image_gets_no_bios_boot() {
    let folder = empty_folder("arm64");
    let service = FakeService {
        architecture: ARM64,
        ..FakeService::new()
    };

    build_image(&service, &request(&folder), |_, _| {}).unwrap();

    assert!(service.operations.borrow()[2].ends_with("bios=false"));
}

#[test]
fn a_failed_step_stops_the_build_is_named_and_leaves_no_iso_or_working_files() {
    let folder = empty_folder("failed");
    let service = FakeService {
        failing: Some("iso"),
        ..FakeService::new()
    };
    let mut last = Vec::new();

    let report = build_image(&service, &request(&folder), |step, status| {
        last.retain(|(seen, _)| *seen != step);
        last.push((step, status));
    })
    .unwrap();

    assert_eq!(
        last,
        [
            (BuildStep::CopyMedia, StepStatus::Completed),
            (BuildStep::ExportEdition, StepStatus::Completed),
            (BuildStep::CreateIso, StepStatus::Failed),
            (BuildStep::FinishIso, StepStatus::Skipped),
        ]
    );
    assert_eq!(service.operations.borrow().len(), 3);
    assert_eq!(names_in(&folder), [RECORDS, "windows.iso"]);
    assert_eq!(names_in(&folder.join(RECORDS)), ["report.json"]);
    let saved = serde_json::to_value(&report).unwrap();
    assert_eq!(
        saved["failure"],
        json!({ "step": "createIso", "message": "iso broke" })
    );
    assert_eq!(saved["iso"], json!(null));
    assert_eq!(saved["steps"][3]["status"], "skipped");
}

#[test]
fn working_files_that_cannot_be_removed_are_reported_without_losing_the_result() {
    let folder = empty_folder("locked");
    let mut lock = None;

    let report = build_image(&FakeService::new(), &request(&folder), |step, status| {
        if (step, status) == (BuildStep::FinishIso, StepStatus::Running) {
            let file = folder.join(RECORDS).join(r"workspace\media\setup.exe");
            lock = Some(
                fs::OpenOptions::new()
                    .read(true)
                    .share_mode(0)
                    .open(file)
                    .unwrap(),
            );
        }
    })
    .unwrap();

    assert!(report.iso.is_some());
    assert_eq!(report.failure, None);
    assert!(report.warnings[0].contains("os error"));
    assert!(folder.join(RECORDS).join("report.json").exists());
}

#[test]
fn a_report_that_cannot_be_saved_is_mentioned_without_losing_the_result() {
    let folder = empty_folder("unsaved-report");

    let report = build_image(&FakeService::new(), &request(&folder), |step, status| {
        if (step, status) == (BuildStep::FinishIso, StepStatus::Running) {
            fs::create_dir(folder.join(RECORDS).join("report.json")).unwrap();
        }
    })
    .unwrap();

    assert!(report.iso.is_some());
    assert!(report.warnings[0].contains("report could not be saved"));
}

fn refusal(service: &FakeService, request: &BuildRequest) -> serde_json::Value {
    let mut progress = 0;
    let error = build_image(service, request, |_, _| progress += 1).unwrap_err();
    assert_eq!(progress, 0, "no step may start");
    assert!(service.operations.borrow().is_empty());
    serde_json::to_value(error).unwrap()
}

#[test]
fn an_existing_iso_is_never_overwritten() {
    let folder = empty_folder("existing");
    let request = request(&folder);
    fs::write(&request.output, "a good build").unwrap();

    assert_eq!(
        refusal(&FakeService::new(), &request),
        json!({ "kind": "outputExists" })
    );
    assert_eq!(fs::read(&request.output).unwrap(), b"a good build");
    assert_eq!(names_in(&folder), ["built.iso", "windows.iso"]);
}

#[test]
fn a_built_image_without_a_full_iso_path_is_refused() {
    let folder = empty_folder("invalid-output");
    for output in [PathBuf::from("built.iso"), folder.join("built.txt")] {
        let request = BuildRequest {
            output,
            ..request(&folder)
        };
        assert_eq!(
            refusal(&FakeService::new(), &request),
            json!({ "kind": "outputInvalid" })
        );
    }
}

#[test]
fn a_built_image_inside_the_source_folder_is_refused() {
    let folder = empty_folder("inside-source");
    fs::create_dir(folder.join("sources")).unwrap();
    let request = BuildRequest {
        source: folder.clone(),
        edition: 1,
        output: folder.join(r"sources\built.iso"),
    };

    assert_eq!(
        refusal(&FakeService::new(), &request),
        json!({ "kind": "outputInsideSource" })
    );
}

#[test]
fn an_edition_the_source_does_not_have_is_refused() {
    let folder = empty_folder("missing-edition");
    let request = BuildRequest {
        edition: 9,
        ..request(&folder)
    };

    assert_eq!(
        refusal(&FakeService::new(), &request),
        json!({ "kind": "editionMissing" })
    );
}

#[test]
fn too_little_disk_space_is_reported_before_the_build_starts() {
    let folder = empty_folder("full-disk");
    let mut service = FakeService::new();
    service.facts.free_bytes = 15 * GIB - 1;

    assert_eq!(
        refusal(&service, &request(&folder)),
        json!({ "kind": "notEnoughSpace", "needed": 15 * GIB, "free": 15 * GIB - 1 })
    );
    assert_eq!(names_in(&folder), ["windows.iso"]);

    service.facts.is_solid = true;
    assert_eq!(refusal(&service, &request(&folder))["needed"], 27 * GIB);

    service.facts.is_solid = false;
    service.facts.free_bytes = 15 * GIB;
    assert!(build_image(&service, &request(&folder), |_, _| {}).is_ok());
}

#[test]
fn unsuitable_image_tools_are_refused_by_name() {
    let folder = empty_folder("tools");
    let good = FakeService::new().facts.tools;
    let missing = ToolFacts {
        path: None,
        ..good[0].clone()
    };
    let tampered = ToolFacts {
        signature: "HashMismatch".into(),
        ..good[0].clone()
    };
    let foreign = ToolFacts {
        signer: "CN=Someone, O=Someone Else, C=US".into(),
        ..good[0].clone()
    };
    let old_oscdimg = ToolFacts {
        version: [2, 55, 9, 9],
        ..good[0].clone()
    };
    let old_dism = ToolFacts {
        version: [6, 3, 9600, 1],
        ..good[1].clone()
    };
    let cases = [
        (
            vec![missing, good[1].clone()],
            json!({ "kind": "toolMissing", "tool": "oscdimg" }),
        ),
        (
            vec![good[1].clone()],
            json!({ "kind": "toolMissing", "tool": "oscdimg" }),
        ),
        (
            vec![tampered, good[1].clone()],
            json!({ "kind": "toolUntrusted", "tool": "oscdimg" }),
        ),
        (
            vec![foreign, good[1].clone()],
            json!({ "kind": "toolUntrusted", "tool": "oscdimg" }),
        ),
        (
            vec![old_oscdimg, good[1].clone()],
            json!({ "kind": "toolOutdated", "tool": "oscdimg", "version": "2.55.9.9", "needed": "2.56.0.0" }),
        ),
        (
            vec![good[0].clone(), old_dism],
            json!({ "kind": "toolOutdated", "tool": "DISM", "version": "6.3.9600.1", "needed": "10.0.19041.0" }),
        ),
    ];

    for (tools, problem) in cases {
        let mut service = FakeService::new();
        service.facts.tools = tools;
        assert_eq!(refusal(&service, &request(&folder)), problem);
    }
}
