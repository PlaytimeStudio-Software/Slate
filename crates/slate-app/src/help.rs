use eframe::egui::{self, text::LayoutJob, FontId, RichText, TextFormat};

pub const GUIDES: [&str; 10] = [
    include_str!("../help/01-getting-started.md"),
    include_str!("../help/02-writing.md"),
    include_str!("../help/03-editing.md"),
    include_str!("../help/04-planning.md"),
    include_str!("../help/05-files.md"),
    include_str!("../help/06-production.md"),
    include_str!("../help/07-appearance.md"),
    include_str!("../help/08-updates.md"),
    include_str!("../help/09-troubleshooting.md"),
    include_str!("../help/10-live-session.md"),
];

pub fn title(guide: &str) -> &str {
    guide.lines().next().unwrap_or_default().trim_start_matches("# ")
}

fn inline(ui: &egui::Ui, text: &str, size: f32) -> LayoutJob {
    let visuals = ui.visuals();
    let mut job = LayoutJob::default();
    for (index, part) in text.split("**").enumerate() {
        for (inner, piece) in part.split('`').enumerate() {
            let mut format = TextFormat::simple(FontId::proportional(size), if index % 2 == 1 { visuals.strong_text_color() } else { visuals.text_color() });
            if inner % 2 == 1 {
                format.font_id = FontId::monospace(size - 1.0);
                format.background = visuals.faint_bg_color;
            }
            job.append(piece, 0.0, format);
        }
    }
    job
}

pub fn show(ui: &mut egui::Ui, guide: &str) {
    for line in guide.lines().skip(1) {
        if let Some(heading) = line.strip_prefix("## ") {
            ui.add_space(8.0);
            ui.label(RichText::new(heading).size(15.0).strong());
        } else if let Some(item) = line.strip_prefix("- ") {
            ui.horizontal_top(|ui| {
                ui.label(RichText::new("•").color(ui.visuals().hyperlink_color));
                ui.add(egui::Label::new(inline(ui, item, 14.0)).wrap());
            });
        } else if !line.trim().is_empty() {
            ui.add(egui::Label::new(inline(ui, line, 14.0)).wrap());
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_guide_has_a_title() {
        for guide in super::GUIDES {
            assert!(guide.starts_with("# ") && !super::title(guide).is_empty());
        }
    }
}
