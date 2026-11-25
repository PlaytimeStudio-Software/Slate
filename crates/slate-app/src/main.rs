#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod editor;
mod files;
mod help;
mod icons;
mod live;
mod log;
mod speech;
mod spelling;
mod story;
mod suggest;
mod update;
mod view;

use editor::{Editor, Emphasis, Pos};
use eframe::egui::{self, Align, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Key, KeyboardShortcut, Layout, Modifiers, RichText, Stroke, Vec2};
use files::{Appearance, Session, Settings};
use icons::Icon;
use slate_core::model::*;
use slate_core::paginate::scene_eighths;
use slate_core::production::{self, CATEGORIES, REVISION_COLORS};
use slate_core::{Script, TitlePage};
use std::path::PathBuf;
use std::sync::Arc;
use view::{PageView, Palette};

const TABS: [&str; 9] = ["Home", "File", "Edit", "Insert", "View", "Format", "Tools", "Production", "Help"];
const SYMBOLS: [&str; 30] = ["©", "®", "™", "•", "—", "–", "…", "§", "¶", "†", "‡", "°", "±", "×", "÷", "½", "¼", "¾", "€", "£", "¥", "¢", "“", "”", "‘", "’", "«", "»", "♪", "♥"];
const SHORTCUTS: [(&str, &str); 23] = [
    ("F1", "Slate Help"),
    ("F6", "Move between the page and the rest of the window; then Tab moves through the buttons"),
    ("Tab", "Move to the element that usually comes next, or accept a suggestion"),
    ("Shift + Tab", "Step back through the elements"),
    ("Enter", "Start the next paragraph; on an empty line, choose an element"),
    ("Up, Down, Esc", "Move through or close suggestions"),
    ("Shift + Enter", "Break the line inside a paragraph"),
    ("Ctrl + 1 to 9", "Scene Heading, Action, Character, Parenthetical, Dialogue, Transition, Shot, General, Outline Action"),
    ("Ctrl + B, I, U", "Bold, italic, underline (the selection, or what you type next)"),
    ("Ctrl + Z", "Undo"),
    ("Ctrl + Shift + Z", "Redo"),
    ("Ctrl + N", "New screenplay"),
    ("Ctrl + O", "Open"),
    ("Ctrl + S", "Save"),
    ("Ctrl + Shift + S", "Save as"),
    ("Ctrl + A", "Select all"),
    ("Ctrl + F", "Find and replace"),
    ("Ctrl + Shift + F", "Focus mode"),
    ("Ctrl + Left or Right", "Move by word"),
    ("Ctrl + Home or End", "Go to the start or end of the script"),
    ("Page Up, Page Down", "Move a page at a time"),
    ("Double-click, triple-click", "Select a word, select a paragraph"),
    ("Ctrl + C, X, V", "Copy, cut, paste"),
];

#[derive(Clone)]
enum Action {
    New,
    Open,
    Save,
    SaveAs,
    Export(&'static str, &'static str),
    TitlePage,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Emphasis(Emphasis),
    Kind(String),
    Dual,
    Scene,
    Navigator,
    Notes,
    Dark,
    Print,
    Spelling,
    Focus,
    Typewriter,
    ShowDeleted,
    Mode(story::Mode),
    Split,
    Marking,
    ClearMarks,
    RejectMarks,
    SceneNumbers,
    LockScenes,
    LockPages,
    Omit,
    Compare,
    Find,
    ErrorLog,
    Show(Modal),
}

#[derive(Clone, PartialEq)]
enum Pending {
    New(&'static str),
    Open(Option<PathBuf>),
}

#[derive(Clone, PartialEq)]
enum Modal {
    None,
    Welcome,
    Shortcuts,
    About,
    Help,
    Updates,
    Appearance,
    Live,
    License,
    Notices,
    TitlePage,
    Typing,
    Characters,
    CustomElements,
    Alternates,
    Symbols,
    Templates,
    Revisions,
    Tag,
    Reports,
    Compare,
    PdfOptions(bool),
    Statistics,
    ReadAloud,
    Sprint,
    PageSetup,
    Versions,
    Discard(Pending),
}

struct App {
    editor: Editor,
    path: Option<PathBuf>,
    saved: u64,
    stored: Option<(u64, u64)>,
    store_due: Option<f64>,
    saver: files::DraftSaver,
    settings: Settings,
    pages: PageView,
    tab: usize,
    modal: Modal,
    filter: String,
    message: Option<(String, f64)>,
    dark_applied: Option<(bool, usize)>,
    search: editor::Search,
    finding: bool,
    find_focus: bool,
    renames: std::collections::HashMap<String, String>,
    alternate: String,
    versioned: u64,
    versioned_at: f64,
    focus: bool,
    reader: speech::Reader,
    sprint: Option<(f64, usize, u32)>,
    logo: egui::TextureHandle,
    splash: Option<(egui::TextureHandle, Option<f64>)>,
    sprint_minutes: u32,
    mode: story::Mode,
    split: bool,
    story: story::Story,
    revision_draft: slate_core::model::RevisionSet,
    tag_category: usize,
    report: usize,
    differences: Vec<slate_core::production::Difference>,
    compared: String,
    pdf: slate_core::pdf::Options,
    updater: update::Updater,
    update_hidden: bool,
    help_topic: usize,
    help_search: String,
    words: ((u64, u64), usize),
    live: Option<live::Session>,
    own_draft: Option<(Editor, Option<PathBuf>, u64)>,
    joining: Option<std::thread::JoinHandle<Result<(live::Session, Script), String>>>,
    live_code: String,
    live_view_only: bool,
    live_error: Option<String>,
    chat: String,
    chatting: bool,
    follow: Option<(String, Option<live::Spot>)>,
}

const PEOPLE: [u32; 8] = [0x2f80ed, 0xe0603a, 0x27a372, 0x9b51e0, 0xc98a00, 0xe84393, 0x0097b2, 0x6f8a1f];

fn person_color(index: usize) -> Color32 {
    rgb(PEOPLE[index % PEOPLE.len()])
}

const DRAFT_DELAY: f64 = 1.0;
const GUESTS_CANNOT_SAVE: &str = "Only the host can save during a live session.";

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

pub const ACCENTS: [(&str, u32, u32); 5] = [("Slate Blue", 0x2f6fde, 0x5b9bff), ("Teal", 0x0d7b7e, 0x3cc4c0), ("Amber", 0xa8650f, 0xf0b44c), ("Rose", 0xc2416b, 0xf07a9c), ("Graphite", 0x4b5563, 0xa3acb7)];

fn accent(index: usize, dark: bool) -> Color32 {
    let (_, light, night) = ACCENTS[index.min(ACCENTS.len() - 1)];
    rgb(if dark { night } else { light })
}

fn visuals(dark: bool, accent: Color32) -> egui::Visuals {
    let mut visuals = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    let (chrome, soft, line, ink, hover, active) = if dark {
        (rgb(0x232629), rgb(0x2c2f33), rgb(0x3a3e44), rgb(0xe5e6e8), rgb(0x373b40), rgb(0x43484e))
    } else {
        (rgb(0xfbfbfc), rgb(0xf1f2f4), rgb(0xe1e3e6), rgb(0x292c30), rgb(0xe8e9ec), rgb(0xdcdee2))
    };
    visuals.panel_fill = chrome;
    visuals.window_fill = if dark { rgb(0x2a2d31) } else { Color32::WHITE };
    visuals.extreme_bg_color = if dark { rgb(0x1f2124) } else { Color32::WHITE };
    visuals.faint_bg_color = soft;
    visuals.window_stroke = Stroke::new(1.0, line);
    visuals.window_corner_radius = CornerRadius::same(10);
    visuals.menu_corner_radius = CornerRadius::same(8);
    visuals.window_shadow = egui::Shadow { offset: [0, 10], blur: 32, spread: 0, color: Color32::from_black_alpha(if dark { 110 } else { 40 }) };
    visuals.popup_shadow = egui::Shadow { offset: [0, 4], blur: 14, spread: 0, color: Color32::from_black_alpha(if dark { 90 } else { 30 }) };
    visuals.override_text_color = Some(ink);
    visuals.weak_text_color = Some(if dark { rgb(0x9ea2a8) } else { rgb(0x666a70) });
    visuals.hyperlink_color = accent;
    visuals.selection.bg_fill = accent.gamma_multiply(if dark { 0.45 } else { 0.28 });
    visuals.selection.stroke = Stroke::new(1.0, ink);
    visuals.text_cursor.stroke = Stroke::new(2.0, accent);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, line);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);
    for (widget, fill) in [(&mut visuals.widgets.inactive, soft), (&mut visuals.widgets.hovered, hover), (&mut visuals.widgets.active, active), (&mut visuals.widgets.open, hover)] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.bg_stroke = Stroke::NONE;
        widget.corner_radius = CornerRadius::same(6);
        widget.expansion = 0.0;
    }
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, line);
    // egui draws a focused widget with the active style, so its outline is what shows keyboard focus.
    visuals.widgets.active.bg_stroke = Stroke::new(2.0, accent);
    visuals
}

fn primary(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let fill = ui.visuals().hyperlink_color;
    let ink = if ui.visuals().dark_mode { rgb(0x15171a) } else { Color32::WHITE };
    ui.add(egui::Button::new(RichText::new(text).color(ink).strong()).fill(fill))
}

fn dialog<R>(context: &egui::Context, window: egui::Window<'_>, title: &str, contents: impl FnOnce(&mut egui::Ui) -> R) -> bool {
    let mut closed = false;
    let frame = egui::Frame::window(&context.global_style()).inner_margin(egui::Margin::same(18));
    window.title_bar(false).collapsible(false).resizable(false).frame(frame).show(context, |ui| {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).size(15.5).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (rect, response) = ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::click());
                if response.hovered() {
                    ui.painter().rect_filled(rect, 6.0, ui.visuals().widgets.hovered.bg_fill);
                }
                if response.has_focus() {
                    ui.painter().rect_stroke(rect, 6.0, Stroke::new(2.0, ui.visuals().hyperlink_color), egui::StrokeKind::Inside);
                }
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Close"));
                let stroke = Stroke::new(1.5, ui.visuals().text_color());
                let cross = egui::Rect::from_center_size(rect.center(), Vec2::splat(9.0));
                ui.painter().line_segment([cross.left_top(), cross.right_bottom()], stroke);
                ui.painter().line_segment([cross.right_top(), cross.left_bottom()], stroke);
                closed = response.on_hover_text("Close").clicked();
            });
        });
        ui.add_space(4.0);
        contents(ui);
    });
    closed
}

fn voice_choice(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, voice: &mut String, installed: Option<&[String]>, default: &str) {
    let shown = if voice.is_empty() { default.to_string() } else { voice.clone() };
    egui::ComboBox::from_id_salt(id).width(190.0).selected_text(shown).show_ui(ui, |ui| {
        ui.selectable_value(voice, String::new(), default);
        match installed {
            None => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.weak("Reading the Windows voices...");
                });
            }
            Some([]) => {
                ui.weak("No other voices are installed in Windows.");
            }
            Some(names) => {
                for name in names {
                    ui.selectable_value(voice, name.clone(), name.as_str());
                }
            }
        }
    });
}

/// The script as (voice, words) pairs: dialogue in its character's voice, everything else in the narrator's.
fn spoken(script: &Script, range: std::ops::Range<usize>, narrator: &str) -> Vec<(String, String)> {
    let voice_of = |cue: &str| script.character_voices.get(&slate_core::layout::speaker(cue)).cloned().unwrap_or_else(|| narrator.to_string());
    let mut speaker = script.blocks[..range.start].iter().rev().take_while(|block| block.kind != SCENE_HEADING).find(|block| block.kind == CHARACTER).map_or_else(|| narrator.to_string(), |block| voice_of(&block.text));
    let mut parts = Vec::new();
    for block in script.blocks[range].iter().filter(|block| !block.text.trim().is_empty()) {
        if block.kind == CHARACTER {
            speaker = voice_of(&block.text);
            parts.push((narrator.to_string(), format!("{}.", slate_core::layout::speaker(&block.text).to_lowercase())));
        } else if block.kind == DIALOGUE {
            parts.push((speaker.clone(), block.text.clone()));
        } else {
            parts.push((narrator.to_string(), block.text.clone()));
        }
    }
    parts
}

fn modal_window(title: &str) -> egui::Window<'static> {
    egui::Window::new(title.to_string()).anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
}

fn palette(dark: bool) -> Palette {
    if dark {
        Palette { highlight: Color32::from_rgb(0x7a, 0x68, 0x1c), note: rgb(0xd9b84a), field: rgb(0x161719), paper: rgb(0x2b2e32), ink: rgb(0xecedee), selection: rgb(0x4d5560), shadow: Color32::from_black_alpha(90) }
    } else {
        Palette { highlight: Color32::from_rgb(0xff, 0xec, 0x80), note: rgb(0xb8932a), field: rgb(0xc9cbce), paper: Color32::WHITE, ink: rgb(0x222222), selection: rgb(0xc5d3e8), shadow: Color32::from_black_alpha(40) }
    }
}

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

fn texture(context: &egui::Context, name: &str, png: &[u8]) -> egui::TextureHandle {
    let image = eframe::icon_data::from_png_bytes(png).expect("bundled images are valid PNG files");
    let pixels = egui::ColorImage::from_rgba_unmultiplied([image.width as usize, image.height as usize], &image.rgba);
    context.load_texture(name, pixels, egui::TextureOptions::LINEAR)
}

const SPLASH: Vec2 = Vec2::new(800.0, 500.0);
const SPLASH_SHORTEST: f64 = 3.0;
const SPLASH_LONGEST: f64 = 6.0;

fn clock(seconds: f64) -> String {
    let seconds = seconds.max(0.0) as u64;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn plural(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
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
            store_due: None,
            saver: files::DraftSaver::default(),
            modal: if settings.welcome && argument.is_none() { Modal::Welcome } else { Modal::None },
            settings,
            pages: PageView::focused(),
            tab: 0,
            filter: String::new(),
            message: None,
            dark_applied: None,
            search: editor::Search::default(),
            finding: false,
            find_focus: false,
            renames: std::collections::HashMap::new(),
            alternate: String::new(),
            versioned: 0,
            versioned_at: 0.0,
            focus: false,
            reader: speech::Reader::default(),
            sprint: None,
            logo: texture(&context.egui_ctx, "logo", include_bytes!("../assets/logo-256.png")),
            splash: Some((texture(&context.egui_ctx, "splash", include_bytes!("../assets/splash.png")), None)),
            sprint_minutes: 15,
            mode: story::Mode::Script,
            split: false,
            story: story::Story::default(),
            revision_draft: slate_core::model::RevisionSet { name: "Blue Revision".into(), color: 1, date: String::new() },
            tag_category: 2,
            report: 0,
            differences: Vec::new(),
            compared: String::new(),
            pdf: slate_core::pdf::Options { title_page: true, ..Default::default() },
            updater: update::Updater::default(),
            update_hidden: false,
            help_topic: 0,
            help_search: String::new(),
            words: ((0, 0), 0),
            live: None,
            own_draft: None,
            joining: None,
            live_code: String::new(),
            live_view_only: false,
            live_error: None,
            chat: String::new(),
            chatting: false,
            follow: None,
        };
        spelling::load_in_background();
        if let Some(path) = argument {
            app.open(path);
        } else if let Some(session) = session {
            app.editor = Editor::new(session.script);
            app.path = session.path;
            app.saved = if session.dirty { u64::MAX } else { 0 };
        }
        app
    }

    fn dark(&self, context: &egui::Context) -> bool {
        match self.settings.appearance {
            Appearance::Light => false,
            Appearance::Dark => true,
            Appearance::System => context.system_theme() == Some(egui::Theme::Dark),
        }
    }

    fn guest(&self) -> bool {
        self.live.as_ref().is_some_and(|live| !live.is_host())
    }

    fn leave_live(&mut self, ui: &egui::Ui, why: Option<String>) {
        let Some(session) = self.live.take() else { return };
        let host = session.is_host();
        session.end();
        if let Some((editor, path, saved)) = self.own_draft.take() {
            self.editor = editor;
            self.path = path;
            self.saved = saved;
            self.pages.layout.invalidate();
        }
        self.follow = None;
        self.chatting = false;
        self.pages.others.clear();
        self.pages.read_only = false;
        self.say(ui, why.unwrap_or_else(|| if host { "The live session ended.".into() } else { "You left the live session.".into() }));
    }

    fn live_frame(&mut self, ui: &egui::Ui) {
        if self.joining.as_ref().is_some_and(std::thread::JoinHandle::is_finished) {
            match self.joining.take().map(std::thread::JoinHandle::join) {
                Some(Ok(Ok((session, _)))) if self.live.is_some() => session.end(),
                Some(Ok(Ok((session, script)))) => {
                    self.saver.keep(Session { script: self.editor.script.clone(), path: self.path.clone(), dirty: self.dirty() });
                    let own = std::mem::replace(&mut self.editor, Editor::new(script));
                    self.pages.layout.invalidate();
                    self.own_draft = Some((own, self.path.take(), self.saved));
                    self.saved = self.editor.revision;
                    self.live = Some(session);
                    self.live_error = None;
                    self.live_code.clear();
                    self.modal = Modal::None;
                    self.pages.focus = true;
                    self.say(ui, "You joined the live session.");
                }
                Some(Ok(Err(error))) => self.live_error = Some(error),
                _ => self.live_error = Some("Joining stopped unexpectedly.".into()),
            }
        }
        let Some(session) = &mut self.live else { return };
        match session.update(&mut self.editor) {
            Some(live::Event::Ended(why)) => return self.leave_live(ui, Some(why)),
            Some(live::Event::Notice(text)) => {
                self.pages.layout.invalidate();
                self.say(ui, text);
            }
            None => {}
        }
        let session = self.live.as_ref().expect("checked above");
        self.pages.read_only = !session.can_edit();
        self.pages.others = session
            .presence
            .iter()
            .filter_map(|(id, (caret, anchor, moved))| {
                let person = session.person(id)?;
                let named = moved.elapsed() < live::NAME_SHOWN || self.follow.as_ref().is_some_and(|(followed, _)| followed == id);
                Some(view::Other { caret: live::locate(&self.editor.script, *caret)?, anchor: anchor.and_then(|anchor| live::locate(&self.editor.script, anchor)), color: person_color(person.color), name: person.name.clone(), named })
            })
            .collect();
        if let Some((id, seen)) = &mut self.follow {
            match session.presence.get(id.as_str()) {
                Some((caret, _, _)) if *seen != Some(*caret) => {
                    *seen = Some(*caret);
                    self.pages.follow = live::locate(&self.editor.script, *caret);
                }
                None if session.person(id).is_none() => self.follow = None,
                _ => {}
            }
        }
    }

    fn dirty(&self) -> bool {
        self.saved != self.editor.revision
    }

    fn say(&mut self, ui: &egui::Ui, text: impl Into<String>) {
        self.message = Some((text.into(), ui.input(|input| input.time)));
    }

    fn load(&mut self, script: Script, path: Option<PathBuf>) {
        self.editor = Editor::new(script);
        self.pages.layout.invalidate();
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
        if self.live.is_some() {
            self.modal = Modal::None;
            return self.say(ui, "Leave the live session before opening or starting another script.");
        }
        if self.dirty() && self.modal != Modal::Discard(pending.clone()) {
            self.modal = Modal::Discard(pending);
            return;
        }
        self.modal = Modal::None;
        match pending {
            Pending::New(template) => self.load(slate_core::templates::create(template), None),
            Pending::Open(path) => {
                let Some(path) = path.or_else(files::pick_open) else { return };
                if let Some(error) = self.open(path) {
                    self.say(ui, format!("Could not open the file: {error}"));
                }
            }
        }
    }

    fn save(&mut self, ui: &egui::Ui, choose: bool) {
        if self.guest() {
            return self.say(ui, GUESTS_CANNOT_SAVE);
        }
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
        let ctrl = Modifiers::CTRL;
        if pressed(Modifiers::NONE, Key::F1) {
            self.modal = Modal::Help;
        }
        if pressed(Modifiers::NONE, Key::F6) {
            if self.pages.has_focus(ui) {
                self.pages.release_focus(ui);
            } else {
                self.pages.focus = true;
            }
        }
        let shifted = Modifiers::CTRL | Modifiers::SHIFT;
        if pressed(shifted, Key::S) {
            self.save(ui, true);
        } else if pressed(ctrl, Key::S) {
            self.save(ui, false);
        }
        if pressed(ctrl, Key::N) {
            self.modal = Modal::Templates;
        }
        if pressed(ctrl, Key::O) {
            self.start(ui, Pending::Open(None));
        }
        if pressed(shifted, Key::Z) || pressed(ctrl, Key::Y) {
            self.editor.redo();
        } else if pressed(ctrl, Key::Z) {
            self.editor.undo();
        }
        if !self.pages.has_focus(ui) {
            return;
        }
        if pressed(shifted, Key::F) {
            self.focus = !self.focus;
        } else if pressed(ctrl, Key::F) || pressed(ctrl, Key::H) {
            self.finding = true;
            self.find_focus = true;
            if let Some(word) = Some(self.editor.selected_text()).filter(|text| !text.is_empty() && !text.contains('\n')) {
                self.search.find = word;
            }
        }
        if pressed(ctrl, Key::A) {
            self.editor.select_all();
        }
        for (key, emphasis) in [(Key::B, Emphasis::Bold), (Key::I, Emphasis::Italic), (Key::U, Emphasis::Underline)] {
            if pressed(ctrl, key) {
                self.editor.toggle_emphasis(emphasis);
            }
        }
        let digits = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9];
        for (key, kind) in digits.into_iter().zip(KINDS) {
            if pressed(ctrl, key) {
                self.editor.set_kind(kind);
            }
        }
    }

    fn top(&mut self, ui: &mut egui::Ui) {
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

    fn act(&mut self, ui: &egui::Ui, action: Action) {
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

    fn ribbon(&mut self, ui: &mut egui::Ui) {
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
        let labels = production::scene_labels(&self.editor.script);
        let current = scenes.iter().rev().find(|scene| scene.index <= self.editor.caret.block).map(|scene| scene.index);
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for scene in scenes.iter().filter(|scene| scene.title.contains(&filter)) {
                let length = eighths(scene_eighths(&self.pages.layout.pagination, scene));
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

    fn font_buttons(&self, ui: &mut egui::Ui, chosen: &mut Option<Action>) {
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

    fn notes(&mut self, ui: &mut egui::Ui) {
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

    fn chat(&mut self, ui: &mut egui::Ui) {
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

    fn status(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let script = &self.editor.script;
            let scenes = script.scenes();
            let scene = scenes.iter().rev().find(|scene| scene.index <= self.editor.caret.block);
            ui.weak(scene.map_or("No scene".to_string(), |scene| format!("Scene {} · {}", scene.number, scene.title)));
            ui.weak(format!("Page {} of {}", self.pages.layout.page_of(self.editor.caret.block), self.pages.layout.pagination.pages.len()));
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

    fn modals(&mut self, ui: &mut egui::Ui) {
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
                        egui::ScrollArea::vertical().max_height(440.0).auto_shrink(false).show_rows(ui, height, lines.len(), |ui, rows| {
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

    fn story_view(&mut self, ui: &mut egui::Ui) {
        let jump = match self.mode {
            story::Mode::Board => self.story.board(ui, &mut self.editor),
            story::Mode::Cards => self.story.cards(ui, &mut self.editor),
            story::Mode::Outline => self.story.outline(ui, &mut self.editor),
            story::Mode::Structure => self.story.structure(ui, &mut self.editor),
            story::Mode::Script => None,
        };
        if let Some(text) = self.story.message.take() {
            self.say(ui, text);
        }
        if let Some(block) = jump {
            self.editor.set_caret(Pos { block, offset: 0 }, false);
            if !self.split {
                self.mode = story::Mode::Script;
            }
            self.pages.reveal = true;
            self.pages.focus = true;
        }
    }

    fn splash_screen(&mut self, ui: &mut egui::Ui) {
        let now = ui.input(|input| input.time);
        let Some((image, started)) = &mut self.splash else { return };
        let started = *started.get_or_insert(now);
        let elapsed = now - started;
        let ready = spelling::Speller::ready();
        let rect = ui.max_rect();
        let painter = ui.painter();
        painter.image(image.id(), rect, egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)), Color32::WHITE);
        let bar = egui::Rect::from_min_size(rect.left_bottom() + Vec2::new(rect.width() * 0.445, -54.0), Vec2::new(rect.width() * 0.33, 3.0));
        painter.rect_filled(bar, 2.0, Color32::from_white_alpha(28));
        let progress = ((elapsed / SPLASH_SHORTEST).min(1.0) * if ready { 1.0 } else { 0.85 }) as f32;
        painter.rect_filled(egui::Rect::from_min_size(bar.min, Vec2::new(bar.width() * progress, bar.height())), 2.0, rgb(0x4fb6ff));
        let small = egui::FontId::proportional(12.0);
        let status = if ready { "Ready" } else { "Loading the dictionary..." };
        painter.text(bar.left_bottom() + Vec2::new(0.0, 10.0), egui::Align2::LEFT_TOP, status, small.clone(), Color32::from_gray(150));
        painter.text(bar.right_bottom() + Vec2::new(0.0, 10.0), egui::Align2::RIGHT_TOP, format!("Version {}", env!("CARGO_PKG_VERSION")), small, Color32::from_gray(150));
        ui.ctx().request_repaint();
        if (elapsed >= SPLASH_SHORTEST && ready) || elapsed >= SPLASH_LONGEST {
            self.splash = None;
            let monitor = ui.input(|input| input.viewport().monitor_size).unwrap_or(Vec2::new(1440.0, 900.0));
            let size = Vec2::new(1440.0, 900.0).min(monitor * 0.92);
            let context = ui.ctx();
            context.send_viewport_cmd(egui::ViewportCommand::Decorations(true));
            context.send_viewport_cmd(egui::ViewportCommand::Resizable(true));
            context.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(Vec2::new(800.0, 600.0)));
            context.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
            context.send_viewport_cmd(egui::ViewportCommand::OuterPosition(((monitor - size) * 0.5).max(Vec2::ZERO).to_pos2()));
        }
    }

    fn updates(&mut self, ui: &mut egui::Ui) {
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

    fn find_window(&mut self, ui: &mut egui::Ui) {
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

    fn version_key(&self) -> String {
        self.path.as_ref().and_then(|path| path.file_stem()).map_or_else(|| self.editor.script.title.clone(), |stem| stem.to_string_lossy().into_owned())
    }

    fn keep_version(&mut self, now: f64, force: bool) {
        if self.guest() {
            return;
        }
        if self.versioned == self.editor.revision || (!force && now - self.versioned_at < 300.0) {
            return;
        }
        self.versioned = self.editor.revision;
        self.versioned_at = now;
        files::snapshot(&self.editor.script, &self.version_key());
    }

    fn store(&mut self, now: f64, context: &egui::Context) {
        if self.guest() {
            return;
        }
        let key = (self.editor.serial, self.editor.revision);
        if self.stored == Some(key) {
            return;
        }
        // The draft goes to disk a second after a change, at most once a second while typing goes on.
        match self.store_due {
            None => {
                self.store_due = Some(now + DRAFT_DELAY);
                context.request_repaint_after_secs(DRAFT_DELAY as f32);
            }
            Some(due) if now >= due => {
                self.store_due = None;
                self.stored = Some(key);
                self.saver.keep(Session { script: self.editor.script.clone(), path: self.path.clone(), dirty: self.dirty() });
            }
            Some(_) => {}
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if self.splash.is_some() {
            self.splash_screen(ui);
            return;
        }
        let size = self.settings.interface_size.clamp(0.75, 2.0);
        if (ui.ctx().zoom_factor() - size).abs() > 0.001 {
            ui.ctx().set_zoom_factor(size);
        }
        let dark = self.dark(ui.ctx());
        if self.dark_applied != Some((dark, self.settings.accent)) {
            ui.ctx().set_visuals(visuals(dark, accent(self.settings.accent, dark)));
            self.dark_applied = Some((dark, self.settings.accent));
        }
        let before = self.settings.clone();
        let title = format!("{}{} — Slate", self.editor.script.title, if self.dirty() { " •" } else { "" });
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Title(title));
        if self.modal == Modal::None {
            self.shortcuts(ui);
        } else if ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape)) {
            self.modal = Modal::None;
            self.pages.focus = true;
        }
        if let Some((_, since)) = &self.message {
            if ui.input(|input| input.time) - since > 4.0 {
                self.message = None;
            }
        }
        self.editor.parentheses = self.settings.parentheses;
        self.editor.smart_quotes = self.settings.smart_quotes;
        self.editor.smart_dashes = self.settings.smart_dashes;
        self.pages.spelling = self.settings.spelling;
        self.pages.typewriter = self.settings.typewriter;
        if let Some(word) = self.pages.learned.take() {
            self.settings.words.push(word);
        }
        if self.pages.words != self.settings.words {
            self.pages.words = self.settings.words.clone();
        }
        self.story.no_export = self.guest();
        self.pages.layout.show_deleted = self.settings.show_deleted;
        if let Some((end, start, minutes)) = self.sprint {
            if ui.input(|input| input.time) >= end {
                self.sprint = None;
                let written = self.editor.script.word_count().saturating_sub(start);
                self.say(ui, format!("Sprint over: {} in {minutes} minutes", counted(written, "word")));
            }
        }

        self.live_frame(ui);
        self.editor.track_revisions();
        self.pages.layout.refresh(&self.editor);
        if self.focus {
            egui::Area::new(egui::Id::unique("leave-focus")).anchor(egui::Align2::RIGHT_TOP, Vec2::new(-24.0, 12.0)).order(egui::Order::Foreground).show(ui.ctx(), |ui| {
                if ui.button("Exit focus mode").on_hover_text("Ctrl + Shift + F").clicked() {
                    self.focus = false;
                }
            });
        } else {
            egui::Panel::top("top").show(ui, |ui| self.top(ui));
            egui::Panel::bottom("status").show(ui, |ui| self.status(ui));
            if self.settings.navigator {
                egui::Panel::left("navigator").default_size(250.0).show(ui, |ui| self.navigator(ui));
            }
            if self.settings.notes {
                egui::Panel::right("notes").default_size(250.0).show(ui, |ui| self.notes(ui));
            }
        }
        let colors = palette(dark);
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
            ui.add_enabled_ui(self.modal == Modal::None, |ui| {
                let story = self.mode != story::Mode::Script;
                if story && self.split {
                    egui::Panel::right("story-split").default_size(ui.available_width() * 0.5).frame(egui::Frame::central_panel(ui.style())).show(ui, |ui| self.story_view(ui));
                    self.pages.show(ui, &mut self.editor, self.settings.zoom, &colors);
                } else if story {
                    egui::Frame::central_panel(ui.style()).show(ui, |ui| {
                        ui.set_min_size(ui.available_size());
                        self.story_view(ui);
                    });
                } else {
                    self.pages.show(ui, &mut self.editor, self.settings.zoom, &colors);
                }
            });
        });
        self.modals(ui);
        self.find_window(ui);
        self.updates(ui);
        self.editor.track_revisions();
        let now = ui.input(|input| input.time);
        self.store(now, ui.ctx());
        self.keep_version(now, false);
        if self.settings != before {
            self.settings.save();
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some(session) = self.live.take() {
            session.end();
        }
        if let Some((editor, path, saved)) = self.own_draft.take() {
            self.editor = editor;
            self.path = path;
            self.saved = saved;
        }
        self.keep_version(f64::MAX, true);
        self.saver.finish(Session { script: self.editor.script.clone(), path: self.path.clone(), dirty: self.dirty() });
        self.settings.save();
    }
}

fn main() -> eframe::Result {
    log::catch_panics();
    let argument = std::env::args_os().nth(1).map(PathBuf::from);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(SPLASH)
            .with_decorations(false)
            .with_resizable(false)
            .with_app_id("slate")
            .with_title("Slate")
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/logo-256.png")).expect("the bundled icon is a valid PNG")),
        centered: true,
        ..Default::default()
    };
    eframe::run_native("Slate", options, Box::new(move |context| Ok(Box::new(App::new(context, argument)))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dialogue_is_read_in_its_characters_voice() {
        let blocks = vec![Block::new(SCENE_HEADING, "INT. HOUSE - NIGHT"), Block::new(CHARACTER, "MARA (V.O.)"), Block::new(PARENTHETICAL, "(quietly)"), Block::new(DIALOGUE, "Run."), Block::new(CHARACTER, "BEN"), Block::new(DIALOGUE, "Where?")];
        let mut script = Script { blocks, ..Script::default() };
        script.character_voices.insert("MARA".into(), "Zira".into());
        let parts = spoken(&script, 0..6, "David");
        let pairs: Vec<(&str, &str)> = parts.iter().map(|(voice, words)| (voice.as_str(), words.as_str())).collect();
        assert_eq!(pairs, vec![("David", "INT. HOUSE - NIGHT"), ("David", "mara."), ("David", "(quietly)"), ("Zira", "Run."), ("David", "ben."), ("David", "Where?")]);
        assert_eq!(spoken(&script, 3..4, "David")[0].0, "Zira");
    }
}
