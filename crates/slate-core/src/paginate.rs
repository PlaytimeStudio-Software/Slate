use crate::layout::*;
use crate::model::*;

#[derive(Clone, Debug)]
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

#[derive(Clone, Debug, Default)]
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

#[derive(Clone, Debug, Default)]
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
    let blocks = &script.blocks;
    let lines = script.options.page.lines();
    let labels = crate::production::scene_labels(script);
    let locks: std::collections::HashMap<(u32, usize), String> = script.locked_pages.iter().map(|(label, id, offset)| ((*id, *offset), label.clone())).collect();
    let mut omitted = false;
    let mut builder = Builder { lines, locked: !locks.is_empty(), base: "1".to_string(), pages: vec![Page { number: "1".to_string(), used: 0, entries: Vec::new() }], breaks: Vec::new() };
    let mut page_by_block = vec![String::new(); blocks.len()];
    let mut duals = Vec::new();
    let mut grouped_until = 0;
    let mut leading_cue: Option<String> = None;

    for index in 0..blocks.len() {
        let block = &blocks[index];
        if block.kind == SCENE_HEADING {
            omitted = block.omitted;
        } else if omitted {
            page_by_block[index] = builder.page().number.clone();
            continue;
        }
        if index < grouped_until {
            page_by_block[index] = builder.page().number.clone();
            continue;
        }
        if let Some(label) = locks.get(&(block.id, 0)).filter(|label| **label != builder.page().number) {
            if builder.page().entries.is_empty() {
                builder.page().number = label.clone();
                builder.base = label.clone();
            } else {
                builder.add_labeled_page(Some((index, 0, false, String::new())), Some(label.clone()));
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
            if !builder.page().entries.is_empty() && tallest as isize > builder.room() {
                builder.add_page(Some((index, 0, false, String::new())));
            }
            let top = builder.page().used;
            for entry in left {
                let space = entry.settings.space;
                builder.add(entry, space);
            }
            builder.page().used = top;
            for entry in right {
                let space = entry.settings.space;
                builder.add(entry, space);
            }
            builder.page().used = top + tallest;
            duals.push(Dual { start: middle, end: end - 1, left_lines, right_lines });
            page_by_block[index] = builder.page().number.clone();
            grouped_until = end;
            leading_cue = None;
            continue;
        }
        if block.page_break {
            if !builder.page().entries.is_empty() {
                builder.add_page(Some((index, 0, false, String::new())));
            }
            page_by_block[index] = builder.page().number.clone();
            continue;
        }
        if block.kind == OUTLINE && !include_outline {
            page_by_block[index] = builder.page().number.clone();
            continue;
        }
        let mut entry = block_entry(script, index);
        entry.number = labels[index].clone();
        let settings = entry.settings;
        let splittable = displayed(script, index).1.chars().count() == block.len();
        let next_kind = blocks.get(index + 1).map(|next| next.kind.as_str());
        let keeps_next = block.kind == SCENE_HEADING
            || (block.kind == CHARACTER && matches!(next_kind, Some(DIALOGUE) | Some(PARENTHETICAL)))
            || (block.kind == PARENTHETICAL && next_kind == Some(DIALOGUE));
        let minimum = entry.lines.len().min(lines) + settings.space + if keeps_next { 2 } else { 0 };
        let follows_lead = builder.page().entries.last().is_some_and(|previous| [SCENE_HEADING, CHARACTER, PARENTHETICAL].contains(&previous.kind.as_str()));
        let room = builder.room();
        if !builder.page().entries.is_empty() && minimum as isize > room && (!follows_lead || room < 2) {
            builder.add_page(Some((index, 0, false, String::new())));
        }
        page_by_block[index] = builder.page().number.clone();
        if block.kind == CHARACTER {
            leading_cue = Some(strip_contd(&displayed(script, index).0));
        }
        while entry.lines.len() as isize > builder.room() {
            let speech = if block.kind == DIALOGUE { leading_cue.clone() } else { None };
            let fit = builder.room() - if speech.is_some() { 1 } else { 0 };
            if fit > 0 {
                let fit = fit as usize;
                let mut head = entry.clone();
                head.lines = entry.lines.drain(..fit).collect();
                head.starts = entry.starts.drain(..fit).collect();
                head.styles = entry.styles.drain(..fit).collect();
                head.gaps = entry.gaps.drain(..fit).collect();
                builder.add(head, 0);
            }
            let more = speech.is_some() && fit > 0;
            if more {
                builder.add(cue(vec!["(MORE)".to_string()]), 0);
            }
            let contd = speech.as_ref().map(|name| format!("{name} (CONT'D)")).unwrap_or_default();
            let offset = if splittable { entry.starts[0] } else { 0 };
            let at = Some((index, offset, more, contd.clone()));
            match locks.get(&(block.id, offset)) {
                Some(label) => builder.add_labeled_page(at, Some(label.clone())),
                None => builder.add_page(at),
            }
            if speech.is_some() {
                builder.add(cue(wrap_rows(&contd, 34).into_iter().map(|row| row.text).collect()), 0);
            }
        }
        if !entry.lines.is_empty() {
            builder.add(entry, settings.space);
        }
    }
    Pagination { pages: builder.pages, page_by_block, breaks: builder.breaks, duals, lines }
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
