use std::{
    env,
    ffi::{OsStr, OsString},
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, ExitStatus, Stdio},
};

use portable_pty::CommandBuilder;

use crate::language::Language;

const RUN_FLAG: &str = "--run-file-in-terminal";

pub fn invocation(
    file: &Path,
    language: Language,
    workspace: Option<&Path>,
    output: &Path,
) -> io::Result<CommandBuilder> {
    let folder = file
        .parent()
        .ok_or_else(|| io::Error::other("The file has no parent folder."))?;
    let mut command = CommandBuilder::new(env::current_exe()?);
    command.cwd(folder);
    command.args([
        OsStr::new(RUN_FLAG),
        file.as_os_str(),
        OsStr::new(language.extension()),
        output.as_os_str(),
    ]);
    if let Some(workspace) = workspace {
        command.arg(workspace);
    }
    Ok(command)
}

pub fn worker(mut args: impl Iterator<Item = OsString>) -> Option<u8> {
    if args.next().as_deref() != Some(OsStr::new(RUN_FLAG)) {
        return None;
    }
    fn execute(mut args: impl Iterator<Item = OsString>) -> io::Result<ExitStatus> {
        let file = args
            .next()
            .map(PathBuf::from)
            .ok_or_else(|| io::Error::other("Missing source file."))?;
        let language = args
            .next()
            .ok_or_else(|| io::Error::other("Missing source language."))?;
        let output = args
            .next()
            .map(PathBuf::from)
            .ok_or_else(|| io::Error::other("Missing output folder."))?;
        let workspace = args.next().map(PathBuf::from);
        let folder = file
            .parent()
            .ok_or_else(|| io::Error::other("The file has no parent folder."))?;
        match language.to_str() {
            Some("py") if cfg!(windows) => call(
                &["py", "python"],
                folder,
                &["-3".into(), file.as_os_str().to_owned()],
                Some(&[file.as_os_str().to_owned()]),
            ),
            Some("py") => call(
                &["python3", "python"],
                folder,
                &[file.as_os_str().to_owned()],
                None,
            ),
            Some("php") => call(&["php"], folder, &[file.as_os_str().to_owned()], None),
            Some("rs") => {
                if let Some(manifest) = cargo_manifest(folder, workspace.as_deref()) {
                    return call(
                        &["cargo"],
                        manifest.parent().unwrap_or(folder),
                        &[
                            "run".into(),
                            "--manifest-path".into(),
                            manifest.clone().into_os_string(),
                        ],
                        None,
                    );
                }
                compile_and_run(
                    &["rustc"],
                    &file,
                    folder,
                    &output,
                    &[
                        "--edition=2024".into(),
                        "--crate-name".into(),
                        "persstudio_program".into(),
                    ],
                )
            }
            Some("c") if cfg!(windows) => {
                compile_and_run(&["gcc", "clang", "cc"], &file, folder, &output, &[])
            }
            Some("cpp") if cfg!(windows) => {
                compile_and_run(&["g++", "clang++", "c++"], &file, folder, &output, &[])
            }
            Some("c") => compile_and_run(&["cc", "gcc", "clang"], &file, folder, &output, &[]),
            Some("cpp") => compile_and_run(&["c++", "g++", "clang++"], &file, folder, &output, &[]),
            _ => Err(io::Error::other(
                "Choose C, C++, Python, PHP, or Rust to run a file.",
            )),
        }
    }
    Some(match execute(&mut args) {
        Ok(status) => status
            .code()
            .and_then(|code| u8::try_from(code).ok())
            .unwrap_or(1),
        Err(error) => {
            eprintln!("PersStudio: {error}");
            1
        }
    })
}

fn cargo_manifest(folder: &Path, workspace: Option<&Path>) -> Option<PathBuf> {
    let root = workspace.filter(|root| folder.starts_with(root));
    folder
        .ancestors()
        .take_while(|ancestor| root.is_none_or(|root| ancestor.starts_with(root)))
        .map(|ancestor| ancestor.join("Cargo.toml"))
        .find(|candidate| candidate.is_file())
}

fn compile_and_run(
    programs: &[&str],
    file: &Path,
    folder: &Path,
    output: &Path,
    extra: &[OsString],
) -> io::Result<ExitStatus> {
    let binary = output.join(format!("persstudio-program{}", env::consts::EXE_SUFFIX));
    let mut args = vec![
        file.as_os_str().to_owned(),
        "-o".into(),
        binary.as_os_str().to_owned(),
    ];
    args.extend_from_slice(extra);
    let status = call(programs, folder, &args, None)?;
    if status.success() {
        println!(
            "\n$ {}",
            file.file_name().unwrap_or_default().to_string_lossy()
        );
        io::stdout().flush()?;
        command(&binary, folder, &[]).status()
    } else {
        Ok(status)
    }
}

fn call(
    programs: &[&str],
    folder: &Path,
    args: &[OsString],
    fallback_args: Option<&[OsString]>,
) -> io::Result<ExitStatus> {
    for (index, program) in programs.iter().enumerate() {
        let args = if index == 0 {
            args
        } else {
            fallback_args.unwrap_or(args)
        };
        let mut command = command(Path::new(program), folder, args);
        match command.spawn() {
            Ok(mut child) => {
                println!(
                    "$ {program} {}",
                    args.iter()
                        .map(|arg| arg.to_string_lossy())
                        .collect::<Vec<_>>()
                        .join(" ")
                );
                io::stdout().flush()?;
                return child.wait();
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::NotFound,
        format!(
            "Install {} and make sure it is on PATH.",
            programs.join(" or ")
        ),
    ))
}

fn command(program: &Path, folder: &Path, args: &[OsString]) -> Command {
    let mut command = Command::new(program);
    command
        .current_dir(folder)
        .args(args)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());
    command
}
