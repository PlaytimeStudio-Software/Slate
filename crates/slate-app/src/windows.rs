//! The windows Slate opens over the page: every dialog, the update message and Find and replace.

use super::*;

impl App {
    pub(super) fn modals(&mut self, ui: &mut egui::Ui) {
        let mut next = None;
        match &self.modal {
            Modal::None => {}
            Modal::Welcome => {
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
                            next = Some((Modal::Templates, None));
                        }
                        if ui.button("Open a file").clicked() {
                            next = Some((Modal::None, Some(Pending::Open(None))));
                        }
                        if ui.button("Shortcuts").clicked() {
                            next = Some((Modal::Shortcuts, None));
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
                                next = Some((Modal::None, Some(Pending::Open(Some(path)))));
                            }
                        }
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut self.settings.welcome, "Show this window when Slate starts");
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if primary(ui, "Continue writing").clicked() {
                                next = Some((Modal::None, None));
                            }
                        });
                    });
                }) {
                    next = Some((Modal::None, None));
                }
            }
            Modal::Shortcuts => {
                if dialog(ui.ctx(), modal_window("Keyboard shortcuts"), "Keyboard shortcuts", |ui| {
                    egui::Grid::new("shortcuts").num_columns(2).spacing([18.0, 8.0]).show(ui, |ui| {
                        for (keys, action) in SHORTCUTS {
                            ui.monospace(keys);
                            ui.label(action);
                            ui.end_row();
                        }
                    });
                }) {
                    next = Some((Modal::None, None));
                }
            }
            Modal::About => {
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
                            next = Some((Modal::License, None));
                        }
                        if ui.button("Third-Party Notices").clicked() {
                            next = Some((Modal::Notices, None));
                        }
                    });
                }) {
                    next = Some((Modal::None, None));
                }
            }
            Modal::License | Modal::Notices => {
                let license = self.modal == Modal::License;
                let title = if license { "License Agreement" } else { "Third-Party Notices" };
                let text = if license { include_str!("../../../build/license.txt") } else { include_str!("../../../THIRD-PARTY-NOTICES.txt") };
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
                            next = Some((Modal::About, None));
                        }
                    });
                }) {
                    next = Some((Modal::None, None));
                }
            }
            Modal::Help => {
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
                    next = Some((Modal::None, None));
                }
                self.help_topic = topic;
                if opened {
                    self.help_search.clear();
                }
            }
            Modal::Appearance => {
                let mut settings = self.settings.clone();
                let dark = self.dark(ui.ctx());
                if dialog(ui.ctx(), modal_window("Appearance"), "Appearance", |ui| {
                    ui.set_width(380.0);
                    ui.weak("MODE");
                    ui.horizontal(|ui| {
                        for (value, label) in [(Appearance::Light, "Light"), (Appearance::Dark, "Dark"), (Appearance::System, "Match Windows")] {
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
                    next = Some((Modal::None, None));
                }
                self.settings = settings;
            }
            Modal::Live => {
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
                                    ui.weak("Windows may ask whether to let Slate through the firewall the first time; allow it on private networks.");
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
                            end = ui.button(if session.is_host() { "End session" } else { "Leave" }).clicked();
                        }
                    }
                    if let Some(error) = &self.live_error {
                        ui.colored_label(ui.visuals().error_fg_color, error);
                    }
                }) {
                    next = Some((Modal::None, None));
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
            Modal::Updates => {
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
                            ui.label(format!("Slate {} is downloaded and checked. Install and Restart closes Slate and runs the setup; your draft is kept.", release.version));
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
                    next = Some((Modal::None, None));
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
            Modal::Typing => {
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
                    next = Some((Modal::None, None));
                }
                if contd != self.editor.script.options.auto_contd {
                    self.editor.edit_script(|script| script.options.auto_contd = contd);
                }
            }
            Modal::Statistics => {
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
                    next = Some((Modal::None, None));
                }
            }
            Modal::ReadAloud => {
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
                    next = Some((Modal::None, None));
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
            Modal::Sprint => {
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
                                next = Some((Modal::None, None));
                            }
                        }
                    }
                }) {
                    next = Some((Modal::None, None));
                }
            }
            Modal::Revisions => {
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
                    next = Some((Modal::None, None));
                }
                if sets != self.editor.script.revisions || marking != self.editor.script.options.marking {
                    self.editor.edit_script(|script| {
                        script.revisions = sets;
                        script.options.marking = marking;
                    });
                }
            }
            Modal::Tag => {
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
                            next = Some((Modal::None, None));
                        }
                        if ui.button("Cancel").clicked() {
                            next = Some((Modal::None, None));
                        }
                    });
                }) {
                    next = Some((Modal::None, None));
                }
            }
            Modal::Reports => {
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
                    next = Some((Modal::None, None));
                }
                if let Some(index) = remove_tag {
                    self.editor.edit_script(|script| {
                        script.tags.remove(index);
                    });
                }
                if let Some((name, text)) = export {
                    if let Some(path) = files::pick_save(&format!("{} {name} report", self.editor.script.title), "Spreadsheet", "csv") {
                        match std::fs::write(&path, text) {
                            Ok(()) => self.say(ui, format!("Exported {}", path.display())),
                            Err(error) => self.say(ui, format!("Could not export: {error}")),
                        }
                    }
                }
            }
            Modal::Compare => {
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
                    next = Some((Modal::None, None));
                }
                if let Some(index) = jump {
                    let last = self.editor.script.blocks.len() - 1;
                    self.editor.set_caret(Pos { block: index.min(last), offset: 0 }, false);
                    self.pages.reveal = true;
                }
            }
            Modal::PdfOptions(printing) => {
                let printing = *printing;
                let mut go = false;
                if dialog(ui.ctx(), modal_window(if printing { "Print" } else { "Export PDF" }), if printing { "Print" } else { "Export PDF" }, |ui| {
                    ui.set_width(400.0);
                    egui::Grid::new("pdf").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
                        ui.label("Pages");
                        ui.horizontal(|ui| {
                            ui.add(egui::DragValue::new(&mut self.pdf.first_page).range(0..=999).prefix("from "));
                            ui.add(egui::DragValue::new(&mut self.pdf.last_page).range(0..=999).prefix("to "));
                            ui.weak("0 means all");
                        });
                        ui.end_row();
                        ui.label("Watermark");
                        ui.add(egui::TextEdit::singleline(&mut self.pdf.watermark).desired_width(240.0));
                        ui.end_row();
                        ui.label("Header");
                        ui.add(egui::TextEdit::singleline(&mut self.pdf.header).desired_width(240.0));
                        ui.end_row();
                        ui.label("Footer");
                        ui.add(egui::TextEdit::singleline(&mut self.pdf.footer).desired_width(240.0));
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
                            next = Some((Modal::None, None));
                        }
                    });
                }) {
                    next = Some((Modal::None, None));
                }
                if go {
                    next = Some((Modal::None, None));
                    if printing {
                        if let Err(error) = files::print(&self.editor.script, &self.pdf) {
                            self.say(ui, format!("Could not open the PDF for printing: {error}"));
                        }
                    } else if let Some(path) = files::pick_save(&self.editor.script.title, "PDF", "pdf") {
                        match std::fs::write(&path, slate_core::pdf::export_with(&self.editor.script, &self.pdf)) {
                            Ok(()) => self.say(ui, format!("Exported {}", path.display())),
                            Err(error) => self.say(ui, format!("Could not export: {error}")),
                        }
                    }
                }
            }
            Modal::Templates => {
                if dialog(ui.ctx(), modal_window("New screenplay"), "New screenplay", |ui| {
                    ui.set_width(420.0);
                    ui.with_layout(Layout::top_down_justified(Align::Min), |ui| {
                        for template in &slate_core::templates::TEMPLATES {
                            let label = RichText::new(format!("{}\n{}", template.name, template.description));
                            if ui.add(egui::Button::new(label).shortcut_text("").min_size(Vec2::new(400.0, 44.0))).clicked() {
                                next = Some((Modal::None, Some(Pending::New(template.name))));
                            }
                        }
                    });
                    if ui.button("Cancel").clicked() {
                        next = Some((Modal::None, None));
                    }
                }) {
                    next = Some((Modal::None, None));
                }
            }
            Modal::PageSetup => {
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
                    next = Some((Modal::None, None));
                }
                if options != self.editor.script.options {
                    self.editor.edit_script(|script| script.options = options);
                }
            }
            Modal::Versions => {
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
                    next = Some((Modal::None, None));
                }
                if let Some(script) = restore {
                    self.editor.edit_script(|current| *current = script);
                    self.editor.set_caret(Pos::default(), false);
                    next = Some((Modal::None, None));
                    self.say(ui, "Version restored. Undo brings back the previous text.");
                }
            }
            Modal::Symbols => {
                if dialog(ui.ctx(), modal_window("Insert symbol"), "Insert symbol", |ui| {
                    egui::Grid::new("symbols").spacing([4.0, 4.0]).show(ui, |ui| {
                        for (index, symbol) in SYMBOLS.iter().enumerate() {
                            if ui.add_sized([34.0, 34.0], egui::Button::new(RichText::new(*symbol).size(17.0))).clicked() {
                                self.editor.insert_symbol(symbol);
                                next = Some((Modal::None, None));
                            }
                            if index % 10 == 9 {
                                ui.end_row();
                            }
                        }
                    });
                }) {
                    next = Some((Modal::None, None));
                }
            }
            Modal::Characters => {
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
                                    next = Some((Modal::None, None));
                                }
                                ui.end_row();
                            }
                        });
                    });
                    ui.add_space(6.0);
                }) {
                    next = Some((Modal::None, None));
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
            Modal::CustomElements => {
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
                    next = Some((Modal::None, None));
                }
                if elements != self.editor.script.custom_elements {
                    self.editor.edit_script(|script| script.custom_elements = elements);
                }
            }
            Modal::Alternates => {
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
                    next = Some((Modal::None, None));
                }
                if let Some(change) = change {
                    self.editor.edit_script(change);
                }
            }
            Modal::TitlePage => {
                let mut page = self.editor.script.title_page.clone().unwrap_or_default();
                let before = page.clone();
                if dialog(ui.ctx(), modal_window("Title page"), "Title page", |ui| {
                    ui.set_width(420.0);
                    egui::Grid::new("title-page").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                        let fields: [(&str, &mut String); 5] = [("Credit", &mut page.credit), ("Author", &mut page.author), ("Source", &mut page.source), ("Draft date", &mut page.draft_date), ("Contact", &mut page.contact)];
                        for (label, value) in fields {
                            ui.label(label);
                            if label == "Contact" || label == "Source" {
                                ui.add(egui::TextEdit::multiline(value).desired_rows(2).desired_width(300.0));
                            } else {
                                ui.add(egui::TextEdit::singleline(value).desired_width(300.0));
                            }
                            ui.end_row();
                        }
                    });
                }) {
                    next = Some((Modal::None, None));
                }
                if page != before {
                    let value = (page != TitlePage::default()).then_some(page);
                    self.editor.edit_script(|script| script.title_page = value);
                }
            }
            Modal::Discard(pending) => {
                let pending = pending.clone();
                if dialog(ui.ctx(), modal_window("Unsaved changes"), "Unsaved changes", |ui| {
                    ui.label(format!("\"{}\" has changes that are not saved to a file.", self.editor.script.title));
                    ui.horizontal(|ui| {
                        if ui.button("Discard changes").clicked() {
                            next = Some((Modal::Discard(pending.clone()), Some(pending.clone())));
                        }
                        if ui.button("Cancel").clicked() {
                            next = Some((Modal::None, None));
                        }
                    });
                }) {
                    next = Some((Modal::None, None));
                }
            }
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
                        ui.label("Slate closes, the setup opens, and your draft is kept.");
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
                ui.label("Find");
                let find = ui.add(egui::TextEdit::singleline(&mut self.search.find).desired_width(260.0));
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
                ui.label("Replace");
                ui.add(egui::TextEdit::singleline(&mut self.search.replace).desired_width(260.0));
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
