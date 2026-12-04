//! The production windows: reports, PDF export, page setup, the title page, templates, versions and unsaved changes.

use super::*;

impl App {
    pub(super) fn reports_window(&mut self, ui: &mut egui::Ui, next: &mut Next) {
        let guest = self.guest();
        let script = &self.editor.script;
        let tables = [
            ("Scenes", production::scene_report(script)),
            ("Locations", production::location_report(script)),
            ("Characters", production::character_report(script)),
            ("Notes", production::notes_report(script)),
            ("Breakdown", production::breakdown(script)),
        ];
        let mut export = None;
        let mut remove_tag = None;
        if dialog(ui.ctx(), modal_window("Reports"), "Reports", |ui| {
            ui.set_width(820.0);
            ui.horizontal(|ui| {
                for (index, (name, _)) in tables.iter().enumerate() {
                    if ui.selectable_label(self.report == index, *name).clicked() {
                        self.report = index;
                    }
                }
            });
            ui.separator();
            let table = &tables[self.report].1;
            egui::ScrollArea::both().max_height(420.0).show(ui, |ui| {
                egui::Grid::new("report").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    for (row, cells) in table.iter().enumerate() {
                        for cell in cells {
                            if row == 0 {
                                ui.strong(cell);
                            } else {
                                ui.add(egui::Label::new(cell).extend());
                            }
                        }
                        ui.end_row();
                    }
                });
                if self.report == 4 && !script.tags.is_empty() {
                    ui.add_space(8.0);
                    ui.strong("Tags");
                    for (index, tag) in script.tags.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(format!("{} · {}", tag.category, tag.name));
                            if ui.small_button("Remove").clicked() {
                                remove_tag = Some(index);
                            }
                        });
                    }
                }
            });
            ui.horizontal(|ui| {
                if ui.add_enabled(!guest, egui::Button::new("Export CSV")).clicked() {
                    export = Some((tables[self.report].0, production::csv(table)));
                }
            });
        }) {
            *next = Some((Modal::None, None));
        }
        if let Some(index) = remove_tag {
            self.editor.edit_script(|script| {
                script.tags.remove(index);
            });
        }
        if let Some((name, text)) = export {
            if let Some(path) = files::pick_save(&format!("{} {name} report", self.editor.script.title), "Spreadsheet", "csv") {
                match files::write_atomic(&path, text) {
                    Ok(()) => self.say(ui, format!("Exported {}", path.display())),
                    Err(error) => self.say(ui, format!("Could not export: {error}")),
                }
            }
        }
    }

    pub(super) fn pdf_window(&mut self, ui: &mut egui::Ui, next: &mut Next, printing: bool) {
        let mut go = false;
        if dialog(ui.ctx(), modal_window(if printing { "Print" } else { "Export PDF" }), if printing { "Print" } else { "Export PDF" }, |ui| {
            ui.set_width(400.0);
            egui::Grid::new("pdf").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
                // When printing, the Windows print dialog that opens next asks which pages.
                if !printing {
                    ui.label("Pages");
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut self.pdf.first_page).range(0..=999).prefix("from "));
                        ui.add(egui::DragValue::new(&mut self.pdf.last_page).range(0..=999).prefix("to "));
                        ui.weak("0 means all");
                    });
                    ui.end_row();
                }
                let label = ui.label("Watermark");
                ui.add(egui::TextEdit::singleline(&mut self.pdf.watermark).desired_width(240.0)).labelled_by(label.id);
                ui.end_row();
                let label = ui.label("Header");
                ui.add(egui::TextEdit::singleline(&mut self.pdf.header).desired_width(240.0)).labelled_by(label.id);
                ui.end_row();
                let label = ui.label("Footer");
                ui.add(egui::TextEdit::singleline(&mut self.pdf.footer).desired_width(240.0)).labelled_by(label.id);
                ui.end_row();
            });
            ui.checkbox(&mut self.pdf.title_page, "Include the title page");
            ui.checkbox(&mut self.pdf.revision_colors, "Print revised pages in the revision color");
            ui.checkbox(&mut self.pdf.deleted_text, "Include deleted text, crossed out (a marked-up review copy)");
            ui.horizontal(|ui| {
                if primary(ui, if printing { "Print" } else { "Export" }).clicked() {
                    go = true;
                }
                if ui.button("Cancel").clicked() {
                    *next = Some((Modal::None, None));
                }
            });
        }) {
            *next = Some((Modal::None, None));
        }
        if go {
            *next = Some((Modal::None, None));
            if printing {
                match printer::print(&self.editor.script, &self.pdf) {
                    Ok(true) => self.say(ui, "Sent to the printer."),
                    Ok(false) => {}
                    Err(error) => self.say(ui, format!("Could not print: {error}")),
                }
            } else if let Some(path) = files::pick_save(&self.editor.script.title, "PDF", "pdf") {
                match files::write_atomic(&path, slate_core::pdf::export_with(&self.editor.script, &self.pdf)) {
                    Ok(()) => self.say(ui, format!("Exported {}", path.display())),
                    Err(error) => self.say(ui, format!("Could not export: {error}")),
                }
            }
        }
    }

    pub(super) fn page_setup_window(&mut self, ui: &mut egui::Ui, next: &mut Next) {
        let mut options = self.editor.script.options.clone();
        if dialog(ui.ctx(), modal_window("Page setup"), "Page setup", |ui| {
            ui.set_width(360.0);
            ui.strong("Paper");
            ui.radio_value(&mut options.page, PageSize::Letter, "US Letter (8.5 x 11 in)");
            ui.radio_value(&mut options.page, PageSize::A4, "A4 (210 x 297 mm)");
            ui.add_space(6.0);
            ui.strong("Format");
            ui.radio_value(&mut options.format, Format::Screenplay, "Screenplay");
            ui.radio_value(&mut options.format, Format::Multicam, "Multicam (action in capitals)");
            ui.radio_value(&mut options.format, Format::StagePlay, "Stage play");
            ui.add_space(6.0);
        }) {
            *next = Some((Modal::None, None));
        }
        if options != self.editor.script.options {
            self.editor.edit_script(|script| script.options = options);
        }
    }

    pub(super) fn title_page_window(&mut self, ui: &mut egui::Ui, next: &mut Next) {
        let mut page = self.editor.script.title_page.clone().unwrap_or_default();
        let before = page.clone();
        if dialog(ui.ctx(), modal_window("Title page"), "Title page", |ui| {
            ui.set_width(420.0);
            egui::Grid::new("title-page").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                let fields: [(&str, &mut String); 5] = [("Credit", &mut page.credit), ("Author", &mut page.author), ("Source", &mut page.source), ("Draft date", &mut page.draft_date), ("Contact", &mut page.contact)];
                for (label, value) in fields {
                    let label_id = ui.label(label).id;
                    if label == "Contact" || label == "Source" {
                        ui.add(egui::TextEdit::multiline(value).desired_rows(2).desired_width(300.0)).labelled_by(label_id);
                    } else {
                        ui.add(egui::TextEdit::singleline(value).desired_width(300.0)).labelled_by(label_id);
                    }
                    ui.end_row();
                }
            });
        }) {
            *next = Some((Modal::None, None));
        }
        if page != before {
            let value = (page != TitlePage::default()).then_some(page);
            self.editor.edit_script(|script| script.title_page = value);
        }
    }

    pub(super) fn templates_window(&mut self, ui: &mut egui::Ui, next: &mut Next) {
        if dialog(ui.ctx(), modal_window("New screenplay"), "New screenplay", |ui| {
            ui.set_width(420.0);
            ui.with_layout(Layout::top_down_justified(Align::Min), |ui| {
                for template in &slate_core::templates::TEMPLATES {
                    let label = RichText::new(format!("{}\n{}", template.name, template.description));
                    if ui.add(egui::Button::new(label).shortcut_text("").min_size(Vec2::new(400.0, 44.0))).clicked() {
                        *next = Some((Modal::None, Some(Pending::New(template.name))));
                    }
                }
            });
            if ui.button("Cancel").clicked() {
                *next = Some((Modal::None, None));
            }
        }) {
            *next = Some((Modal::None, None));
        }
    }

    pub(super) fn versions_window(&mut self, ui: &mut egui::Ui, next: &mut Next) {
        let versions = files::versions(&self.version_key());
        let mut restore = None;
        if dialog(ui.ctx(), modal_window("Versions"), "Versions", |ui| {
            ui.set_width(440.0);
            ui.weak("Slate keeps a copy of this script every five minutes while you write. Restoring a version can be undone.");
            ui.add_space(6.0);
            if versions.is_empty() {
                ui.label("No versions yet.");
            }
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                for (time, path) in &versions {
                    ui.horizontal(|ui| {
                        ui.label(files::age(*time));
                        if let Ok((script, _)) = files::read(path) {
                            ui.weak(format!("{} · {}", counted(script.scenes().len(), "scene"), counted(script.word_count(), "word")));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.button("Restore").clicked() {
                                    restore = Some(script);
                                }
                            });
                        }
                    });
                }
            });
        }) {
            *next = Some((Modal::None, None));
        }
        if let Some(script) = restore {
            self.editor.edit_script(|current| *current = script);
            self.editor.set_caret(Pos::default(), false);
            *next = Some((Modal::None, None));
            self.say(ui, "Version restored. Undo brings back the previous text.");
        }
    }

    pub(super) fn discard_window(&mut self, ui: &mut egui::Ui, next: &mut Next, pending: Pending) {
        if dialog(ui.ctx(), modal_window("Unsaved changes"), "Unsaved changes", |ui| {
            ui.label(format!("\"{}\" has changes that are not saved to a file.", self.editor.script.title));
            ui.horizontal(|ui| {
                if ui.button("Discard changes").clicked() {
                    *next = Some((Modal::Discard(pending.clone()), Some(pending.clone())));
                }
                if ui.button("Cancel").clicked() {
                    *next = Some((Modal::None, None));
                }
            });
        }) {
            *next = Some((Modal::None, None));
        }
    }
}
