//! The panels around the page: the Navigator, the notes and chat panel, and the status bar.

use super::*;

impl App {
    pub(super) fn navigator(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        let scenes = self.editor.script.scenes();
        ui.horizontal(|ui| {
            ui.strong("Navigator");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.weak(counted(scenes.len(), "scene")));
        });
        ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Find a scene...").desired_width(f32::INFINITY));
        ui.add_space(4.0);
        let filter = self.filter.to_uppercase();
        let labels = production::scene_labels(&self.editor.script);
        let current = scenes.iter().rev().find(|scene| scene.index <= self.editor.caret.block).map(|scene| scene.index);
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for scene in scenes.iter().filter(|scene| scene.title.contains(&filter)) {
                let length = eighths(scene_eighths(self.pages.layout.pagination(), scene));
                let number = labels[scene.index].clone().unwrap_or_else(|| format!("{:02}", scene.number));
                let state = if self.editor.script.blocks[scene.index].omitted { "Omitted".to_string() } else { format!("Scene {} · {length}", scene.number) };
                let label = format!("{number}  {}\n      {state}", scene.title);
                let button = egui::Button::selectable(current == Some(scene.index), RichText::new(label).size(12.0)).wrap();
                let response = ui.with_layout(Layout::top_down_justified(Align::Min), |ui| ui.add(button)).inner;
                let here: Vec<Color32> = self.pages.others.iter().filter(|other| other.caret.block >= scene.index && other.caret.block < scene.end).map(|other| other.color).collect();
                for (index, color) in here.iter().enumerate() {
                    ui.painter().circle_filled(egui::pos2(response.rect.right() - 9.0 - index as f32 * 11.0, response.rect.top() + 10.0), 4.0, *color);
                }
                if response.clicked() {
                    self.editor.set_caret(Pos { block: scene.index, offset: 0 }, false);
                    self.pages.reveal = true;
                    self.pages.focus = true;
                }
            }
            if scenes.is_empty() {
                ui.weak("Scene headings appear here.");
            }
        });
    }

    pub(super) fn notes(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        if self.live.is_some() {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.chatting, false, "Script notes");
                ui.selectable_value(&mut self.chatting, true, "Chat");
            });
            if self.chatting {
                return self.chat(ui);
            }
        } else {
            ui.strong("Script notes");
        }
        ui.add_space(4.0);
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let current = self.editor.caret.block;
            let mut note = self.editor.block().note.clone();
            ui.weak(format!("This paragraph · page {}", self.pages.layout.page_of(current)));
            if ui.add(egui::TextEdit::multiline(&mut note).hint_text("Write a note on this paragraph...").desired_rows(3).desired_width(f32::INFINITY)).changed() {
                self.editor.edit_script(|script| script.blocks[current].note = note);
            }
            ui.add_space(8.0);
            let others: Vec<usize> = (0..self.editor.script.blocks.len()).filter(|index| *index != current && !self.editor.script.blocks[*index].note.is_empty()).collect();
            if !others.is_empty() {
                ui.weak("Other paragraph notes");
                for index in others {
                    let block = &self.editor.script.blocks[index];
                    let opening: String = block.text.chars().take(28).collect();
                    let label = format!("p. {} · {}\n{}", self.pages.layout.page_of(index), opening, block.note);
                    if ui.add(egui::Button::new(RichText::new(label).size(12.0)).wrap()).clicked() {
                        self.editor.set_caret(Pos { block: index, offset: 0 }, false);
                        self.pages.reveal = true;
                        self.pages.focus = true;
                    }
                }
                ui.add_space(8.0);
            }
            let mut notes = self.editor.script.notes.clone();
            let mut remove = None;
            for (index, note) in notes.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.weak("Project note");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("Delete").clicked() {
                            remove = Some(index);
                        }
                    });
                });
                ui.add(egui::TextEdit::multiline(note).desired_rows(3).desired_width(f32::INFINITY));
                ui.add_space(6.0);
            }
            if let Some(index) = remove {
                notes.remove(index);
            }
            if ui.button("Add a project note").clicked() {
                notes.push(String::new());
            }
            if notes != self.editor.script.notes {
                self.editor.edit_script(|script| script.notes = notes);
            }
        });
    }

    pub(super) fn chat(&mut self, ui: &mut egui::Ui) {
        let Some(session) = &mut self.live else { return };
        let height = ui.available_height() - 44.0;
        egui::ScrollArea::vertical().max_height(height).auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
            if session.chat.is_empty() {
                ui.weak("Messages to everyone in the session appear here.");
            }
            for line in &session.chat {
                ui.label(RichText::new(&line.name).color(person_color(line.color)).strong().size(12.5));
                ui.add(egui::Label::new(&line.text).wrap());
                ui.add_space(4.0);
            }
        });
        let field = ui.add(egui::TextEdit::singleline(&mut self.chat).hint_text("Message everyone...").desired_width(f32::INFINITY));
        if field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
            session.say(&std::mem::take(&mut self.chat));
            field.request_focus();
        }
    }

    pub(super) fn status(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let script = &self.editor.script;
            let scenes = script.scenes();
            let scene = scenes.iter().rev().find(|scene| scene.index <= self.editor.caret.block);
            ui.weak(scene.map_or("No scene".to_string(), |scene| format!("Scene {} · {}", scene.number, scene.title)));
            ui.weak(format!("Page {} of {}", self.pages.layout.page_of(self.editor.caret.block), self.pages.layout.pagination().pages.len()));
            let key = (self.editor.serial, self.editor.revision);
            if self.words.0 != key {
                self.words = (key, script.word_count());
            }
            ui.weak(format!("{} · {}", counted(self.words.1, "word"), counted(scenes.len(), "scene")));
            if let Some((end, start, _)) = self.sprint {
                let now = ui.input(|input| input.time);
                ui.label(format!("Sprint {} · {}", clock(end - now), counted(self.editor.script.word_count().saturating_sub(start), "word")));
                ui.ctx().request_repaint_after_secs(1.0);
            }
            if let Some(session) = &self.live {
                let text = session.status.clone().unwrap_or_else(|| format!("Live · {}{}", counted(session.people.len(), "person").replace("persons", "people"), if session.can_edit() { "" } else { " · watching" }));
                if ui.link(RichText::new(text).size(12.5)).on_hover_text("Open Live session").clicked() {
                    self.modal = Modal::Live;
                }
            }
            if let Some((text, _)) = &self.message {
                ui.label(text);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.small_button("Fit width").clicked() {
                    self.settings.zoom = PageView::fit_zoom(self.pages.width);
                }
                ui.weak(format!("{:.0}%", self.settings.zoom * 100.0));
                ui.add(egui::Slider::new(&mut self.settings.zoom, 0.5..=2.0).show_value(false));
                ui.weak(self.editor.block().kind.clone());
            });
        });
    }
}
