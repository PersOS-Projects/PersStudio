use std::{ffi::OsStr, io, path::Path};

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
    #[cfg(not(windows))]
    let executable = std::env::current_exe()?;
    #[cfg(windows)]
    let executable = {
        // ConPTY starts a console executable while the editor stays a GUI executable.
        let worker = output.join("console-worker.exe");
        std::fs::write(
            &worker,
            include_bytes!(concat!(env!("OUT_DIR"), "/console-worker.exe")),
        )?;
        worker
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
