use crate::layout::*;
use crate::model::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub index: Option<usize>,
    pub kind: String,
    pub settings: Settings,
    pub styles: Vec<Vec<Style>>,
    pub lines: Vec<String>,
    pub starts: Vec<usize>,
    pub line: usize,
    pub number: Option<String>,
    /// The revision set of text deleted from each line, which still earns the line its mark.
    pub gaps: Vec<Option<usize>>,
}

impl Entry {
    pub fn revision(&self, line: usize) -> Option<usize> {
        let marked = self.styles.get(line).and_then(|styles| line_revision(styles));
        marked.max(self.gaps.get(line).copied().flatten())
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub number: String,
    pub used: usize,
    pub entries: Vec<Entry>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Break {
    pub index: usize,
    pub offset: usize,
    pub more: bool,
    pub contd: String,
    pub fill: isize,
    pub number: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dual {
    pub start: usize,
    pub end: usize,
    pub left_lines: usize,
    pub right_lines: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pagination {
    pub pages: Vec<Page>,
    pub page_by_block: Vec<String>,
    pub breaks: Vec<Break>,
    pub duals: Vec<Dual>,
    pub lines: usize,
}

struct Builder {
    lines: usize,
    locked: bool,
    base: String,
    pages: Vec<Page>,
    breaks: Vec<Break>,
}

impl Builder {
    fn page(&mut self) -> &mut Page {
        self.pages.last_mut().expect("there is always a page")
    }

    fn room(&self) -> isize {
        self.lines as isize - self.pages.last().expect("there is always a page").used as isize
    }

    fn add_page(&mut self, at: Option<(usize, usize, bool, String)>) {
        let label = if self.locked { Some(crate::production::next_page_label(&self.base)) } else { None };
        self.add_labeled_page(at, label);
    }

    fn add_labeled_page(&mut self, at: Option<(usize, usize, bool, String)>, label: Option<String>) {
        let fill = self.room();
        let number = label.unwrap_or_else(|| (self.pages.len() + 1).to_string());
        self.base = number.clone();
        self.pages.push(Page { number: number.clone(), used: 0, entries: Vec::new() });
        if let Some((index, offset, more, contd)) = at {
            self.breaks.push(Break { index, offset, more, contd, fill, number });
        }
    }

    fn add(&mut self, mut entry: Entry, space: usize) {
        let page = self.page();
        entry.line = page.used + 1;
        page.used += entry.lines.len() + space;
        page.entries.push(entry);
    }
}

fn cue(lines: Vec<String>) -> Entry {
    let count = lines.len();
    let styles = lines.iter().map(|line| vec![Style::default(); line.chars().count()]).collect();
    Entry { index: None, kind: CHARACTER.to_string(), settings: screenplay_settings(CHARACTER, false), styles, lines, starts: vec![0; count], line: 0, number: None, gaps: vec![None; count] }
}

fn displayed(script: &Script, index: usize) -> (String, String) {
    let block = &script.blocks[index];
    if block.omitted && block.kind == SCENE_HEADING {
        return ("OMITTED".to_string(), "OMITTED".to_string());
    }
    let upper = if script.shows_capitals(block) { block.text.to_uppercase() } else { block.text.clone() };
    let shown = if auto_contd(script, index) { format!("{upper} (CONT'D)") } else { upper.clone() };
    (upper, shown)
}

fn block_entry(script: &Script, index: usize) -> Entry {
    let block = &script.blocks[index];
    let settings = block_settings(script, index);
    let (upper, shown) = displayed(script, index);
    let rows = wrap_rows(&shown, settings.width);
    let mapped = upper.chars().count() == block.len();
    let style = |at: usize| match (mapped, at < block.len()) {
        (true, true) => block.styles[at],
        (true, false) => Style::default(),
        (false, _) => block.style_at(0),
    };
    let removed = block.removed.iter().filter_map(|ghost| ghost.revision).max();
    let gaps = (0..rows.len())
        .map(|row| {
            let within = rows[row].start..rows.get(row + 1).map_or(usize::MAX, |next| next.start);
            let deleted = block.deleted.iter().filter(|deletion| within.contains(&deletion.at)).map(|deletion| usize::from(deletion.set)).max();
            if row == 0 { deleted.max(removed) } else { deleted }
        })
        .collect();
    Entry {
        index: Some(index),
        kind: block.kind.clone(),
        settings,
        gaps,
        styles: rows.iter().map(|row| (row.start..row.start + row.text.chars().count()).map(style).collect()).collect(),
        starts: rows.iter().map(|row| row.start).collect(),
        lines: rows.into_iter().map(|row| row.text).collect(),
        line: 0,
        number: None,
    }
}

fn strip_contd(cue: &str) -> String {
    let upper = cue.trim_end();
    for marker in ["(CONT'D)", "(CONTD)", "(CONT'D.)", "(CONTD.)"] {
        if let Some(stripped) = upper.strip_suffix(marker) {
            return stripped.trim_end().to_string();
        }
    }
    upper.to_string()
}

pub fn paginate(script: &Script, include_outline: bool) -> Pagination {
    let mut run = Run::new(script, include_outline);
    for index in 0..script.blocks.len() {
        run.step(script, index);
    }
    run.finish()
}

/// Where the page-filling loop stood just before it laid out a paragraph: enough to carry on from there.
#[derive(Clone, PartialEq)]
struct Mark {
    pages: usize,
    number: String,
    /// The kind of the last entry on the page, which decides whether a heading or cue keeps what follows with it.
    last: Option<String>,
    entries: usize,
    used: usize,
    base: String,
    breaks: usize,
    duals: usize,
    grouped_until: usize,
    leading_cue: Option<String>,
    omitted: bool,
}

/// Lays out a script again after each change, redoing only the pages from the change onward and
/// reusing the rest once the new layout lines up with the old one. The result is always exactly what
/// `paginate` would give.
#[derive(Default)]
pub struct Paginator {
    pagination: Pagination,
    redone: Redone,
    marks: Vec<Mark>,
    keys: Vec<u64>,
    whole: Option<u64>,
}

/// A quick hash for telling paragraphs apart from one layout to the next (not for anything an attacker controls).
#[derive(Default)]
struct Quick(u64);

impl std::hash::Hasher for Quick {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        let mut chunks = bytes.chunks_exact(8);
        for chunk in &mut chunks {
            self.write_u64(u64::from_le_bytes(chunk.try_into().expect("chunks are eight bytes")));
        }
        for byte in chunks.remainder() {
            self.write_u64(u64::from(*byte));
        }
    }

    fn write_u64(&mut self, value: u64) {
        self.0 = (self.0.rotate_left(5) ^ value).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }

    fn write_u8(&mut self, value: u8) {
        self.write_u64(u64::from(value));
    }

    fn write_usize(&mut self, value: usize) {
        self.write_u64(value as u64);
    }
}

/// Which pages the last update laid out again, so that whatever is drawn from them can be redone for those alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Redone {
    #[default]
    All,
    /// Pages `first..old_end` of the previous layout became pages `first..new_end`. Later pages are the old ones,
    /// with every paragraph position moved by `shift`.
    Pages { first: usize, old_end: usize, new_end: usize, shift: isize },
}

/// Everything about the script, beyond its paragraphs, that changes how pages are laid out.
fn whole_key(script: &Script, include_outline: bool) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = Quick::default();
    (script.options.page.lines(), format!("{:?}{:?}{}", script.options.format, script.options.page, script.options.auto_contd), include_outline, script.locked_pages.is_empty()).hash(&mut hasher);
    for element in &script.custom_elements {
        (&element.name, element.indent, element.width, format!("{:?}", element.align), element.uppercase).hash(&mut hasher);
    }
    hasher.finish()
}

/// Everything a paragraph's own lines on the page depend on, including what it takes from its neighbors.
fn block_keys(script: &Script) -> Vec<u64> {
    use std::hash::{Hash, Hasher};
    let labels = crate::production::scene_labels(script);
    // Whether each cue gets (CONT'D), worked out in one pass: the same speaker as the last cue in the scene.
    let mut contd = vec![false; script.blocks.len()];
    let mut last_speaker: Option<String> = None;
    for (index, block) in script.blocks.iter().enumerate() {
        if block.kind == SCENE_HEADING {
            last_speaker = None;
        } else if block.kind == CHARACTER {
            contd[index] = auto_contd_after(script, block, last_speaker.as_deref());
            last_speaker = Some(speaker(&block.text));
        }
    }
    let mut locks: std::collections::HashMap<u32, Vec<(usize, &str)>> = std::collections::HashMap::new();
    for (label, id, offset) in &script.locked_pages {
        locks.entry(*id).or_default().push((*offset, label));
    }
    script
        .blocks
        .iter()
        .enumerate()
        .map(|(index, block)| {
            let mut hasher = Quick::default();
            (&block.kind, &block.text, block.dual, block.centered, block.page_break, block.omitted, block.id).hash(&mut hasher);
            let packed = |style: &Style| u16::from(style.bold) | u16::from(style.italic) << 1 | u16::from(style.underline) << 2 | u16::from(style.strike) << 3 | u16::from(style.highlight) << 4 | style.revision.map_or(0, |set| (u16::from(set) + 1) << 5);
            let mut previous = None;
            for (index, style) in block.styles.iter().enumerate() {
                let style = packed(style);
                if previous != Some(style) {
                    (index, style).hash(&mut hasher);
                    previous = Some(style);
                }
            }
            for deletion in &block.deleted {
                (deletion.at, deletion.set).hash(&mut hasher);
            }
            block.removed.iter().map(|ghost| ghost.revision).for_each(|revision| revision.hash(&mut hasher));
            (&labels[index], contd[index], dual_role(script, index).map(|role| role == DualRole::Left)).hash(&mut hasher);
            script.blocks.get(index + 1).map(|next| (&next.kind, next.dual)).hash(&mut hasher);
            if let Some(found) = locks.get(&block.id) {
                found.hash(&mut hasher);
            }
            hasher.finish()
        })
        .collect()
}

impl Paginator {
    pub fn pagination(&self) -> &Pagination {
        &self.pagination
    }

    pub fn redone(&self) -> Redone {
        self.redone
    }

    pub fn update(&mut self, script: &Script, include_outline: bool) -> &Pagination {
        let whole = whole_key(script, include_outline);
        let keys = block_keys(script);
        if self.whole != Some(whole) {
            self.whole = Some(whole);
            self.keys = keys;
            self.full(script, include_outline);
            return &self.pagination;
        }
        let (old_count, new_count) = (self.keys.len(), keys.len());
        let changed = self.keys.iter().zip(&keys).take_while(|(old, new)| old == new).count();
        if changed == old_count && changed == new_count {
            let pages = self.pagination.pages.len();
            self.redone = Redone::Pages { first: pages, old_end: pages, new_end: pages, shift: 0 };
            return &self.pagination;
        }
        let same_end = self.keys.iter().rev().zip(keys.iter().rev()).take_while(|(old, new)| old == new).count().min(old_count.min(new_count) - changed);
        // A paragraph inside a dual dialogue group is laid out with the group, from the group's first cue.
        let mut restart = changed.min(old_count);
        while restart > 0 && self.marks[restart].grouped_until > restart {
            restart -= 1;
        }
        self.keys = keys;
        self.resume(script, include_outline, restart, new_count - same_end, new_count as isize - old_count as isize);
        &self.pagination
    }

    fn full(&mut self, script: &Script, include_outline: bool) {
        self.redone = Redone::All;
        let mut run = Run::new(script, include_outline);
        self.marks.clear();
        for index in 0..script.blocks.len() {
            self.marks.push(run.mark());
            run.step(script, index);
        }
        self.marks.push(run.mark());
        self.pagination = run.finish();
    }

    /// Lays out again from paragraph `restart`. Paragraphs from `settled_from` on are the same as the old ones that
    /// were `shift` places earlier or later; once the loop reaches one of them in the same state as before, the old
    /// pages from there on are reused.
    fn resume(&mut self, script: &Script, include_outline: bool, restart: usize, settled_from: usize, shift: isize) {
        if restart == 0 {
            return self.full(script, include_outline);
        }
        let mut marks = std::mem::take(&mut self.marks);
        let mut old_marks = marks.split_off(restart);
        let at = old_marks[0].clone();
        let Pagination { pages: mut old_pages, page_by_block: mut by_block, breaks: mut old_breaks, duals: mut old_duals, .. } = std::mem::take(&mut self.pagination);
        let mut run = Run::new(script, include_outline);
        let old_total = old_pages.len();
        let mut pages: Vec<Page> = old_pages.drain(..at.pages).collect();
        let current = pages.last_mut().expect("a mark always has a page");
        let rest_of_current = current.entries.split_off(at.entries);
        // A page that was empty when a paragraph with a locked page began gets that page's label, so the number it
        // ends with can differ from the one it had when this paragraph came up.
        let (current_used, current_number) = (current.used, std::mem::replace(&mut current.number, at.number.clone()));
        current.used = at.used;
        run.builder.pages = pages;
        run.builder.base = at.base.clone();
        run.builder.breaks = old_breaks.drain(..at.breaks).collect();
        run.duals = old_duals.drain(..at.duals).collect();
        run.grouped_until = at.grouped_until;
        run.leading_cue = at.leading_cue.clone();
        run.omitted = at.omitted;
        let mut old_by_block = by_block.split_off(restart);
        run.page_by_block = by_block;
        run.page_by_block.resize(script.blocks.len(), String::new());
        let moved = |index: usize| index.checked_add_signed(shift).expect("paragraph positions stay in range");
        for index in restart..script.blocks.len() {
            let mark = run.mark();
            if index >= settled_from && index > restart {
                let before = index.checked_add_signed(-shift).expect("paragraph positions stay in range");
                let then = old_marks[before - restart].clone();
                let then = &then;
                let lines_up = Mark { pages: then.pages, entries: then.entries, breaks: then.breaks, duals: then.duals, grouped_until: then.grouped_until, ..mark.clone() } == *then
                    && mark.grouped_until.saturating_sub(index) == then.grouped_until.saturating_sub(before)
                    && (run.builder.locked || mark.pages == then.pages);
                if lines_up {
                    // The old page `then` was on, the entries it had left, and how full it ended up.
                    let (rest, used, number) = if then.pages == at.pages {
                        (rest_of_current[then.entries - at.entries..].to_vec(), current_used, current_number.clone())
                    } else {
                        let page = &old_pages[then.pages - at.pages - 1];
                        (page.entries[then.entries..].to_vec(), page.used, page.number.clone())
                    };
                    let renumber = |entry: &mut Entry| entry.index = entry.index.map(moved);
                    let page = run.builder.page();
                    page.entries.extend(rest.into_iter().map(|mut entry| {
                        renumber(&mut entry);
                        entry
                    }));
                    page.used = used;
                    page.number = number;
                    for mut page in old_pages.drain(..).skip(then.pages - at.pages) {
                        page.entries.iter_mut().for_each(renumber);
                        run.builder.pages.push(page);
                    }
                    run.builder.breaks.extend(old_breaks.drain(then.breaks - at.breaks..).map(|mut found| {
                        found.index = moved(found.index);
                        found
                    }));
                    run.duals.extend(old_duals.drain(then.duals - at.duals..).map(|mut dual| {
                        dual.start = moved(dual.start);
                        dual.end = moved(dual.end);
                        dual
                    }));
                    run.page_by_block.truncate(index);
                    run.page_by_block.extend(old_by_block.drain(before - restart..));
                    let (pages, breaks, duals) = (mark.pages as isize - then.pages as isize, mark.breaks as isize - then.breaks as isize, mark.duals as isize - then.duals as isize);
                    // On the page where the layouts meet, the new layout may have put more or fewer entries before this point.
                    let entries = mark.entries as isize - then.entries as isize;
                    marks.extend(old_marks.drain(before - restart..).map(|old| Mark {
                        pages: old.pages.checked_add_signed(pages).expect("page counts stay in range"),
                        entries: if old.pages == then.pages { old.entries.checked_add_signed(entries).expect("entry counts stay in range") } else { old.entries },
                        breaks: old.breaks.checked_add_signed(breaks).expect("break counts stay in range"),
                        duals: old.duals.checked_add_signed(duals).expect("dual counts stay in range"),
                        grouped_until: if old.grouped_until == 0 { 0 } else { moved(old.grouped_until) },
                        ..old
                    }));
                    self.redone = Redone::Pages { first: at.pages - 1, old_end: then.pages, new_end: mark.pages, shift };
                    self.marks = marks;
                    self.pagination = run.finish();
                    return;
                }
            }
            marks.push(mark);
            run.step(script, index);
        }
        marks.push(run.mark());
        self.marks = marks;
        self.pagination = run.finish();
        self.redone = Redone::Pages { first: at.pages - 1, old_end: old_total, new_end: self.pagination.pages.len(), shift };
    }
}

/// The page-filling loop, one paragraph at a time, so that it can stop and later carry on from any paragraph.
struct Run {
    builder: Builder,
    include_outline: bool,
    labels: Vec<Option<String>>,
    locks: std::collections::HashMap<(u32, usize), String>,
    page_by_block: Vec<String>,
    duals: Vec<Dual>,
    grouped_until: usize,
    leading_cue: Option<String>,
    omitted: bool,
}

impl Run {
    fn new(script: &Script, include_outline: bool) -> Self {
        let lines = script.options.page.lines();
        let locks: std::collections::HashMap<(u32, usize), String> = script.locked_pages.iter().map(|(label, id, offset)| ((*id, *offset), label.clone())).collect();
        Self {
            builder: Builder { lines, locked: !locks.is_empty(), base: "1".to_string(), pages: vec![Page { number: "1".to_string(), used: 0, entries: Vec::new() }], breaks: Vec::new() },
            include_outline,
            labels: crate::production::scene_labels(script),
            locks,
            page_by_block: vec![String::new(); script.blocks.len()],
            duals: Vec::new(),
            grouped_until: 0,
            leading_cue: None,
            omitted: false,
        }
    }

    fn mark(&self) -> Mark {
        let page = self.builder.pages.last().expect("there is always a page");
        Mark {
            pages: self.builder.pages.len(),
            number: page.number.clone(),
            last: page.entries.last().map(|entry| entry.kind.clone()),
            entries: page.entries.len(),
            used: page.used,
            base: self.builder.base.clone(),
            breaks: self.builder.breaks.len(),
            duals: self.duals.len(),
            grouped_until: self.grouped_until,
            leading_cue: self.leading_cue.clone(),
            omitted: self.omitted,
        }
    }

    fn finish(self) -> Pagination {
        Pagination { pages: self.builder.pages, page_by_block: self.page_by_block, breaks: self.builder.breaks, duals: self.duals, lines: self.builder.lines }
    }

    fn step(&mut self, script: &Script, index: usize) {
            let block = &script.blocks[index];
            if block.kind == SCENE_HEADING {
                self.omitted = block.omitted;
            } else if self.omitted {
                self.page_by_block[index] = self.builder.page().number.clone();
                return;
            }
            if index < self.grouped_until {
                self.page_by_block[index] = self.builder.page().number.clone();
                return;
            }
            if let Some(label) = self.locks.get(&(block.id, 0)).filter(|label| **label != self.builder.page().number) {
                if self.builder.page().entries.is_empty() {
                    self.builder.page().number = label.clone();
                    self.builder.base = label.clone();
                } else {
                    self.builder.add_labeled_page(Some((index, 0, false, String::new())), Some(label.clone()));
                }
            }
            if block.kind == CHARACTER && dual_role(script, index) == Some(DualRole::Left) {
                let middle = speech_end(script, index);
                let end = speech_end(script, middle);
                let left: Vec<Entry> = (index..middle).map(|position| block_entry(script, position)).collect();
                let right: Vec<Entry> = (middle..end).map(|position| block_entry(script, position)).collect();
                let lines = |side: &[Entry]| side.iter().map(|entry| entry.lines.len() + entry.settings.space).sum::<usize>();
                let (left_lines, right_lines) = (lines(&left), lines(&right));
                let tallest = left_lines.max(right_lines);
                if !self.builder.page().entries.is_empty() && tallest as isize > self.builder.room() {
                    self.builder.add_page(Some((index, 0, false, String::new())));
                }
                let top = self.builder.page().used;
                for entry in left {
                    let space = entry.settings.space;
                    self.builder.add(entry, space);
                }
                self.builder.page().used = top;
                for entry in right {
                    let space = entry.settings.space;
                    self.builder.add(entry, space);
                }
                self.builder.page().used = top + tallest;
                self.duals.push(Dual { start: middle, end: end - 1, left_lines, right_lines });
                self.page_by_block[index] = self.builder.page().number.clone();
                self.grouped_until = end;
                self.leading_cue = None;
                return;
            }
            if block.page_break {
                if !self.builder.page().entries.is_empty() {
                    self.builder.add_page(Some((index, 0, false, String::new())));
                }
                self.page_by_block[index] = self.builder.page().number.clone();
                return;
            }
            if block.kind == OUTLINE && !self.include_outline {
                self.page_by_block[index] = self.builder.page().number.clone();
                return;
            }
            let mut entry = block_entry(script, index);
            entry.number = self.labels[index].clone();
            let settings = entry.settings;
            let splittable = displayed(script, index).1.chars().count() == block.len();
            let next_kind = script.blocks.get(index + 1).map(|next| next.kind.as_str());
            let keeps_next = block.kind == SCENE_HEADING
                || (block.kind == CHARACTER && matches!(next_kind, Some(DIALOGUE) | Some(PARENTHETICAL)))
                || (block.kind == PARENTHETICAL && next_kind == Some(DIALOGUE));
            let minimum = entry.lines.len().min(self.builder.lines) + settings.space + if keeps_next { 2 } else { 0 };
            let follows_lead = self.builder.page().entries.last().is_some_and(|previous| [SCENE_HEADING, CHARACTER, PARENTHETICAL].contains(&previous.kind.as_str()));
            let room = self.builder.room();
            if !self.builder.page().entries.is_empty() && minimum as isize > room && (!follows_lead || room < 2) {
                self.builder.add_page(Some((index, 0, false, String::new())));
            }
            self.page_by_block[index] = self.builder.page().number.clone();
            if block.kind == CHARACTER {
                self.leading_cue = Some(strip_contd(&displayed(script, index).0));
            }
            while entry.lines.len() as isize > self.builder.room() {
                let speech = if block.kind == DIALOGUE { self.leading_cue.clone() } else { None };
                let fit = self.builder.room() - if speech.is_some() { 1 } else { 0 };
                if fit > 0 {
                    let fit = fit as usize;
                    let mut head = entry.clone();
                    head.lines = entry.lines.drain(..fit).collect();
                    head.starts = entry.starts.drain(..fit).collect();
                    head.styles = entry.styles.drain(..fit).collect();
                    head.gaps = entry.gaps.drain(..fit).collect();
                    self.builder.add(head, 0);
                }
                let more = speech.is_some() && fit > 0;
                if more {
                    self.builder.add(cue(vec!["(MORE)".to_string()]), 0);
                }
                let contd = speech.as_ref().map(|name| format!("{name} (CONT'D)")).unwrap_or_default();
                let offset = if splittable { entry.starts[0] } else { 0 };
                let at = Some((index, offset, more, contd.clone()));
                match self.locks.get(&(block.id, offset)) {
                    Some(label) => self.builder.add_labeled_page(at, Some(label.clone())),
                    None => self.builder.add_page(at),
                }
                if speech.is_some() {
                    self.builder.add(cue(wrap_rows(&contd, 34).into_iter().map(|row| row.text).collect()), 0);
                }
            }
            if !entry.lines.is_empty() {
                self.builder.add(entry, settings.space);
            }
    }
}

fn padding(settings: &Settings, line: &str) -> usize {
    let extra = settings.width.saturating_sub(line.chars().count());
    match settings.align {
        Align::Right => extra,
        Align::Center => extra / 2,
        Align::Left => 0,
    }
}

pub fn column(entry: &Entry, line: &str) -> usize {
    entry.settings.indent + padding(&entry.settings, line)
}

pub fn page_text(page: &Page) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for entry in &page.entries {
        for (offset, line) in entry.lines.iter().enumerate() {
            let row = entry.line - 1 + offset;
            while lines.len() <= row {
                lines.push(String::new());
            }
            let at = column(entry, line);
            let have = lines[row].chars().count();
            if have < at {
                lines[row].push_str(&" ".repeat(at - have));
            }
            lines[row].push_str(line);
        }
    }
    lines
}

pub fn plain_text(script: &Script) -> String {
    paginate(script, false).pages.iter().map(|page| page_text(page).join("\n")).collect::<Vec<_>>().join("\n\n")
}

pub fn scene_eighths(pagination: &Pagination, scene: &Scene) -> usize {
    let mut lines = 0;
    for page in &pagination.pages {
        for entry in &page.entries {
            if entry.index.is_some_and(|index| index >= scene.index && index < scene.end) {
                lines += entry.lines.len() + entry.settings.space;
            }
        }
    }
    ((lines as f32 / pagination.lines as f32 * 8.0).round() as usize).max(1)
}
