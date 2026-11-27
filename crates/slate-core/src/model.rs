use serde::{Deserialize, Serialize};

pub const SCENE_HEADING: &str = "Scene Heading";
pub const ACTION: &str = "Action";
pub const CHARACTER: &str = "Character";
pub const DIALOGUE: &str = "Dialogue";
pub const PARENTHETICAL: &str = "Parenthetical";
pub const TRANSITION: &str = "Transition";
pub const SHOT: &str = "Shot";
pub const GENERAL: &str = "General";
pub const OUTLINE: &str = "Outline Action";

pub const KINDS: [&str; 9] = [SCENE_HEADING, ACTION, CHARACTER, PARENTHETICAL, DIALOGUE, TRANSITION, SHOT, GENERAL, OUTLINE];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    #[serde(skip_serializing_if = "is_false")]
    pub bold: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub italic: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub underline: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub strike: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub highlight: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<u8>,
}

fn is_false(value: &bool) -> bool {
    !value
}

impl Style {
    pub fn is_plain(&self) -> bool {
        *self == Style::default()
    }

    pub fn looks(&self) -> Style {
        Style { revision: None, ..*self }
    }
}

pub fn line_revision(styles: &[Style]) -> Option<usize> {
    styles.iter().filter_map(|style| style.revision).max().map(usize::from)
}

mod runs {
    use super::Style;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn plain(styles: &[Style]) -> bool {
        styles.iter().all(Style::is_plain)
    }

    pub fn serialize<S: Serializer>(styles: &[Style], serializer: S) -> Result<S::Ok, S::Error> {
        let mut runs: Vec<(usize, Style)> = Vec::new();
        for style in styles {
            match runs.last_mut() {
                Some((count, last)) if last == style => *count += 1,
                _ => runs.push((1, *style)),
            }
        }
        runs.serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<Style>, D::Error> {
        let runs = Vec::<(usize, Style)>::deserialize(deserializer)?;
        Ok(runs.into_iter().flat_map(|(count, style)| std::iter::repeat_n(style, count)).collect())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Block {
    pub kind: String,
    pub text: String,
    #[serde(with = "runs", skip_serializing_if = "runs::plain")]
    pub styles: Vec<Style>,
    #[serde(rename = "style", skip_serializing)]
    pub legacy_style: Option<Style>,
    pub dual: bool,
    pub centered: bool,
    pub page_break: bool,
    pub scene_number: Option<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub alternates: Vec<String>,
    #[serde(skip_serializing_if = "is_zero")]
    pub id: u32,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub summary: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<usize>,
    #[serde(skip_serializing_if = "is_false")]
    pub omitted: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub deleted: Vec<Deletion>,
    /// Paragraphs deleted just before this one while changes were marked.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub removed: Vec<Block>,
}

/// Text taken out of a paragraph while changes were marked, kept so it can be shown crossed out.
/// `at` is the character offset in the paragraph's current text where the text used to be.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Deletion {
    pub at: usize,
    pub text: String,
    pub set: u8,
}

fn is_zero(value: &u32) -> bool {
    *value == 0
}

fn byte_at(text: &str, offset: usize) -> usize {
    text.char_indices().nth(offset).map_or(text.len(), |(index, _)| index)
}

impl Block {
    pub fn new(kind: &str, text: &str) -> Self {
        Self::styled(kind, text, Style::default())
    }

    pub fn styled(kind: &str, text: &str, style: Style) -> Self {
        Self { kind: kind.to_string(), text: text.to_string(), styles: vec![style; text.chars().count()], ..Self::default() }
    }

    pub fn is_capitalized(&self) -> bool {
        [SCENE_HEADING, CHARACTER, TRANSITION, SHOT].contains(&self.kind.as_str())
    }

    pub fn len(&self) -> usize {
        self.styles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.styles.is_empty()
    }

    pub fn style_at(&self, at: usize) -> Style {
        self.styles.get(at).or(self.styles.last()).copied().unwrap_or_default()
    }

    pub fn style_before(&self, at: usize) -> Style {
        at.checked_sub(1).map_or_else(|| self.style_at(0), |previous| self.style_at(previous))
    }

    pub fn normalize(&mut self) {
        if self.text.contains('\t') {
            let mut text = String::new();
            let mut styles = Vec::new();
            for (index, character) in self.text.chars().enumerate() {
                let style = self.styles.get(index).copied().or(self.legacy_style).unwrap_or_default();
                let count = if character == '\t' { 4 } else { 1 };
                for _ in 0..count {
                    text.push(if character == '\t' { ' ' } else { character });
                    styles.push(style);
                }
            }
            self.text = text;
            self.styles = styles;
        }
        let fill = self.legacy_style.take().unwrap_or_else(|| self.styles.last().copied().unwrap_or_default());
        self.styles.resize(self.text.chars().count(), fill);
        // Files from before marks were kept per character mark the whole paragraph.
        if let (Some(set), true) = (self.revision, self.styles.iter().all(|style| style.revision.is_none())) {
            for style in &mut self.styles {
                style.revision = u8::try_from(set).ok();
            }
        }
    }

    pub fn insert(&mut self, at: usize, text: &str, style: Style) {
        let at = at.min(self.len());
        self.text.insert_str(byte_at(&self.text, at), text);
        self.styles.splice(at..at, std::iter::repeat_n(style, text.chars().count()));
    }

    pub fn remove(&mut self, from: usize, to: usize) {
        let (from, to) = (from.min(self.len()), to.min(self.len()));
        if from >= to {
            return;
        }
        self.text.replace_range(byte_at(&self.text, from)..byte_at(&self.text, to), "");
        self.styles.drain(from..to);
    }

    pub fn replace(&mut self, from: usize, to: usize, text: &str) {
        let style = if from < self.len() { self.style_at(from) } else { self.style_before(from) };
        self.remove(from, to);
        self.insert(from, text, style);
    }

    pub fn split_off(&mut self, at: usize) -> (String, Vec<Style>) {
        let at = at.min(self.len());
        let text = self.text.split_off(byte_at(&self.text, at));
        (text, self.styles.split_off(at))
    }

    pub fn append(&mut self, text: &str, styles: &[Style]) {
        self.text.push_str(text);
        self.styles.extend_from_slice(styles);
    }

    pub fn set_text(&mut self, text: &str) {
        let style = self.style_at(0);
        self.text = text.to_string();
        self.styles = vec![style; text.chars().count()];
    }

    pub fn capitalize(&mut self) {
        let upper = self.text.to_uppercase();
        if upper.chars().count() == self.len() {
            self.text = upper;
        } else {
            self.set_text(&upper);
        }
    }

    pub fn mark_revised(&mut self, from: usize, to: usize, set: usize) {
        let Ok(mark) = u8::try_from(set) else { return };
        let to = to.min(self.len());
        for style in &mut self.styles[from.min(to)..to] {
            style.revision = Some(mark);
        }
        self.revision = Some(set);
    }

    /// Whether a marked change sits at `offset`: text deleted there, or added text around it.
    pub fn change_at(&self, offset: usize) -> bool {
        self.deleted.iter().any(|deletion| deletion.at == offset) || self.added_run(offset).is_some()
    }

    fn added_run(&self, offset: usize) -> Option<(usize, usize)> {
        let marked = |index: usize| self.styles.get(index).is_some_and(|style| style.revision.is_some());
        let inside = if marked(offset) { offset } else { offset.checked_sub(1).filter(|before| marked(*before))? };
        let from = (0..=inside).rev().take_while(|index| marked(*index)).last()?;
        let to = (inside..self.len()).take_while(|index| marked(*index)).last()? + 1;
        Some((from, to))
    }

    /// Accepts or rejects the marked change at `offset`. Accepting keeps the text as it reads now; rejecting
    /// puts deleted text back, or takes added text out. Returns whether there was a change there.
    pub fn resolve_change(&mut self, offset: usize, accept: bool) -> bool {
        if self.deleted.iter().any(|deletion| deletion.at == offset) {
            let text: String = self.deleted.iter().filter(|deletion| deletion.at == offset).map(|deletion| deletion.text.as_str()).collect();
            self.deleted.retain(|deletion| deletion.at != offset);
            if !accept {
                let length = text.chars().count();
                self.insert(offset, &text, Style::default());
                self.deleted.iter_mut().filter(|deletion| deletion.at > offset).for_each(|deletion| deletion.at += length);
            }
        } else if let Some((from, to)) = self.added_run(offset) {
            if accept {
                self.styles[from..to].iter_mut().for_each(|style| style.revision = None);
            } else {
                self.remove(from, to);
                for deletion in &mut self.deleted {
                    deletion.at = if deletion.at >= to { deletion.at - (to - from) } else { deletion.at.min(from) };
                }
            }
        } else {
            return false;
        }
        if self.deleted.is_empty() && self.removed.is_empty() && self.styles.iter().all(|style| style.revision.is_none()) {
            self.revision = None;
        }
        true
    }

    pub fn clear_revisions(&mut self) {
        self.revision = None;
        self.deleted.clear();
        self.removed.clear();
        for style in &mut self.styles {
            style.revision = None;
        }
    }

    pub fn set_style(&mut self, from: usize, to: usize, change: impl Fn(&mut Style)) {
        let to = to.min(self.len());
        for style in &mut self.styles[from.min(to)..to] {
            change(style);
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TitlePage {
    pub credit: String,
    pub author: String,
    pub source: String,
    pub draft_date: String,
    pub contact: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Beat {
    pub title: String,
    pub text: String,
    pub archived: bool,
    #[serde(skip_serializing_if = "is_zero")]
    pub id: u32,
    pub act: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scene: Option<u32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<u32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Placement {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PageSize {
    #[default]
    Letter,
    A4,
}

impl PageSize {
    pub fn lines(self) -> usize {
        match self {
            PageSize::Letter => 54,
            PageSize::A4 => 57,
        }
    }

    pub fn inches(self) -> (f32, f32) {
        match self {
            PageSize::Letter => (8.5, 11.0),
            PageSize::A4 => (8.27, 11.69),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Format {
    #[default]
    Screenplay,
    Multicam,
    StagePlay,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomElement {
    pub name: String,
    pub indent: usize,
    pub width: usize,
    pub align: Placement,
    pub uppercase: bool,
}

impl Default for CustomElement {
    fn default() -> Self {
        Self { name: String::new(), indent: 0, width: 60, align: Placement::Left, uppercase: false }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScriptOptions {
    pub auto_contd: bool,
    pub page: PageSize,
    pub format: Format,
    pub scene_numbers: bool,
    pub scenes_locked: bool,
    pub marking: Option<usize>,
    /// The spelling dictionary, such as "fr"; empty means English (US).
    pub language: String,
}

impl Default for ScriptOptions {
    fn default() -> Self {
        Self { auto_contd: true, page: PageSize::Letter, format: Format::Screenplay, scene_numbers: false, scenes_locked: false, marking: None, language: String::new() }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RevisionSet {
    pub name: String,
    pub color: usize,
    pub date: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tag {
    pub category: String,
    pub name: String,
    pub block: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Script {
    pub title: String,
    pub options: ScriptOptions,
    pub title_page: Option<TitlePage>,
    pub blocks: Vec<Block>,
    pub notes: Vec<String>,
    pub beats: Vec<Beat>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub custom_elements: Vec<CustomElement>,
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub character_colors: std::collections::BTreeMap<String, [u8; 3]>,
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub character_voices: std::collections::BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub dictionary: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub acts: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub revisions: Vec<RevisionSet>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<Tag>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub locked_pages: Vec<(String, u32, usize)>,
    /// Paragraphs deleted from the end of the script while changes were marked.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub removed_end: Vec<Block>,
    /// In a live session, the range new paragraph and beat ids are taken from, so writers never pick the same one.
    #[serde(skip)]
    pub id_range: IdRange,
}

/// A working setting, not part of the script: it is never saved and two scripts that differ only in it are equal.
#[derive(Clone, Debug, Default)]
pub struct IdRange(pub Option<(u32, u32)>);

impl PartialEq for IdRange {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for IdRange {}

pub struct Scene {
    pub index: usize,
    pub end: usize,
    pub number: usize,
    pub title: String,
}

impl Script {
    pub fn new(title: &str) -> Self {
        Self { title: title.to_string(), ..Self::default() }
    }

    pub fn blank(title: &str) -> Self {
        Self { title: title.to_string(), blocks: vec![Block::new(SCENE_HEADING, "")], ..Self::default() }
    }

    pub fn scenes(&self) -> Vec<Scene> {
        let mut scenes: Vec<Scene> = Vec::new();
        for (index, block) in self.blocks.iter().enumerate() {
            if block.kind != SCENE_HEADING {
                continue;
            }
            if let Some(last) = scenes.last_mut() {
                last.end = index;
            }
            let title = block.text.trim().to_uppercase();
            scenes.push(Scene { index, end: self.blocks.len(), number: scenes.len() + 1, title: if title.is_empty() { "UNTITLED SCENE".to_string() } else { title } });
        }
        scenes
    }

    pub fn normalize(&mut self) {
        for block in &mut self.blocks {
            block.normalize();
            for removed in &mut block.removed {
                removed.normalize();
            }
        }
        for removed in &mut self.removed_end {
            removed.normalize();
        }
        self.ensure_ids();
    }

    pub fn ensure_ids(&mut self) {
        let ids = self.blocks.iter().map(|block| block.id).chain(self.beats.iter().map(|beat| beat.id));
        let mut next = match self.id_range.0 {
            Some((from, to)) => ids.filter(|id| (from..to).contains(id)).max().unwrap_or(from.saturating_sub(1)),
            None => ids.max().unwrap_or(0),
        };
        let mut seen = std::collections::HashSet::new();
        for block in &mut self.blocks {
            if block.id == 0 || !seen.insert(block.id) {
                next += 1;
                block.id = next;
                seen.insert(next);
            }
        }
        for beat in &mut self.beats {
            if beat.id == 0 || !seen.insert(beat.id) {
                next += 1;
                beat.id = next;
                seen.insert(next);
            }
        }
    }

    /// Gives every paragraph and beat a small id again, keeping beat links, tags and locked pages attached.
    /// Live sessions hand each writer a block of ids, so a script hosted very many times would otherwise run out.
    pub fn renumber_ids(&mut self) {
        let old: Vec<u32> = self.blocks.iter().map(|block| block.id).chain(self.beats.iter().map(|beat| beat.id)).collect();
        let new: std::collections::HashMap<u32, u32> = old.iter().zip(1..).map(|(old, new)| (*old, new)).collect();
        let moved = |id: &mut u32| *id = new.get(id).copied().unwrap_or(0);
        self.blocks.iter_mut().for_each(|block| moved(&mut block.id));
        for beat in &mut self.beats {
            moved(&mut beat.id);
            beat.scene = beat.scene.and_then(|scene| new.get(&scene).copied());
            beat.links = beat.links.iter().filter_map(|link| new.get(link).copied()).collect();
        }
        self.tags.iter_mut().for_each(|tag| moved(&mut tag.block));
        self.locked_pages.iter_mut().for_each(|(_, id, _)| moved(id));
    }

    pub fn act_names(&self) -> Vec<String> {
        if self.acts.is_empty() {
            ["Act One", "Act Two", "Act Three"].iter().map(|name| name.to_string()).collect()
        } else {
            self.acts.clone()
        }
    }

    pub fn scene_by_id(&self, id: u32) -> Option<Scene> {
        self.scenes().into_iter().find(|scene| self.blocks[scene.index].id == id)
    }

    pub fn move_scene(&mut self, scene: usize, before: usize) -> usize {
        let scenes = self.scenes();
        let Some(moving) = scenes.get(scene) else { return scene };
        let range = moving.index..moving.end;
        let target = scenes.get(before).map_or(self.blocks.len(), |other| other.index);
        if target >= range.start && target <= range.end {
            return scene;
        }
        let moved: Vec<Block> = self.blocks.drain(range.clone()).collect();
        let at = if target > range.start { target - moved.len() } else { target };
        self.blocks.splice(at..at, moved);
        self.scenes().iter().position(|other| other.index == at).unwrap_or(scene)
    }

    pub fn kinds(&self) -> Vec<String> {
        let mut kinds: Vec<String> = KINDS.iter().map(|kind| kind.to_string()).collect();
        for element in &self.custom_elements {
            if !element.name.is_empty() && !kinds.contains(&element.name) {
                kinds.push(element.name.clone());
            }
        }
        kinds
    }

    pub fn custom(&self, kind: &str) -> Option<&CustomElement> {
        self.custom_elements.iter().find(|element| element.name == kind)
    }

    pub fn shows_capitals(&self, block: &Block) -> bool {
        block.is_capitalized()
            || self.custom(&block.kind).is_some_and(|element| element.uppercase)
            || (self.options.format == Format::Multicam && block.kind == ACTION)
    }

    pub fn word_count(&self) -> usize {
        self.blocks.iter().map(|block| block.text.split_whitespace().count()).sum()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("a script always serializes")
    }

    pub fn from_json(source: &str) -> Result<Self, String> {
        let mut script: Script = serde_json::from_str(source).map_err(|error| format!("Not a Slate script: {error}"))?;
        script.normalize();
        if script.blocks.is_empty() {
            return Err("The file contains no screenplay paragraphs.".to_string());
        }
        Ok(script)
    }
}
