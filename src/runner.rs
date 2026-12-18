use std::{env, ffi::OsStr, io, path::Path};

use portable_pty::CommandBuilder;

use crate::language::Language;

#[cfg(not(windows))]
pub const RUN_FLAG: &str = "--run-file-in-terminal";

pub fn invocation(
    file: &Path,
    language: Language,
    workspace: Option<&Path>,
    output: &Path,
) -> io::Result<CommandBuilder> {
    let folder = file
        .parent()
        .ok_or_else(|| io::Error::other("The file has no parent folder."))?;
    let executable = env::current_exe()?;
    #[cfg(windows)]
    let executable = {
        let installed = executable
            .with_file_name("libexec")
            .join("persstudio-runner.exe");
        let developer = executable.with_file_name("persstudio-runner.exe");
        if installed.is_file() {
            installed
        } else if developer.is_file() {
            developer
        } else {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "The PersStudio run helper is missing. Extract the entire ZIP or build both binaries from source.",
            ));
        }
    };
    let mut command = CommandBuilder::new(executable);
    #[cfg(not(windows))]
    command.arg(RUN_FLAG);
    command.cwd(folder);
    command.args([
        file.as_os_str(),
        OsStr::new(language.extension()),
        output.as_os_str(),
    ]);
    if let Some(workspace) = workspace {
        command.arg(workspace);
    }
    Ok(command)
}
