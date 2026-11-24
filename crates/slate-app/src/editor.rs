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
}

pub struct Editor {
    pub script: Script,
    pub caret: Pos,
    pub anchor: Option<Pos>,
    pub revision: u64,
    pub smart_quotes: bool,
    pub smart_dashes: bool,
    pub parentheses: bool,
    undo: Vec<(Script, Pos)>,
    redo: Vec<(Script, Pos)>,
    run: Option<Run>,
}

const HISTORY: usize = 500;
const INTROS: [&str; 6] = ["INT./EXT.", "EXT./INT.", "I/E.", "INT.", "EXT.", "EST."];
const TRANSITIONS: [&str; 5] = ["FADE IN", "FADE OUT", "CUT TO", "DISSOLVE TO", "SMASH CUT TO"];

fn byte_at(text: &str, offset: usize) -> usize {
    text.char_indices().nth(offset).map_or(text.len(), |(index, _)| index)
}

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
        Self { script, caret: Pos::default(), anchor: None, revision: 0, smart_quotes: false, smart_dashes: false, parentheses: true, undo: Vec::new(), redo: Vec::new(), run: None }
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

    fn checkpoint(&mut self, run: Option<Run>) {
        if run.is_none() || run != self.run {
            self.undo.push((self.script.clone(), self.caret));
            if self.undo.len() > HISTORY {
                self.undo.remove(0);
            }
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
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    fn restore(&mut self, undo: bool) {
        let (from, to) = if undo { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        if let Some((script, caret)) = from.pop() {
            to.push((std::mem::replace(&mut self.script, script), self.caret));
            self.caret = caret;
            self.anchor = None;
            self.run = None;
            self.revision += 1;
        }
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
                let start = if index == from.block { byte_at(text, from.offset) } else { 0 };
                let end = if index == to.block { byte_at(text, to.offset) } else { text.len() };
                &text[start..end]
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn remove_selection(&mut self) -> bool {
        let Some((from, to)) = self.selection() else { return false };
        let tail = {
            let text = &self.script.blocks[to.block].text;
            text[byte_at(text, to.offset)..].to_string()
        };
        let head = &mut self.script.blocks[from.block].text;
        head.truncate(byte_at(head, from.offset));
        head.push_str(&tail);
        self.script.blocks.drain(from.block + 1..=to.block);
        self.caret = from;
        self.anchor = None;
        true
    }

    pub fn set_caret(&mut self, position: Pos, extend: bool) {
        let block = position.block.min(self.script.blocks.len() - 1);
        let offset = position.offset.min(length(&self.script.blocks[block].text));
        if extend {
            self.anchor.get_or_insert(self.caret);
        } else {
            self.anchor = None;
        }
        self.caret = Pos { block, offset };
        self.run = None;
    }

    pub fn move_horizontal(&mut self, forward: bool, extend: bool) {
        if !extend {
            if let Some((from, to)) = self.selection() {
                return self.set_caret(if forward { to } else { from }, false);
            }
        }
        let Pos { block, offset } = self.caret;
        let end = length(&self.block().text);
        let target = match (forward, offset) {
            (true, at) if at < end => Pos { block, offset: at + 1 },
            (true, _) if block + 1 < self.script.blocks.len() => Pos { block: block + 1, offset: 0 },
            (false, at) if at > 0 => Pos { block, offset: at - 1 },
            (false, _) if block > 0 => Pos { block: block - 1, offset: length(&self.script.blocks[block - 1].text) },
            _ => self.caret,
        };
        self.set_caret(target, extend);
    }

    pub fn select_all(&mut self) {
        let last = self.script.blocks.len() - 1;
        self.anchor = Some(Pos::default());
        self.caret = Pos { block: last, offset: length(&self.script.blocks[last].text) };
        self.run = None;
    }

    pub fn insert(&mut self, text: &str) {
        let text = text.replace("\r\n", "\n").replace('\r', "\n").replace('\t', "    ");
        if text.is_empty() {
            return;
        }
        let pasted = text.contains('\n') || self.selection().is_some();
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
                let block = self.block_mut();
                let at = byte_at(&block.text, offset);
                block.text.remove(at);
                "—".to_string()
            }
            _ => text,
        };
        let mut parts = text.split('\n');
        let first = parts.next().unwrap_or_default();
        let first = if self.block().is_capitalized() { first.to_uppercase() } else { first.to_string() };
        let offset = self.caret.offset;
        let block = self.block_mut();
        let at = byte_at(&block.text, offset);
        let tail = block.text.split_off(at);
        block.text.push_str(&first);
        self.caret.offset += length(&first);
        for part in parts {
            self.caret.block += 1;
            self.caret.offset = length(part);
            self.script.blocks.insert(self.caret.block, Block::new(ACTION, part));
        }
        self.block_mut().text.push_str(&tail);
    }

    pub fn erase(&mut self, forward: bool) {
        if self.selection().is_some() {
            self.checkpoint(None);
            self.remove_selection();
            return;
        }
        let Pos { block, offset } = self.caret;
        let end = length(&self.block().text);
        if (forward && offset < end) || (!forward && offset > 0) {
            self.checkpoint(Some(Run::Erasing(block)));
            let at = if forward { offset } else { offset - 1 };
            let text = &mut self.block_mut().text;
            let start = byte_at(text, at);
            text.remove(start);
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
        self.caret = Pos { block: first, offset: length(&target.text) };
        if !keep_blank {
            target.text.push_str(&removed.text);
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
            block.text.clear();
        }
        block.kind = kind.to_string();
        if kind == PARENTHETICAL && was_empty && parentheses {
            block.text = "()".to_string();
        } else if block.is_capitalized() {
            block.text = block.text.to_uppercase();
        }
        self.caret.offset = if self.block().text == "()" { 1 } else { self.caret.offset.min(length(&self.block().text)) };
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
        let block = self.block_mut();
        let at = byte_at(&block.text, offset);
        let tail = block.text.split_off(at);
        block.kind = infer_kind(&block.kind, &block.text);
        if block.is_capitalized() {
            block.text = block.text.to_uppercase();
        }
        let next = Block::new(enter_next(&block.kind), &tail);
        self.script.blocks.insert(self.caret.block + 1, next);
        self.caret = Pos { block: self.caret.block + 1, offset: 0 };
    }

    pub fn line_break(&mut self) {
        self.checkpoint(None);
        self.remove_selection();
        let offset = self.caret.offset;
        let block = self.block_mut();
        let at = byte_at(&block.text, offset);
        block.text.insert(at, '\n');
        self.caret.offset += 1;
    }

    pub fn tab(&mut self, backward: bool) {
        let kind = self.block().kind.clone();
        if backward {
            let position = KINDS.iter().position(|candidate| *candidate == kind).unwrap_or(0);
            return self.set_kind(KINDS[(position + KINDS.len() - 1) % KINDS.len()]);
        }
        if let (true, Some(next)) = (self.is_blank(), tab_empty(&kind)) {
            return self.set_kind(next);
        }
        match kind.as_str() {
            SCENE_HEADING => {
                if !self.block().text.contains(" - ") {
                    self.checkpoint(None);
                    let block = self.block_mut();
                    block.text = format!("{} - ", block.text.trim_end());
                    self.caret.offset = length(&self.block().text);
                    self.anchor = None;
                }
            }
            CHARACTER | DIALOGUE => self.insert_after(PARENTHETICAL),
            PARENTHETICAL => self.insert_after(DIALOGUE),
            ACTION => self.set_kind(CHARACTER),
            other => {
                let position = KINDS.iter().position(|candidate| *candidate == other).unwrap_or(0);
                self.set_kind(KINDS[(position + 1) % KINDS.len()]);
            }
        }
    }

    pub fn complete(&mut self, from: usize, value: &str) {
        self.checkpoint(None);
        let block = self.block_mut();
        let keep: String = block.text.chars().take(from).collect();
        block.text = keep + value;
        if block.is_capitalized() {
            block.text = block.text.to_uppercase();
        }
        self.caret.offset = length(&self.block().text);
        self.anchor = None;
    }

    pub fn toggle_emphasis(&mut self, emphasis: Emphasis) {
        self.checkpoint(None);
        let (first, last) = self.selection().map_or((self.caret.block, self.caret.block), |(from, to)| (from.block, to.block));
        fn pick(style: &mut Style, emphasis: Emphasis) -> &mut bool {
            match emphasis {
                Emphasis::Bold => &mut style.bold,
                Emphasis::Italic => &mut style.italic,
                Emphasis::Underline => &mut style.underline,
            }
        }
        let on = !*pick(&mut self.script.blocks[first].style, emphasis);
        for block in &mut self.script.blocks[first..=last] {
            *pick(&mut block.style, emphasis) = on;
        }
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
