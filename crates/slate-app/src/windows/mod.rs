//! The windows Slate opens over the page: every dialog, the update message and Find and replace.

mod app;
mod output;
mod writing;

use super::*;

type Next = Option<(Modal, Option<Pending>)>;

impl App {
    pub(super) fn modals(&mut self, ui: &mut egui::Ui) {
        let mut next = None;
        match self.modal.clone() {
            Modal::None => {}
            Modal::Welcome => self.welcome_window(ui, &mut next),
            Modal::Shortcuts => self.shortcuts_window(ui, &mut next),
            Modal::About => self.about_window(ui, &mut next),
            Modal::License | Modal::Notices => self.notices_window(ui, &mut next),
            Modal::Help => self.help_window(ui, &mut next),
            Modal::Appearance => self.appearance_window(ui, &mut next),
            Modal::Live => self.live_window(ui, &mut next),
            Modal::Updates => self.updates_window(ui, &mut next),
            Modal::Typing => self.typing_window(ui, &mut next),
            Modal::Statistics => self.statistics_window(ui, &mut next),
            Modal::ReadAloud => self.read_aloud_window(ui, &mut next),
            Modal::Sprint => self.sprint_window(ui, &mut next),
            Modal::Revisions => self.revisions_window(ui, &mut next),
            Modal::Tag => self.tag_window(ui, &mut next),
            Modal::Reports => self.reports_window(ui, &mut next),
            Modal::Compare => self.compare_window(ui, &mut next),
            Modal::PdfOptions(printing) => self.pdf_window(ui, &mut next, printing),
            Modal::Templates => self.templates_window(ui, &mut next),
            Modal::PageSetup => self.page_setup_window(ui, &mut next),
            Modal::Versions => self.versions_window(ui, &mut next),
            Modal::Symbols => self.symbols_window(ui, &mut next),
            Modal::Characters => self.characters_window(ui, &mut next),
            Modal::CustomElements => self.custom_elements_window(ui, &mut next),
            Modal::Alternates => self.alternates_window(ui, &mut next),
            Modal::TitlePage => self.title_page_window(ui, &mut next),
            Modal::Discard(pending) => self.discard_window(ui, &mut next, pending),
        }
        if let Some((modal, pending)) = next {
            self.modal = modal;
            if let Some(pending) = pending {
                self.start(ui, pending);
            }
        }
    }

    pub(super) fn updates(&mut self, ui: &mut egui::Ui) {
        let context = ui.ctx().clone();
        let now = ui.input(|input| input.time);
        if self.settings.update_auto && self.updater.last_check.is_none_or(|last| now - last >= update::EVERY) {
            self.updater.check(&context, &self.settings.update_source, true);
        }
        if self.settings.update_auto {
            context.request_repaint_after_secs(update::EVERY as f32);
        }
        if self.update_hidden || self.modal == Modal::Updates {
            return;
        }
        let state = self.updater.state();
        let release = match &state {
            update::State::Available(release) if !self.updater.quiet || release.version != self.settings.update_skipped => release.clone(),
            update::State::Downloading(release, _) | update::State::Ready(release, _) => release.clone(),
            update::State::Failed(_) if !self.updater.quiet => update::Release::default(),
            _ => return,
        };
        let (mut later, mut skip, mut download, mut install, mut close) = (false, false, false, false, false);
        egui::Area::new(egui::Id::unique("update-notice")).anchor(egui::Align2::RIGHT_BOTTOM, Vec2::new(-18.0, -44.0)).order(egui::Order::Foreground).show(&context, |ui| {
            egui::Frame::window(ui.style()).inner_margin(egui::Margin::same(16)).show(ui, |ui| {
                ui.set_width(340.0);
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                match &state {
                    update::State::Failed(error) => {
                        ui.label(RichText::new("The update did not finish").size(15.0).strong());
                        ui.colored_label(ui.visuals().error_fg_color, error);
                        close = ui.button("Close").clicked();
                    }
                    update::State::Downloading(_, fraction) => {
                        ui.label(RichText::new(format!("Downloading Slate {}", release.version)).size(15.0).strong());
                        ui.add(egui::ProgressBar::new(*fraction).show_percentage());
                    }
                    update::State::Ready(..) => {
                        ui.label(RichText::new(format!("Slate {} is ready to install", release.version)).size(15.0).strong());
                        ui.label(if cfg!(windows) { "Slate closes, the setup opens, and your draft is kept." } else { "Slate closes, asks for your password to install the update, and opens again with your draft." });
                        ui.horizontal(|ui| {
                            install = primary(ui, "Install and Restart").clicked();
                            later = ui.button("Later").clicked();
                        });
                    }
                    _ => {
                        ui.label(RichText::new(format!("Slate {} is out", release.version)).size(15.0).strong());
                        ui.weak(format!("You have {}.", env!("CARGO_PKG_VERSION")));
                        if !release.notes.trim().is_empty() {
                            egui::ScrollArea::vertical().max_height(120.0).show(ui, |ui| ui.label(release.notes.trim()));
                        }
                        ui.horizontal(|ui| {
                            download = primary(ui, "Update Now").clicked();
                            later = ui.button("Later").clicked();
                            skip = ui.button("Skip This Version").clicked();
                        });
                    }
                }
            });
        });
        if download {
            self.updater.download(&context);
        }
        if install && self.updater.install() {
            context.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if skip {
            self.settings.update_skipped = release.version.clone();
            self.updater.dismiss();
        }
        if close {
            self.updater.dismiss();
        }
        if later {
            self.update_hidden = true;
        }
    }

    pub(super) fn find_window(&mut self, ui: &mut egui::Ui) {
        if !self.finding {
            return;
        }
        let mut message = None;
        let window = egui::Window::new("Find and replace").default_pos(ui.ctx().content_rect().right_top() + Vec2::new(-420.0, 170.0));
        if dialog(ui.ctx(), window, "Find and replace", |ui| {
            ui.set_width(360.0);
            egui::Grid::new("find").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
                let label = ui.label("Find");
                let find = ui.add(egui::TextEdit::singleline(&mut self.search.find).desired_width(260.0)).labelled_by(label.id);
                if self.find_focus {
                    find.request_focus();
                    self.find_focus = false;
                }
                if find.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
                    self.editor.find(&self.search, true);
                    self.pages.reveal = true;
                    find.request_focus();
                }
                ui.end_row();
                let label = ui.label("Replace");
                ui.add(egui::TextEdit::singleline(&mut self.search.replace).desired_width(260.0)).labelled_by(label.id);
                ui.end_row();
            });
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.search.match_case, "Match case");
                ui.checkbox(&mut self.search.whole_word, "Whole words");
            });
            let count = self.editor.matches(&self.search).len();
            ui.weak(if self.search.find.is_empty() { String::new() } else { plural(count, "match", "matches") });
            ui.horizontal(|ui| {
                if ui.button("Previous").clicked() {
                    self.editor.find(&self.search, false);
                    self.pages.reveal = true;
                }
                if ui.button("Next").clicked() {
                    self.editor.find(&self.search, true);
                    self.pages.reveal = true;
                }
                if ui.button("Replace").clicked() {
                    self.editor.replace_current(&self.search);
                    self.pages.reveal = true;
                }
                if ui.button("Replace all").clicked() {
                    message = Some(format!("Replaced {}", plural(self.editor.replace_all(&self.search), "match", "matches")));
                }
            });
        }) {
            self.finding = false;
        }
        if let Some(text) = message {
            self.say(ui, text);
        }
    }
}
