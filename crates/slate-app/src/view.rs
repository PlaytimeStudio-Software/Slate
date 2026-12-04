use crate::editor::{Editor, Pos};
use crate::icons::{self, Icon};
use crate::spelling::{self, Speller};
use crate::suggest::candidates;
use slate_core::layout::speaker;
use slate_core::model::KINDS;
use eframe::egui::{self, Align2, Color32, FontFamily, FontId, Key, Pos2, Rect, Sense, Stroke, Vec2};
use slate_core::model::Style;
use slate_core::paginate::{column, Pagination, Paginator, Redone};

const PAGE_INCHES: Vec2 = Vec2::new(8.5, 11.0);
const LEFT_MARGIN: f32 = 1.5;
const TOP_MARGIN: f32 = 1.0;
const GAP: f32 = 22.0;
const PAGE_STEP: usize = 40;

#[derive(Debug, PartialEq)]
pub struct Line {
    pub page: usize,
    pub row: usize,
    pub column: usize,
    pub block: Option<usize>,
    pub start: usize,
    pub text: String,
    pub styles: Vec<Style>,
    pub number: Option<String>,
    pub revision: Option<usize>,
    offsets: Vec<usize>,
    deleted: Vec<Option<u8>>,
    end: usize,
}

#[derive(Default)]
pub struct Layout {
    key: Option<(u64, u64, bool)>,
    paged: Paginator,
    /// The pages as shown with deleted text, when there is any to show.
    screen: Option<Paginator>,
    pub lines: Vec<Line>,
    /// Where each page's lines begin in `lines`, with one more entry for the end.
    page_starts: Vec<usize>,
    /// Whether `lines` were made without deleted text, so they can be patched page by page.
    plain_lines: bool,
    pub show_deleted: bool,
}

/// The lines of one laid-out page, each knowing which characters of which paragraph it shows.
fn page_lines(script: &slate_core::Script, page: usize, contents: &slate_core::paginate::Page, sources: Option<&[slate_core::production::Source]>) -> Vec<Line> {
    let mut lines = Vec::new();
    for entry in &contents.entries {
        for (offset, text) in entry.lines.iter().enumerate() {
            let first = entry.starts[offset];
            let count = text.chars().count();
            let (block, offsets, deleted, start, end) = match (entry.index, sources) {
                (Some(index), Some(sources)) => {
                    let source = &sources[index];
                    let length = source.block.map_or(0, |block| script.blocks[block].len());
                    let at = |position: usize| source.characters.get(position).copied().unwrap_or((length, None));
                    let cells: Vec<(usize, Option<u8>)> = (first..first + count).map(at).collect();
                    let start = at(first).0;
                    let end = cells.iter().rev().find(|(_, deleted)| deleted.is_none()).map_or(start, |(offset, _)| (offset + 1).min(length));
                    (source.block, cells.iter().map(|cell| cell.0).collect(), cells.iter().map(|cell| cell.1).collect(), start, end)
                }
                (index, _) => {
                    // A line can show more than the paragraph holds, such as the (CONT'D) added to a cue.
                    let length = index.map_or(0, |index| script.blocks[index].len());
                    (index, (first..first + count).map(|offset| offset.min(length)).collect(), vec![None; count], first.min(length), (first + count).min(length))
                }
            };
            lines.push(Line {
                page,
                row: entry.line - 1 + offset,
                column: column(entry, text),
                block,
                start,
                text: text.clone(),
                styles: entry.styles[offset].clone(),
                number: entry.number.clone().filter(|_| offset == 0),
                revision: entry.revision(offset),
                offsets,
                deleted,
                end,
            });
        }
    }
    lines
}

impl Layout {
    pub fn refresh(&mut self, editor: &Editor) {
        let script = &editor.script;
        let marked = self.show_deleted && (!script.removed_end.is_empty() || script.blocks.iter().any(|block| !block.deleted.is_empty() || !block.removed.is_empty()));
        let key = (editor.serial, editor.revision, marked);
        if self.key == Some(key) {
            return;
        }
        self.key = Some(key);
        self.paged.update(script, false);
        let sources = if marked {
            let (shown, sources) = slate_core::production::with_deletions(script, false);
            self.screen.get_or_insert_with(Paginator::default).update(&shown, false);
            Some(sources)
        } else {
            self.screen = None;
            None
        };
        let screen = self.screen.as_ref().map_or_else(|| self.paged.pagination(), Paginator::pagination);
        match (self.paged.redone(), sources.is_none() && self.plain_lines) {
            // Only some pages changed: their lines are made again, and later lines move along with their paragraphs.
            (Redone::Pages { first, old_end, new_end, shift }, true) if old_end < self.page_starts.len() => {
                let fresh: Vec<Line> = (first..new_end).flat_map(|page| page_lines(script, page, &screen.pages[page], None)).collect();
                let (from, to) = (self.page_starts[first], self.page_starts[old_end]);
                let pages = new_end as isize - old_end as isize;
                let added = fresh.len();
                self.lines.splice(from..to, fresh);
                for line in &mut self.lines[from + added..] {
                    line.page = line.page.checked_add_signed(pages).expect("page numbers stay in range");
                    line.block = line.block.map(|block| block.checked_add_signed(shift).expect("paragraph positions stay in range"));
                }
            }
            _ => {
                self.lines = screen.pages.iter().enumerate().flat_map(|(page, contents)| page_lines(script, page, contents, sources.as_deref())).collect();
            }
        }
        self.plain_lines = sources.is_none();
        self.page_starts.clear();
        for (index, line) in self.lines.iter().enumerate() {
            while self.page_starts.len() <= line.page {
                self.page_starts.push(index);
            }
        }
        while self.page_starts.len() <= screen.pages.len() {
            self.page_starts.push(self.lines.len());
        }
    }

    /// Forgets the cached pages, for when the editor is replaced by another and its change counter starts again.
    pub fn invalidate(&mut self) {
        self.key = None;
    }

    pub fn pagination(&self) -> &Pagination {
        self.paged.pagination()
    }

    pub fn screen(&self) -> &Pagination {
        self.screen.as_ref().map_or_else(|| self.paged.pagination(), Paginator::pagination)
    }

    fn line_of(&self, position: Pos) -> Option<usize> {
        let mut found = None;
        for (index, line) in self.lines.iter().enumerate() {
            if line.block == Some(position.block) && (found.is_none() || line.start <= position.offset) {
                found = Some(index);
            }
        }
        found
    }

    fn cell(&self, position: Pos) -> Option<(usize, usize, usize)> {
        let line = &self.lines[self.line_of(position)?];
        let within = (0..line.offsets.len()).find(|index| line.deleted[*index].is_none() && line.offsets[*index] >= position.offset).unwrap_or(line.offsets.len());
        Some((line.page, line.row, line.column + within))
    }

    fn position_in(&self, index: usize, column: usize) -> Pos {
        let line = &self.lines[index];
        let within = column.saturating_sub(line.column);
        Pos { block: line.block.unwrap_or(0), offset: line.offsets.get(within).copied().unwrap_or(line.end) }
    }

    fn vertical(&self, from: Pos, column: usize, down: bool) -> Option<Pos> {
        let mut index = self.line_of(from)?;
        loop {
            index = if down { index + 1 } else { index.checked_sub(1)? };
            let line = self.lines.get(index)?;
            if line.block.is_some() {
                return Some(self.position_in(index, column));
            }
        }
    }

    fn hit(&self, page: usize, row: f32, column: f32) -> Option<Pos> {
        let candidates = self.lines.iter().enumerate().filter(|(_, line)| line.page == page && line.block.is_some());
        let (index, _) = candidates.min_by(|(_, left), (_, right)| {
            let score = |line: &Line| {
                let end = (line.column + line.text.chars().count()) as f32;
                let aside = if column < line.column as f32 { line.column as f32 - column } else { (column - end).max(0.0) };
                (line.row as f32 + 0.5 - row).abs() * 1000.0 + aside
            };
            score(left).total_cmp(&score(right))
        })?;
        Some(self.position_in(index, column.round().max(0.0) as usize))
    }

    pub fn page_of(&self, block: usize) -> &str {
        self.paged.pagination().page_by_block.get(block).map_or("1", String::as_str)
    }
}

fn luminance(color: Color32) -> f32 {
    let channel = |value: u8| {
        let value = f32::from(value) / 255.0;
        if value <= 0.03928 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
}

fn contrast(left: Color32, right: Color32) -> f32 {
    let (left, right) = (luminance(left), luminance(right));
    (left.max(right) + 0.05) / (left.min(right) + 0.05)
}

/// Darkens or lightens a color, keeping its hue, until it reads on `paper` at the WCAG AA ratio for text.
fn readable(color: Color32, paper: Color32) -> Color32 {
    let toward: f32 = if luminance(paper) > 0.2 { 0.0 } else { 255.0 };
    let mix = |value: u8, amount: f32| (f32::from(value) + (toward - f32::from(value)) * amount).round() as u8;
    (0..=20)
        .map(|step| step as f32 / 20.0)
        .map(|amount| Color32::from_rgb(mix(color.r(), amount), mix(color.g(), amount), mix(color.b(), amount)))
        .find(|candidate| contrast(*candidate, paper) >= 4.5)
        .unwrap_or(if toward == 0.0 { Color32::BLACK } else { Color32::WHITE })
}

fn revision_color(script: &slate_core::Script, set: usize, paper: Color32) -> Color32 {
    let colors = &slate_core::production::REVISION_COLORS;
    let [red, green, blue] = script.revisions.get(set).map_or(colors[0].1, |revision| colors[revision.color % colors.len()].1);
    readable(Color32::from_rgb(red, green, blue), paper)
}

pub struct Palette {
    pub highlight: Color32,
    pub note: Color32,
    pub field: Color32,
    pub paper: Color32,
    pub ink: Color32,
    pub selection: Color32,
    pub shadow: Color32,
}

#[derive(Default)]
pub struct PageView {
    pub layout: Layout,
    pub reveal: bool,
    pub focus: bool,
    pub width: f32,
    goal: Option<usize>,
    id: Option<egui::Id>,
    popup: Option<Popup>,
    preedit: String,
    speller: Speller,
    known_cache: Vec<String>,
    known_key: Option<(u64, u64, usize)>,
    spell_cache: std::collections::HashMap<usize, Vec<(usize, usize)>>,
    spell_key: Option<(u64, u64, usize, bool, String)>,
    context: Option<(Pos, Pos, String)>,
    menu_at: Option<Pos>,
    pub spelling: bool,
    pub typewriter: bool,
    pub read_only: bool,
    /// Words the writer added for every script, and one they have just asked to add.
    pub words: Vec<String>,
    pub learned: Option<String>,
    pub others: Vec<Other>,
    pub follow: Option<Pos>,
}

/// A co-writer's caret and selection in a live session.
pub struct Other {
    pub caret: Pos,
    pub anchor: Option<Pos>,
    pub color: Color32,
    pub name: String,
    pub named: bool,
}

enum Choice {
    Suggest { from: usize, suffix: &'static str, complete: bool },
    Picker,
}

struct Popup {
    items: Vec<String>,
    selected: usize,
    choice: Choice,
    at: Pos,
}

fn paint_spans(painter: &egui::Painter, at: Pos2, cell: Vec2, count: usize, color: Color32, mut selected: impl FnMut(usize) -> bool) {
    let mut start: Option<usize> = None;
    for index in 0..=count {
        let on = index < count && selected(index);
        match (start, on) {
            (None, true) => start = Some(index),
            (Some(from), false) => {
                painter.rect_filled(Rect::from_min_size(at + Vec2::new(from as f32 * cell.x, 0.0), Vec2::new((index - from) as f32 * cell.x, cell.y)), 0.0, color);
                start = None;
            }
            _ => {}
        }
    }
}

fn family(style: &Style) -> FontFamily {
    FontFamily::Name(match (style.bold, style.italic) {
        (false, false) => "script",
        (true, false) => "script-bold",
        (false, true) => "script-italic",
        (true, true) => "script-bold-italic",
    }.into())
}

impl PageView {
    pub fn focused() -> Self {
        Self { focus: true, ..Self::default() }
    }

    pub fn fit_zoom(available: f32) -> f32 {
        ((available - 48.0) / (PAGE_INCHES.x * 96.0)).clamp(0.5, 2.0)
    }

    pub fn release_focus(&self, ui: &egui::Ui) {
        if let Some(id) = self.id {
            ui.memory_mut(|memory| memory.surrender_focus(id));
        }
    }

    pub fn has_focus(&self, ui: &egui::Ui) -> bool {
        ui.memory(|memory| memory.focused().is_some_and(|id| Some(id) == self.id))
    }

    fn suggest(&mut self, editor: &Editor) {
        self.popup = None;
        if editor.selection().is_some() {
            return;
        }
        let found = candidates(&editor.script, editor.caret.block, editor.caret.offset);
        self.popup = found.map(|found| Popup {
            items: found.items,
            selected: 0,
            choice: Choice::Suggest { from: found.from, suffix: found.suffix, complete: found.complete },
            at: editor.caret,
        });
    }

    fn pick_element(&mut self, editor: &Editor) {
        let items: Vec<String> = KINDS.iter().map(|kind| kind.to_string()).collect();
        let selected = items.iter().position(|kind| *kind == editor.block().kind).unwrap_or(0);
        self.popup = Some(Popup { items, selected, choice: Choice::Picker, at: editor.caret });
    }

    fn accept(&mut self, editor: &mut Editor) -> bool {
        let Some(popup) = self.popup.take() else { return false };
        let item = &popup.items[popup.selected];
        match popup.choice {
            Choice::Picker => {
                editor.set_kind(item);
                false
            }
            Choice::Suggest { from, suffix, complete } => {
                editor.complete(from, &format!("{item}{suffix}"));
                if !complete {
                    self.suggest(editor);
                }
                complete
            }
        }
    }

    fn popup_key(&mut self, editor: &mut Editor, key: Key, shift: bool) -> bool {
        let Some(popup) = &mut self.popup else { return false };
        let count = popup.items.len();
        match key {
            Key::ArrowDown => popup.selected = (popup.selected + 1) % count,
            Key::ArrowUp => popup.selected = (popup.selected + count - 1) % count,
            Key::Escape => self.popup = None,
            Key::Tab | Key::Enter if !shift => {
                // Enter on a finished cue, time of day or transition also moves on to the next paragraph.
                if self.accept(editor) && key == Key::Enter {
                    editor.enter();
                }
            }
            // Letter keys arrive again as text, which the picker uses to choose an element.
            _ => {
                if matches!(popup.choice, Choice::Picker) && key.name().chars().count() != 1 {
                    self.popup = None;
                }
                return false;
            }
        }
        true
    }

    fn keys(&mut self, ui: &egui::Ui, editor: &mut Editor) {
        let events = ui.input(|input| input.events.clone());
        let moving = |key: &Key| matches!(key, Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown | Key::Home | Key::End | Key::PageUp | Key::PageDown);
        for event in events {
            let edits = match &event {
                egui::Event::Copy => false,
                egui::Event::Key { key, modifiers, .. } => !moving(key) && !(modifiers.ctrl && *key == Key::A),
                _ => true,
            };
            if self.read_only && edits {
                continue;
            }
            if self.popup.as_ref().is_some_and(|popup| popup.at != editor.caret) {
                self.popup = None;
            }
            match event {
                egui::Event::Text(text) if matches!(self.popup, Some(Popup { choice: Choice::Picker, .. })) => {
                    let popup = self.popup.as_mut().unwrap();
                    let letter = text.to_lowercase();
                    match popup.items.iter().position(|item| item.to_lowercase().starts_with(&letter)) {
                        Some(found) => {
                            popup.selected = found;
                            self.accept(editor);
                            self.reveal = true;
                            continue;
                        }
                        None => self.popup = None,
                    }
                }
                egui::Event::Text(text) => {
                    editor.insert(&text);
                    self.suggest(editor);
                }
                egui::Event::Ime(egui::ImeEvent::Preedit { text, .. }) => {
                    self.preedit = text;
                    continue;
                }
                egui::Event::Ime(egui::ImeEvent::Commit(text)) => {
                    self.preedit.clear();
                    editor.insert(&text);
                }
                egui::Event::Paste(text) => editor.insert(&text),
                egui::Event::Copy => ui.ctx().copy_text(editor.selected_text()),
                egui::Event::Cut => {
                    ui.ctx().copy_text(editor.selected_text());
                    editor.erase(false);
                }
                egui::Event::Key { key, pressed: true, modifiers, .. } => {
                    if self.popup_key(editor, key, modifiers.shift) {
                        self.reveal = true;
                        continue;
                    }
                    if key.name().chars().count() == 1 && !modifiers.ctrl {
                        continue;
                    }
                    self.popup = None;
                    let keep_goal = matches!(key, Key::ArrowUp | Key::ArrowDown);
                    match key {
                        Key::Enter if modifiers.shift => editor.line_break(),
                        Key::Enter if editor.is_blank() && editor.selection().is_none() => self.pick_element(editor),
                        Key::Enter => editor.enter(),
                        Key::Tab => editor.tab(modifiers.shift),
                        Key::Backspace | Key::Delete => {
                            editor.erase(key == Key::Delete);
                            self.suggest(editor);
                        }
                        Key::ArrowLeft | Key::ArrowRight if modifiers.ctrl => editor.move_word(key == Key::ArrowRight, modifiers.shift),
                        Key::ArrowLeft => editor.move_horizontal(false, modifiers.shift),
                        Key::ArrowRight => editor.move_horizontal(true, modifiers.shift),
                        Key::Home | Key::End if modifiers.ctrl => editor.document_edge(key == Key::End, modifiers.shift),
                        Key::PageUp | Key::PageDown => {
                            self.layout.refresh(editor);
                            let column = self.goal.or_else(|| self.layout.cell(editor.caret).map(|cell| cell.2)).unwrap_or(0);
                            let mut target = editor.caret;
                            for _ in 0..PAGE_STEP {
                                match self.layout.vertical(target, column, key == Key::PageDown) {
                                    Some(next) => target = next,
                                    None => break,
                                }
                            }
                            editor.set_caret(target, modifiers.shift);
                        }
                        Key::ArrowUp | Key::ArrowDown => {
                            self.layout.refresh(editor);
                            let column = self.goal.or_else(|| self.layout.cell(editor.caret).map(|cell| cell.2)).unwrap_or(0);
                            self.goal = Some(column);
                            if let Some(target) = self.layout.vertical(editor.caret, column, key == Key::ArrowDown) {
                                editor.set_caret(target, modifiers.shift);
                            }
                        }
                        Key::Home | Key::End => {
                            self.layout.refresh(editor);
                            if let Some(index) = self.layout.line_of(editor.caret) {
                                let column = if key == Key::Home { 0 } else { usize::MAX / 2 };
                                editor.set_caret(self.layout.position_in(index, column), modifiers.shift);
                            }
                        }
                        _ => continue,
                    }
                    if !keep_goal {
                        self.goal = None;
                    }
                    self.reveal = true;
                    continue;
                }
                _ => continue,
            }
            self.goal = None;
            self.reveal = true;
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, editor: &mut Editor, zoom: f32, palette: &Palette) {
        let inch = 96.0 * zoom;
        let cell = Vec2::new(inch / 10.0, inch / 6.0);
        let (paper_width, paper_height) = editor.script.options.page.inches();
        let page_size = Vec2::new(paper_width, paper_height) * inch;
        let id = ui.scope_id().with("pages");
        self.id = Some(id);
        self.width = ui.available_width();
        ui.painter().rect_filled(ui.available_rect_before_wrap(), 0.0, palette.field);
        egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            self.layout.refresh(editor);
            let count = self.layout.screen().pages.len();
            let content = Vec2::new(page_size.x + 48.0, count as f32 * (page_size.y + GAP) + GAP);
            let (area, _) = ui.allocate_exact_size(Vec2::new(content.x.max(ui.available_width()), content.y), Sense::hover());
            let response = ui.interact(area, id, Sense::click_and_drag());
            let left = area.center().x - page_size.x / 2.0;
            let page_rect = |page: usize| Rect::from_min_size(Pos2::new(left, area.top() + GAP + page as f32 * (page_size.y + GAP)), page_size);
            let origin = |page: usize| page_rect(page).min + Vec2::new(LEFT_MARGIN, TOP_MARGIN) * inch;

            if response.clicked() || response.drag_started() || self.focus {
                response.request_focus();
                self.focus = false;
            }
            if let (true, Some(pointer)) = (response.is_pointer_button_down_on(), response.interact_pointer_pos()) {
                let page = (((pointer.y - area.top() - GAP / 2.0) / (page_size.y + GAP)).floor().max(0.0) as usize).min(count - 1);
                let local = pointer - origin(page);
                if let Some(target) = self.layout.hit(page, local.y / cell.y, local.x / cell.x) {
                    let secondary = ui.input(|input| input.pointer.secondary_down());
                    let inside = editor.selection().is_some_and(|(from, to)| from <= target && target <= to);
                    if !(secondary && inside) {
                        let extend = response.dragged() && !response.drag_started() || ui.input(|input| input.modifiers.shift);
                        editor.set_caret(target, extend);
                    }
                    if secondary {
                        self.menu_at = Some(target);
                        let text = &editor.script.blocks[target.block].text;
                        self.context = spelling::words(text).into_iter().find(|(from, to)| *from <= target.offset && target.offset <= *to).map(|(from, to)| {
                            let word: String = text.chars().skip(from).take(to - from).collect();
                            (Pos { block: target.block, offset: from }, Pos { block: target.block, offset: to }, word)
                        });
                    }
                    self.goal = None;
                }
            }
            if let Some(pointer) = response.interact_pointer_pos().filter(|_| response.double_clicked() || response.triple_clicked()) {
                let page = (((pointer.y - area.top() - GAP / 2.0) / (page_size.y + GAP)).floor().max(0.0) as usize).min(count - 1);
                let local = pointer - origin(page);
                if let Some(target) = self.layout.hit(page, local.y / cell.y, local.x / cell.x) {
                    if response.triple_clicked() {
                        editor.select_paragraph(target.block);
                    } else {
                        editor.select_word(target);
                    }
                }
            }
            let context = self.context.clone();
            let spelling_on = self.spelling;
            let known_key = (editor.serial, editor.revision, self.words.len());
            if self.known_key != Some(known_key) {
                self.known_cache.clear();
                self.known_cache.extend(editor.script.dictionary.iter().chain(&self.words).cloned());
                self.known_key = Some(known_key);
            }
            let language = editor.script.options.language.clone();
            let wrong = context.as_ref().filter(|_| spelling_on).is_some_and(|(_, _, word)| self.speller.wrong(word, &self.known_cache, &language));
            response.context_menu(|ui| {
                if let (true, false, Some((from, to, word))) = (wrong, self.read_only, &context) {
                    let found = Speller::suggestions(word, &language);
                    for suggestion in &found {
                        if ui.button(suggestion).clicked() {
                            editor.select(*from, *to);
                            editor.insert(suggestion);
                            ui.close();
                        }
                    }
                    if found.is_empty() {
                        ui.weak("No suggestions");
                    }
                    if ui.button(format!("Add \"{word}\" to this script's dictionary")).clicked() {
                        let word = word.clone();
                        editor.edit_script(|script| script.dictionary.push(word));
                        ui.close();
                    }
                    if ui.button(format!("Add \"{word}\" to my dictionary, for every script")).clicked() {
                        self.learned = Some(word.clone());
                        ui.close();
                    }
                    ui.separator();
                }
                if let Some(at) = self.menu_at.filter(|at| !self.read_only && editor.script.blocks.get(at.block).is_some_and(|block| block.change_at(at.offset))) {
                    if ui.button("Accept this change").clicked() {
                        editor.resolve_change(at, true);
                        ui.close();
                    }
                    if ui.button("Reject this change").clicked() {
                        editor.resolve_change(at, false);
                        ui.close();
                    }
                    ui.separator();
                }
                let selected = editor.selection().is_some();
                if ui.add_enabled(selected && !self.read_only, egui::Button::new("Cut")).clicked() {
                    ui.ctx().copy_text(editor.selected_text());
                    editor.erase(false);
                    ui.close();
                }
                if ui.add_enabled(selected, egui::Button::new("Copy")).clicked() {
                    ui.ctx().copy_text(editor.selected_text());
                    ui.close();
                }
                if ui.add_enabled(!self.read_only, egui::Button::new("Paste")).clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                    ui.close();
                }
            });
            if !response.has_focus() {
                self.popup = None;
            }
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Screenplay pages"));
            if response.has_focus() {
                ui.memory_mut(|memory| memory.set_focus_lock_filter(id, egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: false }));
                self.keys(ui, editor);
                self.layout.refresh(editor);
            }

            let painter = ui.painter();
            let font_size = inch / 6.0;
            let selection = editor.selection();
            for page in 0..self.layout.screen().pages.len() {
                let rect = page_rect(page);
                if !ui.is_rect_visible(rect.expand(8.0)) {
                    continue;
                }
                painter.rect_filled(rect.translate(Vec2::new(0.0, 2.0)).expand(1.5), 2.0, palette.shadow);
                painter.rect_filled(rect, 0.0, palette.paper);
                if page > 0 {
                    let label = format!("{}.", self.layout.screen().pages[page].number);
                    painter.text(rect.min + Vec2::new(LEFT_MARGIN + 6.0, 0.5) * inch, Align2::RIGHT_TOP, label, FontId::new(font_size, family(&Style::default())), palette.ink);
                }
            }
            let language = editor.script.options.language.clone();
            let spell = self.spelling && Speller::ready(&language);
            let known_key = (editor.serial, editor.revision, self.words.len());
            if self.known_key != Some(known_key) {
                self.known_cache.clear();
                self.known_cache.extend(editor.script.dictionary.iter().chain(&self.words).cloned());
                self.known_key = Some(known_key);
            }
            let spell_key = (editor.serial, editor.revision, self.words.len(), self.layout.show_deleted, language.clone());
            if self.spell_key.as_ref() != Some(&spell_key) {
                self.spell_cache.clear();
                self.spell_key = Some(spell_key);
            }
            for (line_index, line) in self.layout.lines.iter().enumerate() {
                let at = origin(line.page) + Vec2::new(line.column as f32 * cell.x, line.row as f32 * cell.y);
                let characters: Vec<char> = line.text.chars().collect();
                let width = characters.len();
                let rect = Rect::from_min_size(at, Vec2::new(width as f32 * cell.x, cell.y));
                if !ui.is_rect_visible(rect.expand(cell.y)) {
                    continue;
                }
                let block = line.block.map(|index| &editor.script.blocks[index]);
                if let Some(color) = block.filter(|block| block.kind == slate_core::model::CHARACTER).and_then(|block| editor.script.character_colors.get(&speaker(&block.text))) {
                    painter.rect_filled(rect.expand2(Vec2::new(cell.x * 0.5, 0.0)), 3.0, Color32::from_rgba_unmultiplied(color[0], color[1], color[2], 70));
                }
                if let (Some((from, to)), Some(block)) = (selection, line.block) {
                    let first = if block > from.block { 0 } else { from.offset };
                    let last = if block < to.block { usize::MAX } else { to.offset };
                    if (from.block..=to.block).contains(&block) && last >= line.start {
                        let through = if last == usize::MAX { width + 1 } else { width };
                        paint_spans(painter, at, cell, through, palette.selection, |index| {
                            index >= width || (line.deleted.get(index).is_some_and(Option::is_none) && line.offsets.get(index).is_some_and(|offset| (first..last).contains(offset)))
                        });
                    }
                }
                let mut start = 0;
                while start < width {
                    let style = line.styles.get(start).copied().unwrap_or_default();
                    let gone = line.deleted.get(start).copied().flatten();
                    let end = (start..width).find(|index| line.styles.get(*index).copied().unwrap_or_default() != style || line.deleted.get(*index).copied().flatten() != gone).unwrap_or(width);
                    let span = Rect::from_min_max(at + Vec2::new(start as f32 * cell.x, 0.0), at + Vec2::new(end as f32 * cell.x, cell.y));
                    if style.highlight {
                        painter.rect_filled(span, 0.0, palette.highlight);
                    }
                    let text: String = characters[start..end].iter().collect();
                    let ink = style.revision.map_or(palette.ink, |set| revision_color(&editor.script, usize::from(set), palette.paper));
                    let galley = painter.layout_no_wrap(text, FontId::new(font_size, family(&style)), ink);
                    painter.galley(span.min + Vec2::new(0.0, (cell.y - galley.size().y) / 2.0), galley, ink);
                    if style.underline {
                        painter.hline(span.x_range(), span.bottom() - 1.0, Stroke::new(1.0, palette.ink));
                    }
                    if style.strike {
                        painter.hline(span.x_range(), span.center().y, Stroke::new(1.0, palette.ink));
                    }
                    if gone.is_some() {
                        painter.hline(span.x_range(), span.center().y, Stroke::new(1.2, ink));
                    }
                    start = end;
                }
                if let (true, Some(block)) = (spell, block) {
                    let speller = &mut self.speller;
                    let known = &self.known_cache;
                    let spans = self.spell_cache.entry(line_index).or_insert_with(|| {
                        let mut bad = Vec::new();
                        for (from, to) in spelling::words(&line.text) {
                            if line.deleted[from..to].iter().any(Option::is_some) {
                                continue;
                            }
                            let word: String = block.text.chars().skip(line.offsets[from]).take(to - from).collect();
                            if word.chars().count() == to - from && speller.wrong(&word, known, &language) {
                                bad.push((from, to));
                            }
                        }
                        bad
                    });
                    for &(from, to) in spans.iter() {
                        let (left, right) = (at.x + from as f32 * cell.x, at.x + to as f32 * cell.x);
                        let y = rect.bottom() - 0.5;
                        let points: Vec<Pos2> = (0..=((right - left) / 2.0) as usize).map(|step| Pos2::new(left + step as f32 * 2.0, y + if step % 2 == 0 { 0.0 } else { 1.6 })).collect();
                        painter.add(egui::Shape::line(points, Stroke::new(1.0, Color32::from_rgb(0xd0, 0x3a, 0x3a))));
                    }
                }
                if block.is_some_and(|block| !block.note.is_empty()) && line.start == 0 {
                    let page_right = origin(line.page).x + (paper_width - LEFT_MARGIN) * inch;
                    let mark = Rect::from_center_size(Pos2::new(page_right - 0.45 * inch, rect.center().y), Vec2::splat(cell.y));
                    icons::paint(painter, mark, Icon::Note, palette.note);
                }
                if let Some(number) = &line.number {
                    let font = FontId::new(font_size, family(&Style::default()));
                    painter.text(origin(line.page) + Vec2::new(-0.3 * inch, line.row as f32 * cell.y), Align2::RIGHT_TOP, number, font.clone(), palette.ink);
                    painter.text(origin(line.page) + Vec2::new(6.1 * inch, line.row as f32 * cell.y), Align2::LEFT_TOP, number, font, palette.ink);
                }
                if let Some(set) = line.revision {
                    painter.text(origin(line.page) + Vec2::new(6.4 * inch, line.row as f32 * cell.y), Align2::LEFT_TOP, "*", FontId::new(font_size, family(&Style::default())), revision_color(&editor.script, set, palette.paper));
                }
            }
            if let Some((page, row, column)) = self.layout.cell(editor.caret) {
                let top = origin(page) + Vec2::new(column as f32 * cell.x, row as f32 * cell.y);
                let mut caret = Rect::from_min_size(top, Vec2::new(1.5, cell.y));
                if !self.preedit.is_empty() && response.has_focus() {
                    let galley = painter.layout_no_wrap(self.preedit.clone(), FontId::new(font_size, family(&Style::default())), palette.ink);
                    let size = galley.size();
                    painter.rect_filled(Rect::from_min_size(top, Vec2::new(size.x, cell.y)), 0.0, palette.paper);
                    painter.galley(top, galley, palette.ink);
                    painter.hline(top.x..=top.x + size.x, top.y + cell.y - 1.0, Stroke::new(1.0, palette.ink));
                    caret = caret.translate(Vec2::new(size.x, 0.0));
                }
                if response.has_focus() {
                    ui.ctx().output_mut(|output| output.ime = Some(egui::output::IMEOutput { purpose: egui::IMEPurpose::Normal, rect: area, cursor_rect: caret, should_interrupt_composition: false }));
                }
                let blink = ui.input(|input| input.time) % 1.0 < 0.6;
                if response.has_focus() && (blink || self.reveal) {
                    painter.rect_filled(caret, 0.0, palette.ink);
                }
                if response.has_focus() {
                    ui.ctx().request_repaint_after_secs(0.3);
                }
                for other in &self.others {
                    if let Some((from, to)) = other.anchor.filter(|anchor| *anchor != other.caret).map(|anchor| (anchor.min(other.caret), anchor.max(other.caret))) {
                        let color = other.color.gamma_multiply(0.25);
                        for line in self.layout.lines.iter().filter(|line| line.block.is_some_and(|block| (from.block..=to.block).contains(&block))) {
                            let at = origin(line.page) + Vec2::new(line.column as f32 * cell.x, line.row as f32 * cell.y);
                            let line_rect = Rect::from_min_size(at, Vec2::new(line.offsets.len() as f32 * cell.x, cell.y));
                            if !ui.is_rect_visible(line_rect.expand(cell.y)) {
                                continue;
                            }
                            let block = line.block.unwrap_or_default();
                            let first = if block > from.block { 0 } else { from.offset };
                            let last = if block < to.block { usize::MAX } else { to.offset };
                            paint_spans(painter, at, cell, line.offsets.len(), color, |index| {
                                line.deleted[index].is_none() && (first..last).contains(&line.offsets[index])
                            });
                        }
                    }
                    let Some((page, row, column)) = self.layout.cell(other.caret) else { continue };
                    let top = origin(page) + Vec2::new(column as f32 * cell.x, row as f32 * cell.y);
                    painter.rect_filled(Rect::from_min_size(top, Vec2::new(2.0, cell.y)), 0.0, other.color);
                    if !other.named {
                        continue;
                    }
                    let label = painter.layout_no_wrap(other.name.clone(), FontId::proportional(11.0), Color32::WHITE);
                    let tag = Rect::from_min_size(top - Vec2::new(0.0, label.size().y + 4.0), label.size() + Vec2::new(8.0, 4.0));
                    painter.rect_filled(tag, 4.0, other.color);
                    painter.galley(tag.min + Vec2::new(4.0, 2.0), label, Color32::WHITE);
                }
                if let Some(target) = self.follow.take().and_then(|target| self.layout.cell(target)) {
                    let (page, row, column) = target;
                    let top = origin(page) + Vec2::new(column as f32 * cell.x, row as f32 * cell.y);
                    ui.scroll_to_rect(Rect::from_min_size(top, cell), Some(egui::Align::Center));
                }
                if self.reveal {
                    if self.typewriter {
                        ui.scroll_to_rect(caret, Some(egui::Align::Center));
                    } else {
                        ui.scroll_to_rect(caret.expand2(Vec2::new(cell.x * 4.0, cell.y * 3.0)), None);
                    }
                    self.reveal = false;
                }
                if self.popup.as_ref().is_some_and(|popup| popup.at != editor.caret) {
                    self.popup = None;
                }
                if let Some(popup) = &self.popup {
                    let mut clicked = None;
                    egui::Area::new(id.with("popup")).fixed_pos(caret.left_bottom() + Vec2::new(0.0, 4.0)).order(egui::Order::Foreground).show(ui.ctx(), |ui| {
                        egui::Frame::popup(ui.style()).show(ui, |ui| {
                            ui.set_min_width(190.0);
                            ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
                                for (index, item) in popup.items.iter().enumerate() {
                                    let hint = if matches!(popup.choice, Choice::Picker) { format!("Ctrl {}", index + 1) } else { String::new() };
                                    if ui.add(egui::Button::selectable(index == popup.selected, item.as_str()).shortcut_text(hint)).clicked() {
                                        clicked = Some(index);
                                    }
                                }
                            });
                        });
                    });
                    if let Some(index) = clicked {
                        self.popup.as_mut().unwrap().selected = index;
                        self.accept(editor);
                        self.focus = true;
                        ui.ctx().request_repaint();
                    }
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use slate_core::model::{Block, Deletion, Script, ACTION, SCENE_HEADING};

    #[test]
    fn every_revision_color_reads_on_light_and_dark_pages() {
        for paper in [Color32::WHITE, Color32::from_rgb(0x2b, 0x2e, 0x32)] {
            for (_, [red, green, blue]) in slate_core::production::REVISION_COLORS {
                let shown = readable(Color32::from_rgb(red, green, blue), paper);
                assert!(contrast(shown, paper) >= 4.5, "{shown:?} on {paper:?}");
            }
        }
        let blue = Color32::from_rgb(0x2d, 0x5b, 0x9d);
        assert_eq!(readable(blue, Color32::WHITE), blue);
    }

    #[test]
    fn random_edits_with_marking_on_never_break_the_layout() {
        for round in 0..40u64 {
            let mut seed = 0xfeed + round;
            let mut roll = |limit: usize| {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                ((seed >> 33) as usize) % limit.max(1)
            };
            let kinds = [SCENE_HEADING, ACTION, slate_core::model::CHARACTER, slate_core::model::DIALOGUE, slate_core::model::PARENTHETICAL];
            let blocks = (0..8).map(|index| Block::new(kinds[index % kinds.len()], "The slow beam sweeps the black water again and again tonight.")).collect();
            let mut editor = Editor::new(Script { blocks, revisions: vec![Default::default(), Default::default()], ..Script::default() });
            editor.script.options.marking = Some(1);
            editor.track_revisions();
            let mut layout = Layout { show_deleted: true, ..Layout::default() };
            for step in 0..250 {
                let block = roll(editor.script.blocks.len());
                let offset = roll(editor.script.blocks[block].len() + 1);
                editor.set_caret(Pos { block, offset }, false);
                match roll(14) {
                    0..=3 => editor.insert(["sea ", "x", "(MORE) ", "é"][roll(4)]),
                    4..=6 => editor.erase(false),
                    7 => editor.erase(true),
                    8 => editor.enter(),
                    9 => editor.undo(),
                    10 => editor.redo(),
                    11 => {
                        let to = roll(editor.script.blocks.len());
                        editor.select(Pos { block: block.min(to), offset: 0 }, Pos { block: block.max(to), offset: roll(3) });
                        editor.erase(false);
                    }
                    12 => editor.tab(false),
                    _ => editor.insert("one\ntwo"),
                }
                editor.track_revisions();
                for block in &editor.script.blocks {
                    assert_eq!(block.styles.len(), block.text.chars().count(), "round {round} step {step}");
                    assert!(block.deleted.iter().all(|deletion| deletion.at <= block.len()), "round {round} step {step}");
                }
                layout.show_deleted = step % 7 == 0;
                layout.refresh(&editor);
                let mut fresh = Layout { show_deleted: layout.show_deleted, ..Layout::default() };
                fresh.refresh(&editor);
                assert!(layout.lines == fresh.lines, "round {round} step {step}: the patched lines differ from lines made afresh");
                let cell = layout.cell(editor.caret).unwrap_or_else(|| panic!("round {round} step {step}: the caret is on no line"));
                for (index, line) in layout.lines.iter().enumerate().filter(|(_, line)| line.block.is_some()) {
                    assert_eq!((line.offsets.len(), line.deleted.len()), (line.text.chars().count(), line.text.chars().count()));
                    for column in [0, line.column, line.column + line.text.chars().count() / 2, line.column + 200] {
                        let at = layout.position_in(index, column);
                        assert!(at.offset <= editor.script.blocks[at.block].len(), "round {round} step {step}");
                    }
                }
                let back = layout.hit(cell.0, cell.1 as f32 + 0.5, cell.2 as f32);
                assert!(back.is_some(), "round {round} step {step}");
            }
        }
    }

    #[test]
    fn lines_patched_page_by_page_match_lines_made_afresh_on_a_long_script() {
        let source = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../slate-core/tests/fixtures/long.fountain")).unwrap();
        let mut editor = Editor::new(slate_core::fountain::parse(&source, "Long"));
        let mut layout = Layout::default();
        layout.refresh(&editor);
        let mut seed = 4242u64;
        let mut roll = |limit: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((seed >> 33) as usize) % limit.max(1)
        };
        for step in 0..400 {
            let block = roll(editor.script.blocks.len());
            editor.set_caret(Pos { block, offset: roll(editor.script.blocks[block].len() + 1) }, false);
            match roll(6) {
                0 | 1 => editor.insert(["x", "A long run of words that wraps the line. ", "\n"][roll(3)]),
                2 | 3 => editor.erase(false),
                4 => editor.enter(),
                _ => editor.undo(),
            }
            layout.refresh(&editor);
            let mut fresh = Layout::default();
            fresh.refresh(&editor);
            assert!(layout.lines == fresh.lines, "step {step}: the patched lines differ from lines made afresh");
        }
    }

    #[test]
    fn deleted_text_shows_on_screen_but_not_on_the_printed_pages() {
        let mut block = Block::new(ACTION, "The beam sweeps.");
        block.deleted.push(Deletion { at: 4, text: "quiet ".into(), set: 1 });
        let next = Block { removed: vec![Block::new(ACTION, "A gull cries.")], ..Block::new(ACTION, "Waves.") };
        let editor = Editor::new(Script { blocks: vec![block, next], ..Script::default() });
        let mut layout = Layout { show_deleted: true, ..Layout::default() };
        layout.refresh(&editor);
        let texts: Vec<(&str, Option<usize>)> = layout.lines.iter().map(|line| (line.text.as_str(), line.block)).collect();
        assert_eq!(texts, vec![("The quiet beam sweeps.", Some(0)), ("A gull cries.", None), ("Waves.", Some(1))]);
        assert_eq!(slate_core::paginate::page_text(&layout.pagination().pages[0]).iter().filter(|line| !line.trim().is_empty()).count(), 2);
        let column = layout.lines[0].column;
        assert_eq!(layout.cell(Pos { block: 0, offset: 4 }), Some((0, layout.lines[0].row, column + 10)));
        assert_eq!(layout.position_in(0, column + 6), Pos { block: 0, offset: 4 });
        assert_eq!(layout.position_in(0, column + 12), Pos { block: 0, offset: 6 });
        let saved = Script::from_json(&editor.script.to_json()).unwrap();
        let mut reopened = Layout { show_deleted: true, ..Layout::default() };
        reopened.refresh(&Editor::new(saved));
        assert!(reopened.lines[1].deleted.iter().all(Option::is_some));
        layout.show_deleted = false;
        layout.refresh(&editor);
        assert_eq!(layout.lines.iter().map(|line| line.text.as_str()).collect::<Vec<_>>(), vec!["The beam sweeps.", "Waves."]);
    }
}
