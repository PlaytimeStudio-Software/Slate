//! The writing tools: statistics, reading aloud, sprints, revisions, tags, comparing, symbols, characters, custom elements and alternates.

use super::*;

impl App {
    pub(super) fn statistics_window(&mut self, ui: &mut egui::Ui, next: &mut Next) {
        let statistics = slate_core::stats::compute(&self.editor.script);
        if dialog(ui.ctx(), modal_window("Statistics"), "Statistics", |ui| {
            ui.set_width(560.0);
            ui.horizontal(|ui| {
                for (value, label) in [(statistics.pages, "pages"), (statistics.scenes.len(), "scenes"), (statistics.words, "words"), (statistics.speakers.len(), "speaking parts")] {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(value.to_string()).size(26.0));
                        ui.weak(label);
                    });
                    ui.add_space(24.0);
                }
            });
            ui.separator();
            let bar = |ui: &mut egui::Ui, label: &str, value: usize, total: usize| {
                ui.horizontal(|ui| {
                    ui.add_sized([150.0, 18.0], egui::Label::new(label).truncate());
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(260.0, 12.0), egui::Sense::hover());
                    ui.painter().rect_filled(rect, 3.0, ui.visuals().faint_bg_color);
                    let share = if total == 0 { 0.0 } else { value as f32 / total as f32 };
                    ui.painter().rect_filled(egui::Rect::from_min_size(rect.min, Vec2::new(rect.width() * share, rect.height())), 3.0, rgb(0x6b7280));
                    ui.weak(format!("{value}"));
                });
            };
            egui::ScrollArea::vertical().max_height(460.0).show(ui, |ui| {
                ui.strong("Dialogue by character (words)");
                let total: usize = statistics.speakers.iter().map(|speaker| speaker.words).sum();
                for speaker in &statistics.speakers {
                    bar(ui, &format!("{} · {}", speaker.name, counted(speaker.speeches, "speech")), speaker.words, total);
                }
                ui.add_space(8.0);
                ui.strong("Scenes by setting");
                let scenes = statistics.scenes.len();
                bar(ui, "Interior", statistics.interior, scenes);
                bar(ui, "Exterior", statistics.exterior, scenes);
                bar(ui, "Interior and exterior", statistics.both, scenes);
                ui.add_space(8.0);
                ui.strong("Scenes by time of day");
                bar(ui, "Day", statistics.day, scenes);
                bar(ui, "Night", statistics.night, scenes);
                bar(ui, "Other", statistics.other_time, scenes);
                ui.add_space(8.0);
                ui.strong("Scene lengths (eighths of a page)");
                let longest = statistics.scenes.iter().map(|scene| scene.2).max().unwrap_or(1);
                for (number, title, length) in &statistics.scenes {
                    bar(ui, &format!("{number}. {title}"), *length, longest);
                }
            });
        }) {
            *next = Some((Modal::None, None));
        }
    }

    pub(super) fn read_aloud_window(&mut self, ui: &mut egui::Ui, next: &mut Next) {
        let mut request = None;
        let speaking = self.reader.speaking();
        let installed = speech::voices(ui.ctx());
        let mut narrator = self.settings.narrator_voice.clone();
        if dialog(ui.ctx(), modal_window("Read aloud"), "Read aloud", |ui| {
            ui.set_width(400.0);
            ui.horizontal(|ui| {
                ui.label("Narrator");
                voice_choice(ui, "narrator", &mut narrator, installed, "Windows default");
            });
            ui.weak("The narrator reads headings, action, cues and parentheticals. Give a character their own voice in Tools > Characters.");
            ui.horizontal(|ui| {
                if ui.button("Current scene").clicked() {
                    request = Some(0);
                }
                if ui.button("From the caret").clicked() {
                    request = Some(1);
                }
                if ui.button("Whole script").clicked() {
                    request = Some(2);
                }
            });
            ui.horizontal(|ui| {
                if ui.add_enabled(speaking, egui::Button::new("Stop")).clicked() {
                    self.reader.stop();
                }
                if speaking {
                    ui.weak("Reading...");
                    ui.ctx().request_repaint_after_secs(0.5);
                }
            });
        }) {
            *next = Some((Modal::None, None));
        }
        self.settings.narrator_voice = narrator;
        if let Some(scope) = request {
            let script = &self.editor.script;
            let caret = self.editor.caret.block;
            let scene = script.scenes().into_iter().rev().find(|scene| scene.index <= caret);
            let range = match (scope, scene) {
                (0, Some(scene)) => scene.index..scene.end,
                (1, _) => caret..script.blocks.len(),
                _ => 0..script.blocks.len(),
            };
            let parts = spoken(script, range, &self.settings.narrator_voice);
            if let Err(error) = self.reader.speak(&parts) {
                self.say(ui, error);
            }
        }
    }

    pub(super) fn sprint_window(&mut self, ui: &mut egui::Ui, next: &mut Next) {
        let now = ui.input(|input| input.time);
        if dialog(ui.ctx(), modal_window("Sprint timer"), "Sprint timer", |ui| {
            ui.set_width(320.0);
            match self.sprint {
                Some((end, start, _)) => {
                    ui.label(format!("{} left · {} written", clock(end - now), counted(self.editor.script.word_count().saturating_sub(start), "word")));
                    if ui.button("End sprint").clicked() {
                        self.sprint = None;
                    }
                }
                None => {
                    ui.add(egui::Slider::new(&mut self.sprint_minutes, 5..=90).text("minutes"));
                    if primary(ui, "Start").clicked() {
                        self.sprint = Some((now + f64::from(self.sprint_minutes) * 60.0, self.editor.script.word_count(), self.sprint_minutes));
                        *next = Some((Modal::None, None));
                    }
                }
            }
        }) {
            *next = Some((Modal::None, None));
        }
    }

    pub(super) fn revisions_window(&mut self, ui: &mut egui::Ui, next: &mut Next) {
        let mut sets = self.editor.script.revisions.clone();
        let mut marking = self.editor.script.options.marking;
        if dialog(ui.ctx(), modal_window("Revision sets"), "Revision sets", |ui| {
            ui.set_width(520.0);
            ui.weak("While \"Mark changes\" is on, edited paragraphs get a mark in the right margin in the color of the active set.");
            ui.add_space(6.0);
            let mut remove = None;
            egui::Grid::new("revisions").num_columns(4).spacing([10.0, 6.0]).show(ui, |ui| {
                for (index, set) in sets.iter_mut().enumerate() {
                    ui.radio_value(&mut marking, Some(index), "");
                    ui.add(egui::TextEdit::singleline(&mut set.name).desired_width(160.0));
                    egui::ComboBox::from_id_salt(("color", index)).selected_text(REVISION_COLORS[set.color % REVISION_COLORS.len()].0).show_ui(ui, |ui| {
                        for (position, (name, _)) in REVISION_COLORS.iter().enumerate() {
                            ui.selectable_value(&mut set.color, position, *name);
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut set.date).hint_text("Date").desired_width(100.0));
                        if ui.small_button("Delete").clicked() {
                            remove = Some(index);
                        }
                    });
                    ui.end_row();
                }
            });
            if let Some(index) = remove {
                sets.remove(index);
                marking = None;
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.revision_draft.name).desired_width(160.0));
                egui::ComboBox::from_id_salt("new-color").selected_text(REVISION_COLORS[self.revision_draft.color % REVISION_COLORS.len()].0).show_ui(ui, |ui| {
                    for (position, (name, _)) in REVISION_COLORS.iter().enumerate() {
                        ui.selectable_value(&mut self.revision_draft.color, position, *name);
                    }
                });
                ui.add(egui::TextEdit::singleline(&mut self.revision_draft.date).hint_text("Date").desired_width(100.0));
                if ui.button("Add set").clicked() {
                    sets.push(self.revision_draft.clone());
                    marking = Some(sets.len() - 1);
                    let following = (self.revision_draft.color + 1) % REVISION_COLORS.len();
                    self.revision_draft = slate_core::model::RevisionSet { name: format!("{} Revision", REVISION_COLORS[following].0), color: following, date: String::new() };
                }
            });
        }) {
            *next = Some((Modal::None, None));
        }
        if sets != self.editor.script.revisions || marking != self.editor.script.options.marking {
            self.editor.edit_script(|script| {
                script.revisions = sets;
                script.options.marking = marking;
            });
        }
    }

    pub(super) fn tag_window(&mut self, ui: &mut egui::Ui, next: &mut Next) {
        let selected = self.editor.selected_text().trim().to_uppercase();
        let block = self.editor.selection().map(|(from, _)| self.editor.script.blocks[from.block].id);
        if dialog(ui.ctx(), modal_window("Tag"), "Tag", |ui| {
            ui.set_width(360.0);
            ui.label(format!("Tag \"{selected}\" as"));
            egui::ComboBox::from_id_salt("tag-category").selected_text(CATEGORIES[self.tag_category]).show_ui(ui, |ui| {
                for (index, category) in CATEGORIES.iter().enumerate() {
                    ui.selectable_value(&mut self.tag_category, index, *category);
                }
            });
            ui.horizontal(|ui| {
                if ui.add_enabled(!selected.is_empty() && block.is_some(), egui::Button::new("Add tag")).clicked() {
                    let tag = slate_core::model::Tag { category: CATEGORIES[self.tag_category].to_string(), name: selected.clone(), block: block.unwrap_or_default() };
                    self.editor.edit_script(|script| script.tags.push(tag));
                    *next = Some((Modal::None, None));
                }
                if ui.button("Cancel").clicked() {
                    *next = Some((Modal::None, None));
                }
            });
        }) {
            *next = Some((Modal::None, None));
        }
    }

    pub(super) fn compare_window(&mut self, ui: &mut egui::Ui, next: &mut Next) {
        let mut jump = None;
        if dialog(ui.ctx(), modal_window("Compare"), "Compare", |ui| {
            ui.set_width(620.0);
            ui.label(format!("Changes from {} to this script: {}", self.compared, counted(self.differences.len(), "difference")));
            egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                for difference in &self.differences {
                    let (label, index, text) = match difference {
                        production::Difference::Added { index, text } => ("Added", *index, text.clone()),
                        production::Difference::Removed { index, text } => ("Removed", *index, text.clone()),
                        production::Difference::Changed { index, before, after } => ("Changed", *index, format!("{before}  →  {after}")),
                    };
                    ui.horizontal(|ui| {
                        if ui.small_button("Go").clicked() {
                            jump = Some(index);
                        }
                        ui.strong(label);
                        ui.add(egui::Label::new(text).truncate());
                    });
                }
            });
        }) {
            *next = Some((Modal::None, None));
        }
        if let Some(index) = jump {
            let last = self.editor.script.blocks.len() - 1;
            self.editor.set_caret(Pos { block: index.min(last), offset: 0 }, false);
            self.pages.reveal = true;
        }
    }

    pub(super) fn symbols_window(&mut self, ui: &mut egui::Ui, next: &mut Next) {
        if dialog(ui.ctx(), modal_window("Insert symbol"), "Insert symbol", |ui| {
            egui::Grid::new("symbols").spacing([4.0, 4.0]).show(ui, |ui| {
                for (index, symbol) in SYMBOLS.iter().enumerate() {
                    if ui.add_sized([34.0, 34.0], egui::Button::new(RichText::new(*symbol).size(17.0))).clicked() {
                        self.editor.insert_symbol(symbol);
                        *next = Some((Modal::None, None));
                    }
                    if index % 10 == 9 {
                        ui.end_row();
                    }
                }
            });
        }) {
            *next = Some((Modal::None, None));
        }
    }

    pub(super) fn characters_window(&mut self, ui: &mut egui::Ui, next: &mut Next) {
        let mut cast: Vec<(String, usize, usize)> = Vec::new();
        for (index, block) in self.editor.script.blocks.iter().enumerate().filter(|(_, block)| block.kind == CHARACTER) {
            let name = slate_core::layout::speaker(&block.text);
            if name.is_empty() {
                continue;
            }
            match cast.iter_mut().find(|(known, _, _)| *known == name) {
                Some(entry) => entry.1 += 1,
                None => cast.push((name, 1, index)),
            }
        }
        cast.sort();
        let mut rename = None;
        let mut colors = self.editor.script.character_colors.clone();
        let mut voices = self.editor.script.character_voices.clone();
        let installed = speech::voices(ui.ctx());
        if dialog(ui.ctx(), modal_window("Characters"), "Characters", |ui| {
            ui.set_width(720.0);
            if cast.is_empty() {
                ui.label("Add a Character element to the script to build the cast list.");
            }
            egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                egui::Grid::new("cast").num_columns(6).spacing([10.0, 8.0]).show(ui, |ui| {
                    for (name, speeches, first) in &cast {
                        ui.strong(name);
                        ui.weak(counted(*speeches, "speech"));
                        let mut color = colors.get(name).copied().unwrap_or([0x87, 0xae, 0x9c]);
                        let had = colors.contains_key(name);
                        ui.horizontal(|ui| {
                            if egui::color_picker::color_edit_button_srgb(ui, &mut color).changed() || (had && color != colors[name]) {
                                colors.insert(name.clone(), color);
                            }
                            if had && ui.small_button("Clear").clicked() {
                                colors.remove(name);
                            }
                        });
                        let mut voice = voices.get(name).cloned().unwrap_or_default();
                        voice_choice(ui, ("voice", name), &mut voice, installed, "Narrator's voice");
                        if voice.is_empty() {
                            voices.remove(name);
                        } else {
                            voices.insert(name.clone(), voice);
                        }
                        let field = self.renames.entry(name.clone()).or_insert_with(|| name.clone());
                        ui.horizontal(|ui| {
                            ui.add(egui::TextEdit::singleline(field).desired_width(140.0));
                            if ui.button("Rename").clicked() && !field.trim().is_empty() && field.trim().to_uppercase() != *name {
                                rename = Some((name.clone(), field.trim().to_string()));
                            }
                        });
                        if ui.button("Jump").clicked() {
                            self.editor.set_caret(Pos { block: *first, offset: 0 }, false);
                            self.pages.reveal = true;
                            *next = Some((Modal::None, None));
                        }
                        ui.end_row();
                    }
                });
            });
            ui.add_space(6.0);
        }) {
            *next = Some((Modal::None, None));
        }
        if colors != self.editor.script.character_colors {
            self.editor.edit_script(|script| script.character_colors = colors);
        }
        if voices != self.editor.script.character_voices {
            self.editor.edit_script(|script| script.character_voices = voices);
        }
        if let Some((old, new)) = rename {
            let count = self.editor.rename_character(&old, &new);
            self.renames.clear();
            self.say(ui, format!("Renamed {old} to {} in {}", new.to_uppercase(), counted(count, "place")));
        }
    }

    pub(super) fn custom_elements_window(&mut self, ui: &mut egui::Ui, next: &mut Next) {
        let mut elements = self.editor.script.custom_elements.clone();
        if dialog(ui.ctx(), modal_window("Custom elements"), "Custom elements", |ui| {
            ui.set_width(620.0);
            ui.weak("Indent and width are in characters; a page line holds 60.");
            let mut remove = None;
            egui::Grid::new("custom").num_columns(6).spacing([10.0, 8.0]).show(ui, |ui| {
                for label in ["Name", "Indent", "Width", "Alignment", "Capitals", ""] {
                    ui.weak(label);
                }
                ui.end_row();
                for (index, element) in elements.iter_mut().enumerate() {
                    ui.add(egui::TextEdit::singleline(&mut element.name).desired_width(150.0));
                    ui.add(egui::DragValue::new(&mut element.indent).range(0..=50));
                    ui.add(egui::DragValue::new(&mut element.width).range(10..=60));
                    egui::ComboBox::from_id_salt(("align", index)).width(80.0).selected_text(format!("{:?}", element.align)).show_ui(ui, |ui| {
                        for placement in [Placement::Left, Placement::Center, Placement::Right] {
                            ui.selectable_value(&mut element.align, placement, format!("{placement:?}"));
                        }
                    });
                    ui.checkbox(&mut element.uppercase, "");
                    if ui.small_button("Delete").clicked() {
                        remove = Some(index);
                    }
                    ui.end_row();
                }
            });
            if let Some(index) = remove {
                elements.remove(index);
            }
            ui.horizontal(|ui| {
                if ui.button("Add element").clicked() {
                    elements.push(slate_core::model::CustomElement { name: format!("Element {}", elements.len() + 1), ..Default::default() });
                }
            });
        }) {
            *next = Some((Modal::None, None));
        }
        if elements != self.editor.script.custom_elements {
            self.editor.edit_script(|script| script.custom_elements = elements);
        }
    }

    pub(super) fn alternates_window(&mut self, ui: &mut egui::Ui, next: &mut Next) {
        let index = self.editor.caret.block;
        let block = self.editor.script.blocks[index].clone();
        let mut change: Option<Box<dyn FnOnce(&mut Script)>> = None;
        if dialog(ui.ctx(), modal_window("Alternate dialogue"), "Alternate dialogue", |ui| {
            ui.set_width(480.0);
            if block.kind != DIALOGUE {
                ui.label("Put the caret in a line of dialogue to keep alternates for it.");
            } else {
                ui.weak("Current line");
                ui.label(&block.text);
                ui.add_space(6.0);
                for (position, line) in block.alternates.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if ui.button("Use").clicked() {
                            let current = block.text.clone();
                            let chosen = line.clone();
                            change = Some(Box::new(move |script: &mut Script| {
                                let target = &mut script.blocks[index];
                                target.set_text(&chosen);
                                target.alternates[position] = current;
                            }));
                        }
                        if ui.button("Delete").clicked() {
                            change = Some(Box::new(move |script: &mut Script| {
                                script.blocks[index].alternates.remove(position);
                            }));
                        }
                        ui.label(line);
                    });
                }
                ui.add_space(6.0);
                ui.add(egui::TextEdit::multiline(&mut self.alternate).hint_text("Write another version of this line...").desired_rows(2).desired_width(f32::INFINITY));
                ui.horizontal(|ui| {
                    if ui.add_enabled(!self.alternate.trim().is_empty(), egui::Button::new("Add alternate")).clicked() {
                        let line = std::mem::take(&mut self.alternate).trim().to_string();
                        change = Some(Box::new(move |script: &mut Script| script.blocks[index].alternates.push(line)));
                    }
                    if ui.button("Keep current line as an alternate").clicked() {
                        let line = block.text.clone();
                        change = Some(Box::new(move |script: &mut Script| script.blocks[index].alternates.push(line)));
                    }
                });
            }
        }) {
            *next = Some((Modal::None, None));
        }
        if let Some(change) = change {
            self.editor.edit_script(change);
        }
    }
}
