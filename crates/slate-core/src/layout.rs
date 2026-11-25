use crate::model::*;

pub const PAGE_COLUMNS: usize = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub indent: usize,
    pub width: usize,
    pub space: usize,
    pub align: Align,
}

const fn settings(indent: usize, width: usize, space: usize, align: Align) -> Settings {
    Settings { indent, width, space, align }
}

pub fn screenplay_settings(kind: &str, centered: bool) -> Settings {
    format_settings(kind, centered, Format::Screenplay)
}

pub fn format_settings(kind: &str, centered: bool, format: Format) -> Settings {
    if centered {
        return settings(0, 60, 1, Align::Center);
    }
    if format == Format::StagePlay {
        return match kind {
            SCENE_HEADING | CHARACTER => settings(0, 60, if kind == CHARACTER { 0 } else { 1 }, Align::Center),
            ACTION => settings(25, 35, 1, Align::Left),
            PARENTHETICAL => settings(15, 30, 0, Align::Left),
            TRANSITION => settings(24, 36, 1, Align::Right),
            _ => settings(0, 60, 1, Align::Left),
        };
    }
    match kind {
        CHARACTER => settings(22, 34, 0, Align::Left),
        DIALOGUE => settings(10, 36, 1, Align::Left),
        PARENTHETICAL => settings(16, 29, 0, Align::Left),
        TRANSITION => settings(24, 36, 1, Align::Right),
        _ => settings(0, 60, 1, Align::Left),
    }
}

fn dual_settings(kind: &str, right: bool) -> Settings {
    let column = if right { 32 } else { 0 };
    match kind {
        CHARACTER => settings(column + 8, 20, 0, Align::Left),
        PARENTHETICAL => settings(column + 4, 20, 0, Align::Left),
        _ => settings(column, 28, 1, Align::Left),
    }
}

fn in_speech(kind: &str) -> bool {
    kind == DIALOGUE || kind == PARENTHETICAL
}

pub fn speech_start(script: &Script, index: usize) -> Option<usize> {
    let mut start = index;
    while start > 0 && in_speech(&script.blocks[start].kind) {
        start -= 1;
    }
    (script.blocks.get(start)?.kind == CHARACTER).then_some(start)
}

pub fn speech_end(script: &Script, start: usize) -> usize {
    let mut end = start + 1;
    while end < script.blocks.len() && in_speech(&script.blocks[end].kind) {
        end += 1;
    }
    end
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DualRole {
    Left,
    Right,
}

pub fn dual_role(script: &Script, index: usize) -> Option<DualRole> {
    let start = speech_start(script, index)?;
    if script.blocks[start].dual {
        let previous = if start > 0 { speech_start(script, start - 1) } else { None }?;
        return (!script.blocks[previous].dual).then_some(DualRole::Right);
    }
    let next = script.blocks.get(speech_end(script, start))?;
    (next.kind == CHARACTER && next.dual).then_some(DualRole::Left)
}

pub fn block_settings(script: &Script, index: usize) -> Settings {
    let block = &script.blocks[index];
    let custom = script.custom(&block.kind).filter(|_| !block.centered);
    let mut result = match (dual_role(script, index), custom) {
        (Some(role), _) => dual_settings(&block.kind, role == DualRole::Right),
        (None, Some(element)) => {
            let indent = element.indent.min(PAGE_COLUMNS - 10);
            let align = match element.align {
                Placement::Left => Align::Left,
                Placement::Center => Align::Center,
                Placement::Right => Align::Right,
            };
            settings(indent, element.width.clamp(10, PAGE_COLUMNS - indent), 1, align)
        }
        (None, None) => format_settings(&block.kind, block.centered, script.options.format),
    };
    let next_is_parenthetical = script.blocks.get(index + 1).is_some_and(|next| next.kind == PARENTHETICAL);
    if block.kind == DIALOGUE && next_is_parenthetical {
        result.space = 0;
    }
    result
}

pub fn speaker(text: &str) -> String {
    let trimmed = text.trim_end();
    let name = match (trimmed.ends_with(')'), trimmed.rfind('(')) {
        (true, Some(open)) => &trimmed[..open],
        _ => trimmed,
    };
    name.trim().to_uppercase()
}

pub fn has_contd(text: &str) -> bool {
    let upper = text.to_uppercase();
    ["(CONT'D)", "(CONTD)", "(CONT'D.)", "(CONTD.)"].iter().any(|marker| upper.contains(marker))
}

pub fn auto_contd(script: &Script, index: usize) -> bool {
    let block = &script.blocks[index];
    let previous = script.blocks[..index].iter().rev().take_while(|previous| previous.kind != SCENE_HEADING).find(|previous| previous.kind == CHARACTER).map(|previous| speaker(&previous.text));
    auto_contd_after(script, block, previous.as_deref())
}

/// Whether cue `block` gets (CONT'D), given the speaker of the cue before it in the same scene.
pub fn auto_contd_after(script: &Script, block: &Block, previous: Option<&str>) -> bool {
    let name = speaker(&block.text);
    script.options.auto_contd && block.kind == CHARACTER && !block.dual && !name.is_empty() && !has_contd(&block.text) && previous == Some(name.as_str())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub text: String,
    pub start: usize,
}

pub fn wrap_rows(value: &str, width: usize) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut start = 0;
    for raw in value.split('\n') {
        let raw: Vec<char> = raw.chars().collect();
        let mut line = &raw[..];
        let mut offset = start;
        while line.len() > width {
            let space = line[..=width].iter().rposition(|character| *character == ' ').filter(|position| *position > 0);
            if let Some(space) = space {
                rows.push(Row { text: line[..space].iter().collect(), start: offset });
                let rest = &line[space + 1..];
                let skipped = rest.iter().take_while(|character| character.is_whitespace()).count();
                offset += space + 1 + skipped;
                line = &rest[skipped..];
            } else {
                rows.push(Row { text: line[..width].iter().collect(), start: offset });
                offset += width;
                line = &line[width..];
            }
        }
        rows.push(Row { text: line.iter().collect(), start: offset });
        start += raw.len() + 1;
    }
    rows
}
