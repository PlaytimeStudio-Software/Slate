use crate::layout::speaker;
use crate::model::*;
use crate::paginate::{paginate, scene_eighths};

pub const REVISION_COLORS: [(&str, [u8; 3]); 10] = [
    ("White", [0x40, 0x40, 0x40]),
    ("Blue", [0x2d, 0x5b, 0x9d]),
    ("Pink", [0xc2, 0x4f, 0x86]),
    ("Yellow", [0xb0, 0x8a, 0x00]),
    ("Green", [0x34, 0x86, 0x5a]),
    ("Goldenrod", [0xc0, 0x72, 0x10]),
    ("Buff", [0x8a, 0x6a, 0x4d]),
    ("Salmon", [0xd1, 0x5a, 0x45]),
    ("Cherry", [0xa3, 0x1f, 0x3d]),
    ("Tan", [0x9b, 0x7f, 0x58]),
];

pub const PAPER: [[u8; 3]; 10] = [
    [0xff, 0xff, 0xff],
    [0xd9, 0xe6, 0xfa],
    [0xfa, 0xdc, 0xea],
    [0xfb, 0xf4, 0xc4],
    [0xd9, 0xf2, 0xdc],
    [0xf7, 0xe2, 0xb5],
    [0xf2, 0xe8, 0xd5],
    [0xfb, 0xdc, 0xd2],
    [0xf4, 0xc9, 0xd2],
    [0xec, 0xe0, 0xc8],
];

pub const CATEGORIES: [&str; 13] = ["Cast", "Extras", "Props", "Wardrobe", "Makeup", "Vehicles", "Animals", "Special effects", "Stunts", "Sound", "Music", "Set dressing", "Locations"];

fn next_letter(label: &str) -> String {
    let digits: String = label.chars().take_while(char::is_ascii_digit).collect();
    let letters = &label[digits.len()..];
    match letters.chars().last() {
        Some(last) if last.is_ascii_uppercase() && last != 'Z' => format!("{digits}{}{}", &letters[..letters.len() - 1], (last as u8 + 1) as char),
        Some(_) => format!("{label}A"),
        None => format!("{digits}A"),
    }
}

pub fn scene_labels(script: &Script) -> Vec<Option<String>> {
    let mut labels = vec![None; script.blocks.len()];
    let mut count = 0;
    let mut previous = String::from("0");
    for (index, block) in script.blocks.iter().enumerate().filter(|(_, block)| block.kind == SCENE_HEADING) {
        count += 1;
        let label = if !script.options.scene_numbers {
            block.scene_number.clone()
        } else if script.options.scenes_locked {
            Some(block.scene_number.clone().filter(|number| !number.is_empty()).unwrap_or_else(|| next_letter(&previous)))
        } else {
            Some(count.to_string())
        };
        if let Some(label) = &label {
            previous = label.clone();
        }
        labels[index] = label;
    }
    labels
}

pub fn lock_scenes(script: &mut Script) {
    script.options.scene_numbers = true;
    script.options.scenes_locked = false;
    let labels = scene_labels(script);
    for (block, label) in script.blocks.iter_mut().zip(labels) {
        if label.is_some() {
            block.scene_number = label;
        }
    }
    script.options.scenes_locked = true;
}

pub fn lock_pages(script: &mut Script) {
    script.ensure_ids();
    script.locked_pages.clear();
    let pagination = paginate(script, false);
    for page in pagination.pages.iter().skip(1) {
        if let Some(entry) = page.entries.iter().find(|entry| entry.index.is_some()) {
            let index = entry.index.unwrap();
            script.locked_pages.push((page.number.clone(), script.blocks[index].id, entry.starts.first().copied().unwrap_or(0)));
        }
    }
}

pub fn next_page_label(label: &str) -> String {
    next_letter(label)
}

pub type Table = Vec<Vec<String>>;

pub fn scene_report(script: &Script) -> Table {
    let pagination = paginate(script, false);
    let labels = scene_labels(script);
    let mut rows = vec![vec!["Scene".into(), "Heading".into(), "Page".into(), "Length (eighths)".into(), "Characters".into()]];
    for scene in script.scenes() {
        let mut cast: Vec<String> = Vec::new();
        for block in &script.blocks[scene.index..scene.end] {
            let name = speaker(&block.text);
            if block.kind == CHARACTER && !name.is_empty() && !cast.contains(&name) {
                cast.push(name);
            }
        }
        let label = labels[scene.index].clone().unwrap_or_else(|| scene.number.to_string());
        rows.push(vec![label, scene.title.clone(), pagination.page_by_block[scene.index].clone(), scene_eighths(&pagination, &scene).to_string(), cast.join(", ")]);
    }
    rows
}

pub fn location_report(script: &Script) -> Table {
    let pagination = paginate(script, false);
    let mut places: Vec<(String, Vec<String>, usize)> = Vec::new();
    for scene in script.scenes() {
        let place = scene.title.split(" - ").next().unwrap_or("").trim().to_string();
        let page = pagination.page_by_block[scene.index].clone();
        let length = scene_eighths(&pagination, &scene);
        match places.iter_mut().find(|(known, _, _)| *known == place) {
            Some((_, pages, eighths)) => {
                if !pages.contains(&page) {
                    pages.push(page);
                }
                *eighths += length;
            }
            None => places.push((place, vec![page], length)),
        }
    }
    let mut rows = vec![vec!["Location".into(), "Scenes".into(), "Pages".into(), "Length (eighths)".into()]];
    for (place, pages, eighths) in places {
        let scenes = script.scenes().iter().filter(|scene| scene.title.split(" - ").next().unwrap_or("").trim() == place).count();
        rows.push(vec![place, scenes.to_string(), pages.join(", "), eighths.to_string()]);
    }
    rows
}

pub fn character_report(script: &Script) -> Table {
    let pagination = paginate(script, false);
    let statistics = crate::stats::compute(script);
    let mut rows = vec![vec!["Character".into(), "Speeches".into(), "Words".into(), "Scenes".into(), "First page".into()]];
    for speaker_row in statistics.speakers {
        let scenes = script.scenes().iter().filter(|scene| script.blocks[scene.index..scene.end].iter().any(|block| block.kind == CHARACTER && speaker(&block.text) == speaker_row.name)).count();
        let first = script.blocks.iter().position(|block| block.kind == CHARACTER && speaker(&block.text) == speaker_row.name).map(|index| pagination.page_by_block[index].clone()).unwrap_or_default();
        rows.push(vec![speaker_row.name, speaker_row.speeches.to_string(), speaker_row.words.to_string(), scenes.to_string(), first]);
    }
    rows
}

pub fn notes_report(script: &Script) -> Table {
    let pagination = paginate(script, false);
    let mut rows = vec![vec!["Page".into(), "Paragraph".into(), "Note".into()]];
    for (index, block) in script.blocks.iter().enumerate().filter(|(_, block)| !block.note.is_empty()) {
        rows.push(vec![pagination.page_by_block[index].clone(), block.text.chars().take(60).collect(), block.note.clone()]);
    }
    for note in script.notes.iter().filter(|note| !note.trim().is_empty()) {
        rows.push(vec![String::new(), "Project note".into(), note.clone()]);
    }
    rows
}

pub fn breakdown(script: &Script) -> Table {
    let labels = scene_labels(script);
    let mut header = vec!["Scene".to_string(), "Heading".to_string()];
    header.extend(CATEGORIES.iter().map(|category| category.to_string()));
    let mut rows = vec![header];
    for scene in script.scenes() {
        let ids: Vec<u32> = script.blocks[scene.index..scene.end].iter().map(|block| block.id).collect();
        let mut row = vec![labels[scene.index].clone().unwrap_or_else(|| scene.number.to_string()), scene.title.clone()];
        for category in CATEGORIES {
            let mut names: Vec<String> = script.tags.iter().filter(|tag| tag.category == category && ids.contains(&tag.block)).map(|tag| tag.name.clone()).collect();
            if category == "Cast" {
                for block in script.blocks[scene.index..scene.end].iter().filter(|block| block.kind == CHARACTER) {
                    names.push(speaker(&block.text));
                }
            }
            names.retain(|name| !name.is_empty());
            names.sort();
            names.dedup();
            row.push(names.join(", "));
        }
        rows.push(row);
    }
    rows
}

pub fn csv(table: &Table) -> String {
    table
        .iter()
        .map(|row| {
            row.iter()
                .map(|cell| if cell.contains([',', '"', '\n']) { format!("\"{}\"", cell.replace('"', "\"\"")) } else { cell.clone() })
                .collect::<Vec<_>>()
                .join(",")
        })
        .collect::<Vec<_>>()
        .join("\r\n")
        + "\r\n"
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Difference {
    Added { index: usize, text: String },
    Removed { index: usize, text: String },
    Changed { index: usize, before: String, after: String },
}

pub fn compare(before: &Script, after: &Script) -> Vec<Difference> {
    let key = |block: &Block| (block.kind.clone(), block.text.clone());
    let (old, new): (Vec<_>, Vec<_>) = (before.blocks.iter().map(key).collect(), after.blocks.iter().map(key).collect());
    let mut table = vec![vec![0usize; new.len() + 1]; old.len() + 1];
    for first in (0..old.len()).rev() {
        for second in (0..new.len()).rev() {
            table[first][second] = if old[first] == new[second] { table[first + 1][second + 1] + 1 } else { table[first + 1][second].max(table[first][second + 1]) };
        }
    }
    let (mut first, mut second) = (0, 0);
    let mut raw = Vec::new();
    while first < old.len() || second < new.len() {
        if first < old.len() && second < new.len() && old[first] == new[second] {
            first += 1;
            second += 1;
        } else if first < old.len() && (second == new.len() || table[first + 1][second] >= table[first][second + 1]) {
            raw.push(Difference::Removed { index: second, text: old[first].1.clone() });
            first += 1;
        } else {
            raw.push(Difference::Added { index: second, text: new[second].1.clone() });
            second += 1;
        }
    }
    let mut merged: Vec<Difference> = Vec::new();
    for difference in raw {
        if let (Some(Difference::Removed { index, text }), Difference::Added { index: added, text: after }) = (merged.last().cloned(), &difference) {
            if index == *added {
                merged.pop();
                merged.push(Difference::Changed { index, before: text, after: after.clone() });
                continue;
            }
        }
        merged.push(difference);
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;

    fn script(blocks: &[(&str, &str)]) -> Script {
        let mut script = Script { blocks: blocks.iter().map(|(kind, text)| Block::new(kind, text)).collect(), ..Script::default() };
        script.ensure_ids();
        script
    }

    #[test]
    fn locked_scene_numbers_give_new_scenes_letters() {
        let mut script = script(&[(SCENE_HEADING, "A"), (SCENE_HEADING, "B"), (SCENE_HEADING, "C")]);
        script.options.scene_numbers = true;
        assert_eq!(scene_labels(&script), vec![Some("1".into()), Some("2".into()), Some("3".into())]);
        lock_scenes(&mut script);
        script.blocks.insert(2, Block::new(SCENE_HEADING, "B2"));
        script.blocks.insert(3, Block::new(SCENE_HEADING, "B3"));
        let labels: Vec<String> = scene_labels(&script).into_iter().flatten().collect();
        assert_eq!(labels, vec!["1", "2", "2A", "2B", "3"]);
    }

    #[test]
    fn reports_list_scenes_locations_characters_and_tags() {
        let mut script = script(&[(SCENE_HEADING, "INT. ROOM - DAY"), (CHARACTER, "TOM"), (DIALOGUE, "Hello there."), (SCENE_HEADING, "EXT. PIER - NIGHT"), (ACTION, "A lamp."), (SCENE_HEADING, "INT. ROOM - NIGHT")]);
        script.tags.push(Tag { category: "Props".into(), name: "LAMP".into(), block: script.blocks[4].id });
        assert_eq!(scene_report(&script)[1], vec!["1", "INT. ROOM - DAY", "1", "1", "TOM"]);
        assert_eq!(location_report(&script)[1][..2], ["INT. ROOM".to_string(), "2".to_string()]);
        assert_eq!(character_report(&script)[1][..3], ["TOM".to_string(), "1".to_string(), "2".to_string()]);
        let table = breakdown(&script);
        let props = table[0].iter().position(|cell| cell == "Props").unwrap();
        assert_eq!(table[2][props], "LAMP");
        assert_eq!(table[1][2], "TOM");
        assert_eq!(csv(&vec![vec!["a,b".into(), "c".into()]]), "\"a,b\",c\r\n");
    }

    #[test]
    fn compare_finds_added_removed_and_changed_paragraphs() {
        let before = script(&[(ACTION, "One"), (ACTION, "Two"), (ACTION, "Three")]);
        let after = script(&[(ACTION, "One"), (ACTION, "Two, changed"), (ACTION, "Three"), (ACTION, "Four")]);
        assert_eq!(compare(&before, &after), vec![
            Difference::Changed { index: 1, before: "Two".into(), after: "Two, changed".into() },
            Difference::Added { index: 3, text: "Four".into() },
        ]);
    }
}

/// Where each character of a paragraph shown with its deleted text comes from: its offset in the real
/// paragraph, and the revision set if it is deleted text.
pub struct Source {
    pub block: Option<usize>,
    pub characters: Vec<(usize, Option<u8>)>,
}

/// The script with the text deleted while changes were marked put back where it was, in its revision's
/// color, for showing on screen or printing a marked-up copy. `strike` also gives that text the
/// strikethrough style. Returns where each shown paragraph's characters come from.
pub fn with_deletions(script: &Script, strike: bool) -> (Script, Vec<Source>) {
    let mut shown = Script { blocks: Vec::new(), removed_end: Vec::new(), ..script.clone() };
    let mut sources = Vec::new();
    let gone = |set: u8, style: Style| Style { revision: Some(set), strike: strike || style.strike, ..style };
    let ghosts = |shown: &mut Script, removed: &[Block], sources: &mut Vec<Source>| {
        for ghost in removed {
            let set = ghost.revision.and_then(|set| u8::try_from(set).ok()).unwrap_or(0);
            // A deleted scene heading must not count as a scene, so it is shown as action.
            let kind = if ghost.kind == SCENE_HEADING { ACTION.to_string() } else { ghost.kind.clone() };
            let styles = (0..ghost.len()).map(|index| gone(set, ghost.styles.get(index).copied().unwrap_or_default())).collect();
            shown.blocks.push(Block { kind, text: ghost.text.clone(), styles, revision: Some(usize::from(set)), ..Block::default() });
            sources.push(Source { block: None, characters: (0..ghost.len()).map(|_| (0, Some(set))).collect() });
        }
    };
    for (index, block) in script.blocks.iter().enumerate() {
        ghosts(&mut shown, &block.removed, &mut sources);
        let characters: Vec<char> = block.text.chars().collect();
        let mut text = String::new();
        let mut styles = Vec::new();
        let mut map = Vec::new();
        for at in 0..=characters.len() {
            for deletion in block.deleted.iter().filter(|deletion| deletion.at == at) {
                for character in deletion.text.chars() {
                    text.push(character);
                    styles.push(gone(deletion.set, Style::default()));
                    map.push((at, Some(deletion.set)));
                }
            }
            if let Some(character) = characters.get(at) {
                text.push(*character);
                styles.push(block.styles.get(at).copied().unwrap_or_default());
                map.push((at, None));
            }
        }
        let revision = block.revision.or_else(|| block.deleted.first().map(|deletion| usize::from(deletion.set)));
        // A locked page starts at a character of this paragraph, which the deleted text has moved along.
        for (_, _, offset) in shown.locked_pages.iter_mut().filter(|(_, id, _)| *id == block.id) {
            *offset = map.iter().position(|(at, deleted)| deleted.is_none() && *at >= *offset).unwrap_or(map.len());
        }
        shown.blocks.push(Block { text, styles, revision, deleted: Vec::new(), removed: Vec::new(), ..block.clone() });
        sources.push(Source { block: Some(index), characters: map });
    }
    ghosts(&mut shown, &script.removed_end, &mut sources);
    (shown, sources)
}

/// Rejects every marked change: added text and paragraphs go, deleted text and paragraphs come back, and no marks are left.
pub fn reject_changes(script: &mut Script) {
    let restored = |ghost: Block| {
        let mut block = Block { id: 0, removed: Vec::new(), deleted: Vec::new(), ..ghost };
        block.clear_revisions();
        block
    };
    let mut blocks = Vec::new();
    for mut block in std::mem::take(&mut script.blocks) {
        blocks.extend(std::mem::take(&mut block.removed).into_iter().map(restored));
        let added_whole = !block.is_empty() && block.styles.iter().all(|style| style.revision.is_some()) && block.deleted.is_empty();
        let characters: Vec<(char, Style)> = block.text.chars().zip(block.styles.iter().copied()).collect();
        let mut kept: Vec<(char, Style)> = Vec::new();
        for at in 0..=characters.len() {
            for deletion in block.deleted.iter().filter(|deletion| deletion.at == at) {
                kept.extend(deletion.text.chars().map(|character| (character, Style::default())));
            }
            kept.extend(characters.get(at).filter(|(_, style)| style.revision.is_none()));
        }
        // A paragraph made entirely of added text was itself added in this revision.
        if added_whole {
            continue;
        }
        block.text = kept.iter().map(|(character, _)| character).collect();
        block.styles = kept.into_iter().map(|(_, style)| style).collect();
        block.clear_revisions();
        blocks.push(block);
    }
    blocks.extend(std::mem::take(&mut script.removed_end).into_iter().map(restored));
    if blocks.is_empty() {
        blocks.push(Block::new(SCENE_HEADING, ""));
    }
    script.blocks = blocks;
    script.ensure_ids();
}
