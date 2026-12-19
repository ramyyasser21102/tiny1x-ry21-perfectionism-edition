use std::{
    ffi::{OsStr, OsString, c_void},
    io,
    os::windows::ffi::OsStrExt,
    path::Path,
    ptr::null,
};

use crate::source_image::ImageServiceError;

const CANCELLED_BY_USER: i32 = 1223;
const SHOW_NORMAL: i32 = 1;
const LARGEST_SHELL_ERROR: usize = 32;

#[link(name = "shell32")]
unsafe extern "system" {
    fn ShellExecuteW(
        window: *const c_void,
        verb: *const u16,
        file: *const u16,
        arguments: *const u16,
        folder: *const u16,
        show: i32,
    ) -> usize;
    fn IsUserAnAdmin() -> i32;
}

pub fn restart_as_administrator(executable: &Path, source: &Path) -> Result<(), ImageServiceError> {
    let verb = null_terminated(OsStr::new("runas"));
    let file = null_terminated(executable.as_os_str());
    let arguments = null_terminated(&quoted_argument(source));
    let result = unsafe {
        ShellExecuteW(
            null(),
            verb.as_ptr(),
            file.as_ptr(),
            arguments.as_ptr(),
            null(),
            SHOW_NORMAL,
        )
    };
    if result > LARGEST_SHELL_ERROR {
        Ok(())
    } else {
        Err(launch_problem(&io::Error::last_os_error()))
    }
}

pub fn is_administrator() -> bool {
    unsafe { IsUserAnAdmin() != 0 }
}

pub fn quoted_argument(argument: &Path) -> OsString {
    let text = argument.as_os_str();
    let trailing_backslashes = text
        .encode_wide()
        .collect::<Vec<_>>()
        .iter()
        .rev()
        .take_while(|unit| **unit == u16::from(b'\\'))
        .count();
    let mut quoted = OsString::from("\"");
    quoted.push(text);
    quoted.push("\\".repeat(trailing_backslashes));
    quoted.push("\"");
    quoted
}

pub fn launch_problem(error: &io::Error) -> ImageServiceError {
    if error.raw_os_error() == Some(CANCELLED_BY_USER) {
        return ImageServiceError::AdministratorRefused;
    }
    ImageServiceError::Failed {
        message: error.to_string(),
    }
}

fn null_terminated(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}
