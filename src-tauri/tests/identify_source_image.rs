use std::path::Path;

use tiny1x::source_image::{
    Architecture, EditionFacts, IdentifyError, ImageService, ImageServiceError, Notice,
    Unsupported, WindowsVersion, identify,
};

const X86: u32 = 0;
const X64: u32 = 9;
const ARM64: u32 = 12;

struct FakeImageService {
    editions: Result<Vec<EditionFacts>, ImageServiceError>,
    installed_build: Result<u32, ImageServiceError>,
}

const PRO_INDEX: u32 = 6;

impl ImageService for FakeImageService {
    fn read_editions(&self, _source: &Path) -> Result<Vec<EditionFacts>, ImageServiceError> {
        self.editions.clone()
    }

    fn read_installed_build(&self, _source: &Path, index: u32) -> Result<u32, ImageServiceError> {
        assert_eq!(
            index, PRO_INDEX,
            "the build must come from the preselected edition"
        );
        self.installed_build.clone()
    }
}

fn edition(
    index: u32,
    name: &str,
    edition_id: &str,
    architecture: u32,
    build: u32,
) -> EditionFacts {
    EditionFacts {
        index,
        name: name.into(),
        edition_id: edition_id.into(),
        installation_type: "Client".into(),
        architecture,
        build,
        revision: 6584,
        language: "en-US".into(),
    }
}

fn service_with(editions: Vec<EditionFacts>) -> FakeImageService {
    FakeImageService {
        editions: Ok(editions),
        installed_build: Err(ImageServiceError::NeedsAdministrator),
    }
}

fn source() -> &'static Path {
    Path::new(r"C:\isos\misleading-windows-7-name.iso")
}

#[test]
fn windows_11_is_accepted_without_administrator_rights_and_pro_is_preselected() {
    let service = service_with(vec![
        edition(1, "Windows 11 Home", "Core", X64, 26200),
        edition(6, "Windows 11 Pro", "Professional", X64, 26200),
        edition(7, "Windows 11 Pro N", "ProfessionalN", X64, 26200),
    ]);

    let image = identify(&service, source()).unwrap();

    assert_eq!(image.windows, WindowsVersion::Windows11);
    assert_eq!(image.architecture, Architecture::X64);
    assert_eq!((image.build, image.revision), (26200, 6584));
    assert_eq!(image.editions.len(), 3);
    assert_eq!(image.preselected_edition, 6);
    assert!(image.notices.is_empty());
}

#[test]
fn windows_10_22h2_is_accepted_although_its_metadata_says_19041() {
    let service = FakeImageService {
        installed_build: Ok(19045),
        ..service_with(vec![
            edition(1, "Windows 10 Home", "Core", X64, 19041),
            edition(6, "Windows 10 Pro", "Professional", X64, 19041),
        ])
    };

    let image = identify(&service, source()).unwrap();

    assert_eq!(image.windows, WindowsVersion::Windows10);
    assert_eq!(image.build, 19045);
    assert_eq!(image.preselected_edition, 6);
    assert_eq!(image.notices, [Notice::Windows10SupportEnded]);
}

#[test]
fn an_older_windows_10_with_the_same_metadata_is_refused() {
    let service = FakeImageService {
        installed_build: Ok(19044),
        ..service_with(vec![edition(
            PRO_INDEX,
            "Windows 10 Pro",
            "Professional",
            X64,
            19041,
        )])
    };

    assert_eq!(
        identify(&service, source()),
        Err(Unsupported::TooOld { build: 19044 }.into())
    );
}

#[test]
fn the_first_edition_is_preselected_when_there_is_no_pro() {
    let service = service_with(vec![
        edition(4, "Windows 11 Education", "Education", X64, 22621),
        edition(5, "Windows 11 Education N", "EducationN", X64, 22621),
    ]);

    assert_eq!(identify(&service, source()).unwrap().preselected_edition, 4);
}

#[test]
fn windows_11_on_arm64_is_accepted_and_marked_untested() {
    let service = service_with(vec![edition(
        3,
        "Windows 11 Pro",
        "Professional",
        ARM64,
        26300,
    )]);

    let image = identify(&service, source()).unwrap();

    assert_eq!(image.architecture, Architecture::Arm64);
    assert_eq!(image.notices, [Notice::Arm64Untested]);
}

#[test]
fn unsupported_images_are_refused_with_the_reason() {
    let server = EditionFacts {
        installation_type: "Server".into(),
        ..edition(1, "Windows Server 2025", "ServerStandard", X64, 26100)
    };
    let cases = [
        (vec![server], Unsupported::NotClient),
        (
            vec![edition(1, "Windows 11 Pro", "Professional", X64, 22000)],
            Unsupported::TooOld { build: 22000 },
        ),
        (
            vec![edition(1, "Windows 10 Pro", "Professional", X64, 18363)],
            Unsupported::TooOld { build: 18363 },
        ),
        (
            vec![edition(
                1,
                "Windows 7 Professional",
                "Professional",
                X64,
                7601,
            )],
            Unsupported::TooOld { build: 7601 },
        ),
        (
            vec![edition(1, "Windows 10 Pro", "Professional", X86, 19041)],
            Unsupported::Architecture,
        ),
        (
            vec![edition(1, "Windows 10 Pro", "Professional", ARM64, 19041)],
            Unsupported::Architecture,
        ),
        (
            vec![
                edition(1, "Windows 11 Pro", "Professional", X64, 26200),
                edition(2, "Windows 11 Pro", "Professional", X64, 22000),
            ],
            Unsupported::MixedEditions,
        ),
    ];

    for (editions, reason) in cases {
        let service = service_with(editions.clone());
        assert_eq!(
            identify(&service, source()),
            Err(reason.into()),
            "{editions:?}"
        );
    }
}

#[test]
fn windows_10_without_administrator_rights_says_they_are_needed() {
    let service = service_with(vec![edition(
        6,
        "Windows 10 Pro",
        "Professional",
        X64,
        19041,
    )]);

    assert_eq!(
        identify(&service, source()),
        Err(ImageServiceError::NeedsAdministrator.into())
    );
}

#[test]
fn a_source_without_editions_is_not_installation_media() {
    assert_eq!(
        identify(&service_with(Vec::new()), source()),
        Err(ImageServiceError::NotInstallationMedia.into())
    );
}

#[test]
fn answers_have_the_shape_the_interface_reads() {
    let image = identify(
        &service_with(vec![edition(
            6,
            "Windows 11 Pro",
            "Professional",
            ARM64,
            26200,
        )]),
        source(),
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(image).unwrap(),
        serde_json::json!({
            "windows": "11",
            "architecture": "arm64",
            "build": 26200,
            "revision": 6584,
            "editions": [{ "index": 6, "name": "Windows 11 Pro", "language": "en-US" }],
            "preselectedEdition": 6,
            "notices": ["arm64Untested"],
        })
    );

    let problem = |error: IdentifyError| serde_json::to_value(error).unwrap();
    assert_eq!(
        problem(Unsupported::TooOld { build: 22000 }.into()),
        serde_json::json!({ "kind": "tooOld", "build": 22000 })
    );
    assert_eq!(
        problem(ImageServiceError::NeedsAdministrator.into()),
        serde_json::json!({ "kind": "needsAdministrator" })
    );
}
