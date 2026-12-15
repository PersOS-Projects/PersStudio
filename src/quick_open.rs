use std::{
    path::{Path, PathBuf},
    sync::mpsc,
};

use eframe::egui::{self, Align2, Context, Key, Modifiers, RichText, Vec2};

use crate::{theme, workspace::file_name};

const MAX_FILES: usize = 25_000;
const MAX_RESULTS: usize = 12;

struct File {
    path: PathBuf,
    label: String,
    name: String,
    searchable: String,
    open: bool,
}

impl File {
    fn new(path: PathBuf, root: Option<&Path>, open: bool) -> Self {
        let label = root
            .and_then(|root| path.strip_prefix(root).ok())
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let name = file_name(&path);
        let searchable = label.to_lowercase();
        Self {
            path,
            label,
            name,
            searchable,
            open,
        }
    }
}

#[derive(Default)]
pub struct QuickOpen {
    open: bool,
    focus: bool,
    query: String,
    files: Vec<File>,
    results: Vec<usize>,
    selected: usize,
    navigation: (bool, bool, bool),
    loading: Option<mpsc::Receiver<Vec<File>>>,
}

impl QuickOpen {
    pub fn visible(&self) -> bool {
        self.open
    }

    pub fn open(
        &mut self,
        root: Option<PathBuf>,
        paths: impl IntoIterator<Item = PathBuf>,
        ctx: &Context,
    ) {
        if self.open {
            return;
        }
        self.open = true;
        self.focus = true;
        self.query.clear();
        self.files = paths
            .into_iter()
            .map(|path| File::new(path, root.as_deref(), true))
            .collect();
        self.refresh();
        self.loading = root.map(|root| {
            let (sender, receiver) = mpsc::channel();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let walker = ignore::WalkBuilder::new(&root)
                    .hidden(false)
                    .filter_entry(|entry| entry.file_name() != ".git")
                    .build();
                let files = walker
                    .filter_map(Result::ok)
                    .filter(|entry| entry.file_type().is_some_and(|kind| kind.is_file()))
                    .take(MAX_FILES)
                    .map(|entry| File::new(entry.into_path(), Some(&root), false))
                    .collect();
                let _ = sender.send(files);
                ctx.request_repaint();
            });
            receiver
        });
    }

    fn refresh(&mut self) {
        let query = self.query.trim().replace('\\', "/").to_lowercase();
        let mut results: Vec<_> = self
            .files
            .iter()
            .enumerate()
            .filter_map(|(index, file)| {
                let mut score = match_score(&file.searchable, &query)?;
                if !query.is_empty() && file.name.to_lowercase().starts_with(&query) {
                    score /= 2;
                }
                Some((
                    (score, !file.open, file.label.len(), file.label.as_str()),
                    index,
                ))
            })
            .collect();
        results.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        self.results = results
            .into_iter()
            .take(MAX_RESULTS)
            .map(|(_, index)| index)
            .collect();
        self.selected = 0;
    }

    pub fn capture_keys(&mut self, ctx: &Context) {
        self.navigation = ctx.input_mut(|input| {
            (
                input.consume_key(Modifiers::NONE, Key::ArrowUp),
                input.consume_key(Modifiers::NONE, Key::ArrowDown),
                input.consume_key(Modifiers::NONE, Key::Enter),
            )
        });
    }

    pub fn show(&mut self, ctx: &Context) -> Option<PathBuf> {
        if !self.open {
            return None;
        }
        if let Some(receiver) = &self.loading
            && let Ok(files) = receiver.try_recv()
        {
            let open: std::collections::HashSet<_> =
                self.files.iter().map(|file| file.path.clone()).collect();
            self.files
                .extend(files.into_iter().filter(|file| !open.contains(&file.path)));
            self.loading = None;
            self.refresh();
        }
        let (up, down, enter) = std::mem::take(&mut self.navigation);
        let id = egui::Id::new("quick-open");
        let popup = egui::Modal::new(id)
            .area(
                egui::Modal::default_area(id)
                    .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 49.0))
                    .fade_in(false),
            )
            .backdrop_color(egui::Color32::from_black_alpha(48))
            .show(ctx, |ui| {
                let width = (ctx.content_rect().width() - 36.0).clamp(280.0, 560.0);
                ui.set_width(width);
                let input = ui.add_sized(
                    [width, 29.0],
                    egui::TextEdit::singleline(&mut self.query)
                        .hint_text("Open a file by name or path"),
                );
                if std::mem::take(&mut self.focus) {
                    input.request_focus();
                }
                if input.changed() {
                    self.refresh();
                }
                let count = self.results.len();
                if count == 0 {
                    ui.label(
                        RichText::new(if self.loading.is_some() {
                            "Reading workspace files…"
                        } else {
                            "No matching files"
                        })
                        .color(theme::MUTED),
                    );
                    return None;
                }
                if up {
                    self.selected = (self.selected + count - 1) % count;
                }
                if down {
                    self.selected = (self.selected + 1) % count;
                }
                let enter = enter
                    || (input.lost_focus() && ctx.input(|input| input.key_pressed(Key::Enter)));
                let mut picked =
                    enter.then(|| self.files[self.results[self.selected]].path.clone());
                for (line, &index) in self.results.iter().enumerate() {
                    let file = &self.files[index];
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::new(width, 25.0), egui::Sense::click());
                    if line == self.selected || response.hovered() {
                        ui.painter().rect_filled(rect, 3, theme::SELECTED);
                    }
                    let painter = ui.painter().with_clip_rect(rect);
                    painter.text(
                        rect.left_center() + Vec2::new(8.0, 0.0),
                        Align2::LEFT_CENTER,
                        &file.label,
                        egui::FontId::proportional(13.0),
                        theme::TEXT,
                    );
                    if response.on_hover_text(&file.label).clicked() {
                        picked = Some(file.path.clone());
                    }
                }
                picked
            });
        if popup.inner.is_some() || popup.should_close() {
            self.open = false;
            self.loading = None;
        }
        popup.inner
    }
}

fn match_score(path: &str, query: &str) -> Option<usize> {
    if let Some(start) = path.find(query) {
        return Some(start.min(100));
    }
    let mut previous = 0;
    let mut score = 100;
    let mut source = path.char_indices();
    for expected in query.chars() {
        let (index, _) = source.find(|&(_, actual)| actual == expected)?;
        score += index - previous;
        previous = index;
    }
    Some(score)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contiguous_paths_rank_above_fuzzy_and_unmatched_paths_are_hidden() {
        assert!(
            match_score("src/test.rs", "test").unwrap()
                < match_score("src/temp-st.rs", "test").unwrap()
        );
        assert_eq!(match_score("config/settings.php", "zz"), None);
    }
}
