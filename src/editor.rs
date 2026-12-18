use std::sync::Arc;

use eframe::egui::{
    self, Align2, Context, FontId, Key, Layout, Modifiers, RichText, ScrollArea, TextEdit, Ui,
    Vec2,
    text::{CCursor, CCursorRange, LayoutJob, TextFormat},
    text_edit::TextEditState,
};
use syntect::{
    highlighting::ThemeSet,
    parsing::{SyntaxReference, SyntaxSet},
    util::LinesWithEndings,
};

use crate::{
    editor_search::{Action, Search},
    language::{self, Language, Suggestion},
    minimap, theme,
    workspace::Document,
};

const PADDING: f32 = 12.0;

struct Highlighting {
    syntaxes: SyntaxSet,
    extra_syntaxes: SyntaxSet,
    theme: syntect::highlighting::Theme,
    cache: Option<(Language, String, Arc<egui::Galley>)>,
}

impl Default for Highlighting {
    fn default() -> Self {
        let mut themes = ThemeSet::load_defaults().themes;
        let mut syntaxes = SyntaxSet::load_defaults_newlines().into_builder();
        syntaxes.add(
            syntect::parsing::SyntaxDefinition::load_from_str(
                include_str!("syntaxes/TOML.sublime-syntax"),
                true,
                None,
            )
            .expect("bundled TOML syntax"),
        );
        Self {
            syntaxes: syntaxes.build(),
            extra_syntaxes: two_face::syntax::extra_newlines(),
            theme: themes
                .remove("base16-ocean.dark")
                .expect("bundled syntax theme"),
            cache: None,
        }
    }
}

impl Highlighting {
    fn grammar(&self, language: Language) -> (&SyntaxSet, Option<&SyntaxReference>) {
        match language {
            Language::Extra(extra) => (
                &self.extra_syntaxes,
                self.extra_syntaxes.find_syntax_by_name(extra.syntax()),
            ),
            _ => (
                &self.syntaxes,
                self.syntaxes.find_syntax_by_extension(language.extension()),
            ),
        }
    }

    fn layout(
        &mut self,
        ui: &Ui,
        text: &str,
        language: Language,
        format: &TextFormat,
    ) -> Arc<egui::Galley> {
        if let Some((cached_language, cached_text, galley)) = &self.cache
            && *cached_language == language
            && cached_text == text
        {
            return Arc::clone(galley);
        }
        let mut job = LayoutJob::default();
        let (syntaxes, syntax) = self.grammar(language);
        if let Some(syntax) =
            syntax.filter(|_| language != Language::Plain && text.len() <= 256 * 1024)
        {
            let mut highlighter = syntect::easy::HighlightLines::new(syntax, &self.theme);
            for line in LinesWithEndings::from(text) {
                match highlighter.highlight_line(line, syntaxes) {
                    Ok(spans) => {
                        for (style, part) in spans {
                            let mut token = format.clone();
                            let color = style.foreground;
                            token.color = egui::Color32::from_rgb(color.r, color.g, color.b);
                            job.append(part, 0.0, token);
                        }
                    }
                    Err(_) => job.append(line, 0.0, format.clone()),
                }
            }
        } else {
            job.append(text, 0.0, format.clone());
        }
        job.break_on_newline = true;
        let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
        self.cache = Some((language, text.to_owned(), Arc::clone(&galley)));
        galley
    }
}

pub struct Editor {
    highlighting: Highlighting,
    selected: usize,
    expanded: Option<(u64, usize)>,
    dismissed: Option<(u64, usize)>,
    previous: Option<(u64, usize)>,
    pub search: Search,
    pub show_minimap: bool,
    scroll_to: Option<(u64, f32)>,
    search_action: Option<Action>,
}

impl Default for Editor {
    fn default() -> Self {
        Self {
            highlighting: Highlighting::default(),
            selected: 0,
            expanded: None,
            dismissed: None,
            previous: None,
            search: Search::default(),
            show_minimap: true,
            scroll_to: None,
            search_action: None,
        }
    }
}

impl Editor {
    pub fn close_search(&mut self) {
        self.search_action = Some(self.search.close());
    }

    pub fn go_to_line(&mut self, document: &Document, line: usize) {
        if let Some(caret) = crate::editor_search::line_start(&document.text, line) {
            self.search.close();
            self.search_action = Some(Action::GoTo(caret));
        }
    }

    pub fn show(&mut self, ui: &mut Ui, document: &mut Document, other_text: &[&str], focus: bool) {
        let id = egui::Id::new(("editor", document.id));
        if focus && !self.search.visible() {
            ui.memory_mut(|memory| memory.request_focus(id));
        }
        let mut jump = None;
        let action = self
            .search_action
            .take()
            .or_else(|| self.search.show(ui, document));
        if let Some(action) = action {
            match action {
                Action::Jump(caret) => jump = Some(caret),
                Action::GoTo(caret) => {
                    set_selection(ui.ctx(), id, caret..caret);
                    jump = Some(caret);
                }
                Action::Replace { text, chars } => {
                    let mut state = TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
                    let previous = state.cursor.char_range().unwrap_or_default();
                    let mut undo = state.undoer();
                    undo.add_undo(&(previous, document.text.clone()));
                    document.text = text;
                    let selection = cursor_range(chars.clone());
                    undo.add_undo(&(selection, document.text.clone()));
                    state.set_undoer(undo);
                    state.cursor.set_char_range(Some(selection));
                    state.store(ui.ctx(), id);
                    jump = Some(chars.start);
                }
                Action::Close(selection) => {
                    if let Some(selection) = selection {
                        jump = Some(selection.start);
                        set_selection(ui.ctx(), id, selection);
                    } else {
                        ui.memory_mut(|memory| memory.request_focus(id));
                    }
                }
            }
        }
        let width = ui.available_width();
        let height = ui.available_height();
        let show_minimap = self.show_minimap && width >= 340.0;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let code_width = if show_minimap {
                width - minimap::WIDTH
            } else {
                width
            };
            let view = ui
                .allocate_ui_with_layout(
                    Vec2::new(code_width, height),
                    Layout::top_down(egui::Align::Min),
                    |ui| self.code(ui, document, other_text, jump),
                )
                .inner;
            if show_minimap
                && let Some(offset) = minimap::show(
                    ui,
                    &view.inner,
                    view.inner_rect.height(),
                    view.content_size.y,
                    view.state.offset.y,
                )
            {
                self.scroll_to = Some((document.id, offset));
                ui.ctx().request_repaint();
            }
        });
    }

    fn code(
        &mut self,
        ui: &mut Ui,
        document: &mut Document,
        other_text: &[&str],
        jump: Option<usize>,
    ) -> egui::scroll_area::ScrollAreaOutput<Arc<egui::Galley>> {
        let id = egui::Id::new(("editor", document.id));
        if ui.memory(|memory| memory.has_focus(id)) {
            self.handle_keys(ui.ctx(), id, document, other_text);
        }
        let language = document.language;
        let font = FontId::monospace(15.0);
        let line_height = ui.fonts_mut(|fonts| fonts.row_height(&font)) + 5.0;
        let format = TextFormat {
            font_id: font.clone(),
            color: theme::TEXT,
            line_height: Some(line_height),
            ..Default::default()
        };
        let line_count = document.text.bytes().filter(|&byte| byte == b'\n').count() + 1;
        let gutter_width = 44.0 + line_count.ilog10() as f32 * 8.0;
        let height = ui.available_height();
        let width = ui.available_width();
        let previous_line_column = document.line_column;
        let mut popup = None;
        let mut scrolling = ScrollArea::both().id_salt(id).auto_shrink([false, false]);
        if let Some((scroll_document, offset)) = self.scroll_to.take()
            && scroll_document == document.id
        {
            scrolling = scrolling.vertical_scroll_offset(offset);
        }
        let view = scrolling.show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.horizontal_top(|ui| {
                let (gutter, _) = ui.allocate_exact_size(
                    Vec2::new(
                        gutter_width,
                        height.max(PADDING * 2.0 + line_count as f32 * line_height),
                    ),
                    egui::Sense::hover(),
                );
                let mut layouter = |ui: &Ui, buffer: &dyn egui::TextBuffer, _: f32| {
                    self.highlighting
                        .layout(ui, buffer.as_str(), language, &format)
                };
                let line_background = ui.painter().add(egui::Shape::Noop);
                let output = TextEdit::multiline(&mut document.text)
                    .id(id)
                    .code_editor()
                    .cursor_at_end(false)
                    .frame(false)
                    .lock_focus(true)
                    .margin(egui::Margin::symmetric(PADDING as i8, PADDING as i8))
                    .desired_width((width - gutter_width - PADDING * 2.0 - 8.0).max(64.0))
                    .desired_rows(((height - PADDING * 2.0) / line_height).max(1.0) as usize)
                    .font(font.clone())
                    .layouter(&mut layouter)
                    .show(ui);
                if let Some(caret) = jump {
                    let target = output
                        .galley
                        .pos_from_cursor(CCursor::new(caret))
                        .translate(output.galley_pos.to_vec2());
                    ui.scroll_to_rect(target.expand(6.0), Some(egui::Align::Center));
                }
                if let Some(range) = output.cursor_range {
                    let caret = range.primary.index;
                    let before = &document.text[..language::byte_index(&document.text, caret)];
                    let line = before.bytes().filter(|&byte| byte == b'\n').count() + 1;
                    let column = before
                        .rsplit('\n')
                        .next()
                        .unwrap_or_default()
                        .chars()
                        .count()
                        + 1;
                    document.line_column = (line, column);
                    if output.response.has_focus() {
                        let cursor = output
                            .galley
                            .pos_from_cursor(range.primary)
                            .translate(output.galley_pos.to_vec2());
                        if jump.is_none()
                            && previous_line_column != document.line_column
                            && !ui.clip_rect().contains_rect(cursor.expand(7.0))
                        {
                            ui.scroll_to_rect(cursor.expand(12.0), None);
                        }
                        if !self.search.visible()
                            && range.is_empty()
                            && ui.clip_rect().contains(cursor.center())
                        {
                            popup = Some((caret, cursor.left_bottom()));
                        }
                    }
                    if output.response.changed() {
                        self.selected = 0;
                        self.dismissed = None;
                    }
                }
                let painter = ui.painter();
                let active_row = output
                    .galley
                    .rows
                    .get(document.line_column.0.saturating_sub(1));
                if let Some(row) = active_row {
                    let y = output.galley_pos.y + row.pos.y;
                    let background = egui::Rect::from_min_max(
                        egui::pos2(gutter.right() + 1.0, y),
                        egui::pos2(ui.clip_rect().right(), y + row.size.y),
                    );
                    painter.set(
                        line_background,
                        egui::Shape::rect_filled(
                            background,
                            0,
                            theme::SURFACE.gamma_multiply(0.55),
                        ),
                    );
                }
                self.search
                    .paint(painter, document, &output.galley, output.galley_pos);
                painter.rect_filled(gutter, 0, theme::SIDEBAR);
                painter.line_segment(
                    [gutter.right_top(), gutter.right_bottom()],
                    egui::Stroke::new(1.0_f32, theme::LINE),
                );
                let start_y = output.galley_pos.y;
                let first = ((ui.clip_rect().top() - start_y) / line_height)
                    .floor()
                    .max(0.0) as usize;
                let last = ((ui.clip_rect().bottom() - start_y) / line_height)
                    .ceil()
                    .max(0.0) as usize;
                for index in first..last.min(line_count) {
                    if let Some(row) = output.galley.rows.get(index) {
                        let code =
                            painter.with_clip_rect(ui.clip_rect().with_min_x(gutter.right() + 1.0));
                        let mut columns = 0;
                        for glyph in row
                            .glyphs
                            .iter()
                            .take_while(|glyph| matches!(glyph.chr, ' ' | '\t'))
                        {
                            columns += if glyph.chr == '\t' {
                                4 - columns % 4
                            } else {
                                1
                            };
                            if columns % 4 == 0 {
                                let x = output.galley_pos.x
                                    + row.pos.x
                                    + glyph.pos.x
                                    + glyph.advance_width;
                                let y = output.galley_pos.y + row.pos.y;
                                code.line_segment(
                                    [egui::pos2(x, y), egui::pos2(x, y + row.size.y)],
                                    egui::Stroke::new(1.0_f32, theme::LINE.gamma_multiply(0.66)),
                                );
                            }
                        }
                    }
                    let pos = egui::pos2(
                        gutter.right() - 13.0,
                        start_y + (index as f32 + 0.5) * line_height,
                    );
                    let color = if index + 1 == document.line_column.0 {
                        theme::ACCENT
                    } else {
                        theme::DIM
                    };
                    painter.text(
                        pos,
                        Align2::RIGHT_CENTER,
                        (index + 1).to_string(),
                        FontId::monospace(12.0),
                        color,
                    );
                }
                output.galley
            })
            .inner
        });
        if let Some((caret, position)) = popup {
            self.show_completion(ui.ctx(), id, document, other_text, caret, position);
        }
        view
    }

    fn handle_keys(
        &mut self,
        ctx: &Context,
        id: egui::Id,
        document: &mut Document,
        other_text: &[&str],
    ) {
        let Some(mut state) = TextEdit::load_state(ctx, id) else {
            return;
        };
        let Some(cursor) = state.cursor.char_range() else {
            return;
        };
        // Tab is claimed by the editor; consume it before TextEdit's own indentation.
        let (backtab, tab, manual) = ctx.input_mut(|input| {
            (
                input.consume_key(Modifiers::SHIFT, Key::Tab),
                input.consume_key(Modifiers::NONE, Key::Tab),
                input.consume_key(Modifiers::CTRL, Key::Space),
            )
        });
        let anchor = (document.id, cursor.primary.index);
        if manual {
            self.expanded = Some(anchor);
            self.dismissed = None;
        }
        let (word, prefix) = language::prefix_at(&document.text, cursor.primary.index);
        let options = if cursor.is_empty() && self.visible(anchor, prefix) {
            self.candidates(document, other_text, prefix)
        } else {
            Vec::new()
        };
        if !options.is_empty() {
            self.selected = self.selected.min(options.len() - 1);
            if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::ArrowDown)) {
                self.selected = (self.selected + 1) % options.len();
            }
            if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::ArrowUp)) {
                self.selected = (self.selected + options.len() - 1) % options.len();
            }
            if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape)) {
                self.dismissed = Some(anchor);
            }
            if tab && self.dismissed != Some(anchor) {
                let candidate = &options[self.selected];
                let (label, snippet) = (candidate.label.to_owned(), candidate.snippet);
                let mut undo = state.undoer();
                undo.add_undo(&(cursor, document.text.clone()));
                let caret = language::apply_suggestion(&mut document.text, word, &label, snippet);
                self.set_caret(ctx, id, document, &mut state, undo, caret);
                return;
            }
        }
        let enter = cursor.is_empty()
            && ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter));
        if tab || backtab || enter {
            let range = cursor.as_sorted_char_range();
            let from = language::byte_index(&document.text, range.start);
            let to = language::byte_index(&document.text, range.end);
            let line_start = document.text[..from]
                .rfind('\n')
                .map_or(0, |index| index + 1);
            let mut undo = state.undoer();
            undo.add_undo(&(cursor, document.text.clone()));
            let caret = if backtab {
                let leading = &document.text[line_start..];
                let count = if leading.starts_with('\t') {
                    1
                } else {
                    leading.bytes().take(4).take_while(|&ch| ch == b' ').count()
                };
                document
                    .text
                    .replace_range(line_start..line_start + count, "");
                range.start.saturating_sub(count.min(from - line_start))
            } else if enter {
                let before = &document.text[line_start..from];
                let mut indent: String = before
                    .chars()
                    .take_while(|ch| matches!(ch, ' ' | '\t'))
                    .collect();
                if before.trim_end().ends_with('{')
                    || (document.language == Language::Python && before.trim_end().ends_with(':'))
                {
                    indent.push_str("    ");
                }
                document
                    .text
                    .replace_range(from..to, &format!("\n{indent}"));
                range.start + indent.len() + 1
            } else {
                let col = document.text[line_start..from].chars().count();
                let spaces = 4 - col % 4;
                document.text.replace_range(from..to, &" ".repeat(spaces));
                range.start + spaces
            };
            self.set_caret(ctx, id, document, &mut state, undo, caret);
        }
    }

    fn candidates<'a>(
        &self,
        document: &'a Document,
        other_text: &[&'a str],
        prefix: &str,
    ) -> Vec<Suggestion<'a>> {
        language::suggestions(
            document.language,
            std::iter::once(document.text.as_str()).chain(other_text.iter().copied()),
            prefix,
        )
    }

    fn visible(&self, anchor: (u64, usize), prefix: &str) -> bool {
        self.dismissed != Some(anchor)
            && (prefix.chars().count() >= 2 || self.expanded == Some(anchor))
    }

    fn set_caret(
        &mut self,
        ctx: &Context,
        id: egui::Id,
        document: &Document,
        state: &mut TextEditState,
        mut undo: egui::util::undoer::Undoer<(CCursorRange, String)>,
        caret: usize,
    ) {
        let selection = CCursorRange::one(CCursor::new(caret));
        undo.add_undo(&(selection, document.text.clone()));
        state.set_undoer(undo);
        state.cursor.set_char_range(Some(selection));
        state.clone().store(ctx, id);
        self.dismissed = Some((document.id, caret));
        self.expanded = None;
        self.selected = 0;
    }

    fn show_completion(
        &mut self,
        ctx: &Context,
        id: egui::Id,
        document: &mut Document,
        other_text: &[&str],
        caret: usize,
        position: egui::Pos2,
    ) {
        let anchor = (document.id, caret);
        if self.previous != Some(anchor) {
            self.selected = 0;
            self.previous = Some(anchor);
        }
        let (range, prefix) = language::prefix_at(&document.text, caret);
        if !self.visible(anchor, prefix) {
            return;
        }
        let options = self.candidates(document, other_text, prefix);
        if options.is_empty() {
            return;
        }
        self.selected = self.selected.min(options.len() - 1);
        let viewport = ctx.content_rect();
        let estimated_height = 30.0 + options.len() as f32 * 26.0;
        let x = position.x.min(viewport.right() - 272.0);
        let y = if position.y + estimated_height <= viewport.bottom() - 22.0 {
            position.y + 3.0
        } else {
            position.y - estimated_height - 25.0
        };
        let mut picked = None;
        egui::Area::new(egui::Id::new("editor-completions"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(x, y))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style())
                    .fill(theme::HEADER)
                    .stroke(egui::Stroke::new(1.0_f32, theme::LINE))
                    .show(ui, |ui| {
                        ui.set_width(245.0);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        for (index, entry) in options.iter().enumerate() {
                            let (rect, response) = ui
                                .allocate_exact_size(Vec2::new(245.0, 24.0), egui::Sense::click());
                            if index == self.selected || response.hovered() {
                                ui.painter().rect_filled(rect, 4, theme::SELECTED);
                            }
                            ui.painter().text(
                                rect.left_center() + Vec2::new(8.0, 0.0),
                                Align2::LEFT_CENTER,
                                entry.label,
                                FontId::monospace(13.0),
                                theme::TEXT,
                            );
                            ui.painter().text(
                                rect.right_center() - Vec2::new(8.0, 0.0),
                                Align2::RIGHT_CENTER,
                                if entry.snippet.is_some() {
                                    "snippet"
                                } else {
                                    "word"
                                },
                                FontId::proportional(11.0),
                                theme::MUTED,
                            );
                            if response.clicked() {
                                picked = Some((entry.label.to_owned(), entry.snippet));
                            }
                        }
                        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new("↑ ↓ Select   Tab Insert")
                                    .size(11.0)
                                    .color(theme::MUTED),
                            )
                        });
                    });
            });
        if let Some((label, snippet)) = picked
            && let Some(mut state) = TextEdit::load_state(ctx, id)
        {
            let mut undo = state.undoer();
            undo.add_undo(&(
                CCursorRange::one(CCursor::new(caret)),
                document.text.clone(),
            ));
            let caret = language::apply_suggestion(&mut document.text, range, &label, snippet);
            self.set_caret(ctx, id, document, &mut state, undo, caret);
            ctx.memory_mut(|memory| memory.request_focus(id));
            ctx.request_repaint();
        }
    }
}

fn cursor_range(chars: std::ops::Range<usize>) -> CCursorRange {
    CCursorRange::two(CCursor::new(chars.start), CCursor::new(chars.end))
}

fn set_selection(ctx: &Context, id: egui::Id, chars: std::ops::Range<usize>) {
    let mut state = TextEdit::load_state(ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(cursor_range(chars)));
    state.store(ctx, id);
    ctx.memory_mut(|memory| memory.request_focus(id));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_languages_have_working_syntax_grammars() {
        let highlighting = Highlighting::default();
        for language in Language::all().filter(|&language| language != Language::Plain) {
            let (syntaxes, syntax) = highlighting.grammar(language);
            let syntax = syntax.unwrap_or_else(|| panic!("missing {} grammar", language.name()));
            let mut parser = syntect::easy::HighlightLines::new(syntax, &highlighting.theme);
            let mut colors = std::collections::BTreeSet::new();
            let sample = match language.name() {
                "JSON" => "{\"enabled\": true}\n",
                "YAML" => "enabled: true\n",
                "TOML" => "enabled = true\n",
                "Properties" => "server-port=25565\n",
                "Markdown" => "# Example\n\nNormal and **bold**\n",
                _ => language.starter(),
            };
            for line in LinesWithEndings::from(sample) {
                let tokens = parser
                    .highlight_line(line, syntaxes)
                    .unwrap_or_else(|error| panic!("{}: {error}", language.name()));
                colors.extend(tokens.into_iter().map(|(style, _)| {
                    let color = style.foreground;
                    (color.r, color.g, color.b)
                }));
            }
            assert!(
                colors.len() > 1,
                "{} did not apply any syntax colors",
                language.name()
            );
        }
    }
}
