//! The top of the main window: the title row, the tabs and the ribbon, and what each button does.

use super::*;

fn group(ui: &mut egui::Ui, title: &str, contents: impl FnOnce(&mut egui::Ui)) {
    ui.vertical(|ui| {
        let buttons = ui.horizontal(|ui| {
            ui.set_min_height(56.0);
            contents(ui);
        });
        let width = buttons.response.rect.width();
        ui.allocate_ui_with_layout(Vec2::new(width, 14.0), Layout::top_down(Align::Center), |ui| {
            ui.set_min_width(width);
            ui.label(RichText::new(title).size(10.5).weak());
        });
    });
    ui.separator();
}

fn pick(ui: &mut egui::Ui, chosen: &mut Option<Action>, items: &[(Icon, &str, Action, bool, bool)]) {
    for (icon, label, action, selected, enabled) in items {
        if icons::tool(ui, *icon, label, *selected, *enabled).clicked() {
            *chosen = Some(action.clone());
        }
    }
}

impl App {
    pub(super) fn top(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add(egui::Image::new((self.logo.id(), Vec2::splat(28.0))));
            ui.add_space(4.0);
            if icons::small(ui, Icon::Undo, "Undo", false, self.editor.can_undo()).clicked() {
                self.editor.undo();
            }
            if icons::small(ui, Icon::Redo, "Redo", false, self.editor.can_redo()).clicked() {
                self.editor.redo();
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let dark = self.dark(ui.ctx());
                if icons::small(ui, Icon::Dark, "Dark mode", dark, true).clicked() {
                    self.settings.appearance = if dark { Appearance::Light } else { Appearance::Dark };
                }
                let state = if self.guest() { "In the host's live session" } else if self.dirty() { "Unsaved changes" } else if self.path.is_some() { "Saved" } else { "Not saved to a file" };
                ui.label(RichText::new(state).weak().size(12.0));
                ui.with_layout(Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| {
                    let mut title = self.editor.script.title.clone();
                    let field = egui::TextEdit::singleline(&mut title).align(egui::Align2::CENTER_CENTER).frame(egui::Frame::NONE).font(egui::FontId::proportional(15.0));
                    if ui.add(field).changed() {
                        self.editor.edit_script(|script| script.title = title);
                    }
                });
            });
        });
        ui.horizontal(|ui| {
            for (index, name) in TABS.iter().enumerate() {
                if ui.selectable_label(self.tab == index, *name).clicked() {
                    self.tab = index;
                }
            }
        });
        ui.separator();
        egui::ScrollArea::horizontal().id_salt("ribbon").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.set_min_height(76.0);
                self.ribbon(ui);
            });
        });
        ui.add_space(2.0);
    }

    pub(super) fn act(&mut self, ui: &egui::Ui, action: Action) {
        let saves = matches!(action, Action::Save | Action::SaveAs | Action::Export(..) | Action::Print | Action::Show(Modal::Versions));
        if saves && self.guest() {
            return self.say(ui, GUESTS_CANNOT_SAVE);
        }
        self.pages.focus = !matches!(action, Action::Show(_) | Action::TitlePage | Action::Navigator | Action::Notes | Action::Dark | Action::Find | Action::ErrorLog | Action::Mode(_) | Action::Split | Action::Compare | Action::Print | Action::Export("PDF", _));
        match action {
            Action::New => self.modal = Modal::Templates,
            Action::Print => self.modal = Modal::PdfOptions(true),
            Action::Export("PDF", _) => self.modal = Modal::PdfOptions(false),
            Action::Open => self.start(ui, Pending::Open(None)),
            Action::Save => self.save(ui, false),
            Action::SaveAs => self.save(ui, true),
            Action::Export(label, extension) => self.export(ui, label, extension),
            Action::TitlePage => self.modal = Modal::TitlePage,
            Action::Undo => self.editor.undo(),
            Action::Redo => self.editor.redo(),
            Action::Cut => {
                ui.ctx().copy_text(self.editor.selected_text());
                self.editor.erase(false);
            }
            Action::Copy => ui.ctx().copy_text(self.editor.selected_text()),
            Action::Paste => ui.ctx().send_viewport_cmd(egui::ViewportCommand::RequestPaste),
            Action::SelectAll => self.editor.select_all(),
            Action::Emphasis(emphasis) => self.editor.toggle_emphasis(emphasis),
            Action::Kind(kind) => self.editor.set_kind(&kind),
            Action::Dual => {
                if !self.editor.toggle_dual() {
                    self.say(ui, "Select the second cue in two adjacent speeches");
                }
            }
            Action::Scene => {
                self.editor.add_scene();
                self.pages.reveal = true;
            }
            Action::Navigator => self.settings.navigator = !self.settings.navigator,
            Action::Notes => self.settings.notes = !self.settings.notes,
            Action::Dark => self.settings.appearance = if self.dark(ui.ctx()) { Appearance::Light } else { Appearance::Dark },
            Action::Spelling => self.settings.spelling = !self.settings.spelling,
            Action::Language(code) => self.editor.edit_script(|script| script.options.language = code.to_string()),
            Action::Focus => self.focus = !self.focus,
            Action::Mode(mode) => self.mode = mode,
            Action::Marking => {
                if self.editor.script.revisions.is_empty() {
                    self.modal = Modal::Revisions;
                } else {
                    let latest = self.editor.script.revisions.len() - 1;
                    let marking = if self.editor.script.options.marking.is_some() { None } else { Some(latest) };
                    self.editor.edit_script(|script| script.options.marking = marking);
                }
            }
            Action::RejectMarks => self.editor.reject_changes(),
            Action::ClearMarks => self.editor.edit_script(|script| {
                for block in &mut script.blocks {
                    block.clear_revisions();
                }
                script.removed_end.clear();
            }),
            Action::SceneNumbers => self.editor.edit_script(|script| script.options.scene_numbers = !script.options.scene_numbers),
            Action::LockScenes => self.editor.edit_script(|script| {
                if script.options.scenes_locked {
                    script.options.scenes_locked = false;
                } else {
                    slate_core::production::lock_scenes(script);
                }
            }),
            Action::LockPages => self.editor.edit_script(|script| {
                if script.locked_pages.is_empty() {
                    slate_core::production::lock_pages(script);
                } else {
                    script.locked_pages.clear();
                }
            }),
            Action::Omit => {
                let caret = self.editor.caret.block;
                match self.editor.script.scenes().into_iter().rev().find(|scene| scene.index <= caret) {
                    Some(scene) => self.editor.edit_script(|script| script.blocks[scene.index].omitted = !script.blocks[scene.index].omitted),
                    None => self.say(ui, "Put the caret in a scene to omit it"),
                }
            }
            Action::Compare => {
                if let Some(path) = files::pick_open() {
                    match files::read(&path) {
                        Ok((other, _)) => {
                            self.differences = slate_core::production::compare(&other, &self.editor.script);
                            self.compared = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
                            self.modal = Modal::Compare;
                        }
                        Err(error) => self.say(ui, format!("Could not open the file: {error}")),
                    }
                }
            }
            Action::Split => self.split = !self.split,
            Action::Typewriter => self.settings.typewriter = !self.settings.typewriter,
            Action::ShowDeleted => self.settings.show_deleted = !self.settings.show_deleted,
            Action::Find => {
                self.finding = true;
                self.find_focus = true;
            }
            Action::ErrorLog => match log::folder().map(open::that_detached) {
                Some(Ok(())) => {}
                Some(Err(error)) => self.say(ui, format!("Could not open the error log folder: {error}")),
                None => self.say(ui, "Slate has no folder for its error log on this computer"),
            },
            Action::Show(modal) => self.modal = modal,
        }
    }

    pub(super) fn ribbon(&mut self, ui: &mut egui::Ui) {
        let mut chosen = None;
        let guest = self.guest();
        let selection = self.editor.selection().is_some();
        let kinds = self.editor.script.kinds();
        let dialogue = self.editor.block().kind == DIALOGUE;
        let file = [
            (Icon::New, "New", Action::New, false, true),
            (Icon::Open, "Open", Action::Open, false, true),
            (Icon::Save, "Save", Action::Save, false, !guest),
        ];
        let panels = [
            (Icon::Navigator, "Navigator", Action::Navigator, self.settings.navigator, true),
            (Icon::Notes, "Notes", Action::Notes, self.settings.notes, true),
        ];
        match TABS[self.tab] {
            "Home" => {
                group(ui, "File", |ui| pick(ui, &mut chosen, &file));
                group(ui, "Clipboard", |ui| pick(ui, &mut chosen, &[
                    (Icon::Cut, "Cut", Action::Cut, false, selection),
                    (Icon::Copy, "Copy", Action::Copy, false, selection),
                    (Icon::Paste, "Paste", Action::Paste, false, true),
                ]));
                group(ui, "Font", |ui| self.font_buttons(ui, &mut chosen));
                group(ui, "Script elements", |ui| {
                    let current = self.editor.block().kind.clone();
                    egui::ComboBox::from_id_salt("element").selected_text(current.clone()).width(150.0).show_ui(ui, |ui| {
                        for kind in &kinds {
                            if ui.selectable_label(current == *kind, kind).clicked() {
                                chosen = Some(Action::Kind(kind.clone()));
                            }
                        }
                    });
                    pick(ui, &mut chosen, &[(Icon::Dual, "Dual dialogue", Action::Dual, false, true)]);
                });
                group(ui, "Insert", |ui| pick(ui, &mut chosen, &[(Icon::Scene, "Scene", Action::Scene, false, true)]));
                group(ui, "Views", |ui| pick(ui, &mut chosen, &panels));
            }
            "File" => {
                group(ui, "Script", |ui| {
                    pick(ui, &mut chosen, &file);
                    pick(ui, &mut chosen, &[(Icon::SaveAs, "Save as", Action::SaveAs, false, !guest)]);
                });
                group(ui, "Export", |ui| pick(ui, &mut chosen, &[
                    (Icon::Export, "Final Draft", Action::Export("Final Draft", "fdx"), false, !guest),
                    (Icon::Export, "Fountain", Action::Export("Fountain", "fountain"), false, !guest),
                    (Icon::Export, "Plain text", Action::Export("Plain text", "txt"), false, !guest),
                    (Icon::Export, "Rich text", Action::Export("Rich text", "rtf"), false, !guest),
                    (Icon::Pdf, "PDF", Action::Export("PDF", "pdf"), false, !guest),
                ]));
                group(ui, "Print", |ui| pick(ui, &mut chosen, &[(Icon::Pdf, "Print", Action::Print, false, !guest)]));
                group(ui, "Together", |ui| pick(ui, &mut chosen, &[(Icon::Characters, "Live session", Action::Show(Modal::Live), self.live.is_some(), true)]));
                group(ui, "Setup", |ui| pick(ui, &mut chosen, &[
                    (Icon::TitlePage, "Title page", Action::TitlePage, false, true),
                    (Icon::Options, "Page setup", Action::Show(Modal::PageSetup), false, true),
                    (Icon::Undo, "Versions", Action::Show(Modal::Versions), false, !guest),
                ]));
            }
            "Edit" => {
                group(ui, "History", |ui| pick(ui, &mut chosen, &[
                    (Icon::Undo, "Undo", Action::Undo, false, self.editor.can_undo()),
                    (Icon::Redo, "Redo", Action::Redo, false, self.editor.can_redo()),
                ]));
                group(ui, "Clipboard", |ui| pick(ui, &mut chosen, &[
                    (Icon::Cut, "Cut", Action::Cut, false, selection),
                    (Icon::Copy, "Copy", Action::Copy, false, selection),
                    (Icon::Paste, "Paste", Action::Paste, false, true),
                    (Icon::SelectAll, "Select all", Action::SelectAll, false, true),
                ]));
                group(ui, "Search", |ui| pick(ui, &mut chosen, &[(Icon::Find, "Find and replace", Action::Find, self.finding, true)]));
            }
            "Insert" => {
                group(ui, "Script", |ui| pick(ui, &mut chosen, &[
                    (Icon::Scene, "Scene", Action::Scene, false, true),
                    (Icon::Symbol, "Symbol", Action::Show(Modal::Symbols), false, true),
                ]));
                group(ui, "Notes", |ui| pick(ui, &mut chosen, &[(Icon::Note, "Paragraph note", Action::Notes, false, true)]));
            }
            "Tools" => {
                group(ui, "Proofing", |ui| pick(ui, &mut chosen, &[
                    (Icon::Spelling, "Spelling", Action::Spelling, self.settings.spelling, true),
                    (Icon::Find, "Find and replace", Action::Find, self.finding, true),
                ]));
                group(ui, "Language", |ui| {
                    let current = &self.editor.script.options.language;
                    let shown = spelling::LANGUAGES.iter().find(|(code, _)| code == current).map_or("English (US)", |(_, name)| name);
                    egui::ComboBox::from_id_salt("language").selected_text(shown).width(120.0).show_ui(ui, |ui| {
                        for (code, name) in spelling::LANGUAGES {
                            if ui.selectable_label(current == code, name).clicked() && current != code {
                                chosen = Some(Action::Language(code));
                            }
                        }
                    });
                });
                group(ui, "Script", |ui| pick(ui, &mut chosen, &[
                    (Icon::Characters, "Characters", Action::Show(Modal::Characters), false, true),
                    (Icon::Elements, "Statistics", Action::Show(Modal::Statistics), false, true),
                ]));
                group(ui, "Writing", |ui| pick(ui, &mut chosen, &[
                    (Icon::Shortcuts, "Read aloud", Action::Show(Modal::ReadAloud), false, true),
                    (Icon::Options, "Sprint timer", Action::Show(Modal::Sprint), self.sprint.is_some(), true),
                ]));
            }
            "View" => {
                group(ui, "Views", |ui| pick(ui, &mut chosen, &[
                    (Icon::Elements, "Script", Action::Mode(story::Mode::Script), self.mode == story::Mode::Script, true),
                    (Icon::Dual, "Beat board", Action::Mode(story::Mode::Board), self.mode == story::Mode::Board, true),
                    (Icon::Navigator, "Scene cards", Action::Mode(story::Mode::Cards), self.mode == story::Mode::Cards, true),
                    (Icon::SelectAll, "Outline", Action::Mode(story::Mode::Outline), self.mode == story::Mode::Outline, true),
                    (Icon::Characters, "Structure", Action::Mode(story::Mode::Structure), self.mode == story::Mode::Structure, true),
                    (Icon::Notes, "Split view", Action::Split, self.split, self.mode != story::Mode::Script),
                ]));
                group(ui, "Panels", |ui| pick(ui, &mut chosen, &panels));
                group(ui, "Writing", |ui| pick(ui, &mut chosen, &[
                    (Icon::Navigator, "Focus mode", Action::Focus, self.focus, true),
                    (Icon::Elements, "Typewriter", Action::Typewriter, self.settings.typewriter, true),
                    (Icon::Deleted, "Deleted text", Action::ShowDeleted, self.settings.show_deleted, true),
                    (Icon::Characters, "Statistics", Action::Show(Modal::Statistics), false, true),
                ]));
                group(ui, "Window", |ui| pick(ui, &mut chosen, &[
                    (Icon::Dark, "Dark mode", Action::Dark, self.dark(ui.ctx()), true),
                    (Icon::Appearance, "Appearance", Action::Show(Modal::Appearance), false, true),
                    (Icon::Welcome, "Welcome", Action::Show(Modal::Welcome), false, true),
                ]));
            }
            "Format" => {
                group(ui, "Elements", |ui| {
                    let current = self.editor.block().kind.clone();
                    let columns = kinds.len().div_ceil(2);
                    egui::Grid::new("kinds").num_columns(columns).spacing([4.0, 2.0]).show(ui, |ui| {
                        for (index, kind) in kinds.iter().enumerate() {
                            if ui.selectable_label(current == *kind, kind).clicked() {
                                chosen = Some(Action::Kind(kind.clone()));
                            }
                            if index % columns == columns - 1 {
                                ui.end_row();
                            }
                        }
                    });
                });
                group(ui, "Custom", |ui| pick(ui, &mut chosen, &[(Icon::Elements, "Custom elements", Action::Show(Modal::CustomElements), false, true)]));
                group(ui, "Font", |ui| self.font_buttons(ui, &mut chosen));
                group(ui, "Dialogue", |ui| pick(ui, &mut chosen, &[
                    (Icon::Dual, "Dual dialogue", Action::Dual, false, true),
                    (Icon::Alternate, "Alternates", Action::Show(Modal::Alternates), false, dialogue),
                ]));
                group(ui, "Typing", |ui| pick(ui, &mut chosen, &[(Icon::Options, "Typing options", Action::Show(Modal::Typing), false, true)]));
            }
            "Production" => {
                let options = &self.editor.script.options;
                let omitted = self.editor.script.scenes().into_iter().rev().find(|scene| scene.index <= self.editor.caret.block).is_some_and(|scene| self.editor.script.blocks[scene.index].omitted);
                group(ui, "Revisions", |ui| pick(ui, &mut chosen, &[
                    (Icon::Options, "Revision sets", Action::Show(Modal::Revisions), false, true),
                    (Icon::SaveAs, "Mark changes", Action::Marking, options.marking.is_some(), true),
                    (Icon::Spelling, "Accept all", Action::ClearMarks, false, true),
                    (Icon::Undo, "Reject all", Action::RejectMarks, false, true),
                    (Icon::Find, "Compare", Action::Compare, false, true),
                ]));
                group(ui, "Numbering", |ui| pick(ui, &mut chosen, &[
                    (Icon::Elements, "Scene numbers", Action::SceneNumbers, options.scene_numbers, true),
                    (Icon::Scene, "Lock scenes", Action::LockScenes, options.scenes_locked, true),
                    (Icon::TitlePage, "Lock pages", Action::LockPages, !self.editor.script.locked_pages.is_empty(), true),
                    (Icon::Cut, "Omit scene", Action::Omit, omitted, true),
                ]));
                group(ui, "Breakdown", |ui| pick(ui, &mut chosen, &[
                    (Icon::Note, "Tag", Action::Show(Modal::Tag), false, selection),
                    (Icon::SelectAll, "Reports", Action::Show(Modal::Reports), false, true),
                ]));
            }
            _ => {
                group(ui, "Help", |ui| pick(ui, &mut chosen, &[
                    (Icon::Help, "Slate Help", Action::Show(Modal::Help), false, true),
                    (Icon::Shortcuts, "Shortcuts", Action::Show(Modal::Shortcuts), false, true),
                    (Icon::Welcome, "Welcome", Action::Show(Modal::Welcome), false, true),
                ]));
                group(ui, "Support", |ui| pick(ui, &mut chosen, &[
                    (Icon::Update, "Check for updates", Action::Show(Modal::Updates), false, true),
                    (Icon::Folder, "Error log folder", Action::ErrorLog, false, true),
                    (Icon::About, "About Slate", Action::Show(Modal::About), false, true),
                ]));
            }
        }
        if let Some(action) = chosen {
            self.act(ui, action);
        }
    }

    pub(super) fn font_buttons(&self, ui: &mut egui::Ui, chosen: &mut Option<Action>) {
        for (label, emphasis) in [("B", Emphasis::Bold), ("I", Emphasis::Italic), ("U", Emphasis::Underline), ("S", Emphasis::Strike), ("H", Emphasis::Highlight)] {
            let text = match emphasis {
                Emphasis::Bold => RichText::new(label).strong(),
                Emphasis::Italic => RichText::new(label).italics(),
                Emphasis::Underline => RichText::new(label).underline(),
                Emphasis::Strike => RichText::new(label).strikethrough(),
                Emphasis::Highlight => RichText::new(label).background_color(rgb(0xffe680)).color(rgb(0x292c30)),
            };
            let hint = match emphasis {
                Emphasis::Bold => "Bold",
                Emphasis::Italic => "Italic",
                Emphasis::Underline => "Underline",
                Emphasis::Strike => "Strikethrough",
                Emphasis::Highlight => "Highlight",
            };
            if ui.add_sized([30.0, 30.0], egui::Button::selectable(self.editor.emphasis_on(emphasis), text.size(15.0))).on_hover_text(hint).clicked() {
                *chosen = Some(Action::Emphasis(emphasis));
            }
        }
    }
}
