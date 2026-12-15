use eframe::egui::{
    self, Align2, Button, Color32, Context, FontId, Pos2, Rect, Response, RichText, Sense, Shape,
    Stroke, Ui, Vec2,
};

pub const BASE: Color32 = Color32::from_rgb(15, 21, 22);
pub const HEADER: Color32 = Color32::from_rgb(22, 30, 30);
pub const SIDEBAR: Color32 = Color32::from_rgb(19, 27, 27);
pub const EDITOR: Color32 = Color32::from_rgb(16, 23, 24);
pub const TERMINAL: Color32 = Color32::from_rgb(12, 18, 19);
pub const SURFACE: Color32 = Color32::from_rgb(29, 42, 42);
pub const LINE: Color32 = Color32::from_rgb(40, 56, 55);
pub const TEXT: Color32 = Color32::from_rgb(222, 234, 229);
pub const MUTED: Color32 = Color32::from_rgb(146, 171, 162);
pub const DIM: Color32 = Color32::from_rgb(107, 134, 128);
pub const MINT: Color32 = Color32::from_rgb(125, 232, 183);
pub const GREEN: Color32 = Color32::from_rgb(30, 68, 56);
pub const AMBER: Color32 = Color32::from_rgb(241, 196, 128);

pub fn install(ctx: &Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.override_text_color = Some(TEXT);
    visuals.panel_fill = BASE;
    visuals.window_fill = HEADER;
    visuals.extreme_bg_color = TERMINAL;
    visuals.faint_bg_color = SURFACE;
    visuals.selection.bg_fill = Color32::from_rgb(48, 91, 77);
    visuals.selection.stroke = Stroke::new(1.0_f32, MINT);
    visuals.text_cursor.stroke = Stroke::new(1.6_f32, MINT);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE);
    visuals.widgets.inactive.bg_fill = SURFACE;
    visuals.widgets.inactive.weak_bg_fill = SURFACE;
    visuals.widgets.hovered.bg_fill = GREEN;
    visuals.widgets.hovered.weak_bg_fill = GREEN;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, LINE);
    visuals.widgets.active.bg_fill = GREEN;
    visuals.widgets.active.weak_bg_fill = GREEN;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, MINT);
    ctx.set_visuals(visuals);
    ctx.style_mut(|style| {
        style.spacing.item_spacing = Vec2::new(8.0, 7.0);
        style.spacing.button_padding = Vec2::new(9.0, 5.0);
        style.spacing.scroll.bar_width = 8.0;
        style.spacing.scroll.floating = false;
        style
            .text_styles
            .insert(egui::TextStyle::Body, FontId::proportional(14.0));
        style
            .text_styles
            .insert(egui::TextStyle::Button, FontId::proportional(13.0));
        style
            .text_styles
            .insert(egui::TextStyle::Monospace, FontId::monospace(14.0));
    });
}

#[derive(Clone, Copy)]
pub enum Icon {
    Brand,
    File,
    Folder,
    Save,
    Terminal,
    Run,
    Close,
    Refresh,
    Panel,
    Plus,
    Stop,
    Up,
    Down,
}

pub fn draw(ui: &Ui, rect: Rect, icon: Icon, color: Color32) {
    let at =
        |x: f32, y: f32| rect.min + Vec2::new(x * rect.width() / 20.0, y * rect.height() / 20.0);
    let painter = ui.painter();
    let stroke = Stroke::new((rect.width() / 12.0).clamp(1.3, 2.8), color);
    let path = |points: &[(f32, f32)]| {
        painter.add(Shape::line(
            points.iter().map(|&(x, y)| at(x, y)).collect(),
            stroke,
        ));
    };
    let box_at = |x, y, right, bottom| {
        painter.rect_stroke(
            Rect::from_min_max(at(x, y), at(right, bottom)),
            2,
            stroke,
            egui::StrokeKind::Inside,
        );
    };
    match icon {
        Icon::Brand => {
            painter.rect_filled(rect, rect.width() * 0.26, GREEN);
            path(&[(7.0, 6.0), (3.4, 10.0), (7.0, 14.0)]);
            path(&[(13.0, 6.0), (16.6, 10.0), (13.0, 14.0)]);
            path(&[(11.4, 5.0), (8.6, 15.0)]);
        }
        Icon::File => {
            path(&[
                (5.0, 2.5),
                (11.8, 2.5),
                (15.5, 6.5),
                (15.5, 17.5),
                (5.0, 17.5),
                (5.0, 2.5),
            ]);
            path(&[(11.5, 2.5), (11.5, 7.0), (15.5, 7.0)]);
        }
        Icon::Folder => path(&[
            (2.4, 6.5),
            (2.4, 4.5),
            (8.2, 4.5),
            (10.4, 7.0),
            (17.6, 7.0),
            (17.6, 16.0),
            (2.4, 16.0),
            (2.4, 6.5),
        ]),
        Icon::Save => {
            box_at(3.0, 3.0, 17.0, 17.0);
            path(&[(7.0, 3.2), (7.0, 8.0), (13.0, 8.0), (13.0, 3.2)]);
            path(&[(6.5, 16.7), (6.5, 12.0), (13.5, 12.0), (13.5, 16.7)]);
        }
        Icon::Terminal => {
            box_at(2.0, 4.0, 18.0, 16.0);
            path(&[(5.0, 7.0), (8.0, 10.0), (5.0, 13.0)]);
            path(&[(10.0, 13.0), (14.5, 13.0)]);
        }
        Icon::Run => {
            painter.add(Shape::convex_polygon(
                vec![at(6.5, 3.5), at(16.0, 10.0), at(6.5, 16.5)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Close => {
            path(&[(5.0, 5.0), (15.0, 15.0)]);
            path(&[(15.0, 5.0), (5.0, 15.0)]);
        }
        Icon::Refresh => {
            path(&[
                (15.5, 7.7),
                (13.0, 4.2),
                (8.0, 3.5),
                (4.0, 6.5),
                (3.5, 11.1),
                (6.3, 15.5),
                (11.1, 16.5),
                (15.5, 13.6),
            ]);
            path(&[(15.5, 3.3), (15.5, 8.0), (10.9, 8.0)]);
        }
        Icon::Panel => {
            box_at(2.5, 3.5, 17.5, 16.5);
            path(&[(7.7, 4.0), (7.7, 16.0)]);
        }
        Icon::Plus => {
            path(&[(10.0, 4.5), (10.0, 15.5)]);
            path(&[(4.5, 10.0), (15.5, 10.0)]);
        }
        Icon::Up => path(&[(5.0, 12.5), (10.0, 7.5), (15.0, 12.5)]),
        Icon::Down => path(&[(5.0, 7.5), (10.0, 12.5), (15.0, 7.5)]),
        Icon::Stop => {
            painter.rect_filled(Rect::from_min_max(at(5.2, 5.2), at(14.8, 14.8)), 1, color);
        }
    }
}

pub fn button(ui: &mut Ui, icon: Icon, label: &str, primary: bool, tooltip: &str) -> Response {
    let font = FontId::proportional(13.0);
    let color = if primary { MINT } else { TEXT };
    let text = ui.painter().layout_no_wrap(label.to_owned(), font, color);
    let width = if label.is_empty() {
        30.0
    } else {
        42.0 + text.size().x
    };
    let response = ui.add_sized(
        [width, 29.0],
        Button::new("")
            .fill(if primary { GREEN } else { Color32::TRANSPARENT })
            .stroke(Stroke::NONE)
            .corner_radius(6),
    );
    if ui.is_rect_visible(response.rect) {
        let origin = response.rect.left_center() + Vec2::new(8.0, -7.0);
        draw(
            ui,
            Rect::from_min_size(origin, Vec2::splat(14.0)),
            icon,
            if primary { MINT } else { MUTED },
        );
        if !label.is_empty() {
            let pos = response.rect.left_center() + Vec2::new(29.0, -text.size().y / 2.0);
            ui.painter().galley(pos, text, color);
        }
    }
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            true,
            if label.is_empty() { tooltip } else { label },
        )
    });
    response.on_hover_text(tooltip)
}

pub fn rule(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0, LINE);
}

pub fn language_color(language: crate::language::Language) -> Color32 {
    use crate::language::Language;
    match language {
        Language::Plain => MUTED,
        Language::C => Color32::from_rgb(138, 183, 238),
        Language::Cpp => Color32::from_rgb(180, 161, 241),
        Language::Python => Color32::from_rgb(240, 210, 115),
        Language::Rust => Color32::from_rgb(244, 159, 126),
        Language::Json => Color32::from_rgb(226, 203, 140),
        Language::Yaml => Color32::from_rgb(205, 157, 223),
        Language::Toml => Color32::from_rgb(227, 168, 129),
        Language::Properties => Color32::from_rgb(138, 197, 194),
    }
}

pub fn language_tag(ui: &Ui, rect: Rect, language: crate::language::Language) {
    use crate::language::Language;
    let mark = match language {
        Language::Plain => "TXT",
        Language::C => "C",
        Language::Cpp => "C++",
        Language::Python => "PY",
        Language::Rust => "RS",
        Language::Json => "{}",
        Language::Yaml => "YML",
        Language::Toml => "TML",
        Language::Properties => "CFG",
    };
    let color = language_color(language);
    ui.painter()
        .rect_filled(rect, 4, color.gamma_multiply(0.16));
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        mark,
        FontId::monospace(10.0),
        color,
    );
}

pub fn eyebrow(label: &str) -> RichText {
    RichText::new(label).size(11.0).color(MUTED).strong()
}

pub fn at_center(rect: Rect, size: f32) -> Rect {
    Rect::from_center_size(
        Pos2::new(rect.center().x, rect.center().y),
        Vec2::splat(size),
    )
}
