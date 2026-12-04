use slate_core::layout::speech_start;
use slate_core::model::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pos {
    pub block: usize,
    pub offset: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Run {
    Typing(usize),
    Erasing(usize),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Emphasis {
    Bold,
    Italic,
    Underline,
    Strike,
    Highlight,
}

impl Emphasis {
    fn flag(self, style: &mut Style) -> &mut bool {
        match self {
            Emphasis::Bold => &mut style.bold,
            Emphasis::Italic => &mut style.italic,
            Emphasis::Underline => &mut style.underline,
            Emphasis::Strike => &mut style.strike,
            Emphasis::Highlight => &mut style.highlight,
        }
    }
}

#[derive(Clone, Default)]
pub struct Search {
    pub find: String,
    pub replace: String,
    pub match_case: bool,
    pub whole_word: bool,
}

fn word_character(character: char) -> bool {
    character.is_alphanumeric() || character == '\'' || character == '’'
}

struct UndoStep {
    changes: Vec<slate_core::sync::Change>,
    caret: Pos,
}

enum OpenEdit {
    Block { block: Block, caret: Pos },
    Script { script: Script, caret: Pos },
}

pub struct Editor {
    pub script: Script,
    pub caret: Pos,
    pub anchor: Option<Pos>,
    pub revision: u64,
    /// Different for every editor, so something cached for one script and change count is never taken for another's.
    pub serial: u64,
    pub smart_quotes: bool,
    pub smart_dashes: bool,
    pub parentheses: bool,
    pending: Option<Style>,
    baseline: Option<(u64, Vec<Block>)>,
    undo: Vec<UndoStep>,
    redo: Vec<UndoStep>,
    open_edit: Option<OpenEdit>,
    run: Option<Run>,
}

const HISTORY: usize = 500;
const INTROS: [&str; 6] = ["INT./EXT.", "EXT./INT.", "I/E.", "INT.", "EXT.", "EST."];
const TRANSITIONS: [&str; 5] = ["FADE IN", "FADE OUT", "CUT TO", "DISSOLVE TO", "SMASH CUT TO"];

fn length(text: &str) -> usize {
    text.chars().count()
}

fn infer_kind(kind: &str, text: &str) -> String {
    let upper = text.trim().to_uppercase();
    if kind == ACTION {
        let heading = INTROS.iter().any(|intro| upper.strip_prefix(intro).is_some_and(|rest| rest.starts_with(' ') && !rest.trim().is_empty()));
        if heading {
            return SCENE_HEADING.to_string();
        }
        if TRANSITIONS.contains(&upper.trim_end_matches(':')) {
            return TRANSITION.to_string();
        }
    }
    kind.to_string()
}

fn enter_next(kind: &str) -> &'static str {
    match kind {
        CHARACTER | PARENTHETICAL => DIALOGUE,
        TRANSITION => SCENE_HEADING,
        GENERAL => GENERAL,
        _ => ACTION,
    }
}

fn tab_empty(kind: &str) -> Option<&'static str> {
    match kind {
        ACTION => Some(CHARACTER),
        CHARACTER => Some(TRANSITION),
        TRANSITION => Some(SCENE_HEADING),
        SCENE_HEADING => Some(ACTION),
        DIALOGUE => Some(PARENTHETICAL),
        PARENTHETICAL => Some(DIALOGUE),
        _ => None,
    }
}

impl Editor {
    pub fn new(script: Script) -> Self {
        let mut script = script;
        if script.blocks.is_empty() {
            script.blocks.push(Block::new(SCENE_HEADING, ""));
        }
        script.ensure_ids();
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let serial = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Self { script, caret: Pos::default(), anchor: None, revision: 0, serial, smart_quotes: false, smart_dashes: false, parentheses: true, pending: None, baseline: None, undo: Vec::new(), redo: Vec::new(), open_edit: None, run: None }
    }

    pub fn block(&self) -> &Block {
        &self.script.blocks[self.caret.block]
    }

    fn block_mut(&mut self) -> &mut Block {
        &mut self.script.blocks[self.caret.block]
    }

    pub fn is_blank(&self) -> bool {
        let block = self.block();
        block.text.trim().is_empty() || (block.kind == PARENTHETICAL && block.text == "()")
    }

    fn commit_open_edit(&mut self) {
        let Some(open) = self.open_edit.take() else { return };
        let step = match open {
            OpenEdit::Block { block: before, caret } => {
                let current = self.script.blocks.iter().find(|candidate| candidate.id == before.id).cloned();
                match current {
                    Some(current) if current != before => Some(UndoStep {
                        changes: vec![slate_core::sync::Change::Paragraph { block: before, base: Some(current) }],
                        caret,
                    }),
                    _ => None,
                }
            }
            OpenEdit::Script { script: before, caret } => {
                self.script.ensure_ids();
                let changes = slate_core::sync::diff(&self.script, &before);
                (!changes.is_empty()).then_some(UndoStep { changes, caret })
            }
        };
        if let Some(step) = step {
            self.undo.push(step);
            if self.undo.len() > HISTORY {
                self.undo.remove(0);
            }
        }
    }

    fn checkpoint(&mut self, run: Option<Run>) {
        if run.is_none() || run != self.run {
            self.commit_open_edit();
            self.open_edit = match run {
                Some(Run::Typing(index) | Run::Erasing(index)) => {
                    if self.script.blocks[index].id == 0 {
                        self.script.ensure_ids();
                    }
                    Some(OpenEdit::Block { block: self.script.blocks[index].clone(), caret: self.caret })
                }
                None => {
                    self.script.ensure_ids();
                    Some(OpenEdit::Script { script: self.script.clone(), caret: self.caret })
                }
            };
        }
        self.run = run;
        self.redo.clear();
        self.revision += 1;
    }

    pub fn edit_script(&mut self, change: impl FnOnce(&mut Script)) {
        self.checkpoint(None);
        change(&mut self.script);
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty() || self.open_edit.is_some()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    fn restore(&mut self, undo: bool) {
        if undo {
            self.commit_open_edit();
        }
        let step = if undo { self.undo.pop() } else { self.redo.pop() };
        let Some(step) = step else { return };
        let previous_caret = self.caret;
        let inverse = if let [slate_core::sync::Change::Paragraph { block, .. }] = step.changes.as_slice() {
            let id = block.id;
            let before = self.script.blocks.iter().find(|candidate| candidate.id == id).cloned();
            for change in step.changes {
                slate_core::sync::apply(&mut self.script, change);
            }
            let after = self.script.blocks.iter().find(|candidate| candidate.id == id).cloned();
            match before {
                Some(before) => vec![slate_core::sync::Change::Paragraph { block: before, base: after }],
                None => Vec::new(),
            }
        } else {
            self.script.ensure_ids();
            let before = self.script.clone();
            for change in step.changes {
                slate_core::sync::apply(&mut self.script, change);
            }
            self.script.ensure_ids();
            slate_core::sync::diff(&self.script, &before)
        };
        if !inverse.is_empty() {
            let target = if undo { &mut self.redo } else { &mut self.undo };
            target.push(UndoStep { changes: inverse, caret: previous_caret });
            if target.len() > HISTORY {
                target.remove(0);
            }
        }
        let block = step.caret.block.min(self.script.blocks.len().saturating_sub(1));
        let offset = step.caret.offset.min(self.script.blocks.get(block).map_or(0, Block::len));
        self.pending = None;
        self.caret = Pos { block, offset };
        self.anchor = None;
        self.run = None;
        self.revision += 1;
    }

    pub fn undo(&mut self) {
        self.restore(true);
    }

    pub fn redo(&mut self) {
        self.restore(false);
    }

    pub fn selection(&self) -> Option<(Pos, Pos)> {
        let anchor = self.anchor.filter(|anchor| *anchor != self.caret)?;
        Some((anchor.min(self.caret), anchor.max(self.caret)))
    }

    pub fn selected_text(&self) -> String {
        let Some((from, to)) = self.selection() else { return String::new() };
        (from.block..=to.block)
            .map(|index| {
                let text = &self.script.blocks[index].text;
                let start = if index == from.block { from.offset } else { 0 };
                let end = if index == to.block { to.offset } else { usize::MAX };
                text.chars().skip(start).take(end.saturating_sub(start)).collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn remove_selection(&mut self) -> bool {
        let Some((from, to)) = self.selection() else { return false };
        let (tail, styles) = self.script.blocks[to.block].split_off(to.offset);
        let head = &mut self.script.blocks[from.block];
        head.remove(from.offset, head.len());
        head.append(&tail, &styles);
        self.script.blocks.drain(from.block + 1..=to.block);
        self.caret = from;
        self.anchor = None;
        true
    }

    fn capitalized(&self) -> bool {
        self.script.shows_capitals(self.block())
    }

    pub fn set_caret(&mut self, position: Pos, extend: bool) {
        let block = position.block.min(self.script.blocks.len() - 1);
        let offset = position.offset.min(self.script.blocks[block].len());
        if extend {
            self.anchor.get_or_insert(self.caret);
        } else {
            self.anchor = None;
        }
        self.caret = Pos { block, offset };
        self.run = None;
        self.pending = None;
    }

    pub fn select(&mut self, from: Pos, to: Pos) {
        self.set_caret(from, false);
        self.set_caret(to, true);
    }

    pub fn move_horizontal(&mut self, forward: bool, extend: bool) {
        if !extend {
            if let Some((from, to)) = self.selection() {
                return self.set_caret(if forward { to } else { from }, false);
            }
        }
        let Pos { block, offset } = self.caret;
        let end = self.block().len();
        let target = match (forward, offset) {
            (true, at) if at < end => Pos { block, offset: at + 1 },
            (true, _) if block + 1 < self.script.blocks.len() => Pos { block: block + 1, offset: 0 },
            (false, at) if at > 0 => Pos { block, offset: at - 1 },
            (false, _) if block > 0 => Pos { block: block - 1, offset: self.script.blocks[block - 1].len() },
            _ => self.caret,
        };
        self.set_caret(target, extend);
    }

    pub fn move_word(&mut self, forward: bool, extend: bool) {
        let characters: Vec<char> = self.block().text.chars().collect();
        let Pos { block, mut offset } = self.caret;
        if (forward && offset == characters.len()) || (!forward && offset == 0) {
            return self.move_horizontal(forward, extend);
        }
        if forward {
            while offset < characters.len() && !word_character(characters[offset]) {
                offset += 1;
            }
            while offset < characters.len() && word_character(characters[offset]) {
                offset += 1;
            }
        } else {
            while offset > 0 && !word_character(characters[offset - 1]) {
                offset -= 1;
            }
            while offset > 0 && word_character(characters[offset - 1]) {
                offset -= 1;
            }
        }
        self.set_caret(Pos { block, offset }, extend);
    }

    pub fn select_word(&mut self, at: Pos) {
        let characters: Vec<char> = self.script.blocks[at.block].text.chars().collect();
        let (mut start, mut end) = (at.offset.min(characters.len()), at.offset.min(characters.len()));
        while start > 0 && word_character(characters[start - 1]) {
            start -= 1;
        }
        while end < characters.len() && word_character(characters[end]) {
            end += 1;
        }
        self.select(Pos { block: at.block, offset: start }, Pos { block: at.block, offset: end });
    }

    pub fn select_paragraph(&mut self, block: usize) {
        let end = self.script.blocks[block].len();
        self.select(Pos { block, offset: 0 }, Pos { block, offset: end });
    }

    pub fn document_edge(&mut self, end: bool, extend: bool) {
        let last = self.script.blocks.len() - 1;
        let target = if end { Pos { block: last, offset: self.script.blocks[last].len() } } else { Pos::default() };
        self.set_caret(target, extend);
    }

    pub fn select_all(&mut self) {
        self.document_edge(false, false);
        self.document_edge(true, true);
    }

    pub fn typing_style(&self) -> Style {
        self.pending.unwrap_or_else(|| self.block().style_before(self.caret.offset))
    }

    pub fn insert(&mut self, text: &str) {
        let text = text.replace("\r\n", "\n").replace('\r', "\n").replace('\t', "    ");
        if text.is_empty() {
            return;
        }
        let pasted = text.contains('\n') || self.selection().is_some();
        let style = self.selection().map_or_else(|| self.typing_style(), |(from, _)| self.script.blocks[from.block].style_at(from.offset)).looks();
        self.checkpoint(if pasted { None } else { Some(Run::Typing(self.caret.block)) });
        self.remove_selection();
        let previous = self.caret.offset.checked_sub(1).and_then(|at| self.block().text.chars().nth(at));
        let opening = previous.is_none_or(|character| character.is_whitespace() || "([{—-".contains(character));
        let text = match text.as_str() {
            "\"" if self.smart_quotes => if opening { "“" } else { "”" }.to_string(),
            "'" if self.smart_quotes => if opening { "‘" } else { "’" }.to_string(),
            "-" if self.smart_dashes && previous == Some('-') => {
                self.caret.offset -= 1;
                let offset = self.caret.offset;
                self.block_mut().remove(offset, offset + 1);
                "—".to_string()
            }
            _ => text,
        };
        let mut parts = text.split('\n');
        let first = parts.next().unwrap_or_default();
        let first = if self.capitalized() { first.to_uppercase() } else { first.to_string() };
        let offset = self.caret.offset;
        let (tail, tail_styles) = self.block_mut().split_off(offset);
        self.block_mut().insert(offset, &first, style);
        self.caret.offset += length(&first);
        for part in parts {
            self.caret.block += 1;
            self.caret.offset = length(part);
            self.script.blocks.insert(self.caret.block, Block::styled(ACTION, part, style));
        }
        self.block_mut().append(&tail, &tail_styles);
    }

    pub fn erase(&mut self, forward: bool) {
        if self.selection().is_some() {
            self.checkpoint(None);
            self.remove_selection();
            return;
        }
        let Pos { block, offset } = self.caret;
        let end = self.block().len();
        if (forward && offset < end) || (!forward && offset > 0) {
            self.checkpoint(Some(Run::Erasing(block)));
            let at = if forward { offset } else { offset - 1 };
            self.block_mut().remove(at, at + 1);
            self.caret.offset = at;
            return;
        }
        let (first, second) = if forward { (block, block + 1) } else if block > 0 { (block - 1, block) } else { return };
        if second >= self.script.blocks.len() {
            return;
        }
        self.checkpoint(None);
        let removed = self.script.blocks.remove(second);
        let keep_blank = removed.kind == PARENTHETICAL && removed.text == "()";
        let target = &mut self.script.blocks[first];
        self.caret = Pos { block: first, offset: target.len() };
        if !keep_blank {
            target.append(&removed.text, &removed.styles);
        }
    }

    pub fn set_kind(&mut self, kind: &str) {
        if self.block().kind == kind {
            return;
        }
        self.checkpoint(None);
        let parentheses = self.parentheses;
        let block = self.block_mut();
        let was_empty = block.text.is_empty();
        if block.text == "()" {
            block.set_text("");
        }
        block.kind = kind.to_string();
        if kind == PARENTHETICAL && was_empty && parentheses {
            block.set_text("()");
        } else if self.capitalized() {
            self.block_mut().capitalize();
        }
        self.caret.offset = if self.block().text == "()" { 1 } else { self.caret.offset.min(self.block().len()) };
        self.anchor = None;
    }

    fn insert_after(&mut self, kind: &str) {
        self.checkpoint(None);
        let text = if kind == PARENTHETICAL && self.parentheses { "()" } else { "" };
        self.script.blocks.insert(self.caret.block + 1, Block::new(kind, text));
        self.caret = Pos { block: self.caret.block + 1, offset: length(text).min(1) };
        self.anchor = None;
    }

    pub fn enter(&mut self) {
        if self.selection().is_none() && self.is_blank() {
            return self.set_kind(ACTION);
        }
        if self.block().kind == PARENTHETICAL {
            return self.insert_after(DIALOGUE);
        }
        self.checkpoint(None);
        self.remove_selection();
        let offset = self.caret.offset;
        let (tail, styles) = self.block_mut().split_off(offset);
        let kind = infer_kind(&self.block().kind, &self.block().text);
        self.block_mut().kind = kind;
        if self.capitalized() {
            self.block_mut().capitalize();
        }
        let next = Block { kind: enter_next(&self.block().kind).to_string(), text: tail, styles, ..Block::default() };
        self.script.blocks.insert(self.caret.block + 1, next);
        self.caret = Pos { block: self.caret.block + 1, offset: 0 };
    }

    pub fn line_break(&mut self) {
        let style = self.typing_style();
        self.checkpoint(None);
        self.remove_selection();
        let offset = self.caret.offset;
        self.block_mut().insert(offset, "\n", style);
        self.caret.offset += 1;
    }

    pub fn tab(&mut self, backward: bool) {
        let kind = self.block().kind.clone();
        let kinds = self.script.kinds();
        let position = kinds.iter().position(|candidate| *candidate == kind).unwrap_or(0);
        if backward {
            return self.set_kind(&kinds[(position + kinds.len() - 1) % kinds.len()]);
        }
        if let (true, Some(next)) = (self.is_blank(), tab_empty(&kind)) {
            return self.set_kind(next);
        }
        match kind.as_str() {
            SCENE_HEADING => {
                if !self.block().text.contains(" - ") {
                    self.checkpoint(None);
                    let trimmed = self.block().text.trim_end().chars().count();
                    let end = self.block().len();
                    self.block_mut().replace(trimmed, end, " - ");
                    self.caret.offset = self.block().len();
                    self.anchor = None;
                }
            }
            CHARACTER | DIALOGUE => self.insert_after(PARENTHETICAL),
            PARENTHETICAL => self.insert_after(DIALOGUE),
            ACTION => self.set_kind(CHARACTER),
            _ => self.set_kind(&kinds[(position + 1) % kinds.len()]),
        }
    }

    pub fn complete(&mut self, from: usize, value: &str) {
        self.checkpoint(None);
        let end = self.block().len();
        self.block_mut().replace(from, end, value);
        if self.capitalized() {
            self.block_mut().capitalize();
        }
        self.caret.offset = self.block().len();
        self.anchor = None;
    }

    pub fn emphasis_on(&self, emphasis: Emphasis) -> bool {
        let mut style = match self.selection() {
            Some((from, _)) => self.script.blocks[from.block].style_at(from.offset),
            None => self.typing_style(),
        };
        *emphasis.flag(&mut style)
    }

    pub fn toggle_emphasis(&mut self, emphasis: Emphasis) {
        let Some((from, to)) = self.selection() else {
            let mut style = self.typing_style();
            let flag = emphasis.flag(&mut style);
            *flag = !*flag;
            self.pending = Some(style);
            return;
        };
        let span = |index: usize| (if index == from.block { from.offset } else { 0 }, if index == to.block { to.offset } else { usize::MAX });
        let all_on = (from.block..=to.block).all(|index| {
            let (start, end) = span(index);
            let block = &self.script.blocks[index];
            block.styles[start.min(block.len())..end.min(block.len())].iter().all(|style| *emphasis.flag(&mut style.clone()))
        });
        self.checkpoint(None);
        for index in from.block..=to.block {
            let (start, end) = span(index);
            self.script.blocks[index].set_style(start, end, |style| *emphasis.flag(style) = !all_on);
        }
    }

    pub fn find(&mut self, search: &Search, forward: bool) -> bool {
        let matches = self.matches(search);
        if matches.is_empty() {
            return false;
        }
        let (start, end) = self.selection().unwrap_or((self.caret, self.caret));
        let found = if forward {
            matches.iter().find(|(from, _)| *from >= end && *from != start).or(matches.first())
        } else {
            matches.iter().rev().find(|(from, _)| *from < start).or(matches.last())
        };
        let (from, to) = *found.unwrap();
        self.select(from, to);
        true
    }

    pub fn matches(&self, search: &Search) -> Vec<(Pos, Pos)> {
        let needle: Vec<char> = if search.match_case { search.find.chars().collect() } else { search.find.to_lowercase().chars().collect() };
        if needle.is_empty() {
            return Vec::new();
        }
        let mut found = Vec::new();
        for (index, block) in self.script.blocks.iter().enumerate() {
            let haystack: Vec<char> = block.text.chars().collect();
            let folded: Vec<char> = if search.match_case { haystack.clone() } else { haystack.iter().map(|character| character.to_lowercase().next().unwrap_or(*character)).collect() };
            let mut at = 0;
            while at + needle.len() <= folded.len() {
                let hit = folded[at..at + needle.len()] == needle[..];
                let bounded = !search.whole_word || ((at == 0 || !word_character(haystack[at - 1])) && haystack.get(at + needle.len()).is_none_or(|next| !word_character(*next)));
                if hit && bounded {
                    found.push((Pos { block: index, offset: at }, Pos { block: index, offset: at + needle.len() }));
                    at += needle.len();
                } else {
                    at += 1;
                }
            }
        }
        found
    }

    pub fn replace_current(&mut self, search: &Search) -> bool {
        let current = self.selection();
        if current.is_none_or(|selected| !self.matches(search).contains(&selected)) {
            return self.find(search, true);
        }
        let (from, to) = current.unwrap();
        self.checkpoint(None);
        self.script.blocks[from.block].replace(from.offset, to.offset, &search.replace);
        self.set_caret(Pos { block: from.block, offset: from.offset + length(&search.replace) }, false);
        self.find(search, true);
        true
    }

    pub fn replace_all(&mut self, search: &Search) -> usize {
        let matches = self.matches(search);
        if matches.is_empty() {
            return 0;
        }
        self.checkpoint(None);
        for (from, to) in matches.iter().rev() {
            self.script.blocks[from.block].replace(from.offset, to.offset, &search.replace);
        }
        self.set_caret(self.caret, false);
        matches.len()
    }

    pub fn rename_character(&mut self, old: &str, new: &str) -> usize {
        let search = Search { find: old.to_string(), replace: new.to_uppercase(), match_case: false, whole_word: true };
        let count = self.replace_all(&search);
        if let Some(voice) = self.script.character_voices.remove(old) {
            self.script.character_voices.insert(new.to_uppercase(), voice);
        }
        if let Some(color) = self.script.character_colors.remove(old) {
            self.script.character_colors.insert(new.to_uppercase(), color);
        }
        for beat in &mut self.script.beats {
            for field in [&mut beat.title, &mut beat.text] {
                let mut block = Block::new(ACTION, field);
                for (from, to) in Editor::new(Script { blocks: vec![block.clone()], ..Script::default() }).matches(&search).iter().rev() {
                    block.replace(from.offset, to.offset, &search.replace);
                }
                *field = block.text;
            }
        }
        count
    }

    pub fn track_revisions(&mut self) {
        let Some(set) = self.script.options.marking else {
            self.baseline = None;
            return;
        };
        let Some((seen, mut before)) = self.baseline.take() else {
            self.baseline = Some((self.revision, self.script.blocks.clone()));
            return;
        };
        if seen == self.revision {
            self.baseline = Some((seen, before));
            return;
        }
        let Ok(mark) = u8::try_from(set) else {
            self.baseline = Some((seen, before));
            return;
        };
        let same = |left: &Block, right: &Block| left.kind == right.kind && left.text == right.text && left.styles == right.styles;
        let after = &self.script.blocks;
        let prefix = before.iter().zip(after).take_while(|(left, right)| same(left, right)).count();
        let suffix = before.iter().rev().zip(after.iter().rev()).take_while(|(left, right)| same(left, right)).count().min(before.len().min(after.len()) - prefix);
        let end = after.len() - suffix;
        let old_end = before.len() - suffix;
        let olds: Vec<Block> = before[prefix..old_end].to_vec();
        let unmarked: Vec<Block> = self.script.blocks[prefix..end].to_vec();
        // A paragraph split by Enter shows up as text leaving one paragraph; that text was moved, not deleted.
        let split = end - prefix > olds.len();
        for (offset, block) in self.script.blocks[prefix..end].iter_mut().enumerate() {
            let Some(old) = olds.get(offset).filter(|old| old.kind == block.kind) else {
                if !block.text.trim().is_empty() {
                    block.mark_revised(0, block.len(), set);
                }
                continue;
            };
            let key = |block: &Block| block.text.chars().zip(block.styles.iter().map(Style::looks)).collect::<Vec<_>>();
            let (was, now) = (key(old), key(block));
            let start = was.iter().zip(&now).take_while(|(left, right)| left == right).count();
            let tail = was[start..].iter().rev().zip(now[start..].iter().rev()).take_while(|(left, right)| left == right).count();
            let (old_finish, new_finish) = (was.len() - tail, now.len() - tail);
            if !split {
                record_deletion(block, old, start, old_finish, new_finish, mark);
            }
            if block.text.trim().is_empty() {
                continue;
            }
            let (mut start, mut finish) = (start, new_finish);
            // A pure insertion can be placed several ways; move it left so it starts where the writer typed a whole word.
            if finish - start == now.len().saturating_sub(was.len()) {
                let size = finish - start;
                let mut earliest = start;
                while earliest > 0 && now[earliest - 1] == now[earliest - 1 + size] {
                    earliest -= 1;
                }
                let starts_word = |at: usize| (at == 0 || now[at - 1].0.is_whitespace()) && !now[at].0.is_whitespace();
                if let Some(at) = (earliest..=start).find(|at| starts_word(*at)) {
                    start = at;
                    finish = at + size;
                }
            }
            if start < finish {
                block.mark_revised(start, finish, set);
            }
        }
        // A paragraph that was split or joined, or changed in a way no deletion was recorded for, may have become shorter than a deletion's place in it.
        for block in &mut self.script.blocks {
            let length = block.len();
            block.deleted.iter_mut().for_each(|deletion| deletion.at = deletion.at.min(length));
        }
        let kept: Vec<String> = self.script.blocks[prefix..end].iter().map(|block| block.text.clone()).collect();
        let mut gone: Vec<Block> = Vec::new();
        for old in olds.iter().skip(end - prefix) {
            gone.extend(old.removed.iter().cloned());
            let original = old.styles.iter().any(|style| style.revision != Some(mark));
            // Backspace at the start of a paragraph joins it to the one before; its text lives on at the end of that one.
            let joined = kept.iter().any(|text| text.ends_with(&old.text));
            if original && !old.text.trim().is_empty() && !joined {
                gone.push(Block { removed: Vec::new(), deleted: Vec::new(), revision: Some(set), ..old.clone() });
            }
        }
        let removed = !gone.is_empty();
        if removed {
            let target = match self.script.blocks.get_mut(end) {
                Some(block) => &mut block.removed,
                None => &mut self.script.removed_end,
            };
            gone.append(target);
            *target = gone;
        }
        // The page layout is rebuilt when the revision counter moves, so new marks have to move it too.
        if removed || self.script.blocks[prefix..end] != unmarked[..] {
            self.revision += 1;
        }
        let sync_end = if removed && end < self.script.blocks.len() { end + 1 } else { end };
        let sync_old_end = if removed && old_end < before.len() { old_end + 1 } else { old_end };
        before.splice(prefix..sync_old_end, self.script.blocks[prefix..sync_end].iter().cloned());
        self.baseline = Some((self.revision, before));
    }

    /// Accepts or rejects the marked change at `at`; the result is not itself marked as a revision.
    pub fn resolve_change(&mut self, at: Pos, accept: bool) {
        if !self.script.blocks[at.block].change_at(at.offset) {
            return;
        }
        self.checkpoint(None);
        self.script.blocks[at.block].resolve_change(at.offset, accept);
        self.settle();
    }

    pub fn reject_changes(&mut self) {
        self.checkpoint(None);
        slate_core::production::reject_changes(&mut self.script);
        self.settle();
    }

    /// Keeps the caret inside the text after paragraphs changed under it, and stops the change being marked as a revision.
    fn settle(&mut self) {
        let block = self.caret.block.min(self.script.blocks.len() - 1);
        self.caret = Pos { block, offset: self.caret.offset.min(self.script.blocks[block].len()) };
        self.anchor = None;
        self.baseline = None;
    }

    /// Applies co-writers' changes. The caret stays where it was in the text, undo keeps only this
    /// writer's own steps, and the changes are not marked as this writer's revisions.
    pub fn apply_remote(&mut self, changes: Vec<slate_core::sync::Change>) {
        if changes.is_empty() {
            return;
        }
        // Finalize any in-progress local edit as an inverse delta before applying remote changes,
        // so undo/redo entries stay compact and never need to be replayed on every incoming edit.
        self.commit_open_edit();
        self.run = None;
        let place = |script: &Script, at: Pos| script.blocks.get(at.block).map(|block| (block.id, block.text.clone(), at.offset, at.block));
        let (caret, anchor) = (place(&self.script, self.caret), self.anchor.and_then(|anchor| place(&self.script, anchor)));
        for change in changes {
            slate_core::sync::apply(&mut self.script, change);
        }
        let find = |script: &Script, (id, text, offset, index): (u32, String, usize, usize)| match script.blocks.iter().position(|block| block.id == id) {
            Some(block) => Pos { block, offset: slate_core::sync::moved(&text, &script.blocks[block].text, offset) },
            None => Pos { block: index.min(script.blocks.len() - 1), offset: 0 },
        };
        self.caret = caret.map_or(Pos::default(), |caret| find(&self.script, caret));
        self.anchor = anchor.map(|anchor| find(&self.script, anchor));
        self.revision += 1;
        if self.baseline.is_some() {
            self.baseline = Some((self.revision, self.script.blocks.clone()));
        }
    }

    /// Puts back `script` in place of whatever was typed, for a guest who may only watch.
    pub fn replace_script(&mut self, script: Script) {
        self.script = script;
        let last = self.script.blocks.len().saturating_sub(1);
        let clamp = |at: Pos, script: &Script| {
            let block = at.block.min(last);
            Pos { block, offset: at.offset.min(script.blocks.get(block).map_or(0, Block::len)) }
        };
        self.caret = clamp(self.caret, &self.script);
        self.anchor = self.anchor.map(|anchor| clamp(anchor, &self.script));
        self.undo.clear();
        self.redo.clear();
        self.open_edit = None;
        self.run = None;
        self.baseline = None;
        self.revision += 1;
    }

    pub fn insert_symbol(&mut self, symbol: &str) {
        self.insert(symbol);
        self.run = None;
    }

    pub fn toggle_dual(&mut self) -> bool {
        let Some(start) = speech_start(&self.script, self.caret.block) else { return false };
        let follows_speech = start > 0 && [DIALOGUE, PARENTHETICAL].contains(&self.script.blocks[start - 1].kind.as_str());
        if !follows_speech {
            return false;
        }
        self.checkpoint(None);
        let cue = &mut self.script.blocks[start];
        cue.dual = !cue.dual;
        true
    }

    pub fn add_scene(&mut self) {
        self.checkpoint(None);
        let heading = "INT. LOCATION - DAY";
        self.script.blocks.push(Block::new(SCENE_HEADING, heading));
        self.script.blocks.push(Block::new(ACTION, ""));
        let block = self.script.blocks.len() - 2;
        self.anchor = Some(Pos { block, offset: 0 });
        self.caret = Pos { block, offset: length(heading) };
    }
}

/// Keeps the text that `old[start..old_finish]` lost when it became `block[start..new_finish]`, and moves earlier deletions with the edit.
/// Text added under the same revision set is dropped instead, as it was never part of the marked draft.
fn record_deletion(block: &mut Block, old: &Block, start: usize, old_finish: usize, new_finish: usize, mark: u8) {
    let text: String = old.text.chars().zip(old.styles.iter().map(Some).chain(std::iter::repeat(None))).skip(start).take(old_finish - start).filter(|(_, style)| style.is_none_or(|style| style.revision != Some(mark))).map(|(character, _)| character).collect();
    let mut deletions: Vec<(usize, u8, Deletion)> = std::mem::take(&mut block.deleted)
        .into_iter()
        .map(|mut deletion| {
            let order = if deletion.at <= start {
                0
            } else if deletion.at >= old_finish {
                deletion.at = deletion.at - old_finish + new_finish;
                2
            } else {
                deletion.at = start;
                2
            };
            (deletion.at, order, deletion)
        })
        .collect();
    if !text.is_empty() {
        deletions.push((start, 1, Deletion { at: start, text, set: mark }));
    }
    deletions.sort_by_key(|(at, order, _)| (*at, *order));
    let length = block.len();
    for (_, _, mut deletion) in deletions {
        deletion.at = deletion.at.min(length);
        match block.deleted.last_mut() {
            Some(last) if last.at == deletion.at && last.set == deletion.set => last.text.push_str(&deletion.text),
            _ => block.deleted.push(deletion),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(editor: &Editor) -> Vec<(String, String)> {
        editor.script.blocks.iter().map(|block| (block.kind.clone(), block.text.clone())).collect()
    }

    fn pair(kind: &str, text: &str) -> (String, String) {
        (kind.to_string(), text.to_string())
    }

    #[test]
    fn typing_a_scene_follows_the_element_flow() {
        let mut editor = Editor::new(Script::blank("Test"));
        editor.insert("int. harbor");
        editor.tab(false);
        editor.insert("night");
        editor.enter();
        editor.insert("Rain.");
        editor.enter();
        editor.tab(false);
        editor.insert("mara");
        editor.enter();
        editor.insert("Last boat.");
        editor.tab(false);
        editor.insert("low");
        editor.enter();
        editor.insert("Go.");
        editor.enter();
        assert_eq!(kinds(&editor), vec![
            pair(SCENE_HEADING, "INT. HARBOR - NIGHT"),
            pair(ACTION, "Rain."),
            pair(CHARACTER, "MARA"),
            pair(DIALOGUE, "Last boat."),
            pair(PARENTHETICAL, "(low)"),
            pair(DIALOGUE, "Go."),
            pair(ACTION, ""),
        ]);
    }

    #[test]
    fn an_action_line_that_reads_as_a_heading_becomes_one() {
        let mut editor = Editor::new(Script { blocks: vec![Block::new(ACTION, "")], ..Script::default() });
        editor.insert("ext. pier - dawn");
        editor.enter();
        assert_eq!(kinds(&editor)[0], pair(SCENE_HEADING, "EXT. PIER - DAWN"));
    }

    #[test]
    fn backspace_at_the_start_joins_paragraphs() {
        let mut editor = Editor::new(Script { blocks: vec![Block::new(ACTION, "One"), Block::new(ACTION, "Two")], ..Script::default() });
        editor.set_caret(Pos { block: 1, offset: 0 }, false);
        editor.erase(false);
        assert_eq!(kinds(&editor), vec![pair(ACTION, "OneTwo")]);
        assert_eq!(editor.caret, Pos { block: 0, offset: 3 });
    }

    #[test]
    fn a_selection_across_paragraphs_is_replaced_and_undone_in_one_step() {
        let blocks = vec![Block::new(ACTION, "First line"), Block::new(ACTION, "Middle"), Block::new(ACTION, "Last line")];
        let mut editor = Editor::new(Script { blocks, ..Script::default() });
        editor.set_caret(Pos { block: 0, offset: 6 }, false);
        editor.set_caret(Pos { block: 2, offset: 5 }, true);
        assert_eq!(editor.selected_text(), "line\nMiddle\nLast ");
        editor.insert("x");
        assert_eq!(kinds(&editor), vec![pair(ACTION, "First xline")]);
        editor.undo();
        assert_eq!(editor.script.blocks.len(), 3);
        editor.redo();
        assert_eq!(kinds(&editor), vec![pair(ACTION, "First xline")]);
    }

    #[test]
    fn a_run_of_typing_undoes_together() {
        let mut editor = Editor::new(Script { blocks: vec![Block::new(ACTION, "")], ..Script::default() });
        for letter in ["a", "b", "c"] {
            editor.insert(letter);
        }
        editor.undo();
        assert_eq!(kinds(&editor), vec![pair(ACTION, "")]);
    }

    #[test]
    fn emphasis_applies_to_the_selection_or_to_what_is_typed_next() {
        let mut editor = Editor::new(Script { blocks: vec![Block::new(ACTION, "one two")], ..Script::default() });
        editor.select(Pos { block: 0, offset: 4 }, Pos { block: 0, offset: 7 });
        editor.toggle_emphasis(Emphasis::Bold);
        let bold: Vec<bool> = editor.script.blocks[0].styles.iter().map(|style| style.bold).collect();
        assert_eq!(bold, vec![false, false, false, false, true, true, true]);
        editor.set_caret(Pos { block: 0, offset: 7 }, false);
        editor.toggle_emphasis(Emphasis::Bold);
        editor.toggle_emphasis(Emphasis::Italic);
        editor.insert("!");
        let last = editor.script.blocks[0].style_at(7);
        assert!(!last.bold && last.italic);
        editor.enter();
        editor.undo();
        assert_eq!(editor.script.blocks[0].len(), 8);
    }

    #[test]
    fn find_and_replace_respect_case_and_whole_words() {
        let blocks = vec![Block::new(ACTION, "Tom sees tomorrow."), Block::new(CHARACTER, "TOM"), Block::new(DIALOGUE, "Tom!")];
        let mut editor = Editor::new(Script { blocks, ..Script::default() });
        let mut search = Search { find: "tom".into(), replace: "Ann".into(), match_case: false, whole_word: true };
        assert_eq!(editor.matches(&search).len(), 3);
        assert!(editor.find(&search, true));
        assert_eq!(editor.selected_text(), "TOM");
        search.whole_word = false;
        assert_eq!(editor.matches(&search).len(), 4);
        search.match_case = true;
        assert_eq!(editor.matches(&search).len(), 1);
        search.match_case = false;
        search.whole_word = true;
        assert_eq!(editor.replace_all(&search), 3);
        assert_eq!(kinds(&editor), vec![pair(ACTION, "Ann sees tomorrow."), pair(CHARACTER, "Ann"), pair(DIALOGUE, "Ann!")]);
    }

    #[test]
    fn renaming_a_character_changes_cues_and_mentions() {
        let blocks = vec![Block::new(ACTION, "Ellis waits."), Block::new(CHARACTER, "ELLIS (V.O.)"), Block::new(DIALOGUE, "Hi.")];
        let mut editor = Editor::new(Script { blocks, ..Script::default() });
        editor.script.character_colors.insert("ELLIS".into(), [1, 2, 3]);
        editor.script.character_voices.insert("ELLIS".into(), "Zira".into());
        assert_eq!(editor.rename_character("ELLIS", "Mara"), 2);
        assert_eq!(kinds(&editor)[..2], [pair(ACTION, "MARA waits."), pair(CHARACTER, "MARA (V.O.)")]);
        assert_eq!(editor.script.character_colors.get("MARA"), Some(&[1, 2, 3]));
        assert_eq!(editor.script.character_voices.get("MARA").map(String::as_str), Some("Zira"));
    }

    #[test]
    fn words_move_and_select_by_whole_words() {
        let mut editor = Editor::new(Script { blocks: vec![Block::new(ACTION, "it's a long day")], ..Script::default() });
        editor.move_word(true, false);
        assert_eq!(editor.caret.offset, 4);
        editor.move_word(true, true);
        assert_eq!(editor.selected_text(), " a");
        editor.select_word(Pos { block: 0, offset: 9 });
        assert_eq!(editor.selected_text(), "long");
    }

    #[test]
    fn edits_in_revision_mode_mark_only_the_changed_paragraphs() {
        let blocks = vec![Block::new(ACTION, "One"), Block::new(ACTION, "Two"), Block::new(ACTION, "Three")];
        let mut editor = Editor::new(Script { blocks, ..Script::default() });
        editor.script.options.marking = Some(0);
        editor.track_revisions();
        editor.set_caret(Pos { block: 1, offset: 3 }, false);
        editor.insert("!");
        editor.enter();
        editor.insert("New");
        editor.track_revisions();
        let marks: Vec<Option<usize>> = editor.script.blocks.iter().map(|block| block.revision).collect();
        assert_eq!(marks, vec![None, Some(0), Some(0), None]);
    }

    #[test]
    fn revision_marks_cover_only_the_changed_words() {
        let blocks = vec![Block::new(ACTION, "The beam sweeps the water.")];
        let mut editor = Editor::new(Script { blocks, ..Script::default() });
        editor.script.options.marking = Some(0);
        editor.track_revisions();
        editor.set_caret(Pos { block: 0, offset: 9 }, false);
        editor.insert("slowly ");
        editor.track_revisions();
        let marked: String = editor.script.blocks[0].text.chars().zip(&editor.script.blocks[0].styles).filter(|(_, style)| style.revision.is_some()).map(|(character, _)| character).collect();
        assert_eq!(marked, "slowly ");
        editor.script.options.marking = None;
        editor.set_caret(Pos { block: 0, offset: 0 }, false);
        editor.insert("X");
        assert_eq!(editor.script.blocks[0].styles[0].revision, None);
    }

    #[test]
    fn letters_typed_one_at_a_time_are_all_marked() {
        let blocks = vec![Block::new(ACTION, "The iron rail. The beam.")];
        let mut editor = Editor::new(Script { blocks, ..Script::default() });
        editor.script.options.marking = Some(0);
        editor.track_revisions();
        editor.set_caret(Pos { block: 0, offset: 13 }, false);
        for letter in [" ", "q", "u", "i", "e", "t", "l", "y"] {
            editor.insert(letter);
            editor.track_revisions();
        }
        let marked: String = editor.script.blocks[0].text.chars().zip(&editor.script.blocks[0].styles).filter(|(_, style)| style.revision.is_some()).map(|(character, _)| character).collect();
        assert_eq!(marked, " quietly");
    }

    fn marking(texts: &[&str]) -> Editor {
        let blocks = texts.iter().map(|text| Block::new(ACTION, text)).collect();
        let mut editor = Editor::new(Script { blocks, ..Script::default() });
        editor.script.options.marking = Some(0);
        editor.track_revisions();
        editor
    }

    fn deletions(editor: &Editor, block: usize) -> Vec<(usize, String)> {
        editor.script.blocks[block].deleted.iter().map(|deletion| (deletion.at, deletion.text.clone())).collect()
    }

    #[test]
    fn backspace_and_delete_keep_the_removed_words_in_reading_order() {
        let mut editor = marking(&["The quiet beam sweeps."]);
        editor.set_caret(Pos { block: 0, offset: 10 }, false);
        for _ in 0..6 {
            editor.erase(false);
            editor.track_revisions();
        }
        assert_eq!(editor.script.blocks[0].text, "The beam sweeps.");
        assert_eq!(deletions(&editor, 0), vec![(4, "quiet ".to_string())]);
        editor.set_caret(Pos { block: 0, offset: 9 }, false);
        for _ in 0..7 {
            editor.erase(true);
            editor.track_revisions();
        }
        assert_eq!(editor.script.blocks[0].text, "The beam ");
        assert_eq!(deletions(&editor, 0), vec![(4, "quiet ".to_string()), (9, "sweeps.".to_string())]);
    }

    #[test]
    fn replacing_a_selection_keeps_the_old_words_and_deleting_new_words_keeps_nothing() {
        let mut editor = marking(&["The beam sweeps."]);
        editor.select(Pos { block: 0, offset: 4 }, Pos { block: 0, offset: 8 });
        editor.insert("light");
        editor.track_revisions();
        assert_eq!(deletions(&editor, 0), vec![(4, "beam".to_string())]);
        editor.set_caret(Pos { block: 0, offset: 0 }, false);
        editor.insert("Now ");
        editor.track_revisions();
        assert_eq!(deletions(&editor, 0), vec![(8, "beam".to_string())]);
        for _ in 0..4 {
            editor.erase(false);
            editor.track_revisions();
        }
        assert_eq!(editor.script.blocks[0].text, "The light sweeps.");
        assert_eq!(deletions(&editor, 0), vec![(4, "beam".to_string())]);
    }

    #[test]
    fn deleted_paragraphs_are_kept_before_the_next_one() {
        let mut editor = marking(&["One.", "Two.", "Three."]);
        editor.select(Pos { block: 0, offset: 4 }, Pos { block: 1, offset: 4 });
        editor.erase(false);
        editor.track_revisions();
        let texts: Vec<&str> = editor.script.blocks.iter().map(|block| block.text.as_str()).collect();
        assert_eq!(texts, vec!["One.", "Three."]);
        assert_eq!(editor.script.blocks[1].removed.iter().map(|block| block.text.as_str()).collect::<Vec<_>>(), vec!["Two."]);
        editor.select(Pos { block: 0, offset: 4 }, Pos { block: 1, offset: 6 });
        editor.erase(false);
        editor.track_revisions();
        assert_eq!(editor.script.removed_end.iter().map(|block| block.text.as_str()).collect::<Vec<_>>(), vec!["Two.", "Three."]);
    }

    #[test]
    fn splitting_and_joining_paragraphs_deletes_nothing() {
        let mut editor = marking(&["One two.", "Three."]);
        editor.set_caret(Pos { block: 0, offset: 3 }, false);
        editor.enter();
        editor.track_revisions();
        editor.set_caret(Pos { block: 2, offset: 0 }, false);
        editor.erase(false);
        editor.track_revisions();
        assert!(editor.script.blocks.iter().all(|block| block.deleted.is_empty() && block.removed.is_empty()));
        assert!(editor.script.removed_end.is_empty());
    }

    #[test]
    fn retyping_the_end_of_a_paragraph_marks_only_the_new_words() {
        let mut editor = marking(&["Waves hammer the rocks far below."]);
        editor.set_caret(Pos { block: 0, offset: 33 }, false);
        for _ in 0..11 {
            editor.erase(false);
            editor.track_revisions();
        }
        for letter in [" ", "b", "e", "l", "o", "w", "."] {
            editor.insert(letter);
            editor.track_revisions();
        }
        let block = &editor.script.blocks[0];
        let marked: String = block.text.chars().zip(&block.styles).filter(|(_, style)| style.revision.is_some()).map(|(character, _)| character).collect();
        assert_eq!(block.text, "Waves hammer the rocks below.");
        assert_eq!(marked, " below.");
        assert_eq!(deletions(&editor, 0), vec![(22, " far below.".to_string())]);
    }

    #[test]
    fn co_writers_changes_keep_the_caret_and_stay_out_of_undo() {
        use slate_core::sync::Change;
        let mut editor = Editor::new(Script { blocks: vec![Block { id: 1, ..Block::new(ACTION, "One two.") }], ..Script::default() });
        editor.set_caret(Pos { block: 0, offset: 7 }, false);
        editor.insert(" three");
        let known = Block { id: 1, ..Block::new(ACTION, "One two.") };
        let theirs = Block { id: 1, ..Block::new(ACTION, "Zero one two.") };
        editor.apply_remote(vec![Change::Paragraph { block: theirs, base: Some(known) }, Change::Insert { after: Some(1), blocks: vec![Block { id: 50, ..Block::new(ACTION, "Ben's line.") }] }]);
        assert_eq!(kinds(&editor), vec![pair(ACTION, "Zero one two three."), pair(ACTION, "Ben's line.")]);
        assert_eq!(editor.caret, Pos { block: 0, offset: 18 });
        editor.undo();
        assert_eq!(kinds(&editor), vec![pair(ACTION, "Zero one two."), pair(ACTION, "Ben's line.")]);
        editor.set_caret(Pos { block: 1, offset: 11 }, false);
        editor.enter();
        editor.script.id_range = IdRange(Some((7000, 8000)));
        editor.script.ensure_ids();
        assert_eq!(editor.script.blocks.iter().map(|block| block.id).collect::<Vec<_>>(), vec![1, 50, 7000]);
    }

    #[test]
    fn rejecting_a_change_restores_the_text_without_marking_it_again() {
        let mut editor = marking(&["The quiet beam sweeps.", "Waves."]);
        editor.select(Pos { block: 0, offset: 4 }, Pos { block: 0, offset: 10 });
        editor.insert("slow ");
        editor.track_revisions();
        editor.resolve_change(Pos { block: 0, offset: 6 }, false);
        editor.track_revisions();
        assert_eq!(editor.script.blocks[0].text, "The  beam sweeps.");
        editor.resolve_change(Pos { block: 0, offset: 4 }, false);
        editor.track_revisions();
        let block = &editor.script.blocks[0];
        assert_eq!((block.text.as_str(), block.revision, block.deleted.len()), ("The quiet beam sweeps.", None, 0));
        assert!(block.styles.iter().all(|style| style.revision.is_none()));
        editor.select(Pos { block: 0, offset: 22 }, Pos { block: 1, offset: 6 });
        editor.erase(false);
        editor.insert(" More.");
        editor.track_revisions();
        editor.reject_changes();
        editor.track_revisions();
        assert_eq!(kinds(&editor), vec![pair(ACTION, "The quiet beam sweeps."), pair(ACTION, "Waves.")]);
        editor.undo();
        assert_eq!(editor.script.blocks[0].text, "The quiet beam sweeps. More.");
    }

    #[test]
    fn pasted_lines_become_paragraphs() {
        let mut editor = Editor::new(Script { blocks: vec![Block::new(ACTION, "AB")], ..Script::default() });
        editor.set_caret(Pos { block: 0, offset: 1 }, false);
        editor.insert("1\n2\n3");
        assert_eq!(kinds(&editor), vec![pair(ACTION, "A1"), pair(ACTION, "2"), pair(ACTION, "3B")]);
        assert_eq!(editor.caret, Pos { block: 2, offset: 1 });
    }

    #[test]
    fn smart_quotes_and_dashes_follow_the_text_before_them() {
        let mut editor = Editor::new(Script { blocks: vec![Block::new(ACTION, "")], ..Script::default() });
        editor.smart_quotes = true;
        editor.smart_dashes = true;
        for typed in ["\"", "H", "i", "\"", " ", "i", "t", "'", "s", "-", "-"] {
            editor.insert(typed);
        }
        assert_eq!(editor.script.blocks[0].text, "“Hi” it’s—");
    }

    #[test]
    fn a_suggestion_replaces_the_typed_part() {
        let mut editor = Editor::new(Script { blocks: vec![Block::new(CHARACTER, "")], ..Script::default() });
        editor.insert("tom (v");
        editor.complete(5, "V.O.)");
        assert_eq!((editor.script.blocks[0].text.as_str(), editor.caret.offset), ("TOM (V.O.)", 10));
    }

    #[test]
    fn dual_dialogue_needs_a_speech_before_it() {
        let blocks = vec![Block::new(CHARACTER, "A"), Block::new(DIALOGUE, "x"), Block::new(CHARACTER, "B"), Block::new(DIALOGUE, "y")];
        let mut editor = Editor::new(Script { blocks, ..Script::default() });
        assert!(!editor.toggle_dual());
        editor.set_caret(Pos { block: 3, offset: 0 }, false);
        assert!(editor.toggle_dual());
        assert!(editor.script.blocks[2].dual);
    }
}
