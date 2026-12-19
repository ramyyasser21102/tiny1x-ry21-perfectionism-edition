use std::{io, path::Path};

use tiny1x::{
    restart::{launch_problem, quoted_argument, restart_as_administrator},
    source_image::ImageServiceError,
};

#[test]
fn a_path_survives_as_one_argument() {
    let cases = [
        (
            r"C:\my isos\windows 10.iso",
            r#""C:\my isos\windows 10.iso""#,
        ),
        (r"D:\", r#""D:\\""#),
    ];

    for (path, argument) in cases {
        assert_eq!(quoted_argument(Path::new(path)), argument);
    }
}

#[test]
fn a_refused_prompt_is_told_apart_from_other_failures() {
    assert_eq!(
        launch_problem(&io::Error::from_raw_os_error(1223)),
        ImageServiceError::AdministratorRefused
    );
    assert!(matches!(
        launch_problem(&io::Error::from_raw_os_error(5)),
        ImageServiceError::Failed { .. }
    ));
}

#[test]
fn a_missing_program_is_reported_with_its_cause() {
    let result = restart_as_administrator(
        Path::new(r"C:\no such folder\missing.exe"),
        Path::new(r"C:\windows.iso"),
    );

    let Err(ImageServiceError::Failed { message }) = result else {
        panic!("expected a failure, got {result:?}");
    };
    assert!(message.contains("os error"), "{message}");
}
