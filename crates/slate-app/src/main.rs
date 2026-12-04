#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod editor;
mod files;
mod help;
mod icons;
mod live;
mod log;
mod panels;
mod printer;
mod ribbon;
mod speech;
mod spelling;
mod story;
mod suggest;
mod update;
mod view;
mod windows;
#[cfg(test)]
mod ui_tests;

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
const SYMBOLS: [&str; 28] = ["©", "®", "™", "•", "—", "–", "…", "§", "¶", "†", "‡", "°", "±", "×", "÷", "½", "¼", "¾", "€", "£", "¥", "¢", "“", "”", "‘", "’", "«", "»"];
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
    Language(&'static str),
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
    last_title: String,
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
    /// The splash artwork, the strip of it with the swoosh painted out, and when the splash first showed.
    splash: Option<(egui::TextureHandle, egui::TextureHandle, Option<f64>)>,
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

/// Courier Prime in its four styles, in the order regular, bold, italic, bold italic.
const SCRIPT_FONTS: [(&str, &[u8]); 4] = [
    ("script", include_bytes!("../assets/CourierPrime-Regular.ttf")),
    ("script-bold", include_bytes!("../assets/CourierPrime-Bold.ttf")),
    ("script-italic", include_bytes!("../assets/CourierPrime-Italic.ttf")),
    ("script-bold-italic", include_bytes!("../assets/CourierPrime-BoldItalic.ttf")),
];

fn fonts(extra: &[PathBuf]) -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    for (name, bytes) in SCRIPT_FONTS {
        fonts.font_data.insert(name.to_string(), Arc::new(FontData::from_static(bytes)));
        fonts.families.insert(FontFamily::Name(name.into()), vec![name.to_string(), "Hack".to_string()]);
    }
    // The bundled fonts have no Chinese or Japanese, so the system's own fonts fill in for text typed with an input method.
    for path in extra {
        let Ok(bytes) = std::fs::read(path) else { continue };
        let name = path.to_string_lossy().into_owned();
        fonts.font_data.insert(name.clone(), Arc::new(FontData::from_owned(bytes)));
        for family in fonts.families.values_mut() {
            family.push(name.clone());
        }
    }
    fonts
}

#[cfg(windows)]
fn system_fonts() -> Vec<PathBuf> {
    let folder = PathBuf::from(std::env::var_os("WINDIR").unwrap_or_default()).join("Fonts");
    ["msyh.ttc", "YuGothR.ttc"].iter().map(|file| folder.join(file)).collect()
}

/// The fonts fontconfig picks for Chinese and Japanese.
#[cfg(not(windows))]
fn system_fonts() -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = Vec::new();
    for pattern in [":lang=zh-cn", ":lang=ja"] {
        let Ok(output) = std::process::Command::new("fc-match").args(["-f", "%{file}", pattern]).output() else { continue };
        let path = PathBuf::from(String::from_utf8_lossy(&output.stdout).into_owned());
        if output.status.success() && !path.as_os_str().is_empty() && !paths.contains(&path) {
            paths.push(path);
        }
    }
    paths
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
                let response = ui.add(egui::Button::new("").frame(false).min_size(Vec2::splat(24.0)));
                let rect = response.rect;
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
                    ui.weak("Reading the installed voices...");
                });
            }
            Some([]) => {
                ui.weak("No other voices are installed.");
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

fn texture(context: &egui::Context, name: &str, png: &[u8]) -> egui::TextureHandle {
    let image = eframe::icon_data::from_png_bytes(png).expect("bundled images are valid PNG files");
    let pixels = egui::ColorImage::from_rgba_unmultiplied([image.width as usize, image.height as usize], &image.rgba);
    context.load_texture(name, pixels, egui::TextureOptions::LINEAR)
}

const SPLASH: Vec2 = Vec2::new(800.0, 500.0);
const SPLASH_SHORTEST: f64 = 3.0;
const SPLASH_LONGEST: f64 = 6.0;
/// Where the swoosh-free strip sits in the 1200 by 750 splash artwork: left, right, top, bottom.
const SWOOSH: [f32; 4] = [515.0, 945.0, 348.0, 394.0];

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
        context.egui_ctx.set_fonts(fonts(&system_fonts()));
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
            last_title: String::new(),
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
            splash: Some((texture(&context.egui_ctx, "splash", include_bytes!("../assets/splash.png")), texture(&context.egui_ctx, "splash-swoosh-blank", include_bytes!("../assets/splash-swoosh-blank.png")), None)),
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

    /// Ends this writer's part in the session and brings back the script they had open before joining, unless nobody else is left to hold the session's script.
    fn end_live(&mut self) -> Option<String> {
        self.end_live_mode(false)
    }

    fn end_live_mode(&mut self, wait: bool) -> Option<String> {
        let session = self.live.take()?;
        let host = session.is_host();
        let continues = if wait { session.end_sync() } else { session.end() };
        let Some((editor, path, saved)) = self.own_draft.take() else {
            return Some(if !host { "You left the live session." } else if continues { "You left the live session. A guest is hosting it now." } else { "The live session ended." }.into());
        };
        if continues || !host {
            self.editor = editor;
            self.path = path;
            self.saved = saved;
            self.pages.layout.invalidate();
            return Some("You left the live session.".into());
        }
        // A guest who took over hosting and leaves last keeps the session's script, unsaved, so Slate asks to save it.
        self.saved = self.editor.revision.wrapping_sub(1);
        if saved != editor.revision {
            let key = path.as_ref().and_then(|path| path.file_stem()).map_or_else(|| editor.script.title.clone(), |stem| stem.to_string_lossy().into_owned());
            files::snapshot(&editor.script, &key);
            return Some(format!("The live session ended. Its script is still open; save it to keep it. Your own unsaved \"{}\" was kept in File > Versions of that script.", editor.script.title));
        }
        Some("The live session ended. Its script is still open; save it to keep it.".into())
    }

    fn leave_live(&mut self, ui: &egui::Ui, why: Option<String>) {
        let left = self.end_live();
        self.follow = None;
        self.chatting = false;
        self.pages.others.clear();
        self.pages.read_only = false;
        if let Some(text) = why.or(left) {
            self.say(ui, text);
        }
    }

    fn live_frame(&mut self, ui: &egui::Ui) {
        if self.joining.as_ref().is_some_and(std::thread::JoinHandle::is_finished) {
            match self.joining.take().map(std::thread::JoinHandle::join) {
                Some(Ok(Ok((session, _)))) if self.live.is_some() => {
                    session.end();
                }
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
        match files::write_atomic(&path, self.editor.script.to_json()) {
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
        match files::write_atomic(&path, files::export(&self.editor.script, extension)) {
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
        if !self.pages.has_focus(ui) {
            return;
        }
        if pressed(shifted, Key::Z) || pressed(ctrl, Key::Y) {
            self.editor.redo();
        } else if pressed(ctrl, Key::Z) {
            self.editor.undo();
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
        let Some((image, blank, started)) = &mut self.splash else { return };
        let started = *started.get_or_insert(now);
        let elapsed = now - started;
        let ready = spelling::Speller::ready("");
        let rect = ui.max_rect();
        let painter = ui.painter();
        painter.image(image.id(), rect, egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)), Color32::WHITE);
        let scale = rect.width() / 1200.0;
        let at = |x: f32, y: f32| rect.min + Vec2::new(x, y) * scale;
        let progress = ((elapsed / SPLASH_SHORTEST).min(1.0) * if ready { 1.0 } else { 0.85 }) as f32;
        // The swoosh is the loading bar: the part not loaded yet is covered by the same artwork with the swoosh painted out, behind a soft edge.
        let [left, right, top, bottom] = SWOOSH;
        let cut = (left + 7.0 + (right - left - 7.0) * progress).max(left);
        let edge = (cut + 14.0).min(right);
        let mut cover = egui::Mesh::with_texture(blank.id());
        for (from, to, fade) in [(cut, edge, true), (edge, right, false)] {
            if to <= from {
                continue;
            }
            let base = cover.vertices.len() as u32;
            let u = |x: f32| (x - left) / (right - left);
            for (x, y, v, opaque) in [(from, top, 0.0, !fade), (to, top, 0.0, true), (to, bottom, 1.0, true), (from, bottom, 1.0, !fade)] {
                cover.vertices.push(egui::epaint::Vertex { pos: at(x, y), uv: egui::Pos2::new(u(x), v), color: if opaque { Color32::WHITE } else { Color32::TRANSPARENT } });
            }
            cover.indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
        painter.add(cover);
        painter.text(at(709.5, 476.0), egui::Align2::CENTER_CENTER, format!("Version {}", env!("CARGO_PKG_VERSION")), egui::FontId::proportional(24.0 * scale), Color32::from_rgb(165, 170, 178));
        ui.ctx().request_repaint();
        if (elapsed >= SPLASH_SHORTEST && ready) || elapsed >= SPLASH_LONGEST {
            self.splash = None;
            let monitor = ui.input(|input| input.viewport().monitor_size).unwrap_or(Vec2::new(1440.0, 900.0));
            let size = Vec2::new(1440.0, 900.0).min(monitor * 0.92);
            let context = ui.ctx();
            context.send_viewport_cmd(egui::ViewportCommand::Decorations(true));
            context.send_viewport_cmd(egui::ViewportCommand::Resizable(true));
            // On Wayland the fixed-size splash leaves its size behind as the window's maximum, and a minimum larger than that maximum makes the compositor close Slate.
            context.send_viewport_cmd(egui::ViewportCommand::MaxInnerSize(Vec2::INFINITY));
            context.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(Vec2::new(800.0, 600.0)));
            context.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
            context.send_viewport_cmd(egui::ViewportCommand::OuterPosition(((monitor - size) * 0.5).max(Vec2::ZERO).to_pos2()));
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
        // The draft file still holds the script this writer had open before joining, until they leave.
        if self.own_draft.is_some() {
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
        if title != self.last_title {
            self.last_title = title.clone();
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Title(title));
        }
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
        self.end_live_mode(true);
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
