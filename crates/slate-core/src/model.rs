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
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Block {
    pub kind: String,
    pub text: String,
    pub style: Style,
    pub dual: bool,
    pub centered: bool,
    pub page_break: bool,
    pub scene_number: Option<String>,
}

impl Block {
    pub fn new(kind: &str, text: &str) -> Self {
        Self { kind: kind.to_string(), text: text.to_string(), ..Self::default() }
    }

    pub fn is_capitalized(&self) -> bool {
        [SCENE_HEADING, CHARACTER, TRANSITION, SHOT].contains(&self.kind.as_str())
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
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScriptOptions {
    pub auto_contd: bool,
}

impl Default for ScriptOptions {
    fn default() -> Self {
        Self { auto_contd: true }
    }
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
}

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

    pub fn word_count(&self) -> usize {
        self.blocks.iter().map(|block| block.text.split_whitespace().count()).sum()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("a script always serializes")
    }

    pub fn from_json(source: &str) -> Result<Self, String> {
        let script: Script = serde_json::from_str(source).map_err(|error| format!("Not a Slate script: {error}"))?;
        if script.blocks.is_empty() {
            return Err("The file contains no screenplay paragraphs.".to_string());
        }
        Ok(script)
    }
}
