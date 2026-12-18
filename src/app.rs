use std::{
    env, fs,
    path::{Path, PathBuf},
};

use eframe::egui::{
    self, Align, Align2, Button, Color32, Context, FontId, Key, Layout, Modifiers, RichText,
    ScrollArea, Sense, Stroke, Ui, Vec2,
};

use crate::{
    editor::Editor,
    editor_search::Panel,
    language::Language,
    quick_open::QuickOpen,
    runner,
    terminal::{ShellProfile, Terminal},
    theme::{self, Icon},
    workspace::{Document, Workspace, file_name},
    workspace_view::{self, GitChanges},
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Session {
    Shell,
    Run,
}

impl Session {
    fn id(self) -> egui::Id {
        egui::Id::new(("terminal-input", self == Self::Run))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sidebar {
    Explorer,
    Changes,
}

#[derive(Clone, Copy)]
enum Pending {
    Close(u64),
    Quit,
}

pub struct Studio {
    documents: Vec<Document>,
    selected: Option<u64>,
    next_id: u64,
    workspace: Option<Workspace>,
    editor: Editor,
    quick_open: QuickOpen,
    sidebar: Sidebar,
    sidebar_visible: bool,
    git_changes: GitChanges,
    terminal_visible: bool,
    terminal_expanded: bool,
    shell_profile: ShellProfile,
    terminal_session: Session,
    shell: Option<Terminal>,
    shell_root: Option<PathBuf>,
    run: Option<Terminal>,
    pending: Option<Pending>,
    quit_confirmed: bool,
    editor_focus: bool,
    terminal_focus: bool,
    notice: Option<(String, bool)>,
}

impl Studio {
    pub fn new(ctx: &Context, paths: impl IntoIterator<Item = PathBuf>) -> Self {
        theme::install(ctx);
        let mut studio = Self {
            documents: Vec::new(),
            selected: None,
            next_id: 0,
            workspace: None,
            editor: Editor::default(),
            quick_open: QuickOpen::default(),
            sidebar: Sidebar::Explorer,
            sidebar_visible: true,
            git_changes: GitChanges::default(),
            terminal_visible: false,
            terminal_expanded: false,
            shell_profile: ShellProfile::default(),
            terminal_session: Session::Shell,
            shell: None,
            shell_root: None,
            run: None,
            pending: None,
            quit_confirmed: false,
            editor_focus: false,
            terminal_focus: false,
            notice: None,
        };
        for path in paths {
            studio.open_path(path);
        }
        studio
    }

    fn new_document(&mut self, language: Language) {
        let id = self.next_id;
        self.next_id += 1;
        self.documents.push(Document::new(id, language));
        self.activate(id);
    }

    fn activate(&mut self, id: u64) {
        self.selected = Some(id);
        self.editor_focus = true;
    }

    fn selected_index(&self) -> Option<usize> {
        self.selected
            .and_then(|id| self.documents.iter().position(|doc| doc.id == id))
    }

    fn error(&mut self, message: impl Into<String>) {
        self.notice = Some((message.into(), true));
    }

    fn open_path(&mut self, path: PathBuf) {
        let path = match fs::canonicalize(&path) {
            Ok(path) => path,
            Err(error) => {
                self.error(format!("Could not open {}: {error}", file_name(&path)));
                return;
            }
        };
        if path.is_dir() {
            self.workspace = Some(Workspace::new(path));
            self.sidebar = Sidebar::Explorer;
            self.sidebar_visible = true;
        } else if let Some(document) = self
            .documents
            .iter()
            .find(|doc| doc.path.as_ref() == Some(&path))
        {
            self.activate(document.id);
        } else {
            match Document::open(self.next_id, path.clone()) {
                Ok(document) => {
                    self.activate(document.id);
                    self.next_id += 1;
                    self.documents.push(document);
                }
                Err(error) => self.error(format!("Could not open {}: {error}", file_name(&path))),
            }
        }
    }

    fn dialog(&self) -> rfd::FileDialog {
        let dialog = rfd::FileDialog::new();
        if let Some(workspace) = &self.workspace {
            dialog.set_directory(&workspace.root)
        } else {
            dialog
        }
    }

    fn open_file(&mut self) {
        if let Some(paths) = self
            .dialog()
            .set_title("Open files in PersStudio")
            .pick_files()
        {
            for path in paths {
                self.open_path(path);
            }
        }
    }

    fn open_folder(&mut self) {
        if let Some(path) = self.dialog().set_title("Open project folder").pick_folder() {
            self.open_path(path);
        }
    }

    fn save(&mut self, index: usize, save_as: bool) -> bool {
        let document = &self.documents[index];
        let path = if save_as || document.path.is_none() {
            let mut dialog = self
                .dialog()
                .set_title("Save file")
                .set_file_name(document.name());
            if let Some(parent) = document.path.as_deref().and_then(Path::parent) {
                dialog = dialog.set_directory(parent);
            }
            let Some(chosen) = dialog.save_file() else {
                return false;
            };
            if chosen.exists() {
                match fs::canonicalize(&chosen) {
                    Ok(path) => path,
                    Err(error) => {
                        self.error(format!("Could not access {}: {error}", file_name(&chosen)));
                        return false;
                    }
                }
            } else if let Some((parent, name)) = chosen.parent().zip(chosen.file_name()) {
                match fs::canonicalize(parent) {
                    Ok(parent) => parent.join(name),
                    Err(error) => {
                        self.error(format!("Could not access {}: {error}", parent.display()));
                        return false;
                    }
                }
            } else {
                chosen
            }
        } else {
            document.path.clone().unwrap()
        };
        if self
            .documents
            .iter()
            .enumerate()
            .any(|(other, doc)| other != index && doc.path.as_ref() == Some(&path))
        {
            self.error("That file is already open in another tab.");
            return false;
        }
        match self.documents[index].save(path) {
            Ok(()) => {
                self.notice = Some((format!("Saved {}", self.documents[index].name()), false));
                if let Some(workspace) = &mut self.workspace {
                    workspace.refresh();
                }
                true
            }
            Err(error) => {
                self.error(format!("Save failed: {error}"));
                false
            }
        }
    }

    fn remove_document(&mut self, id: u64) {
        if let Some(index) = self.documents.iter().position(|document| document.id == id) {
            self.documents.remove(index);
            if self.selected == Some(id) {
                self.selected = self
                    .documents
                    .get(index)
                    .or_else(|| self.documents.last())
                    .map(|doc| doc.id);
                self.editor_focus = self.selected.is_some();
            }
        }
    }

    fn close_document(&mut self, id: u64) {
        if self.documents.iter().any(|doc| doc.id == id && doc.dirty()) {
            self.pending = Some(Pending::Close(id));
        } else {
            self.remove_document(id);
        }
    }

    fn ensure_shell(&mut self, ctx: &Context, restart: bool) {
        if self.shell.is_some() && !restart {
            return;
        }
        self.start_shell(ctx, self.shell_profile);
    }

    fn start_shell(&mut self, ctx: &Context, profile: ShellProfile) {
        let root = self
            .workspace
            .as_ref()
            .map(|workspace| workspace.root.clone())
            .or_else(|| {
                self.selected_index().and_then(|index| {
                    self.documents[index]
                        .path
                        .as_deref()
                        .and_then(Path::parent)
                        .map(Path::to_owned)
                })
            })
            .or_else(|| env::current_dir().ok());
        let Some(root) = root else {
            self.error("No working directory is available for the shell.");
            return;
        };
        match Terminal::shell(&root, ctx, profile) {
            Ok(shell) => {
                self.shell = Some(shell);
                self.shell_root = Some(root);
                self.shell_profile = profile;
            }
            Err(error) => self.error(format!("Could not start the shell: {error}")),
        }
    }

    fn toggle_terminal(&mut self, ctx: &Context) {
        self.terminal_visible = !self.terminal_visible;
        if self.terminal_visible {
            if self.terminal_session == Session::Shell {
                self.ensure_shell(ctx, false);
            }
            self.terminal_focus = true;
        } else {
            self.terminal_expanded = false;
            self.editor_focus = true;
        }
    }

    fn quick_open(&mut self, ctx: &Context) {
        let root = self
            .workspace
            .as_ref()
            .map(|workspace| workspace.root.clone());
        let paths = self
            .documents
            .iter()
            .filter_map(|document| document.path.clone());
        self.quick_open.open(root, paths, ctx);
    }

    fn is_running(&self) -> bool {
        self.run
            .as_ref()
            .is_some_and(|session| session.exit().is_none())
    }

    fn stop_run(&mut self) {
        if let Some(run) = &mut self.run
            && run.exit().is_none()
        {
            match run.stop() {
                Ok(()) => {
                    self.terminal_session = Session::Run;
                    self.terminal_visible = true;
                }
                Err(error) => self.error(format!("Could not stop the program: {error}")),
            }
        }
    }

    fn run_active(&mut self, ctx: &Context) {
        if self.is_running() {
            self.error("A program is already running. Use Stop before starting another.");
            return;
        }
        let Some(index) = self.selected_index() else {
            return;
        };
        if !self.documents[index].language.is_runnable() {
            self.error(
                "Choose C, C++, Python, PHP, or Rust in the language picker before running.",
            );
            return;
        }
        if (self.documents[index].dirty() || self.documents[index].path.is_none())
            && !self.save(index, false)
        {
            return;
        }
        let document = &self.documents[index];
        let Some(path) = &document.path else { return };
        if !document.language.is_runnable() {
            self.error("Save the file with a C, C++, Python, PHP, or Rust extension to run it.");
            return;
        }
        let root = self
            .workspace
            .as_ref()
            .map(|workspace| workspace.root.as_path());
        let session = tempfile::tempdir()
            .map_err(|error| error.to_string())
            .and_then(|directory| {
                let command = runner::invocation(path, document.language, root, directory.path())
                    .map_err(|error| error.to_string())?;
                Terminal::run(command, ctx, directory)
            });
        match session {
            Ok(session) => {
                self.run = Some(session);
                self.terminal_session = Session::Run;
                self.terminal_visible = true;
                self.terminal_focus = true;
            }
            Err(error) => self.error(format!("Could not run {}: {error}", document.name())),
        }
    }

    fn shortcuts(&mut self, ctx: &Context) {
        if self.pending.is_some() {
            return;
        }
        if self.quick_open.visible() {
            self.quick_open.capture_keys(ctx);
            return;
        }
        let terminal_focused = self.terminal_visible
            && ctx.memory(|memory| memory.has_focus(self.terminal_session.id()));
        let trigger = |modifiers, key| ctx.input_mut(|input| input.consume_key(modifiers, key));
        if trigger(Modifiers::CTRL, Key::Backtick) {
            self.toggle_terminal(ctx);
        }
        if trigger(Modifiers::SHIFT, Key::F5) {
            self.stop_run();
        } else if trigger(Modifiers::NONE, Key::F5) {
            self.run_active(ctx);
        }
        if trigger(Modifiers::COMMAND, Key::P) {
            self.quick_open(ctx);
            return;
        }
        if terminal_focused {
            return;
        }
        if self.selected.is_some() {
            if self.editor.search.visible() && trigger(Modifiers::NONE, Key::Escape) {
                self.editor.close_search();
            } else if trigger(Modifiers::COMMAND | Modifiers::ALT, Key::F)
                || trigger(
                    if cfg!(target_os = "macos") {
                        Modifiers::CTRL
                    } else {
                        Modifiers::COMMAND
                    },
                    Key::H,
                )
            {
                self.editor.search.open(Panel::Replace);
            } else if trigger(Modifiers::COMMAND, Key::F)
                || (!self.editor.search.visible() && trigger(Modifiers::NONE, Key::F3))
            {
                self.editor.search.open(Panel::Find);
            } else if trigger(Modifiers::COMMAND, Key::G) {
                self.editor.search.open(Panel::GoTo);
            }
        }
        if trigger(Modifiers::COMMAND, Key::N) {
            self.new_document(Language::Plain);
        }
        if trigger(Modifiers::COMMAND | Modifiers::SHIFT, Key::O) {
            self.open_folder();
        }
        if trigger(Modifiers::COMMAND, Key::O) {
            self.open_file();
        }
        let save_as = trigger(Modifiers::COMMAND | Modifiers::SHIFT, Key::S);
        if (save_as || trigger(Modifiers::COMMAND, Key::S))
            && let Some(index) = self.selected_index()
        {
            self.save(index, save_as);
        }
        if trigger(Modifiers::COMMAND, Key::W)
            && let Some(id) = self.selected
        {
            self.close_document(id);
        }
    }

    fn toolbar(&mut self, ctx: &Context) {
        egui::TopBottomPanel::top("toolbar")
            .exact_height(40.0)
            .frame(
                egui::Frame::new()
                    .fill(theme::HEADER)
                    .inner_margin(egui::Margin::symmetric(8, 4))
                    .stroke(Stroke::new(1.0_f32, theme::LINE)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let (mark, _) = ui.allocate_exact_size(Vec2::splat(25.0), Sense::hover());
                    theme::draw(ui, mark, Icon::Brand, theme::ACCENT);
                    ui.label(RichText::new("PersStudio").strong().size(15.0));
                    ui.add_space(5.0);
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.menu_button("File", |ui| {
                        if ui.button("New File").clicked() {
                            self.new_document(Language::Plain);
                            ui.close();
                        }
                        ui.menu_button("New From Template", |ui| {
                            egui::ScrollArea::vertical()
                                .max_height(280.0)
                                .show(ui, |ui| {
                                    for language in Language::all().skip(1) {
                                        if ui.button(language.name()).clicked() {
                                            self.new_document(language);
                                            ui.close_kind(egui::UiKind::Menu);
                                        }
                                    }
                                });
                        });
                        if ui.button("Open File…").clicked() {
                            self.open_file();
                            ui.close();
                        }
                        if ui.button("Open Folder…").clicked() {
                            self.open_folder();
                            ui.close();
                        }
                        ui.separator();
                        if let Some(index) = self.selected_index() {
                            if ui.button("Save").clicked() {
                                self.save(index, false);
                                ui.close();
                            }
                            if ui.button("Save As…").clicked() {
                                self.save(index, true);
                                ui.close();
                            }
                            if ui.button("Close Tab").clicked() {
                                self.close_document(self.documents[index].id);
                                ui.close();
                            }
                        }
                    });
                    ui.add_enabled_ui(self.selected.is_some(), |ui| {
                        ui.menu_button("Edit", |ui| {
                            for (label, panel) in
                                [("Find…", Panel::Find), ("Replace…", Panel::Replace)]
                            {
                                if ui.button(label).clicked() {
                                    self.editor.search.open(panel);
                                    ui.close();
                                }
                            }
                        });
                    });
                    ui.menu_button("View", |ui| {
                        ui.checkbox(&mut self.sidebar_visible, "Sidebar");
                        ui.checkbox(&mut self.editor.show_minimap, "Minimap");
                        if ui
                            .selectable_label(self.terminal_visible, "Terminal")
                            .clicked()
                        {
                            self.toggle_terminal(ctx);
                            ui.close();
                        }
                    });
                    ui.menu_button("Go", |ui| {
                        if ui.button("Quick Open…").clicked() {
                            self.quick_open(ctx);
                            ui.close();
                        }
                        if ui
                            .add_enabled(self.selected.is_some(), Button::new("Go to Line…"))
                            .clicked()
                        {
                            self.editor.search.open(Panel::GoTo);
                            ui.close();
                        }
                    });
                    ui.add_space(8.0);
                    let project = self
                        .workspace
                        .as_ref()
                        .map(|workspace| file_name(&workspace.root))
                        .unwrap_or_else(|| "Workspace".to_owned());
                    if theme::command_center(ui, &project).clicked() {
                        self.quick_open(ctx);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if self.is_running() {
                            let stopping = self.run.as_ref().is_some_and(Terminal::stopping);
                            let label = if stopping { "Stopping" } else { "Stop" };
                            if ui
                                .add_enabled_ui(!stopping, |ui| {
                                    theme::button(
                                        ui,
                                        Icon::Stop,
                                        label,
                                        true,
                                        "Stop the running program (Shift+F5)",
                                    )
                                })
                                .inner
                                .clicked()
                            {
                                self.stop_run();
                            }
                        } else {
                            let can_run = self
                                .selected_index()
                                .is_some_and(|index| self.documents[index].language.is_runnable());
                            if ui
                                .add_enabled_ui(can_run, |ui| {
                                    theme::button(
                                        ui,
                                        Icon::Run,
                                        "Run",
                                        true,
                                        "Run the current file (F5)",
                                    )
                                })
                                .inner
                                .clicked()
                            {
                                self.run_active(ctx);
                            }
                        }
                        if theme::button(
                            ui,
                            Icon::Terminal,
                            "",
                            self.terminal_visible,
                            "Toggle Terminal (Ctrl+`)",
                        )
                        .clicked()
                        {
                            self.toggle_terminal(ctx);
                        }
                        if ui
                            .add_enabled_ui(self.selected.is_some(), |ui| {
                                theme::button(ui, Icon::Save, "", false, "Save the current file")
                            })
                            .inner
                            .clicked()
                            && let Some(index) = self.selected_index()
                        {
                            self.save(index, false);
                        }
                    });
                })
            });
    }

    fn status(&mut self, ctx: &Context) {
        egui::TopBottomPanel::bottom("status")
            .exact_height(27.0)
            .frame(
                egui::Frame::new()
                    .fill(theme::HEADER)
                    .inner_margin(egui::Margin::symmetric(12, 3))
                    .stroke(Stroke::new(1.0_f32, theme::LINE)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let project = self
                        .workspace
                        .as_ref()
                        .map(|workspace| file_name(&workspace.root));
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                    ui.painter().circle_filled(
                        rect.center(),
                        3.0,
                        if project.is_some() {
                            theme::ACCENT
                        } else {
                            theme::DIM
                        },
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(project.as_deref().unwrap_or("No folder open"))
                                .size(11.0)
                                .color(theme::MUTED),
                        )
                        .truncate(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some(index) = self.selected_index() {
                            let doc = &mut self.documents[index];
                            ui.menu_button(
                                RichText::new(doc.language.name())
                                    .size(12.0)
                                    .color(theme::ACCENT),
                                |ui| {
                                    egui::ScrollArea::vertical()
                                        .max_height(280.0)
                                        .show(ui, |ui| {
                                            for language in Language::all() {
                                                if ui
                                                    .selectable_label(
                                                        language == doc.language,
                                                        language.name(),
                                                    )
                                                    .clicked()
                                                {
                                                    doc.language = language;
                                                    ui.close();
                                                }
                                            }
                                        });
                                },
                            )
                            .response
                            .on_hover_text("Change syntax language");
                            ui.label(
                                RichText::new(if doc.crlf { "CRLF" } else { "LF" })
                                    .size(11.0)
                                    .color(theme::MUTED),
                            );
                            ui.label(RichText::new("UTF-8").size(11.0).color(theme::MUTED));
                            ui.label(RichText::new("Spaces: 4").size(11.0).color(theme::MUTED));
                            ui.label(
                                RichText::new(format!(
                                    "Ln {}, Col {}",
                                    doc.line_column.0, doc.line_column.1
                                ))
                                .size(11.0)
                                .color(theme::MUTED),
                            );
                        }
                    });
                })
            });
    }

    fn set_sidebar(&mut self, sidebar: Sidebar, ctx: &Context) {
        self.sidebar_visible = self.sidebar != sidebar || !self.sidebar_visible;
        self.sidebar = sidebar;
        if self.sidebar_visible && sidebar == Sidebar::Changes {
            self.git_changes.refresh(
                self.workspace
                    .as_ref()
                    .map(|workspace| workspace.root.as_path()),
                ctx,
            );
        }
    }

    fn activity_rail(&mut self, ctx: &Context) {
        egui::SidePanel::left("activity")
            .exact_width(50.0)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(theme::RAIL)
                    .inner_margin(egui::Margin::symmetric(5, 6)),
            )
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.spacing_mut().item_spacing.y = 7.0;
                    if theme::rail_button(
                        ui,
                        Icon::File,
                        "Explorer",
                        self.sidebar_visible && self.sidebar == Sidebar::Explorer,
                    )
                    .clicked()
                    {
                        self.set_sidebar(Sidebar::Explorer, ctx);
                    }
                    if ui
                        .add_enabled_ui(self.selected.is_some(), |ui| {
                            theme::rail_button(
                                ui,
                                Icon::Search,
                                "Find in File",
                                self.editor.search.visible(),
                            )
                        })
                        .inner
                        .clicked()
                    {
                        if self.editor.search.visible() {
                            self.editor.close_search();
                        } else {
                            self.editor.search.open(Panel::Find);
                        }
                    }
                    if theme::rail_button(
                        ui,
                        Icon::Branch,
                        "Git Changes",
                        self.sidebar_visible && self.sidebar == Sidebar::Changes,
                    )
                    .clicked()
                    {
                        self.set_sidebar(Sidebar::Changes, ctx);
                    }
                    if self.is_running() {
                        if theme::rail_button(ui, Icon::Stop, "Stop Program (Shift+F5)", true)
                            .clicked()
                        {
                            self.stop_run();
                        }
                    } else {
                        let runnable = self
                            .selected_index()
                            .is_some_and(|index| self.documents[index].language.is_runnable());
                        if ui
                            .add_enabled_ui(runnable, |ui| {
                                theme::rail_button(ui, Icon::Run, "Run Current File", false)
                            })
                            .inner
                            .clicked()
                        {
                            self.run_active(ctx);
                        }
                    }
                    if theme::rail_button(
                        ui,
                        Icon::Terminal,
                        "Terminal",
                        self.terminal_visible && self.terminal_session == Session::Shell,
                    )
                    .clicked()
                    {
                        if self.terminal_visible && self.terminal_session != Session::Shell {
                            self.terminal_session = Session::Shell;
                            self.ensure_shell(ctx, false);
                            self.terminal_focus = true;
                        } else {
                            self.terminal_session = Session::Shell;
                            self.toggle_terminal(ctx);
                        }
                    }
                    ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                        let button =
                            theme::rail_button(ui, Icon::Settings, "Workspace Settings", false);
                        egui::Popup::menu(&button).show(|ui| {
                            ui.label(theme::eyebrow("WORKSPACE"));
                            ui.checkbox(&mut self.sidebar_visible, "Show sidebar");
                            ui.checkbox(&mut self.editor.show_minimap, "Show minimap");
                            if ui
                                .selectable_label(self.terminal_visible, "Show terminal")
                                .clicked()
                            {
                                self.toggle_terminal(ctx);
                                ui.close();
                            }
                        });
                    });
                });
            });
    }

    fn sidebar(&mut self, ctx: &Context) {
        if !self.sidebar_visible {
            return;
        }
        let mut open = None;
        let mut browse = false;
        let mut new = false;
        let mut outline_line = None;
        let current = self.selected_index();
        let selected = current.and_then(|index| self.documents[index].path.as_deref());
        let mode = self.sidebar;
        egui::SidePanel::left("sidebar")
            .resizable(true)
            .default_width((ctx.content_rect().width() * 0.16).clamp(198.0, 306.0))
            .width_range(175.0..=390.0)
            .frame(
                egui::Frame::new()
                    .fill(theme::SIDEBAR)
                    .inner_margin(egui::Margin::symmetric(9, 6)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(4.0);
                    ui.label(theme::eyebrow(if mode == Sidebar::Explorer {
                        "EXPLORER"
                    } else {
                        "GIT CHANGES"
                    }));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::button(ui, Icon::Refresh, "", false, "Refresh").clicked() {
                            if mode == Sidebar::Changes {
                                self.git_changes.refresh(
                                    self.workspace
                                        .as_ref()
                                        .map(|workspace| workspace.root.as_path()),
                                    ctx,
                                );
                            } else if let Some(workspace) = &mut self.workspace {
                                workspace.refresh();
                            }
                        }
                        if mode == Sidebar::Explorer {
                            new = theme::button(ui, Icon::Plus, "", false, "New File").clicked();
                        }
                    });
                });
                theme::rule(ui);
                ui.add_space(8.0);
                if mode == Sidebar::Changes {
                    open = self.git_changes.show(ui).and_then(|path| {
                        self.workspace
                            .as_ref()
                            .map(|workspace| workspace.root.join(path))
                    });
                    return;
                }
                outline_line =
                    workspace_view::outline(ui, current.map(|index| &self.documents[index]));
                if let Some(workspace) = &mut self.workspace {
                    let root = workspace.root.clone();
                    ui.horizontal(|ui| {
                        ui.add_space(6.0);
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
                        theme::draw(ui, rect, Icon::Folder, theme::ACCENT);
                        ui.add(
                            egui::Label::new(RichText::new(file_name(&root)).size(13.0).strong())
                                .truncate(),
                        )
                        .on_hover_text(root.display().to_string());
                    });
                    ui.add_space(5.0);
                    ScrollArea::vertical()
                        .id_salt("project-tree")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            tree(ui, workspace, &root, selected, &mut open);
                        });
                } else {
                    ui.label(
                        RichText::new("No project folder open")
                            .size(13.0)
                            .color(theme::MUTED),
                    );
                    ui.add_space(4.0);
                    browse = theme::button(
                        ui,
                        Icon::Folder,
                        "Open Folder",
                        true,
                        "Browse for a project folder",
                    )
                    .clicked();
                }
            });
        if let Some(path) = open {
            self.open_path(path);
        }
        if browse {
            self.open_folder();
        }
        if new {
            self.new_document(Language::Plain);
        }
        if let Some(line) = outline_line
            && let Some(index) = self.selected_index()
        {
            self.editor.go_to_line(&self.documents[index], line);
        }
    }

    fn terminal_panel(&mut self, ctx: &Context) {
        if !self.terminal_visible {
            return;
        }
        let mut close = false;
        let mut restart = false;
        let mut profile = None;
        let mut expand = false;
        let mut stop = false;
        let panel = if self.terminal_expanded {
            egui::TopBottomPanel::bottom("terminal-expanded")
                .exact_height((ctx.available_rect().height() - 69.0).max(125.0))
        } else {
            egui::TopBottomPanel::bottom("terminal")
                .resizable(true)
                .default_height((ctx.available_rect().height() * 0.31).clamp(185.0, 315.0))
                .min_height(125.0)
                .max_height(430.0)
        };
        panel
            .frame(
                egui::Frame::new()
                    .fill(theme::TERMINAL)
                    .inner_margin(egui::Margin::ZERO),
            )
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(theme::HEADER)
                    .inner_margin(egui::Margin::symmetric(8, 2))
                    .show(ui, |ui| {
                        ui.set_height(30.0);
                        ui.horizontal_centered(|ui| {
                            if theme::panel_tab(
                                ui,
                                "Terminal",
                                self.terminal_session == Session::Shell,
                            )
                            .clicked()
                            {
                                self.terminal_session = Session::Shell;
                                self.ensure_shell(ctx, false);
                                self.terminal_focus = true;
                            }
                            if theme::panel_tab(
                                ui,
                                "Run Output",
                                self.terminal_session == Session::Run,
                            )
                            .clicked()
                            {
                                self.terminal_session = Session::Run;
                                self.terminal_focus = true;
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                close = theme::button(ui, Icon::Close, "", false, "Hide Terminal")
                                    .clicked();
                                let (action, label) = if self.terminal_expanded {
                                    (Icon::Restore, "Restore Panel")
                                } else {
                                    (Icon::Expand, "Expand Panel")
                                };
                                expand = theme::button(ui, action, "", false, label).clicked();
                                match self.terminal_session {
                                    Session::Shell => {
                                        restart = theme::button(
                                            ui,
                                            Icon::Refresh,
                                            "",
                                            false,
                                            "Restart Shell in the current project folder",
                                        )
                                        .clicked();
                                        ui.menu_button(self.shell_profile.label(), |ui| {
                                            ui.label(theme::eyebrow("START A SHELL"));
                                            for candidate in ShellProfile::ALL {
                                                if ui
                                                    .selectable_label(
                                                        self.shell_profile == *candidate,
                                                        candidate.label(),
                                                    )
                                                    .clicked()
                                                {
                                                    profile = Some(*candidate);
                                                    ui.close();
                                                }
                                            }
                                        })
                                        .response
                                        .on_hover_text(
                                            self.shell_root.as_ref().map_or_else(
                                                || "Choose a shell profile".to_owned(),
                                                |path| path.display().to_string(),
                                            ),
                                        );
                                        if let Some(exit) =
                                            self.shell.as_ref().and_then(Terminal::exit)
                                        {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(exit)
                                                        .size(11.0)
                                                        .color(theme::MUTED),
                                                )
                                                .truncate(),
                                            );
                                        }
                                    }
                                    Session::Run => {
                                        if let Some(run) = &self.run {
                                            if let Some(exit) = run.exit() {
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(exit)
                                                            .size(11.0)
                                                            .color(theme::MUTED),
                                                    )
                                                    .truncate(),
                                                );
                                            } else if run.stopping() {
                                                ui.label(
                                                    RichText::new("Stopping…")
                                                        .size(11.0)
                                                        .color(theme::MUTED),
                                                );
                                            } else {
                                                stop = theme::button(
                                                    ui,
                                                    Icon::Stop,
                                                    "Stop",
                                                    false,
                                                    "Stop the running program (Shift+F5)",
                                                )
                                                .clicked();
                                            }
                                        }
                                    }
                                }
                            });
                        });
                    });
                theme::rule(ui);
                let session = match self.terminal_session {
                    Session::Shell => &mut self.shell,
                    Session::Run => &mut self.run,
                };
                if let Some(session) = session {
                    session.show(
                        ui,
                        self.terminal_session.id(),
                        std::mem::take(&mut self.terminal_focus),
                    );
                } else {
                    let message = if self.terminal_session == Session::Run {
                        "Run a file to see its output here."
                    } else {
                        "Start a shell from the profile menu."
                    };
                    egui::Frame::new()
                        .inner_margin(egui::Margin::symmetric(13, 8))
                        .show(ui, |ui| {
                            ui.label(RichText::new(message).color(theme::MUTED))
                        });
                }
            });
        if stop {
            self.stop_run();
        }
        if close {
            self.toggle_terminal(ctx);
        }
        if expand {
            self.terminal_expanded = !self.terminal_expanded;
        }
        if let Some(profile) = profile {
            self.start_shell(ctx, profile);
            self.terminal_focus = true;
        } else if restart {
            self.ensure_shell(ctx, true);
            self.terminal_focus = true;
        }
    }

    fn breadcrumbs(&self, ui: &mut Ui) -> Option<PathBuf> {
        let index = self.selected_index()?;
        let document = &self.documents[index];
        let mut picked = None;
        egui::Frame::new()
            .fill(theme::EDITOR)
            .inner_margin(egui::Margin::symmetric(12, 1))
            .show(ui, |ui| {
                ui.set_height(24.0);
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if let Some(file) = &document.path
                        && let Some(parent) = file.parent()
                    {
                        let mut ancestors = Vec::new();
                        let root = self
                            .workspace
                            .as_ref()
                            .map(|workspace| workspace.root.as_path())
                            .filter(|root| file.starts_with(root))
                            .unwrap_or(parent);
                        for dir in parent.ancestors() {
                            ancestors.push(dir);
                            if dir == root {
                                break;
                            }
                        }
                        if ancestors.len() > 4 {
                            ui.label(RichText::new("…").size(12.0).color(theme::DIM))
                                .on_hover_text(root.display().to_string());
                        }
                        ancestors.truncate(4);
                        for dir in ancestors.into_iter().rev() {
                            if ui.available_width() < 140.0 {
                                break;
                            }
                            ui.menu_button(
                                RichText::new(file_name(dir)).size(12.0).color(theme::MUTED),
                                |ui| {
                                    if let Ok(entries) = fs::read_dir(dir) {
                                        let mut files: Vec<_> = entries
                                            .flatten()
                                            .filter(|entry| {
                                                entry.file_type().is_ok_and(|kind| kind.is_file())
                                            })
                                            .map(|entry| entry.path())
                                            .collect();
                                        files.sort_unstable();
                                        if files.is_empty() {
                                            ui.label("No files in this folder");
                                        }
                                        ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
                                            for candidate in files.into_iter().take(500) {
                                                if ui
                                                    .selectable_label(
                                                        candidate == *file,
                                                        file_name(&candidate),
                                                    )
                                                    .clicked()
                                                {
                                                    picked = Some(candidate);
                                                    ui.close();
                                                }
                                            }
                                        });
                                    } else {
                                        ui.label("Folder unavailable");
                                    }
                                },
                            )
                            .response
                            .on_hover_text(dir.display().to_string());
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                            theme::draw(ui, rect, Icon::Chevron, theme::DIM);
                        }
                    }
                    ui.add(
                        egui::Label::new(
                            RichText::new(document.name())
                                .size(12.0)
                                .color(theme::language_color(document.language)),
                        )
                        .truncate(),
                    );
                });
            });
        theme::rule(ui);
        picked
    }

    fn document_tabs(&mut self, ui: &mut Ui) {
        let mut activate = None;
        let mut close = None;
        egui::Frame::new().fill(theme::HEADER).show(ui, |ui| {
            ui.set_height(34.0);
            ScrollArea::horizontal()
                .id_salt("document-tabs")
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    ui.horizontal(|ui| {
                        for doc in &self.documents {
                            let picked = self.selected == Some(doc.id);
                            let name = doc.name();
                            let galley = ui.painter().layout_no_wrap(
                                name.clone(),
                                FontId::proportional(13.0),
                                if picked { theme::TEXT } else { theme::MUTED },
                            );
                            let width = (galley.size().x + 73.0).clamp(109.0, 205.0);
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::new(width, 34.0), Sense::hover());
                            let tab = ui.interact(
                                rect.with_max_x(rect.right() - 29.0),
                                egui::Id::new(("tab", doc.id)),
                                Sense::click(),
                            );
                            let close_rect = egui::Rect::from_center_size(
                                rect.right_center() - Vec2::new(14.0, 0.0),
                                Vec2::splat(22.0),
                            );
                            let close_button = ui.interact(
                                close_rect,
                                egui::Id::new(("tab-close", doc.id)),
                                Sense::click(),
                            );
                            let painter = ui.painter();
                            painter.rect_filled(
                                rect,
                                0,
                                if picked {
                                    theme::EDITOR
                                } else if tab.hovered() {
                                    theme::SURFACE
                                } else {
                                    theme::HEADER
                                },
                            );
                            painter.line_segment(
                                [rect.right_top(), rect.right_bottom()],
                                Stroke::new(1.0_f32, theme::LINE),
                            );
                            if picked {
                                painter.line_segment(
                                    [rect.left_top(), rect.right_top()],
                                    Stroke::new(2.0_f32, theme::ACCENT),
                                );
                            }
                            let badge = egui::Rect::from_center_size(
                                rect.left_center() + Vec2::new(23.0, 0.0),
                                Vec2::new(27.0, 18.0),
                            );
                            theme::language_tag(ui, badge, doc.language);
                            painter
                                .with_clip_rect(rect.with_max_x(rect.right() - 32.0))
                                .galley(
                                    rect.left_center() + Vec2::new(44.0, -galley.size().y / 2.0),
                                    galley,
                                    theme::TEXT,
                                );
                            if doc.dirty() && !close_button.hovered() {
                                painter.circle_filled(close_rect.center(), 3.5, theme::AMBER);
                            } else {
                                theme::draw(
                                    ui,
                                    theme::at_center(close_rect, 12.0),
                                    Icon::Close,
                                    if close_button.hovered() {
                                        theme::TEXT
                                    } else {
                                        theme::DIM
                                    },
                                );
                            }
                            tab.widget_info(|| {
                                egui::WidgetInfo::labeled(
                                    egui::WidgetType::SelectableLabel,
                                    true,
                                    &name,
                                )
                            });
                            if tab
                                .on_hover_text(doc.path.as_ref().map_or_else(
                                    || name.clone(),
                                    |path| path.display().to_string(),
                                ))
                                .clicked()
                            {
                                activate = Some(doc.id);
                            }
                            if close_button.on_hover_text("Close tab").clicked() {
                                close = Some(doc.id);
                            }
                        }
                    });
                });
        });
        theme::rule(ui);
        if let Some(id) = activate {
            self.activate(id);
        }
        if let Some(id) = close {
            self.close_document(id);
        }
    }

    fn welcome(&mut self, ui: &mut Ui) {
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let width = ui.available_width().clamp(360.0, 620.0);
                let left = ((ui.available_width() - width) / 2.0).max(0.0);
                let top = (ui.available_height() * 0.17).clamp(24.0, 126.0);
                ui.add_space(top);
                ui.horizontal_top(|ui| {
                    ui.add_space(left);
                    ui.vertical(|ui| {
                        ui.set_width(width - 16.0);
                        let (mark, _) = ui.allocate_exact_size(Vec2::splat(52.0), Sense::hover());
                        theme::draw(ui, mark, Icon::Brand, theme::ACCENT);
                        ui.add_space(6.0);
                        ui.label(RichText::new("PersStudio").size(42.0).strong());
                        ui.label(
                            RichText::new("Open a project or start with a file.")
                                .size(16.0)
                                .color(theme::MUTED),
                        );
                        ui.add_space(17.0);
                        ui.horizontal_wrapped(|ui| {
                            if theme::button(
                                ui,
                                Icon::Folder,
                                "Open Folder",
                                true,
                                "Open a project folder",
                            )
                            .clicked()
                            {
                                self.open_folder();
                            }
                            if theme::button(
                                ui,
                                Icon::File,
                                "Open File",
                                false,
                                "Open one or more files",
                            )
                            .clicked()
                            {
                                self.open_file();
                            }
                            if theme::button(
                                ui,
                                Icon::Plus,
                                "New File",
                                false,
                                "Create a blank file",
                            )
                            .clicked()
                            {
                                self.new_document(Language::Plain);
                            }
                        });
                        ui.add_space(23.0);
                        theme::rule(ui);
                        ui.add_space(12.0);
                        ui.label(theme::eyebrow("START FROM A TEMPLATE"));
                        ui.horizontal_wrapped(|ui| {
                            for language in Language::RUNNABLE {
                                if ui
                                    .add_sized(
                                        [85.0, 30.0],
                                        Button::new(
                                            RichText::new(language.name())
                                                .color(theme::language_color(language)),
                                        )
                                        .fill(theme::SURFACE)
                                        .corner_radius(6),
                                    )
                                    .clicked()
                                {
                                    self.new_document(language);
                                }
                            }
                        });
                    });
                });
            });
    }

    fn confirmation(&mut self, ctx: &Context) {
        let Some(pending) = self.pending else { return };
        let dirty = self
            .documents
            .iter()
            .enumerate()
            .filter(|(_, doc)| {
                doc.dirty()
                    && (matches!(pending, Pending::Quit)
                        || matches!(pending, Pending::Close(id) if doc.id == id))
            })
            .collect::<Vec<_>>();
        let response = egui::Modal::new(egui::Id::new("unsaved-changes")).show(ctx, |ui| {
            ui.set_min_width(306.0);
            ui.heading("Save changes?");
            if dirty.len() == 1 {
                ui.label(format!("{} has unsaved changes.", dirty[0].1.name()));
            } else {
                ui.label(format!("{} files have unsaved changes.", dirty.len()));
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let save = ui
                    .button(RichText::new("Save").color(theme::ACCENT))
                    .clicked();
                let discard = ui.button("Discard").clicked();
                let cancel = ui.button("Cancel").clicked();
                (save, discard, cancel)
            })
            .inner
        });
        let (save, discard, cancel) = response.inner;
        let indices: Vec<_> = dirty.iter().map(|(index, _)| *index).collect();
        if save && !indices.into_iter().all(|index| self.save(index, false)) {
            return;
        }
        if save || discard {
            self.pending = None;
            match pending {
                Pending::Close(id) => self.remove_document(id),
                Pending::Quit => {
                    self.quit_confirmed = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        } else if cancel || response.should_close() {
            self.pending = None;
            self.editor_focus = true;
        }
    }
}

impl eframe::App for Studio {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if ctx.input(|input| input.viewport().close_requested())
            && !self.quit_confirmed
            && self.documents.iter().any(Document::dirty)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.pending = Some(Pending::Quit);
        }
        let dropped = ctx.input(|input| input.raw.dropped_files.clone());
        for file in dropped {
            if let Some(path) = file.path {
                self.open_path(path);
            }
        }
        self.shortcuts(ctx);
        self.toolbar(ctx);
        if self.pending.is_none() && self.quick_open.visible() {
            if let Some(path) = self.quick_open.show(ctx) {
                self.open_path(path);
            }
            if !self.quick_open.visible() {
                self.editor_focus = true;
                ctx.request_discard("Quick Open closed");
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
            }
        }
        self.status(ctx);
        self.activity_rail(ctx);
        self.sidebar(ctx);
        self.terminal_panel(ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::EDITOR))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                if let Some((message, error)) = &self.notice {
                    let mut hide = false;
                    egui::Frame::new()
                        .fill(theme::SURFACE)
                        .inner_margin(egui::Margin::symmetric(10, 2))
                        .show(ui, |ui| {
                            ui.set_height(29.0);
                            ui.horizontal_centered(|ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(message).size(12.0).color(if *error {
                                            theme::AMBER
                                        } else {
                                            theme::ACCENT
                                        }),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(message);
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    hide = theme::button(
                                        ui,
                                        Icon::Close,
                                        "",
                                        false,
                                        "Dismiss notification",
                                    )
                                    .clicked()
                                });
                            })
                        });
                    if hide {
                        self.notice = None;
                    }
                }
                if self.documents.is_empty() {
                    self.welcome(ui);
                } else {
                    self.document_tabs(ui);
                    if let Some(path) = self.breadcrumbs(ui) {
                        self.open_path(path);
                    }
                    if let Some(index) = self.selected_index() {
                        let (before, current_and_after) = self.documents.split_at_mut(index);
                        let (current, after) = current_and_after.split_first_mut().unwrap();
                        let other_text: Vec<_> = before
                            .iter()
                            .chain(after.iter())
                            .filter(|doc| doc.language == current.language)
                            .map(|doc| doc.text.as_str())
                            .collect();
                        self.editor.show(
                            ui,
                            current,
                            &other_text,
                            std::mem::take(&mut self.editor_focus) && self.pending.is_none(),
                        );
                    }
                }
            });
        self.confirmation(ctx);
    }
}

fn tree(
    ui: &mut Ui,
    workspace: &mut Workspace,
    dir: &Path,
    selected: Option<&Path>,
    open: &mut Option<PathBuf>,
) {
    let entries = match workspace.entries(dir) {
        Ok(entries) => entries.to_vec(),
        Err(error) => {
            ui.label(RichText::new(error).color(theme::AMBER).size(12.0));
            return;
        }
    };
    if entries.is_empty() {
        ui.label(RichText::new("Empty folder").color(theme::DIM).size(12.0));
    }
    for entry in entries {
        let name = file_name(&entry.path);
        if entry.directory {
            egui::CollapsingHeader::new(RichText::new(&name).color(theme::TEXT))
                .id_salt(&entry.path)
                .show(ui, |ui| tree(ui, workspace, &entry.path, selected, open));
        } else {
            let (rect, response) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 25.0), Sense::click());
            let active = selected == Some(entry.path.as_path());
            ui.painter().rect_filled(
                rect,
                4,
                if active {
                    theme::SELECTED
                } else if response.hovered() {
                    theme::SURFACE
                } else {
                    Color32::TRANSPARENT
                },
            );
            let rect_tag = egui::Rect::from_center_size(
                rect.left_center() + Vec2::new(20.0, 0.0),
                Vec2::new(28.0, 17.0),
            );
            theme::language_tag(ui, rect_tag, Language::from_path(&entry.path));
            ui.painter().with_clip_rect(rect).text(
                rect.left_center() + Vec2::new(40.0, 0.0),
                Align2::LEFT_CENTER,
                name,
                FontId::proportional(13.0),
                theme::TEXT,
            );
            if response
                .on_hover_text(entry.path.display().to_string())
                .clicked()
            {
                *open = Some(entry.path);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_opens_file_arguments_with_spaces_and_unicode() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("نمونه component.TSX");
        let text = "export const Card = () => <div>PersStudio</div>;\n";
        fs::write(&file, text).unwrap();
        let studio = Studio::new(&Context::default(), [file.clone(), file.clone()]);
        assert_eq!(studio.documents.len(), 1);
        let document = &studio.documents[studio.selected_index().unwrap()];
        assert_eq!(document.name(), "نمونه component.TSX");
        assert_eq!(
            document.path.as_deref(),
            Some(fs::canonicalize(file).unwrap().as_path())
        );
        assert_eq!(document.language.name(), "TSX");
        assert_eq!(document.text, text);
    }
}
