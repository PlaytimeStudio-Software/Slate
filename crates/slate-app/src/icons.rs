use eframe::egui::{self, Color32, Pos2, Rect, Sense, Shape, Stroke, Vec2};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    New,
    Open,
    Save,
    SaveAs,
    Export,
    Pdf,
    TitlePage,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Find,
    Spelling,
    Characters,
    Scene,
    Note,
    Symbol,
    Dual,
    Alternate,
    Elements,
    Navigator,
    Notes,
    Dark,
    Welcome,
    Shortcuts,
    About,
    Options,
    Help,
    Update,
    Folder,
    Appearance,
    Deleted,
}

enum Mark {
    Line(&'static [(f32, f32)]),
    Circle(f32, f32, f32),
    Arc(f32, f32, f32, f32, f32),
}

use Mark::*;

fn marks(icon: Icon) -> &'static [Mark] {
    match icon {
        Icon::New => &[Line(&[(6.0, 3.0), (14.0, 3.0), (18.0, 7.0), (18.0, 21.0), (6.0, 21.0), (6.0, 3.0)]), Line(&[(14.0, 3.0), (14.0, 7.0), (18.0, 7.0)]), Line(&[(12.0, 11.0), (12.0, 17.0)]), Line(&[(9.0, 14.0), (15.0, 14.0)])],
        Icon::Open => &[Line(&[(3.0, 7.0), (9.0, 7.0), (11.0, 9.0), (21.0, 9.0), (21.0, 19.0), (3.0, 19.0), (3.0, 7.0)])],
        Icon::Save => &[Line(&[(4.0, 4.0), (17.0, 4.0), (20.0, 7.0), (20.0, 20.0), (4.0, 20.0), (4.0, 4.0)]), Line(&[(8.0, 4.0), (8.0, 9.0), (15.0, 9.0), (15.0, 4.0)]), Line(&[(8.0, 20.0), (8.0, 14.0), (16.0, 14.0), (16.0, 20.0)])],
        Icon::SaveAs => &[Line(&[(4.0, 4.0), (15.0, 4.0), (18.0, 7.0), (18.0, 11.0)]), Line(&[(4.0, 4.0), (4.0, 20.0), (11.0, 20.0)]), Line(&[(8.0, 4.0), (8.0, 9.0), (14.0, 9.0), (14.0, 4.0)]), Line(&[(13.0, 21.0), (14.0, 18.0), (20.0, 12.0), (22.0, 14.0), (16.0, 20.0), (13.0, 21.0)])],
        Icon::Export => &[Line(&[(12.0, 3.0), (12.0, 15.0)]), Line(&[(8.0, 11.0), (12.0, 15.0), (16.0, 11.0)]), Line(&[(4.0, 19.0), (20.0, 19.0)])],
        Icon::Pdf => &[Line(&[(6.0, 3.0), (14.0, 3.0), (18.0, 7.0), (18.0, 21.0), (6.0, 21.0), (6.0, 3.0)]), Line(&[(14.0, 3.0), (14.0, 7.0), (18.0, 7.0)]), Line(&[(9.0, 12.0), (15.0, 12.0)]), Line(&[(9.0, 15.0), (15.0, 15.0)]), Line(&[(9.0, 18.0), (12.0, 18.0)])],
        Icon::TitlePage => &[Line(&[(6.0, 3.0), (18.0, 3.0), (18.0, 21.0), (6.0, 21.0), (6.0, 3.0)]), Line(&[(9.0, 9.0), (15.0, 9.0)]), Line(&[(10.0, 12.0), (14.0, 12.0)]), Line(&[(8.0, 18.0), (12.0, 18.0)])],
        Icon::Undo => &[Line(&[(8.0, 5.0), (3.0, 10.0), (8.0, 15.0)]), Line(&[(3.0, 10.0), (14.0, 10.0)]), Arc(14.0, 15.5, 5.5, -90.0, 90.0), Line(&[(14.0, 21.0), (11.0, 21.0)])],
        Icon::Redo => &[Line(&[(16.0, 5.0), (21.0, 10.0), (16.0, 15.0)]), Line(&[(21.0, 10.0), (10.0, 10.0)]), Arc(10.0, 15.5, 5.5, 90.0, 270.0), Line(&[(10.0, 21.0), (13.0, 21.0)])],
        Icon::Cut => &[Circle(7.0, 17.0, 3.0), Circle(17.0, 17.0, 3.0), Line(&[(9.0, 15.0), (18.0, 3.0)]), Line(&[(15.0, 15.0), (6.0, 3.0)])],
        Icon::Copy => &[Line(&[(9.0, 9.0), (20.0, 9.0), (20.0, 20.0), (9.0, 20.0), (9.0, 9.0)]), Line(&[(15.0, 9.0), (15.0, 4.0), (4.0, 4.0), (4.0, 15.0), (9.0, 15.0)])],
        Icon::Paste => &[Line(&[(8.0, 5.0), (5.0, 5.0), (5.0, 21.0), (19.0, 21.0), (19.0, 5.0), (16.0, 5.0)]), Line(&[(8.0, 3.0), (16.0, 3.0), (16.0, 7.0), (8.0, 7.0), (8.0, 3.0)])],
        Icon::SelectAll => &[Line(&[(4.0, 4.0), (20.0, 4.0), (20.0, 20.0), (4.0, 20.0), (4.0, 4.0)]), Line(&[(8.0, 9.0), (16.0, 9.0)]), Line(&[(8.0, 12.0), (16.0, 12.0)]), Line(&[(8.0, 15.0), (13.0, 15.0)])],
        Icon::Find => &[Circle(10.5, 10.5, 6.5), Line(&[(15.5, 15.5), (21.0, 21.0)])],
        Icon::Spelling => &[Line(&[(4.0, 15.0), (8.0, 5.0), (12.0, 15.0)]), Line(&[(5.5, 12.0), (10.5, 12.0)]), Line(&[(14.0, 16.0), (17.0, 19.0), (22.0, 12.0)])],
        Icon::Characters => &[Circle(9.0, 8.5, 3.5), Line(&[(2.5, 21.0), (3.5, 17.0), (9.0, 15.0), (14.5, 17.0), (15.5, 21.0)]), Arc(17.0, 9.0, 3.0, -90.0, 90.0), Line(&[(18.0, 15.0), (21.5, 16.5), (22.0, 21.0)])],
        Icon::Scene => &[Line(&[(3.0, 5.0), (21.0, 5.0), (21.0, 19.0), (3.0, 19.0), (3.0, 5.0)]), Line(&[(12.0, 9.0), (12.0, 15.0)]), Line(&[(9.0, 12.0), (15.0, 12.0)])],
        Icon::Note => &[Line(&[(4.0, 4.0), (20.0, 4.0), (20.0, 16.0), (15.0, 21.0), (4.0, 21.0), (4.0, 4.0)]), Line(&[(15.0, 21.0), (15.0, 16.0), (20.0, 16.0)])],
        Icon::Symbol => &[Line(&[(5.0, 19.0), (10.0, 19.0), (10.0, 17.0)]), Arc(12.0, 11.0, 6.5, 120.0, 420.0), Line(&[(14.0, 17.0), (14.0, 19.0), (19.0, 19.0)])],
        Icon::Dual => &[Line(&[(3.0, 6.0), (10.0, 6.0)]), Line(&[(3.0, 10.0), (10.0, 10.0)]), Line(&[(3.0, 14.0), (8.0, 14.0)]), Line(&[(14.0, 6.0), (21.0, 6.0)]), Line(&[(14.0, 10.0), (21.0, 10.0)]), Line(&[(14.0, 14.0), (19.0, 14.0)])],
        Icon::Alternate => &[Line(&[(4.0, 5.0), (20.0, 5.0), (20.0, 15.0), (9.0, 15.0), (4.0, 19.0), (4.0, 5.0)]), Line(&[(9.0, 10.0), (15.0, 10.0)])],
        Icon::Elements => &[Line(&[(4.0, 6.0), (20.0, 6.0)]), Line(&[(4.0, 12.0), (14.0, 12.0)]), Line(&[(4.0, 18.0), (12.0, 18.0)]), Line(&[(18.0, 15.0), (18.0, 21.0)]), Line(&[(15.0, 18.0), (21.0, 18.0)])],
        Icon::Navigator => &[Line(&[(3.0, 5.0), (21.0, 5.0), (21.0, 19.0), (3.0, 19.0), (3.0, 5.0)]), Line(&[(9.0, 5.0), (9.0, 19.0)])],
        Icon::Notes => &[Line(&[(3.0, 5.0), (21.0, 5.0), (21.0, 19.0), (3.0, 19.0), (3.0, 5.0)]), Line(&[(15.0, 5.0), (15.0, 19.0)])],
        Icon::Dark => &[Arc(12.0, 12.0, 8.5, -40.0, 220.0), Arc(12.0, 3.0, 7.38, 28.3, 151.7)],
        Icon::Welcome => &[Line(&[(4.0, 11.0), (12.0, 4.0), (20.0, 11.0)]), Line(&[(6.0, 9.5), (6.0, 20.0), (10.0, 20.0), (10.0, 14.0), (14.0, 14.0), (14.0, 20.0), (18.0, 20.0), (18.0, 9.5)])],
        Icon::Shortcuts => &[Line(&[(3.0, 7.0), (21.0, 7.0), (21.0, 17.0), (3.0, 17.0), (3.0, 7.0)]), Line(&[(7.0, 11.0), (8.0, 11.0)]), Line(&[(11.0, 11.0), (13.0, 11.0)]), Line(&[(16.0, 11.0), (17.0, 11.0)]), Line(&[(8.0, 14.0), (16.0, 14.0)])],
        Icon::About => &[Circle(12.0, 12.0, 9.0), Line(&[(12.0, 11.0), (12.0, 17.0)]), Line(&[(12.0, 7.5), (12.0, 8.0)])],
        Icon::Options => &[Line(&[(4.0, 7.0), (20.0, 7.0)]), Line(&[(4.0, 17.0), (20.0, 17.0)]), Circle(9.0, 7.0, 2.2), Circle(15.0, 17.0, 2.2)],
        Icon::Help => &[Circle(12.0, 12.0, 9.0), Arc(12.0, 9.5, 2.8, 180.0, 405.0), Line(&[(13.98, 11.48), (12.0, 13.0), (12.0, 14.0)]), Line(&[(12.0, 17.0), (12.0, 17.5)])],
        Icon::Update => &[Arc(12.0, 12.0, 8.0, -150.0, 150.0), Line(&[(4.0, 3.5), (5.07, 8.0), (9.5, 6.8)]), Line(&[(12.0, 8.0), (12.0, 15.0)]), Line(&[(9.0, 12.5), (12.0, 15.5), (15.0, 12.5)])],
        Icon::Folder => &[Line(&[(3.0, 6.0), (9.0, 6.0), (11.0, 8.0), (21.0, 8.0), (21.0, 19.0), (3.0, 19.0), (3.0, 6.0)]), Line(&[(8.0, 13.0), (16.0, 13.0)])],
        Icon::Deleted => &[Line(&[(4.0, 7.0), (20.0, 7.0)]), Line(&[(4.0, 12.0), (20.0, 12.0)]), Line(&[(4.0, 17.0), (13.0, 17.0)]), Line(&[(3.0, 14.5), (21.0, 9.5)])],
        Icon::Appearance => &[Circle(12.0, 12.0, 9.0), Circle(8.5, 9.5, 1.3), Circle(12.5, 7.5, 1.3), Circle(16.0, 10.5, 1.3), Line(&[(10.0, 16.5), (14.0, 16.5)])],
    }
}

pub fn paint(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let scale = rect.width() / 24.0;
    let at = |(x, y): (f32, f32)| rect.min + Vec2::new(x, y) * scale;
    let stroke = Stroke::new(1.6 * scale.max(0.75), color);
    for mark in marks(icon) {
        match mark {
            Line(points) => {
                painter.add(Shape::line(points.iter().copied().map(at).collect(), stroke));
            }
            Circle(x, y, radius) => {
                painter.circle_stroke(at((*x, *y)), radius * scale, stroke);
            }
            Arc(x, y, radius, from, to) => {
                let steps = 24;
                let points: Vec<Pos2> = (0..=steps)
                    .map(|step| {
                        let angle = (from + (to - from) * step as f32 / steps as f32).to_radians();
                        at((x + radius * angle.cos(), y + radius * angle.sin()))
                    })
                    .collect();
                painter.add(Shape::line(points, stroke));
            }
        }
    }
}

pub fn tool(ui: &mut egui::Ui, icon: Icon, label: &str, selected: bool, enabled: bool) -> egui::Response {
    let font = egui::FontId::proportional(11.5);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, Color32::PLACEHOLDER);
    let size = Vec2::new((galley.size().x + 14.0).max(54.0), 54.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let visuals = ui.visuals();
    if selected || (enabled && response.hovered()) {
        let fill = if selected { visuals.widgets.active.bg_fill } else { visuals.widgets.hovered.bg_fill };
        ui.painter().rect_filled(rect, 8.0, fill);
    }
    if response.has_focus() {
        ui.painter().rect_stroke(rect, 8.0, Stroke::new(2.0, visuals.hyperlink_color), egui::StrokeKind::Inside);
    }
    let color = if enabled { visuals.text_color() } else { visuals.weak_text_color() };
    let icon_rect = Rect::from_center_size(Pos2::new(rect.center().x, rect.top() + 17.0), Vec2::splat(22.0));
    paint(ui.painter(), icon_rect, icon, color);
    ui.painter().galley(Pos2::new(rect.center().x - galley.size().x / 2.0, rect.bottom() - galley.size().y - 5.0), galley, color);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, selected, label));
    response.on_hover_cursor(if enabled { egui::CursorIcon::PointingHand } else { egui::CursorIcon::Default })
}

pub fn small(ui: &mut egui::Ui, icon: Icon, hint: &str, selected: bool, enabled: bool) -> egui::Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(28.0), sense);
    let visuals = ui.visuals();
    if selected || (enabled && response.hovered()) {
        let fill = if selected { visuals.widgets.active.bg_fill } else { visuals.widgets.hovered.bg_fill };
        ui.painter().rect_filled(rect, 6.0, fill);
    }
    if response.has_focus() {
        ui.painter().rect_stroke(rect, 6.0, Stroke::new(2.0, visuals.hyperlink_color), egui::StrokeKind::Inside);
    }
    let color = if enabled { visuals.text_color() } else { visuals.weak_text_color() };
    paint(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(18.0)), icon, color);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, selected, hint));
    response.on_hover_text(hint)
}
