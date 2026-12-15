use eframe::egui::{self, Color32, CursorIcon, Galley, Rect, Sense, Stroke, Ui, Vec2};

use crate::theme;

pub const WIDTH: f32 = 106.0;

pub fn show(ui: &mut Ui, galley: &Galley, viewport: f32, content: f32, offset: f32) -> Option<f32> {
    let (response, painter) = ui.allocate_painter(
        Vec2::new(WIDTH, ui.available_height()),
        Sense::click_and_drag(),
    );
    let rect = response.rect;
    painter.rect_filled(rect, 0, theme::SIDEBAR);
    painter.line_segment(
        [rect.left_top(), rect.left_bottom()],
        Stroke::new(1.0_f32, theme::LINE),
    );
    if galley.rows.is_empty() || rect.height() <= 16.0 {
        return None;
    }

    let map = rect.shrink2(Vec2::new(7.0, 7.0));
    let line_step = (map.height() / galley.rows.len() as f32).min(3.0);
    let stride = (2.0 / line_step).ceil().max(1.0) as usize;
    let map_height = line_step * galley.rows.len() as f32;
    let visible_height = (map_height * viewport / content.max(1.0)).clamp(0.0, map_height);
    let max_scroll = (content - viewport).max(0.0);
    let travel = (map_height - visible_height).max(0.0);
    let top = if max_scroll > 0.0 {
        map.top() + offset / max_scroll * travel
    } else {
        map.top()
    };
    let viewport_rect = Rect::from_min_size(
        egui::pos2(map.left(), top),
        Vec2::new(map.width(), visible_height),
    );
    if max_scroll > 0.0 {
        painter.rect_filled(viewport_rect, 3, theme::SELECTED.gamma_multiply(0.74));
        painter.rect_stroke(
            viewport_rect,
            3,
            Stroke::new(1.0_f32, theme::LINE),
            egui::StrokeKind::Inside,
        );
    }

    for (index, row) in galley.rows.iter().enumerate().step_by(stride) {
        let y = map.top() + index as f32 * line_step + 1.0;
        let mut segment: Option<(f32, f32, Color32)> = None;
        let paint_segment = |(start, end, color)| {
            painter.line_segment(
                [egui::pos2(start, y), egui::pos2(end, y)],
                Stroke::new(1.1_f32, color),
            );
        };
        for glyph in &row.glyphs {
            let start = map.left() + glyph.pos.x * 0.16;
            if start >= map.right() {
                break;
            }
            if glyph.chr.is_whitespace() {
                if let Some(segment) = segment.take() {
                    paint_segment(segment);
                }
                continue;
            }
            let end = (start + (glyph.advance_width * 0.16).max(1.0)).min(map.right());
            let color = row
                .visuals
                .mesh
                .vertices
                .get(glyph.first_vertex as usize)
                .map_or(theme::MUTED, |vertex| vertex.color)
                .gamma_multiply(0.72);
            if let Some((_, last_end, last_color)) = &mut segment
                && *last_color == color
                && start <= *last_end + 0.6
            {
                *last_end = end;
            } else {
                if let Some(segment) = segment {
                    paint_segment(segment);
                }
                segment = Some((start, end, color));
            }
        }
        if let Some(segment) = segment {
            paint_segment(segment);
        }
    }

    if max_scroll > 0.0 && travel > 0.0 {
        let response = response
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Click or drag to scroll the editor");
        if (response.clicked() || response.dragged())
            && let Some(cursor) = response.interact_pointer_pos()
        {
            return Some(
                ((cursor.y - map.top() - visible_height / 2.0) / travel).clamp(0.0, 1.0)
                    * max_scroll,
            );
        }
    }
    None
}
