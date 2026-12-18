use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{LazyLock, mpsc},
};

use eframe::egui::{self, RichText, ScrollArea, Ui};
use regex::Regex;

use crate::{
    language::Language,
    theme,
    workspace::{Document, file_name},
};

#[derive(Default)]
pub enum GitChanges {
    #[default]
    Empty,
    Loading(mpsc::Receiver<Result<Status, String>>),
    Ready(Result<Status, String>),
}

pub struct Status {
    branch: String,
    changes: Vec<Change>,
}

struct Change {
    path: PathBuf,
    state: String,
}

impl GitChanges {
    pub fn refresh(&mut self, root: Option<&Path>, ctx: &egui::Context) {
        let Some(root) = root.map(Path::to_owned) else {
            *self = Self::Empty;
            return;
        };
        let (sender, receiver) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = read_status(&root);
            let _ = sender.send(result);
            ctx.request_repaint();
        });
        *self = Self::Loading(receiver);
    }

    pub fn show(&mut self, ui: &mut Ui) -> Option<PathBuf> {
        if let Self::Loading(receiver) = self
            && let Ok(result) = receiver.try_recv()
        {
            *self = Self::Ready(result);
        }
        match self {
            Self::Ready(Ok(status)) => {
                if !status.branch.is_empty() {
                    ui.label(
                        RichText::new(&status.branch)
                            .size(12.0)
                            .color(theme::ACCENT),
                    );
                }
                if status.changes.is_empty() {
                    ui.label(RichText::new("Working tree is clean").color(theme::MUTED));
                    return None;
                }
                ScrollArea::vertical()
                    .id_salt("git-changes")
                    .show(ui, |ui| {
                        let mut open = None;
                        for change in &status.changes {
                            let name = file_name(&change.path);
                            let deleted = change.state.contains('D');
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(&change.state)
                                        .monospace()
                                        .size(11.0)
                                        .color(if deleted { theme::AMBER } else { theme::ACCENT }),
                                );
                                if ui
                                    .add_enabled(!deleted, egui::Button::new(name).frame(false))
                                    .on_hover_text(change.path.display().to_string())
                                    .clicked()
                                {
                                    open = Some(change.path.clone());
                                }
                            });
                        }
                        open
                    })
                    .inner
            }
            state => {
                let message = match state {
                    Self::Empty => "Open a Git project to see its changes",
                    Self::Loading(_) => "Reading Git status…",
                    Self::Ready(Err(error)) => error,
                    Self::Ready(Ok(_)) => unreachable!(),
                };
                ui.label(RichText::new(message).color(theme::MUTED));
                None
            }
        }
    }
}

fn git_at(root: &Path) -> Command {
    let mut command = Command::new("git");
    command
        .current_dir(root)
        .args(["--no-optional-locks", "-c", "core.fsmonitor=false"])
        .stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

fn read_status(root: &Path) -> Result<Status, String> {
    let output = git_at(root)
        .args([
            "status",
            "--porcelain=v1",
            "-z",
            "--branch",
            "--untracked-files=normal",
        ])
        .output()
        .map_err(|error| format!("Could not run Git: {error}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    let repo = git_at(root)
        .args(["rev-parse", "--show-prefix"])
        .output()
        .map_err(|error| format!("Could not locate Git project: {error}"))?;
    if !repo.status.success() {
        return Err(String::from_utf8_lossy(&repo.stderr).trim().to_owned());
    }
    let prefix = String::from_utf8_lossy(&repo.stdout);
    let prefix = Path::new(prefix.trim_end_matches(['\r', '\n']));
    let mut status = parse_status(&output.stdout);
    status.changes.retain_mut(|change| {
        if let Ok(relative) = change.path.strip_prefix(prefix) {
            change.path = relative.to_owned();
            true
        } else {
            false
        }
    });
    Ok(status)
}

fn parse_status(bytes: &[u8]) -> Status {
    let mut status = Status {
        branch: String::new(),
        changes: Vec::new(),
    };
    let mut lines = bytes.split(|&byte| byte == 0);
    while let Some(line) = lines.next().filter(|line| !line.is_empty()) {
        if let Some(branch) = line.strip_prefix(b"## ") {
            status.branch = String::from_utf8_lossy(branch).into_owned();
        } else if line.len() > 3 && line[2] == b' ' {
            let state = String::from_utf8_lossy(&line[..2]);
            #[cfg(unix)]
            let path = {
                use std::os::unix::ffi::OsStrExt;
                PathBuf::from(std::ffi::OsStr::from_bytes(&line[3..]))
            };
            #[cfg(not(unix))]
            let path = PathBuf::from(String::from_utf8_lossy(&line[3..]).as_ref());
            if state.contains(['R', 'C']) {
                lines.next();
            }
            status.changes.push(Change {
                path,
                state: state.trim().to_owned(),
            });
        }
    }
    status
}

pub fn outline(ui: &mut Ui, current: Option<&Document>) -> Option<usize> {
    let mut line = None;
    egui::TopBottomPanel::bottom("file-outline")
        .resizable(false)
        .frame(egui::Frame::new().fill(theme::SIDEBAR))
        .show_inside(ui, |ui| {
            theme::rule(ui);
            egui::CollapsingHeader::new(RichText::new("Outline").size(12.0).strong()).show(
                ui,
                |ui| {
                    let Some(document) = current else {
                        ui.label(
                            RichText::new("Open a file to see its outline").color(theme::MUTED),
                        );
                        return;
                    };
                    ScrollArea::vertical()
                        .id_salt("outline-items")
                        .max_height(152.0)
                        .show(ui, |ui| {
                            let symbols = symbols(document);
                            if symbols.is_empty() {
                                ui.label(RichText::new("No symbols found").color(theme::MUTED));
                            }
                            for (number, name) in symbols {
                                if ui
                                    .selectable_label(document.line_column.0 == number, name)
                                    .on_hover_text(format!("Line {number}"))
                                    .clicked()
                                {
                                    line = Some(number);
                                }
                            }
                        });
                },
            );
        });
    line
}

fn symbols(document: &Document) -> Vec<(usize, &str)> {
    static RUST: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"^\s*(?:(?:pub(?:\([^)]*\))?|async|unsafe|const|extern(?:\s+"[^"]+")?)\s+)*(?:fn|struct|enum|trait|mod|const|type|union)\s+([\w#]+)"#).unwrap()
    });
    static PHP: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^\s*(?:(?:public|private|protected|final|abstract|static)\s+)*(?:function|class|trait|enum|interface)\s+([\w]+)").unwrap()
    });
    static PYTHON: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^\s*(?:async\s+)?(?:def|class)\s+([\w]+)").unwrap());
    static C: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^\s*(?:[\w:<>*&]+\s+)+([\w:]+)\s*\([^;]*\)\s*(?:const\s*)?\{").unwrap()
    });
    static CONFIG: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"^\s*(?:\"?([\w.-]+)\"?\s*[:=]|(\[\[?[^\]]+\]\]?))"#).unwrap()
    });
    let pattern = match document.language {
        Language::Rust => &*RUST,
        Language::Python => &*PYTHON,
        Language::Php => &*PHP,
        Language::C | Language::Cpp => &*C,
        Language::Json | Language::Yaml | Language::Toml | Language::Properties => &*CONFIG,
        Language::Plain | Language::Extra(_) => return Vec::new(),
    };
    document
        .text
        .lines()
        .enumerate()
        .take(40_000)
        .filter_map(|(index, line)| {
            let groups = pattern.captures(line)?;
            Some((index + 1, groups.get(1).or_else(|| groups.get(2))?.as_str()))
        })
        .take(100)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_keeps_destination_paths_and_spaces() {
        let status = parse_status(b"## main\0R  new name.py\0old name.py\0?? config.yml\0");
        assert_eq!(status.branch, "main");
        assert_eq!(status.changes.len(), 2);
        assert_eq!(status.changes[0].path, Path::new("new name.py"));
        assert_eq!(status.changes[1].state, "??");
    }

    #[test]
    fn outline_finds_rust_symbols_and_configuration_tables() {
        let mut document = Document::new(1, Language::Rust);
        document.text = "pub(crate) async fn serve() {}\nconst PORT: u16 = 8080;\n".to_owned();
        assert_eq!(symbols(&document), [(1, "serve"), (2, "PORT")]);
        document.language = Language::Toml;
        document.text = "[package]\nname = 'persstudio'\n".to_owned();
        assert_eq!(symbols(&document), [(1, "[package]"), (2, "name")]);
    }
}
