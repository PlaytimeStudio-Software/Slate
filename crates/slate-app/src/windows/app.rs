//! The windows about Slate itself: welcome, help, appearance, updates, live sessions and typing options.

use super::*;

impl App {
    pub(super) fn welcome_window(&mut self, ui: &mut egui::Ui, next: &mut Next) {
        let logo = self.logo.id();
        if dialog(ui.ctx(), modal_window("Welcome to Slate"), "Welcome to Slate", |ui| {
            ui.set_width(460.0);
            ui.horizontal(|ui| {
                ui.add(egui::Image::new((logo, Vec2::splat(64.0))));
                ui.vertical(|ui| {
                    ui.add_space(8.0);
                    ui.label(RichText::new("Slate").size(24.0).strong());
                    ui.weak("Screenwriting, planning and production");
                });
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("New screenplay").clicked() {
                    *next = Some((Modal::Templates, None));
                }
                if ui.button("Open a file").clicked() {
                    *next = Some((Modal::None, Some(Pending::Open(None))));
                }
                if ui.button("Shortcuts").clicked() {
                    *next = Some((Modal::Shortcuts, None));
                }
            });
            ui.add_space(8.0);
            ui.separator();
            ui.weak("CURRENT DRAFT");
            ui.label(format!("{} · {} · {}", self.editor.script.title, counted(self.editor.script.scenes().len(), "scene"), counted(self.editor.script.word_count(), "word")));
            if !self.settings.recent.is_empty() {
                ui.add_space(6.0);
                ui.weak("RECENT SCRIPTS");
                for path in self.settings.recent.clone() {
                    let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
                    if ui.link(name).on_hover_text(path.display().to_string()).clicked() {
                        *next = Some((Modal::None, Some(Pending::Open(Some(path)))));
                    }
                }
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.settings.welcome, "Show this window when Slate starts");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if primary(ui, "Continue writing").clicked() {
                        *next = Some((Modal::None, None));
                    }
                });
            });
        }) {
            *next = Some((Modal::None, None));
        }
    }

    pub(super) fn shortcuts_window(&mut self, ui: &mut egui::Ui, next: &mut Next) {
        if dialog(ui.ctx(), modal_window("Keyboard shortcuts"), "Keyboard shortcuts", |ui| {
            egui::Grid::new("shortcuts").num_columns(2).spacing([18.0, 8.0]).show(ui, |ui| {
                for (keys, action) in SHORTCUTS {
                    ui.monospace(keys);
                    ui.label(action);
                    ui.end_row();
                }
            });
        }) {
            *next = Some((Modal::None, None));
        }
    }

    pub(super) fn about_window(&mut self, ui: &mut egui::Ui, next: &mut Next) {
        let logo = self.logo.id();
        if dialog(ui.ctx(), modal_window("About Slate"), "About Slate", |ui| {
            ui.set_width(520.0);
            ui.horizontal(|ui| {
                ui.add(egui::Image::new((logo, Vec2::splat(64.0))));
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.add_space(6.0);
                    ui.label(RichText::new(format!("Slate {}", env!("CARGO_PKG_VERSION"))).size(20.0).strong());
                    ui.label("A screenwriting application for writing, planning and revising scripts.");
                });
            });
            ui.add_space(4.0);
            ui.weak("Industry-standard pages, Final Draft and Fountain files, beat board and scene cards, revisions, breakdown and reports.");
            ui.add_space(2.0);
            ui.label(RichText::new("Copyright © 2026 Playtime Studio. All rights reserved. Proprietary and confidential. For use by Playtime Studio and people it has authorized only. Do not copy or share.").size(12.5));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("License Agreement").clicked() {
                    *next = Some((Modal::License, None));
                }
                if ui.button("Third-Party Notices").clicked() {
                    *next = Some((Modal::Notices, None));
                }
            });
        }) {
            *next = Some((Modal::None, None));
        }
    }

    pub(super) fn notices_window(&mut self, ui: &mut egui::Ui, next: &mut Next) {
        let license = self.modal == Modal::License;
        let title = if license { "License Agreement" } else { "Third-Party Notices" };
        let text = if license { include_str!("../../../../build/license.txt") } else { include_str!("../../../../THIRD-PARTY-NOTICES.txt") };
        if dialog(ui.ctx(), modal_window(title), title, |ui| {
            ui.set_width(680.0);
            let lines: Vec<&str> = text.lines().collect();
            let height = ui.text_style_height(&egui::TextStyle::Monospace);
            egui::Frame::new().fill(ui.visuals().extreme_bg_color).corner_radius(8.0).inner_margin(12.0).show(ui, |ui| {
                egui::ScrollArea::both().max_height(440.0).max_width(656.0).auto_shrink(false).show_rows(ui, height, lines.len(), |ui, rows| {
                    for line in &lines[rows] {
                        ui.add(egui::Label::new(RichText::new(*line).monospace().size(12.0)).extend());
                    }
                });
            });
            ui.horizontal(|ui| {
                if ui.button("Back").clicked() {
                    *next = Some((Modal::About, None));
                }
            });
        }) {
            *next = Some((Modal::None, None));
        }
    }

    pub(super) fn help_window(&mut self, ui: &mut egui::Ui, next: &mut Next) {
        let mut topic = self.help_topic;
        let mut opened = false;
        if dialog(ui.ctx(), modal_window("Slate Help"), "Slate Help", |ui| {
            let room = ui.ctx().content_rect().size() - Vec2::new(80.0, 220.0);
            ui.set_width(820.0_f32.min(room.x));
            let search = ui.add(egui::TextEdit::singleline(&mut self.help_search).hint_text("Search the guides...").desired_width(190.0));
            if ui.memory(|memory| memory.focused().is_none()) {
                search.request_focus();
            }
            let found = help::search(&self.help_search);
            let searching = !self.help_search.trim().is_empty();
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(190.0);
                    for (index, guide) in help::GUIDES.iter().enumerate().filter(|(index, _)| !searching || found.iter().any(|(guide, _)| guide == index)) {
                        let button = egui::Button::selectable(topic == index, help::title(guide)).min_size(Vec2::new(190.0, 30.0));
                        if ui.add(button).clicked() {
                            topic = index;
                            opened = true;
                        }
                    }
                });
                ui.separator();
                ui.vertical(|ui| {
                    egui::ScrollArea::vertical().id_salt(("help", topic)).max_height(480.0_f32.min(room.y)).min_scrolled_height(480.0_f32.min(room.y)).auto_shrink([false, false]).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 7.0;
                        if searching {
                            if found.is_empty() {
                                ui.weak("No guide mentions that.");
                            }
                            for (index, lines) in &found {
                                if ui.link(RichText::new(help::title(help::GUIDES[*index])).size(16.0).strong()).clicked() {
                                    topic = *index;
                                    opened = true;
                                }
                                for line in lines {
                                    ui.add(egui::Label::new(line.as_str()).wrap());
                                }
                                ui.add_space(6.0);
                            }
                            return;
                        }
                        ui.label(RichText::new(help::title(help::GUIDES[topic])).size(21.0).strong());
                        ui.add_space(2.0);
                        help::show(ui, help::GUIDES[topic]);
                    });
                });
            });
        }) {
            *next = Some((Modal::None, None));
        }
        self.help_topic = topic;
        if opened {
            self.help_search.clear();
        }
    }

    pub(super) fn appearance_window(&mut self, ui: &mut egui::Ui, next: &mut Next) {
        let mut settings = self.settings.clone();
        let dark = self.dark(ui.ctx());
        if dialog(ui.ctx(), modal_window("Appearance"), "Appearance", |ui| {
            ui.set_width(380.0);
            ui.weak("MODE");
            ui.horizontal(|ui| {
                for (value, label) in [(Appearance::Light, "Light"), (Appearance::Dark, "Dark"), (Appearance::System, if cfg!(windows) { "Match Windows" } else { "Match system" })] {
                    ui.selectable_value(&mut settings.appearance, value, label);
                }
            });
            ui.add_space(6.0);
            ui.weak("INTERFACE SIZE");
            ui.horizontal(|ui| {
                for (size, label) in [(0.9, "90%"), (1.0, "100%"), (1.1, "110%"), (1.25, "125%"), (1.5, "150%")] {
                    ui.selectable_value(&mut settings.interface_size, size, label);
                }
            });
            ui.add_space(6.0);
            ui.weak("ACCENT COLOR");
            for (index, (name, _, _)) in ACCENTS.iter().enumerate() {
                let response = ui.horizontal(|ui| {
                    let (swatch, _) = ui.allocate_exact_size(Vec2::splat(20.0), egui::Sense::hover());
                    ui.painter().circle_filled(swatch.center(), 9.0, accent(index, dark));
                    if settings.accent == index {
                        ui.painter().circle_stroke(swatch.center(), 9.0 + 3.0, Stroke::new(2.0, accent(index, dark)));
                    }
                    ui.selectable_label(settings.accent == index, *name)
                });
                if response.inner.clicked() {
                    settings.accent = index;
                }
            }
        }) {
            *next = Some((Modal::None, None));
        }
        self.settings = settings;
    }

    pub(super) fn live_window(&mut self, ui: &mut egui::Ui, next: &mut Next) {
        let mut start = false;
        let mut join = false;
        let mut end = false;
        let mut follow = None;
        let joining = self.joining.is_some();
        let mut name = self.settings.live_name.clone();
        let mut address = self.settings.live_address.clone();
        let mut view_only = self.live_view_only;
        if dialog(ui.ctx(), modal_window("Live session"), "Live session", |ui| {
            ui.set_width(460.0);
            match &self.live {
                None => {
                    ui.horizontal(|ui| {
                        ui.label("Your name");
                        ui.add(egui::TextEdit::singleline(&mut name).desired_width(240.0));
                    });
                    ui.add_space(6.0);
                    ui.label(RichText::new("Host this script").strong());
                    ui.weak("Co-writers on this network join with your computer's address and a code. Only you can save.");
                    ui.checkbox(&mut view_only, "Guests can only watch");
                    start = ui.add_enabled_ui(!joining, |ui| primary(ui, "Start hosting")).inner.clicked();
                    ui.add_space(8.0);
                    ui.separator();
                    ui.label(RichText::new("Join a co-writer").strong());
                    egui::Grid::new("join").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                        ui.label("Address");
                        ui.add(egui::TextEdit::singleline(&mut address).hint_text("192.168.1.20").desired_width(240.0));
                        ui.end_row();
                        ui.label("Code");
                        ui.add(egui::TextEdit::singleline(&mut self.live_code).hint_text("8 digits").desired_width(120.0));
                        ui.end_row();
                    });
                    ui.weak("Your own script is set aside while you are a guest and comes back when you leave.");
                    ui.horizontal(|ui| {
                        join = ui.add_enabled(!joining, egui::Button::new("Join")).clicked();
                        if joining {
                            ui.spinner();
                            ui.weak("Joining...");
                        }
                    });
                }
                Some(session) => {
                    match &session.role {
                        live::Role::Host(host) => {
                            ui.label("You are hosting. Give your co-writers the address and code:");
                            egui::Grid::new("hosting").num_columns(3).spacing([12.0, 8.0]).show(ui, |ui| {
                                for found in &host.addresses {
                                    ui.label("Address");
                                    ui.monospace(found);
                                    if ui.small_button("Copy").clicked() {
                                        ui.ctx().copy_text(found.clone());
                                    }
                                    ui.end_row();
                                }
                                ui.label("Code");
                                ui.monospace(&host.code);
                                if ui.small_button("Copy").clicked() {
                                    ui.ctx().copy_text(host.code.clone());
                                }
                                ui.end_row();
                            });
                            let mut watching = session.view_only;
                            if ui.checkbox(&mut watching, "Guests can only watch").changed() {
                                host.set_view_only(watching);
                            }
                            if cfg!(windows) {
                                ui.weak("Windows may ask whether to let Slate through the firewall the first time; allow it on private networks.");
                            }
                        }
                        live::Role::Guest(guest) => {
                            ui.label(format!("You joined the session at {}.", guest.address));
                            if !session.can_edit() {
                                ui.weak("The host has made this a session where guests only watch.");
                            }
                            ui.weak("Only the host can save. Leaving brings back your own script.");
                        }
                    }
                    if let Some(status) = &session.status {
                        ui.colored_label(ui.visuals().warn_fg_color, status);
                    }
                    ui.add_space(4.0);
                    ui.label(RichText::new("People").strong());
                    for person in &session.people {
                        ui.horizontal(|ui| {
                            let (dot, _) = ui.allocate_exact_size(Vec2::splat(14.0), egui::Sense::hover());
                            ui.painter().circle_filled(dot.center(), 5.0, person_color(person.color));
                            let mut label = person.name.clone();
                            if person.id == session.me.id {
                                label.push_str(" (you)");
                            } else if person.host {
                                label.push_str(" (host)");
                            }
                            ui.label(label);
                            if person.id != session.me.id {
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let following = self.follow.as_ref().is_some_and(|(id, _)| *id == person.id);
                                    if ui.selectable_label(following, if following { "Following" } else { "Follow" }).clicked() {
                                        follow = Some(if following { None } else { Some(person.id.clone()) });
                                    }
                                });
                            }
                        });
                    }
                    ui.add_space(6.0);
                    let ends = session.is_host() && (session.view_only || session.people.len() < 2);
                    end = ui.button(if ends { "End session" } else { "Leave" }).clicked();
                    if session.is_host() && !ends {
                        ui.weak("The guest who has been here longest takes over hosting.");
                    }
                }
            }
            if let Some(error) = &self.live_error {
                ui.colored_label(ui.visuals().error_fg_color, error);
            }
        }) {
            *next = Some((Modal::None, None));
        }
        self.settings.live_name = name.clone();
        self.settings.live_address = address.clone();
        self.live_view_only = view_only;
        if let Some(choice) = follow {
            self.follow = choice.map(|id| (id, None));
        }
        if start {
            match live::Session::host(ui.ctx(), &mut self.editor, &name, view_only) {
                Ok(session) => {
                    self.live = Some(session);
                    self.live_error = None;
                }
                Err(error) => self.live_error = Some(error),
            }
        }
        if join && !joining {
            self.live_error = None;
            let (context, code) = (ui.ctx().clone(), self.live_code.clone());
            self.joining = Some(std::thread::spawn(move || live::Session::join(&context, &address, &code, &name)));
        }
        if end {
            self.leave_live(ui, None);
        }
    }

    pub(super) fn updates_window(&mut self, ui: &mut egui::Ui, next: &mut Next) {
        let state = self.updater.state();
        let mut check = false;
        let mut download = false;
        let mut install = false;
        let mut settings = self.settings.clone();
        if dialog(ui.ctx(), modal_window("Check for Updates"), "Check for Updates", |ui| {
            ui.set_width(520.0);
            ui.label(RichText::new(format!("You have Slate {}.", env!("CARGO_PKG_VERSION"))));
            match &state {
                update::State::Idle => {}
                update::State::Checking => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Checking for a newer version...");
                    });
                }
                update::State::Latest(newest) => {
                    ui.label(format!("You have the latest version (the newest release is {newest})."));
                }
                update::State::Available(release) => {
                    ui.label(RichText::new(format!("Slate {} is out.", release.version)).strong());
                    if !release.notes.trim().is_empty() {
                        egui::ScrollArea::vertical().max_height(140.0).show(ui, |ui| ui.label(release.notes.trim()));
                    }
                }
                update::State::Downloading(release, fraction) => {
                    ui.label(format!("Downloading Slate {}...", release.version));
                    ui.add(egui::ProgressBar::new(*fraction).show_percentage());
                }
                update::State::Ready(release, _) => {
                    let how = if cfg!(windows) { "closes Slate and runs the setup" } else { "closes Slate, asks for your password to install the update, and opens Slate again" };
                    ui.label(format!("Slate {} is downloaded and checked. Install and Restart {how}; your draft is kept.", release.version));
                }
                update::State::Failed(error) => {
                    ui.colored_label(ui.visuals().error_fg_color, error);
                }
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.add_enabled(!self.updater.busy() && !matches!(state, update::State::Ready(..)), egui::Button::new("Check Now")).clicked() {
                    check = true;
                }
                if matches!(state, update::State::Available(_)) && primary(ui, "Download").clicked() {
                    download = true;
                }
                if matches!(state, update::State::Ready(..)) && primary(ui, "Install and Restart").clicked() {
                    install = true;
                }
            });
            ui.add_space(6.0);
            ui.separator();
            egui::Grid::new("update-source").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                ui.label("Update source");
                ui.add(egui::TextEdit::singleline(&mut settings.update_source).desired_width(380.0));
                ui.end_row();
            });
            ui.checkbox(&mut settings.update_auto, "Check when Slate starts and every few hours, and show a message when a new version is out");
        }) {
            *next = Some((Modal::None, None));
        }
        if settings.update_source.trim().is_empty() {
            settings.update_source = update::DEFAULT_SOURCE.to_string();
        }
        self.settings = settings;
        if check {
            self.updater.check(ui.ctx(), &self.settings.update_source, false);
        }
        if download {
            self.updater.download(ui.ctx());
        }
        if install && self.updater.install() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if matches!(next, Some((Modal::None, _))) && matches!(self.updater.state(), update::State::Failed(_) | update::State::Latest(_)) {
            self.updater.dismiss();
        }
    }

    pub(super) fn typing_window(&mut self, ui: &mut egui::Ui, next: &mut Next) {
        let mut contd = self.editor.script.options.auto_contd;
        if dialog(ui.ctx(), modal_window("Typing options"), "Typing options", |ui| {
            ui.set_width(420.0);
            ui.checkbox(&mut contd, "Add (CONT'D) when a character speaks again in the same scene");
            ui.weak("Saved with this script.");
            ui.add_space(6.0);
            ui.checkbox(&mut self.settings.parentheses, "Add brackets to a new parenthetical");
            ui.checkbox(&mut self.settings.smart_quotes, "Turn straight quotes into curly quotes");
            ui.checkbox(&mut self.settings.smart_dashes, "Turn two hyphens into a dash");
            ui.add_space(6.0);
        }) {
            *next = Some((Modal::None, None));
        }
        if contd != self.editor.script.options.auto_contd {
            self.editor.edit_script(|script| script.options.auto_contd = contd);
        }
    }
}
