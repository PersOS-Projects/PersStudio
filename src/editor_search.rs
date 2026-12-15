use std::ops::Range;

use eframe::egui::{
    self, Align, Button, Color32, Key, Layout, Modifiers, RichText, Stroke, TextEdit, Ui,
};
use regex::{Regex, RegexBuilder};

use crate::{
    theme::{self, Icon},
    workspace::Document,
};

const MAX_HITS: usize = 100_000;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Find,
    Replace,
    GoTo,
}

#[derive(Clone, Default, PartialEq, Eq)]
struct Query {
    text: String,
    case_sensitive: bool,
    regex: bool,
}

impl Query {
    fn compile(&self) -> Result<Option<Regex>, regex::Error> {
        if self.text.is_empty() {
            return Ok(None);
        }
        let expression = if self.regex {
            self.text.clone()
        } else {
            regex::escape(&self.text)
        };
        RegexBuilder::new(&expression)
            .case_insensitive(!self.case_sensitive)
            .build()
            .map(Some)
    }
}

struct Hit {
    bytes: Range<usize>,
    chars: Range<usize>,
}

struct Results {
    source: String,
    query: Query,
    pattern: Result<Option<Regex>, regex::Error>,
    hits: Vec<Hit>,
    truncated: bool,
}

impl Results {
    fn new(source: &str, query: &Query) -> Self {
        let pattern = query.compile();
        let mut hits = Vec::new();
        let mut truncated = false;
        if let Ok(Some(pattern)) = &pattern {
            let (mut previous_byte, mut previous_char) = (0, 0);
            for found in pattern.find_iter(source) {
                if hits.len() == MAX_HITS {
                    truncated = true;
                    break;
                }
                let start = previous_char + source[previous_byte..found.start()].chars().count();
                let end = start + found.as_str().chars().count();
                hits.push(Hit {
                    bytes: found.range(),
                    chars: start..end,
                });
                previous_byte = found.end();
                previous_char = end;
            }
        }
        Self {
            source: source.to_owned(),
            query: query.clone(),
            pattern,
            hits,
            truncated,
        }
    }
}

#[derive(Default)]
pub struct Search {
    panel: Option<Panel>,
    query: Query,
    replacement: String,
    destination: String,
    destination_invalid: bool,
    document: Option<u64>,
    results: Option<Results>,
    active: usize,
    resume_at: Option<usize>,
    focus: bool,
}

pub enum Action {
    Jump(usize),
    GoTo(usize),
    Replace { text: String, chars: Range<usize> },
    Close(Option<Range<usize>>),
}

impl Search {
    pub fn open(&mut self, panel: Panel) {
        self.panel = Some(panel);
        self.focus = true;
        self.destination_invalid = false;
    }

    pub fn visible(&self) -> bool {
        self.panel.is_some()
    }

    pub fn show(&mut self, ui: &mut Ui, document: &Document) -> Option<Action> {
        let panel = self.panel?;
        if panel != Panel::GoTo {
            self.update_results(document);
        }
        let mut action = None;
        egui::Frame::new()
            .fill(theme::HEADER)
            .inner_margin(egui::Margin::symmetric(10, 4))
            .show(ui, |ui| {
                ui.set_height(if panel == Panel::Replace { 65.0 } else { 29.0 });
                ui.horizontal(|ui| {
                    if panel == Panel::GoTo {
                        ui.label("Go to Line");
                        let focus = std::mem::take(&mut self.focus);
                        if focus {
                            self.destination = document.line_column.0.to_string();
                        }
                        let input = ui.add(
                            TextEdit::singleline(&mut self.destination)
                                .hint_text("Line number")
                                .desired_width(98.0),
                        );
                        if focus {
                            focus_all(ui, &input, &self.destination);
                        }
                        let enter = input.lost_focus()
                            && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter));
                        if ui.button("Go").clicked() || enter {
                            if let Some(position) = self
                                .destination
                                .trim()
                                .parse::<usize>()
                                .ok()
                                .and_then(|line| line_start(&document.text, line))
                            {
                                self.panel = None;
                                action = Some(Action::GoTo(position));
                            } else {
                                self.destination_invalid = true;
                                input.request_focus();
                            }
                        }
                        if self.destination_invalid {
                            ui.label(
                                RichText::new("Enter a line in this file").color(theme::AMBER),
                            );
                        }
                    } else {
                        let input = ui.add(
                            TextEdit::singleline(&mut self.query.text)
                                .hint_text("Find in this file")
                                .desired_width(ui.available_width().clamp(72.0, 210.0) * 0.76),
                        );
                        if std::mem::take(&mut self.focus) {
                            focus_all(ui, &input, &self.query.text);
                        }
                        let case = ui
                            .selectable_label(self.query.case_sensitive, "Aa")
                            .on_hover_text("Match case");
                        let regex = ui
                            .selectable_label(self.query.regex, RichText::new(".*").monospace())
                            .on_hover_text("Regular expression");
                        self.query.case_sensitive ^= case.clicked();
                        self.query.regex ^= regex.clicked();
                        if case.clicked() || regex.clicked() {
                            input.request_focus();
                        }
                        if input.changed() || case.clicked() || regex.clicked() {
                            self.update_results(document);
                            action = self.current_hit().map(|hit| Action::Jump(hit.chars.start));
                        }
                        let previous =
                            theme::button(ui, Icon::Up, "", false, "Previous match (Shift+F3)")
                                .clicked();
                        let next =
                            theme::button(ui, Icon::Down, "", false, "Next match (F3)").clicked();
                        let enter =
                            input.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
                        let enter_back = enter && ui.input(|input| input.modifiers.shift);
                        let shortcut_back =
                            ui.input_mut(|input| input.consume_key(Modifiers::SHIFT, Key::F3));
                        let shortcut_next =
                            ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::F3));
                        if previous || next || enter || shortcut_back || shortcut_next {
                            action = self.step(previous || enter_back || shortcut_back);
                            input.request_focus();
                        }
                        if let Some(results) = &self.results {
                            if let Err(error) = &results.pattern {
                                ui.label(RichText::new("Invalid regex").color(theme::AMBER))
                                    .on_hover_text(error.to_string());
                            } else if results.hits.is_empty() && !self.query.text.is_empty() {
                                ui.label(RichText::new("No matches").color(theme::MUTED));
                            } else if !results.hits.is_empty() {
                                let suffix = if results.truncated { "+" } else { "" };
                                ui.label(
                                    RichText::new(format!(
                                        "{} / {}{suffix}",
                                        self.active + 1,
                                        results.hits.len()
                                    ))
                                    .color(theme::MUTED),
                                );
                            }
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::button(ui, Icon::Close, "", false, "Close search (Esc)").clicked()
                        {
                            action = Some(self.close());
                        }
                    });
                });
                if self.panel == Some(Panel::Replace) {
                    ui.horizontal(|ui| {
                        let input = ui.add(
                            TextEdit::singleline(&mut self.replacement)
                                .hint_text("Replace with")
                                .desired_width(ui.available_width().clamp(72.0, 210.0) * 0.76),
                        );
                        let enabled = self.current_hit().is_some();
                        let replace = ui.add_enabled(enabled, Button::new("Replace")).clicked()
                            || (input.lost_focus()
                                && ui.input(|input| input.key_pressed(Key::Enter)));
                        let all = ui
                            .add_enabled(enabled, Button::new("Replace All"))
                            .clicked();
                        if all || replace {
                            action = self.apply(&document.text, all);
                            if !all {
                                if let Some(Action::Replace { chars, .. }) = &action {
                                    self.resume_at = self.current_hit().map(|hit| {
                                        if hit.chars.is_empty() && chars.is_empty() {
                                            chars.end + 1
                                        } else {
                                            chars.end
                                        }
                                    });
                                }
                                input.request_focus();
                            }
                        }
                    });
                }
            });
        theme::rule(ui);
        action
    }

    fn update_results(&mut self, document: &Document) {
        let different_file = self.document != Some(document.id);
        let changed_query = self
            .results
            .as_ref()
            .is_none_or(|results| results.query != self.query);
        if different_file
            || changed_query
            || self.resume_at.is_some()
            || self
                .results
                .as_ref()
                .is_some_and(|results| results.source != document.text)
        {
            let results = Results::new(&document.text, &self.query);
            let resume_at = self.resume_at.take();
            let start = if different_file || changed_query {
                Some(
                    line_start(&document.text, document.line_column.0).unwrap_or_default()
                        + document.line_column.1.saturating_sub(1),
                )
            } else {
                resume_at
            };
            self.active = if let Some(start) = start {
                let next = results.hits.partition_point(|hit| hit.chars.start < start);
                if next == results.hits.len() { 0 } else { next }
            } else {
                self.active.min(results.hits.len().saturating_sub(1))
            };
            self.document = Some(document.id);
            self.results = Some(results);
        }
    }

    fn current_hit(&self) -> Option<&Hit> {
        self.results.as_ref()?.hits.get(self.active)
    }

    fn step(&mut self, backwards: bool) -> Option<Action> {
        let count = self.results.as_ref()?.hits.len();
        if count == 0 {
            return None;
        }
        self.active = if backwards {
            (self.active + count - 1) % count
        } else {
            (self.active + 1) % count
        };
        self.current_hit().map(|hit| Action::Jump(hit.chars.start))
    }

    fn apply(&self, source: &str, all: bool) -> Option<Action> {
        let hit = self.current_hit()?;
        let pattern = self.results.as_ref()?.pattern.as_ref().ok()?.as_ref()?;
        let (text, start, end) = if all {
            let text = if self.query.regex {
                pattern.replace_all(source, self.replacement.as_str())
            } else {
                pattern.replace_all(source, regex::NoExpand(&self.replacement))
            }
            .into_owned();
            (text, 0, 0)
        } else {
            let mut replacement = self.replacement.clone();
            if self.query.regex {
                replacement.clear();
                pattern
                    .captures_at(source, hit.bytes.start)?
                    .expand(&self.replacement, &mut replacement);
            }
            let mut text = source.to_owned();
            text.replace_range(hit.bytes.clone(), &replacement);
            (
                text,
                hit.chars.start,
                hit.chars.start + replacement.chars().count(),
            )
        };
        Some(Action::Replace {
            text,
            chars: start..end,
        })
    }

    pub fn close(&mut self) -> Action {
        let previous = self.panel.take();
        Action::Close(if previous.is_some_and(|panel| panel != Panel::GoTo) {
            self.current_hit().map(|hit| hit.chars.clone())
        } else {
            None
        })
    }

    pub fn paint(
        &mut self,
        painter: &egui::Painter,
        document: &Document,
        galley: &egui::Galley,
        origin: egui::Pos2,
    ) {
        if !matches!(self.panel, Some(Panel::Find | Panel::Replace)) {
            return;
        }
        self.update_results(document);
        let Some(results) = &self.results else { return };
        if results.hits.is_empty() {
            return;
        }
        let clip = painter.clip_rect();
        let first = galley
            .rows
            .partition_point(|row| row.pos.y + row.size.y < clip.top() - origin.y);
        let mut start = galley.rows[..first]
            .iter()
            .map(|row| row.char_count_including_newline())
            .sum::<usize>();
        let mut index = results.hits.partition_point(|hit| hit.chars.end < start);
        for row in &galley.rows[first..] {
            if row.pos.y + origin.y > clip.bottom() {
                break;
            }
            let end = start + row.char_count_excluding_newline();
            while let Some(hit) = results.hits.get(index).filter(|hit| hit.chars.start <= end) {
                let before = row.x_offset(hit.chars.start.saturating_sub(start));
                let after = row.x_offset(hit.chars.end.min(end).saturating_sub(start));
                let rect = egui::Rect::from_min_size(
                    origin + row.pos.to_vec2() + egui::vec2(before, 1.0),
                    egui::vec2((after - before).max(3.0), (row.size.y - 2.0).max(2.0)),
                );
                if index == self.active {
                    painter.rect_stroke(
                        rect,
                        2,
                        Stroke::new(1.0_f32, theme::AMBER),
                        egui::StrokeKind::Inside,
                    );
                } else {
                    painter.rect_filled(
                        rect,
                        2,
                        Color32::from_rgba_unmultiplied(241, 196, 128, 30),
                    );
                }
                if hit.chars.end > end {
                    break;
                }
                index += 1;
            }
            start = end + usize::from(row.ends_with_newline);
        }
    }
}

fn focus_all(ui: &Ui, response: &egui::Response, text: &str) {
    use egui::text::{CCursor, CCursorRange};
    response.request_focus();
    if let Some(mut state) = TextEdit::load_state(ui.ctx(), response.id) {
        state.cursor.set_char_range(Some(CCursorRange::two(
            CCursor::new(0),
            CCursor::new(text.chars().count()),
        )));
        state.store(ui.ctx(), response.id);
    }
}

pub(crate) fn line_start(text: &str, line: usize) -> Option<usize> {
    if line == 0 {
        return None;
    }
    let mut offset = 0;
    for (index, row) in text.split('\n').enumerate() {
        if index + 1 == line {
            return Some(offset);
        }
        offset += row.chars().count() + 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_search_is_case_insensitive_and_preserves_dollars_on_replace() {
        let mut doc = Document::new(1, crate::language::Language::Plain);
        doc.text = "ÉLAN élan e.lan".to_owned();
        let mut search = Search::default();
        search.query.text = "élan".to_owned();
        search.replacement = "$0".to_owned();
        search.update_results(&doc);
        assert_eq!(search.results.as_ref().unwrap().hits.len(), 2);
        assert_eq!(search.results.as_ref().unwrap().hits[1].chars, 5..9);
        let Some(Action::Replace { text, .. }) = search.apply(&doc.text, true) else {
            panic!("expected a replacement")
        };
        assert_eq!(text, "$0 $0 e.lan");
    }

    #[test]
    fn regex_capture_replacement_and_unicode_line_navigation() {
        let mut doc = Document::new(1, crate::language::Language::Plain);
        doc.text = "α=12\nβ=34\n".to_owned();
        let mut search = Search::default();
        search.query.text = r"=(\d+)".to_owned();
        search.query.regex = true;
        search.replacement = "[$1]".to_owned();
        search.update_results(&doc);
        let Some(Action::Replace { text, chars }) = search.apply(&doc.text, false) else {
            panic!("expected a replacement")
        };
        assert_eq!(text, "α[12]\nβ=34\n");
        assert_eq!(chars, 1..5);
        assert_eq!(line_start(&doc.text, 2), Some(5));
        assert_eq!(line_start(&doc.text, 3), Some(10));
        assert_eq!(line_start(&doc.text, 4), None);
    }
}
