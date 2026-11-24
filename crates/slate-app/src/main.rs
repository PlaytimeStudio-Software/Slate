#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod editor;
mod files;
mod view;

use editor::{Editor, Emphasis, Pos};
use eframe::egui::{self, Align, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Key, KeyboardShortcut, Layout, Modifiers, RichText, Stroke, Vec2};
use files::{Session, Settings};
use slate_core::model::*;
use slate_core::paginate::scene_eighths;
use slate_core::{Script, TitlePage};
use std::path::PathBuf;
use std::sync::Arc;
use view::{PageView, Palette};

const TABS: [&str; 6] = ["Home", "File", "Edit", "View", "Format", "Help"];
const SHORTCUTS: [(&str, &str); 14] = [
    ("Tab", "Move to the element that usually comes next"),
    ("Shift + Tab", "Step back through the elements"),
    ("Enter", "Start the next paragraph"),
    ("Shift + Enter", "Break the line inside a paragraph"),
    ("Ctrl or Cmd + 1 to 9", "Scene Heading, Action, Character, Parenthetical, Dialogue, Transition, Shot, General, Outline Action"),
    ("Ctrl or Cmd + B, I, U", "Bold, italic, underline"),
    ("Ctrl or Cmd + Z", "Undo"),
    ("Ctrl or Cmd + Shift + Z", "Redo"),
    ("Ctrl or Cmd + N", "New screenplay"),
    ("Ctrl or Cmd + O", "Open"),
    ("Ctrl or Cmd + S", "Save"),
    ("Ctrl or Cmd + Shift + S", "Save as"),
    ("Ctrl or Cmd + A", "Select all"),
    ("Ctrl or Cmd + C, X, V", "Copy, cut, paste"),
];

#[derive(Clone, PartialEq)]
enum Pending {
    New,
    Open(Option<PathBuf>),
}

#[derive(PartialEq)]
enum Modal {
    None,
    Welcome,
    Shortcuts,
    About,
    TitlePage,
    Discard(Pending),
}

struct App {
    editor: Editor,
    path: Option<PathBuf>,
    saved: u64,
    stored: Option<u64>,
    settings: Settings,
    pages: PageView,
    tab: usize,
    modal: Modal,
    filter: String,
    message: Option<(String, f64)>,
    dark_applied: Option<bool>,
}

fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let faces: [(&str, &[u8]); 4] = [
        ("script", include_bytes!("../assets/CourierPrime-Regular.ttf")),
        ("script-bold", include_bytes!("../assets/CourierPrime-Bold.ttf")),
        ("script-italic", include_bytes!("../assets/CourierPrime-Italic.ttf")),
        ("script-bold-italic", include_bytes!("../assets/CourierPrime-BoldItalic.ttf")),
    ];
    for (name, bytes) in faces {
        fonts.font_data.insert(name.to_string(), Arc::new(FontData::from_static(bytes)));
        fonts.families.insert(FontFamily::Name(name.into()), vec![name.to_string()]);
    }
    fonts
}

fn visuals(dark: bool) -> egui::Visuals {
    let mut visuals = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    let (chrome, soft, line, ink, hover, active) = if dark {
        (rgb(0x232629), rgb(0x2a2c30), rgb(0x393d42), rgb(0xe5e6e8), rgb(0x383c41), rgb(0x4a4f56))
    } else {
        (rgb(0xfbfbfc), rgb(0xf2f2f3), rgb(0xdee0e2), rgb(0x292c30), rgb(0xe8e9eb), rgb(0xd6d8db))
    };
    visuals.panel_fill = chrome;
    visuals.window_fill = chrome;
    visuals.extreme_bg_color = if dark { rgb(0x1f2124) } else { Color32::WHITE };
    visuals.faint_bg_color = soft;
    visuals.window_stroke = Stroke::new(1.0, line);
    visuals.window_corner_radius = CornerRadius::same(10);
    visuals.override_text_color = Some(ink);
    visuals.selection.bg_fill = if dark { rgb(0x4a4f56) } else { rgb(0xc9cbce) };
    visuals.selection.stroke = Stroke::new(1.0, ink);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, line);
    for (widget, fill) in [(&mut visuals.widgets.inactive, soft), (&mut visuals.widgets.hovered, hover), (&mut visuals.widgets.active, active), (&mut visuals.widgets.open, hover)] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.bg_stroke = Stroke::NONE;
        widget.corner_radius = CornerRadius::same(6);
        widget.expansion = 0.0;
    }
    visuals
}

fn palette(dark: bool) -> Palette {
    if dark {
        Palette { field: rgb(0x161719), paper: rgb(0x2b2e32), ink: rgb(0xecedee), selection: rgb(0x4d5560), shadow: Color32::from_black_alpha(90) }
    } else {
        Palette { field: rgb(0xc9cbce), paper: Color32::WHITE, ink: rgb(0x222222), selection: rgb(0xc5d3e8), shadow: Color32::from_black_alpha(40) }
    }
}

fn group(ui: &mut egui::Ui, title: &str, contents: impl FnOnce(&mut egui::Ui)) {
    ui.vertical(|ui| {
        let buttons = ui.horizontal(|ui| {
            ui.set_min_height(36.0);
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

fn counted(count: usize, noun: &str) -> String {
    format!("{count} {noun}{}", if count == 1 { "" } else { "s" })
}

fn eighths(count: usize) -> String {
    let whole = count / 8;
    let part = count % 8;
    match (whole, part) {
        (0, part) => format!("{part}/8 pg"),
        (whole, 0) => format!("{whole} pg"),
        (whole, part) => format!("{whole} {part}/8 pg"),
    }
}

impl App {
    fn new(context: &eframe::CreationContext<'_>, argument: Option<PathBuf>) -> Self {
        context.egui_ctx.set_fonts(fonts());
        context.egui_ctx.all_styles_mut(|style| {
            style.spacing.button_padding = Vec2::new(9.0, 5.0);
            style.spacing.item_spacing = Vec2::new(6.0, 6.0);
            for font in style.text_styles.values_mut() {
                font.size *= 1.08;
            }
        });
        let settings = Settings::load();
        let session = Session::load();
        let mut app = Self {
            editor: Editor::new(Script::blank("Untitled Screenplay")),
            path: None,
            saved: 0,
            stored: None,
            modal: if settings.welcome && argument.is_none() { Modal::Welcome } else { Modal::None },
            settings,
            pages: PageView::focused(),
            tab: 0,
            filter: String::new(),
            message: None,
            dark_applied: None,
        };
        if let Some(path) = argument {
            app.open(path);
        } else if let Some(session) = session {
            app.editor = Editor::new(session.script);
            app.path = session.path;
            app.saved = if session.dirty { u64::MAX } else { 0 };
        }
        app
    }

    fn dirty(&self) -> bool {
        self.saved != self.editor.revision
    }

    fn say(&mut self, ui: &egui::Ui, text: impl Into<String>) {
        self.message = Some((text.into(), ui.input(|input| input.time)));
    }

    fn load(&mut self, script: Script, path: Option<PathBuf>) {
        self.editor = Editor::new(script);
        self.path = path;
        self.saved = self.editor.revision;
        self.stored = None;
        self.pages.reveal = true;
        self.pages.focus = true;
    }

    fn open(&mut self, path: PathBuf) -> Option<String> {
        match files::read(&path) {
            Ok((script, native)) => {
                self.settings.remember(&path);
                self.load(script, native.then_some(path));
                if !native {
                    self.saved = u64::MAX;
                }
                None
            }
            Err(error) => Some(error),
        }
    }

    fn start(&mut self, ui: &egui::Ui, pending: Pending) {
        if self.dirty() && self.modal != Modal::Discard(pending.clone()) {
            self.modal = Modal::Discard(pending);
            return;
        }
        self.modal = Modal::None;
        match pending {
            Pending::New => self.load(Script::blank("Untitled Screenplay"), None),
            Pending::Open(path) => {
                let Some(path) = path.or_else(files::pick_open) else { return };
                if let Some(error) = self.open(path) {
                    self.say(ui, format!("Could not open the file: {error}"));
                }
            }
        }
    }

    fn save(&mut self, ui: &egui::Ui, choose: bool) {
        let path = if choose { None } else { self.path.clone() };
        let Some(path) = path.or_else(|| files::pick_save(&self.editor.script.title, "Slate script", "slate")) else { return };
        match std::fs::write(&path, self.editor.script.to_json()) {
            Ok(()) => {
                self.settings.remember(&path);
                self.path = Some(path);
                self.saved = self.editor.revision;
                self.say(ui, "Saved");
            }
            Err(error) => self.say(ui, format!("Could not save: {error}")),
        }
    }

    fn export(&mut self, ui: &egui::Ui, label: &str, extension: &str) {
        let Some(path) = files::pick_save(&self.editor.script.title, label, extension) else { return };
        match std::fs::write(&path, files::export(&self.editor.script, extension)) {
            Ok(()) => self.say(ui, format!("Exported {}", path.display())),
            Err(error) => self.say(ui, format!("Could not export: {error}")),
        }
    }

    fn shortcuts(&mut self, ui: &egui::Ui) {
        let pressed = |modifiers: Modifiers, key: Key| ui.input_mut(|input| input.consume_shortcut(&KeyboardShortcut::new(modifiers, key)));
        let command = Modifiers::COMMAND;
        let shifted = Modifiers::COMMAND | Modifiers::SHIFT;
        if pressed(shifted, Key::S) {
            self.save(ui, true);
        } else if pressed(command, Key::S) {
            self.save(ui, false);
        }
        if pressed(command, Key::N) {
            self.start(ui, Pending::New);
        }
        if pressed(command, Key::O) {
            self.start(ui, Pending::Open(None));
        }
        if pressed(shifted, Key::Z) || pressed(command, Key::Y) {
            self.editor.redo();
        } else if pressed(command, Key::Z) {
            self.editor.undo();
        }
        if !self.pages.has_focus(ui) {
            return;
        }
        if pressed(command, Key::A) {
            self.editor.select_all();
        }
        for (key, emphasis) in [(Key::B, Emphasis::Bold), (Key::I, Emphasis::Italic), (Key::U, Emphasis::Underline)] {
            if pressed(command, key) {
                self.editor.toggle_emphasis(emphasis);
            }
        }
        let digits = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9];
        for (key, kind) in digits.into_iter().zip(KINDS) {
            if pressed(command, key) {
                self.editor.set_kind(kind);
            }
        }
    }

    fn top(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let (mark, _) = ui.allocate_exact_size(Vec2::splat(26.0), egui::Sense::hover());
            ui.painter().rect_filled(mark, 7.0, rgb(0x3c3f44));
            let slant = [(0.36, 0.34), (0.76, 0.34), (0.64, 0.66), (0.24, 0.66)].map(|(x, y)| mark.min + Vec2::new(x, y) * mark.size());
            ui.painter().add(egui::Shape::convex_polygon(slant.to_vec(), Color32::WHITE, Stroke::NONE));
            if ui.add_enabled(self.editor.can_undo(), egui::Button::new("Undo").frame(false)).clicked() {
                self.editor.undo();
            }
            if ui.add_enabled(self.editor.can_redo(), egui::Button::new("Redo").frame(false)).clicked() {
                self.editor.redo();
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.selectable_label(self.settings.dark, "Dark mode").clicked() {
                    self.settings.dark = !self.settings.dark;
                }
                let state = if self.dirty() { "Unsaved changes" } else if self.path.is_some() { "Saved" } else { "Not saved to a file" };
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
        ui.horizontal(|ui| {
            ui.set_min_height(58.0);
            match TABS[self.tab] {
                "Home" => {
                    group(ui, "File", |ui| self.file_buttons(ui, false));
                    group(ui, "Font", |ui| self.font_buttons(ui));
                    group(ui, "Script elements", |ui| {
                        self.element_picker(ui);
                        self.dual_button(ui);
                    });
                    group(ui, "Insert", |ui| {
                        if ui.button("Scene").clicked() {
                            self.editor.add_scene();
                            self.pages.reveal = true;
                            self.pages.focus = true;
                        }
                    });
                    group(ui, "Views", |ui| self.panel_buttons(ui));
                }
                "File" => {
                    group(ui, "Script", |ui| self.file_buttons(ui, true));
                    group(ui, "Export", |ui| {
                        for (label, extension) in [("Final Draft", "fdx"), ("Fountain", "fountain"), ("Plain text", "txt"), ("PDF", "pdf")] {
                            if ui.button(label).clicked() {
                                self.export(ui, label, extension);
                            }
                        }
                    });
                    group(ui, "Setup", |ui| {
                        if ui.button("Title page").clicked() {
                            self.modal = Modal::TitlePage;
                        }
                    });
                }
                "Edit" => {
                    group(ui, "History", |ui| {
                        if ui.add_enabled(self.editor.can_undo(), egui::Button::new("Undo")).clicked() {
                            self.editor.undo();
                        }
                        if ui.add_enabled(self.editor.can_redo(), egui::Button::new("Redo")).clicked() {
                            self.editor.redo();
                        }
                    });
                    group(ui, "Clipboard", |ui| {
                        let selected = self.editor.selection().is_some();
                        if ui.add_enabled(selected, egui::Button::new("Cut")).clicked() {
                            ui.ctx().copy_text(self.editor.selected_text());
                            self.editor.erase(false);
                        }
                        if ui.add_enabled(selected, egui::Button::new("Copy")).clicked() {
                            ui.ctx().copy_text(self.editor.selected_text());
                        }
                        if ui.button("Select all").clicked() {
                            self.editor.select_all();
                            self.pages.focus = true;
                        }
                    });
                }
                "View" => {
                    group(ui, "Panels", |ui| self.panel_buttons(ui));
                    group(ui, "Window", |ui| {
                        if ui.selectable_label(self.settings.dark, "Dark mode").clicked() {
                            self.settings.dark = !self.settings.dark;
                        }
                        if ui.button("Welcome").clicked() {
                            self.modal = Modal::Welcome;
                        }
                    });
                }
                "Format" => {
                    group(ui, "Elements", |ui| {
                        for kind in KINDS {
                            if ui.selectable_label(self.editor.block().kind == kind, kind).clicked() {
                                self.editor.set_kind(kind);
                                self.pages.focus = true;
                            }
                        }
                    });
                    group(ui, "Font", |ui| self.font_buttons(ui));
                    group(ui, "Dialogue", |ui| self.dual_button(ui));
                }
                _ => {
                    group(ui, "Slate", |ui| {
                        if ui.button("Welcome").clicked() {
                            self.modal = Modal::Welcome;
                        }
                        if ui.button("Shortcuts").clicked() {
                            self.modal = Modal::Shortcuts;
                        }
                        if ui.button("About").clicked() {
                            self.modal = Modal::About;
                        }
                    });
                }
            }
        });
        ui.add_space(2.0);
    }

    fn file_buttons(&mut self, ui: &mut egui::Ui, all: bool) {
        if ui.button("New").clicked() {
            self.start(ui, Pending::New);
        }
        if ui.button("Open").clicked() {
            self.start(ui, Pending::Open(None));
        }
        if ui.button("Save").clicked() {
            self.save(ui, false);
        }
        if all && ui.button("Save as").clicked() {
            self.save(ui, true);
        }
    }

    fn font_buttons(&mut self, ui: &mut egui::Ui) {
        let style = self.editor.block().style;
        for (label, on, emphasis) in [("B", style.bold, Emphasis::Bold), ("I", style.italic, Emphasis::Italic), ("U", style.underline, Emphasis::Underline)] {
            if ui.selectable_label(on, RichText::new(label).strong()).clicked() {
                self.editor.toggle_emphasis(emphasis);
                self.pages.focus = true;
            }
        }
    }

    fn element_picker(&mut self, ui: &mut egui::Ui) {
        let current = self.editor.block().kind.clone();
        egui::ComboBox::from_id_salt("element").selected_text(current.clone()).width(150.0).show_ui(ui, |ui| {
            for kind in KINDS {
                if ui.selectable_label(current == kind, kind).clicked() {
                    self.editor.set_kind(kind);
                    self.pages.focus = true;
                }
            }
        });
    }

    fn dual_button(&mut self, ui: &mut egui::Ui) {
        if ui.button("Dual dialogue").clicked() {
            if !self.editor.toggle_dual() {
                self.say(ui, "Select the second cue in two adjacent speeches");
            }
            self.pages.focus = true;
        }
    }

    fn panel_buttons(&mut self, ui: &mut egui::Ui) {
        if ui.selectable_label(self.settings.navigator, "Navigator").clicked() {
            self.settings.navigator = !self.settings.navigator;
        }
        if ui.selectable_label(self.settings.notes, "Notes").clicked() {
            self.settings.notes = !self.settings.notes;
        }
    }

    fn navigator(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        let scenes = self.editor.script.scenes();
        ui.horizontal(|ui| {
            ui.strong("Navigator");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.weak(counted(scenes.len(), "scene")));
        });
        ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Find a scene...").desired_width(f32::INFINITY));
        ui.add_space(4.0);
        let filter = self.filter.to_uppercase();
        let current = scenes.iter().rev().find(|scene| scene.index <= self.editor.caret.block).map(|scene| scene.index);
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for scene in scenes.iter().filter(|scene| scene.title.contains(&filter)) {
                let length = eighths(scene_eighths(&self.pages.layout.pagination, scene));
                let label = format!("{:02}  {}\n      Scene {} · {length}", scene.number, scene.title, scene.number);
                let button = egui::Button::selectable(current == Some(scene.index), RichText::new(label).size(12.0)).wrap();
                if ui.with_layout(Layout::top_down_justified(Align::Min), |ui| ui.add(button)).inner.clicked() {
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

    fn notes(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.strong("Script notes");
        ui.add_space(4.0);
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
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

    fn status(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let script = &self.editor.script;
            let scenes = script.scenes();
            let scene = scenes.iter().rev().find(|scene| scene.index <= self.editor.caret.block);
            ui.weak(scene.map_or("No scene".to_string(), |scene| format!("Scene {} · {}", scene.number, scene.title)));
            ui.weak(format!("Page {} of {}", self.pages.layout.page_of(self.editor.caret.block), self.pages.layout.pagination.pages.len()));
            ui.weak(format!("{} · {}", counted(script.word_count(), "word"), counted(scenes.len(), "scene")));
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

    fn modals(&mut self, ui: &mut egui::Ui) {
        let mut next = None;
        let window = |title: &str| egui::Window::new(title.to_string()).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO);
        match &self.modal {
            Modal::None => {}
            Modal::Welcome => {
                window("Welcome to Slate").show(ui.ctx(), |ui| {
                    ui.set_width(460.0);
                    ui.weak("Screenwriting studio");
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("New screenplay").clicked() {
                            next = Some((Modal::None, Some(Pending::New)));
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
                            if ui.button("Continue writing").clicked() {
                                next = Some((Modal::None, None));
                            }
                        });
                    });
                });
            }
            Modal::Shortcuts => {
                window("Keyboard shortcuts").show(ui.ctx(), |ui| {
                    egui::Grid::new("shortcuts").num_columns(2).spacing([18.0, 8.0]).show(ui, |ui| {
                        for (keys, action) in SHORTCUTS {
                            ui.monospace(keys);
                            ui.label(action);
                            ui.end_row();
                        }
                    });
                    if ui.button("Close").clicked() {
                        next = Some((Modal::None, None));
                    }
                });
            }
            Modal::About => {
                window("About Slate").show(ui.ctx(), |ui| {
                    ui.set_width(420.0);
                    ui.label(format!("Slate {}", env!("CARGO_PKG_VERSION")));
                    ui.label("Slate is Playtime Studio's screenwriting application for writing, planning, revising and preparing scripts for production.");
                    ui.label("Copyright (c) 2026 Playtime Studio. All rights reserved. Proprietary and confidential.");
                    if ui.button("Close").clicked() {
                        next = Some((Modal::None, None));
                    }
                });
            }
            Modal::TitlePage => {
                let mut page = self.editor.script.title_page.clone().unwrap_or_default();
                let before = page.clone();
                window("Title page").show(ui.ctx(), |ui| {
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
                    if ui.button("Close").clicked() {
                        next = Some((Modal::None, None));
                    }
                });
                if page != before {
                    let value = (page != TitlePage::default()).then_some(page);
                    self.editor.edit_script(|script| script.title_page = value);
                }
            }
            Modal::Discard(pending) => {
                let pending = pending.clone();
                window("Unsaved changes").show(ui.ctx(), |ui| {
                    ui.label(format!("\"{}\" has changes that are not saved to a file.", self.editor.script.title));
                    ui.horizontal(|ui| {
                        if ui.button("Discard changes").clicked() {
                            next = Some((Modal::Discard(pending.clone()), Some(pending.clone())));
                        }
                        if ui.button("Cancel").clicked() {
                            next = Some((Modal::None, None));
                        }
                    });
                });
            }
        }
        if let Some((modal, pending)) = next {
            self.modal = modal;
            if let Some(pending) = pending {
                self.start(ui, pending);
            }
        }
    }

    fn store(&mut self) {
        if self.stored == Some(self.editor.revision) {
            return;
        }
        self.stored = Some(self.editor.revision);
        Session { script: self.editor.script.clone(), path: self.path.clone(), dirty: self.dirty() }.save();
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if self.dark_applied != Some(self.settings.dark) {
            ui.ctx().set_visuals(visuals(self.settings.dark));
            self.dark_applied = Some(self.settings.dark);
            self.settings.save();
        }
        let before = self.settings.clone();
        let title = format!("{}{} — Slate", self.editor.script.title, if self.dirty() { " •" } else { "" });
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Title(title));
        if self.modal == Modal::None {
            self.shortcuts(ui);
        }
        if let Some((_, since)) = &self.message {
            if ui.input(|input| input.time) - since > 4.0 {
                self.message = None;
            }
        }
        self.pages.layout.refresh(&self.editor);
        egui::Panel::top("top").show(ui, |ui| self.top(ui));
        egui::Panel::bottom("status").show(ui, |ui| self.status(ui));
        if self.settings.navigator {
            egui::Panel::left("navigator").default_size(250.0).show(ui, |ui| self.navigator(ui));
        }
        if self.settings.notes {
            egui::Panel::right("notes").default_size(250.0).show(ui, |ui| self.notes(ui));
        }
        let colors = palette(self.settings.dark);
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
            ui.add_enabled_ui(self.modal == Modal::None, |ui| self.pages.show(ui, &mut self.editor, self.settings.zoom, &colors));
        });
        self.modals(ui);
        self.store();
        if self.settings != before {
            self.settings.save();
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        Session { script: self.editor.script.clone(), path: self.path.clone(), dirty: self.dirty() }.save();
        self.settings.save();
    }
}

fn main() -> eframe::Result {
    let argument = std::env::args_os().nth(1).map(PathBuf::from);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1440.0, 900.0]).with_min_inner_size([800.0, 600.0]).with_app_id("slate"),
        ..Default::default()
    };
    eframe::run_native("Slate", options, Box::new(move |context| Ok(Box::new(App::new(context, argument)))))
}
