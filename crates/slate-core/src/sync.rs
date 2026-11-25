//! Keeping copies of one script in step during a live session.
//!
//! Each writer compares their script with the last state they shared (`diff`) and sends the
//! differences. The host applies them in the order they arrive (`apply`), merging edits to the same
//! paragraph, and sends the result to everyone, the sender included, so every copy ends up equal.

use crate::model::{Block, Script, Style};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum Change {
    /// A paragraph's new text, styles and settings. `base` is the sender's previous copy of it, which
    /// lets the receiver keep both writers' edits; the host's own messages leave it out.
    Paragraph { block: Block, base: Option<Block> },
    Insert { after: Option<u32>, blocks: Vec<Block> },
    Remove { ids: Vec<u32> },
    Order { ids: Vec<u32> },
    /// Everything about the script except its paragraphs: title page, options, revision sets, notes, beats and so on.
    /// `base` is the sender's previous copy, so two writers' changes to different settings are both kept.
    Meta { script: Box<Script>, base: Option<Box<Script>> },
}

fn meta(script: &Script) -> Script {
    Script { blocks: Vec::new(), ..script.clone() }
}

fn settings(block: &Block) -> Block {
    Block { text: String::new(), styles: Vec::new(), ..block.clone() }
}

/// What turned `known` into `local`, in the order it has to be applied.
pub fn diff(known: &Script, local: &Script) -> Vec<Change> {
    let mut changes = Vec::new();
    let local_meta = meta(local);
    let known_meta = meta(known);
    if known_meta != local_meta {
        changes.push(Change::Meta { script: Box::new(local_meta), base: Some(Box::new(known_meta)) });
    }
    let before: HashMap<u32, &Block> = known.blocks.iter().map(|block| (block.id, block)).collect();
    let after: HashSet<u32> = local.blocks.iter().map(|block| block.id).collect();
    let removed: Vec<u32> = known.blocks.iter().map(|block| block.id).filter(|id| !after.contains(id)).collect();
    if !removed.is_empty() {
        changes.push(Change::Remove { ids: removed });
    }
    let mut previous = None;
    let mut run: Option<(Option<u32>, Vec<Block>)> = None;
    for block in &local.blocks {
        if before.contains_key(&block.id) {
            if let Some((after, blocks)) = run.take() {
                changes.push(Change::Insert { after, blocks });
            }
        } else {
            run.get_or_insert_with(|| (previous, Vec::new())).1.push(block.clone());
        }
        previous = Some(block.id);
    }
    if let Some((after, blocks)) = run {
        changes.push(Change::Insert { after, blocks });
    }
    let order_before: Vec<u32> = known.blocks.iter().map(|block| block.id).filter(|id| after.contains(id)).collect();
    let order_after: Vec<u32> = local.blocks.iter().map(|block| block.id).filter(|id| before.contains_key(id)).collect();
    if order_before != order_after {
        changes.push(Change::Order { ids: local.blocks.iter().map(|block| block.id).collect() });
    }
    for block in &local.blocks {
        if let Some(old) = before.get(&block.id).filter(|old| **old != block) {
            changes.push(Change::Paragraph { block: block.clone(), base: Some((*old).clone()) });
        }
    }
    changes
}

type Run = Vec<(char, Style)>;

fn units(block: &Block) -> Run {
    block.text.chars().zip(block.styles.iter().copied().chain(std::iter::repeat(Style::default()))).collect()
}

/// The one stretch where `other` differs from `base`: where it starts, where it ends in `base`, and what replaces it.
fn span(base: &Run, other: &Run) -> (usize, usize, Run) {
    let start = base.iter().zip(other).take_while(|(left, right)| left == right).count();
    let tail = base[start..].iter().rev().zip(other[start..].iter().rev()).take_while(|(left, right)| left == right).count();
    (start, base.len() - tail, other[start..other.len() - tail].to_vec())
}

/// Combines two writers' versions of a paragraph that both started from `base`. Edits in different
/// places are both kept; edits to the same characters keep `theirs`. Settings keep whichever side changed them.
pub fn merge(base: &Block, ours: &Block, theirs: &Block) -> Block {
    let mut result = if settings(theirs) != settings(base) { theirs.clone() } else { Block { text: theirs.text.clone(), styles: theirs.styles.clone(), ..settings(ours) } };
    let (base_run, our_run, their_run) = (units(base), units(ours), units(theirs));
    let merged = if our_run == base_run {
        their_run
    } else if their_run == base_run {
        our_run
    } else {
        let (our_start, our_end, ours_new) = span(&base_run, &our_run);
        let (their_start, their_end, theirs_new) = span(&base_run, &their_run);
        if our_end <= their_start {
            [&base_run[..our_start], &ours_new[..], &base_run[our_end..their_start], &theirs_new[..], &base_run[their_end..]].concat()
        } else if their_end <= our_start {
            [&base_run[..their_start], &theirs_new[..], &base_run[their_end..our_start], &ours_new[..], &base_run[our_end..]].concat()
        } else {
            their_run
        }
    };
    result.text = merged.iter().map(|(character, _)| character).collect();
    result.styles = merged.into_iter().map(|(_, style)| style).collect();
    result
}

/// Where `offset` in `old` ends up once `old` has become `new`.
pub fn moved(old: &str, new: &str, offset: usize) -> usize {
    let (old, new): (Vec<char>, Vec<char>) = (old.chars().collect(), new.chars().collect());
    let start = old.iter().zip(&new).take_while(|(left, right)| left == right).count();
    let tail = old[start..].iter().rev().zip(new[start..].iter().rev()).take_while(|(left, right)| left == right).count();
    let (end, added) = (old.len() - tail, new.len() - tail - start);
    if offset <= start {
        offset
    } else if offset >= end {
        offset - (end - start) + added
    } else {
        start + added
    }
    .min(new.len())
}

/// Keeps `theirs` where they changed a list item since `base`, and `ours` everywhere else. Items are matched by `key`.
fn merge_items<T: Clone + PartialEq, K: PartialEq>(base: &[T], ours: &[T], theirs: &[T], key: impl Fn(&T) -> K) -> Vec<T> {
    let find = |list: &[T], wanted: &K| list.iter().find(|item| key(item) == *wanted).cloned();
    let mut merged: Vec<T> = Vec::new();
    for item in ours {
        let id = key(item);
        match (find(base, &id), find(theirs, &id)) {
            // They removed an item we both had.
            (Some(_), None) => {}
            (was, Some(now)) if was.as_ref() != Some(&now) => merged.push(now),
            _ => merged.push(item.clone()),
        }
    }
    for item in theirs {
        let id = key(item);
        if find(base, &id).is_none() && find(&merged, &id).is_none() {
            merged.push(item.clone());
        }
    }
    merged
}

/// Combines two writers' script settings that both started from `base`: each setting, beat, tag, note,
/// character color and voice keeps whichever side changed it, and `theirs` where both did.
pub fn merge_meta(base: &Script, ours: &Script, theirs: &Script) -> Script {
    let mut result = ours.clone();
    macro_rules! take {
        ($($field:ident).+) => {
            if theirs.$($field).+ != base.$($field).+ {
                result.$($field).+ = theirs.$($field).+.clone();
            }
        };
    }
    take!(title);
    take!(options.auto_contd);
    take!(options.page);
    take!(options.format);
    take!(options.scene_numbers);
    take!(options.scenes_locked);
    take!(options.marking);
    take!(title_page);
    take!(custom_elements);
    take!(acts);
    take!(revisions);
    take!(locked_pages);
    take!(removed_end);
    result.notes = if base.notes.len() == ours.notes.len() && ours.notes.len() == theirs.notes.len() {
        (0..ours.notes.len()).map(|index| if theirs.notes[index] != base.notes[index] { theirs.notes[index].clone() } else { ours.notes[index].clone() }).collect()
    } else if theirs.notes != base.notes {
        theirs.notes.clone()
    } else {
        ours.notes.clone()
    };
    result.beats = merge_items(&base.beats, &ours.beats, &theirs.beats, |beat| beat.id);
    result.tags = merge_items(&base.tags, &ours.tags, &theirs.tags, |tag| tag.clone());
    result.dictionary = merge_items(&base.dictionary, &ours.dictionary, &theirs.dictionary, |word| word.clone());
    let colors = |script: &Script| script.character_colors.clone().into_iter().collect::<Vec<_>>();
    result.character_colors = merge_items(&colors(base), &colors(ours), &colors(theirs), |(name, _)| name.clone()).into_iter().collect();
    let voices = |script: &Script| script.character_voices.clone().into_iter().collect::<Vec<_>>();
    result.character_voices = merge_items(&voices(base), &voices(ours), &voices(theirs), |(name, _)| name.clone()).into_iter().collect();
    result
}

/// Prepares a change from the host for a copy that may hold newer edits of its own: `known` is that copy as the
/// host last saw it, which becomes the base the change is merged against.
pub fn rebase(change: Change, known: &Script) -> Change {
    match change {
        Change::Paragraph { block, .. } => {
            let base = known.blocks.iter().find(|known| known.id == block.id).cloned();
            Change::Paragraph { block, base }
        }
        Change::Meta { script, .. } => Change::Meta { script, base: Some(Box::new(meta(known))) },
        other => other,
    }
}

/// Applies a writer's change to the host's copy. Returns it as everyone should apply it, and as a copy that
/// may hold newer edits of its own (the host's editor) should: merged against what the host held before.
pub fn apply_rebased(script: &mut Script, change: Change) -> Option<(Change, Change)> {
    let block_before = match &change {
        Change::Paragraph { block, .. } => script.blocks.iter().find(|known| known.id == block.id).cloned(),
        _ => None,
    };
    let meta_before = matches!(change, Change::Meta { .. }).then(|| Box::new(meta(script)));
    let applied = apply(script, change)?;
    let local = match applied.clone() {
        Change::Paragraph { block, .. } => Change::Paragraph { block, base: block_before },
        Change::Meta { script, .. } => Change::Meta { script, base: meta_before },
        other => other,
    };
    Some((applied, local))
}

/// A change as the host sends it on: final, with nothing left to merge.
pub fn settled(change: Change) -> Change {
    match change {
        Change::Paragraph { block, .. } => Change::Paragraph { block, base: None },
        Change::Meta { script, .. } => Change::Meta { script, base: None },
        other => other,
    }
}

fn position(script: &Script, id: u32) -> Option<usize> {
    script.blocks.iter().position(|block| block.id == id)
}

/// Applies a change and returns it as everyone else should apply it, or `None` if it no longer applies
/// (for example, an edit to a paragraph someone has since deleted).
pub fn apply(script: &mut Script, change: Change) -> Option<Change> {
    match change {
        Change::Paragraph { mut block, base } => {
            block.normalize();
            let index = position(script, block.id)?;
            let current = &script.blocks[index];
            let base = base.map(|mut base| {
                base.normalize();
                base
            });
            let result = match base {
                Some(base) if base != *current => merge(&base, current, &block),
                _ => block,
            };
            script.blocks[index] = result.clone();
            Some(Change::Paragraph { block: result, base: None })
        }
        Change::Insert { after, blocks } => {
            let blocks: Vec<Block> = blocks
                .into_iter()
                .filter(|block| position(script, block.id).is_none())
                .map(|mut block| {
                    block.normalize();
                    block
                })
                .collect();
            if blocks.is_empty() {
                return None;
            }
            let at = match after {
                None => 0,
                Some(id) => position(script, id).map_or(script.blocks.len(), |index| index + 1),
            };
            let after = at.checked_sub(1).map(|index| script.blocks[index].id);
            script.blocks.splice(at..at, blocks.iter().cloned());
            Some(Change::Insert { after, blocks })
        }
        Change::Remove { ids } => {
            let gone: HashSet<u32> = ids.iter().copied().collect();
            let before = script.blocks.len();
            script.blocks.retain(|block| !gone.contains(&block.id));
            if script.blocks.is_empty() {
                script.blocks.push(Block::new(crate::model::SCENE_HEADING, ""));
                script.ensure_ids();
            }
            (script.blocks.len() != before).then_some(Change::Remove { ids })
        }
        Change::Order { ids } => {
            reorder(script, &ids);
            Some(Change::Order { ids: script.blocks.iter().map(|block| block.id).collect() })
        }
        Change::Meta { script: incoming, base } => {
            let blocks = std::mem::take(&mut script.blocks);
            let result = match base {
                Some(base) => merge_meta(&base, script, &incoming),
                None => *incoming,
            };
            *script = Script { blocks, id_range: script.id_range.clone(), ..result.clone() };
            Some(Change::Meta { script: Box::new(Script { blocks: Vec::new(), ..result }), base: None })
        }
    }
}

/// Puts paragraphs in the order `ids` gives. Paragraphs it doesn't list, added meanwhile by someone
/// else, stay after the paragraph they followed.
fn reorder(script: &mut Script, ids: &[u32]) {
    let listed: HashSet<u32> = ids.iter().copied().collect();
    let old = std::mem::take(&mut script.blocks);
    let mut unlisted = Vec::new();
    let mut by_id = HashMap::new();
    let mut previous = None;
    for block in old {
        let id = block.id;
        if listed.contains(&id) {
            by_id.insert(id, block);
        } else {
            unlisted.push((previous, block));
        }
        previous = Some(id);
    }
    script.blocks = ids.iter().filter_map(|id| by_id.remove(id)).collect();
    for (previous, block) in unlisted {
        let at = previous.and_then(|id| position(script, id)).map_or(0, |index| index + 1);
        script.blocks.insert(at, block);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ACTION, DIALOGUE};

    fn script(texts: &[(u32, &str)]) -> Script {
        Script { blocks: texts.iter().map(|(id, text)| Block { id: *id, ..Block::new(ACTION, text) }).collect(), ..Script::default() }
    }

    fn texts(script: &Script) -> Vec<&str> {
        script.blocks.iter().map(|block| block.text.as_str()).collect()
    }

    /// The host applies a writer's changes and returns what it sends back to everyone.
    fn host_takes(host: &mut Script, changes: Vec<Change>) -> Vec<Change> {
        changes.into_iter().filter_map(|change| apply(host, change)).collect()
    }

    /// A writer applies what the host sent, keeping their own unsent edits.
    fn writer_takes(local: &mut Script, known: &mut Script, changes: &[Change]) {
        for change in changes {
            let for_local = rebase(change.clone(), known);
            apply(known, change.clone());
            apply(local, for_local);
        }
    }

    fn edit(script: &mut Script, id: u32, text: &str) {
        let block = script.blocks.iter_mut().find(|block| block.id == id).unwrap();
        *block = Block { id, ..Block::new(&block.kind.clone(), text) };
    }

    #[test]
    fn edits_in_different_places_of_one_paragraph_are_both_kept() {
        let start = script(&[(1, "The beam sweeps the water.")]);
        let mut host = start.clone();
        let (mut ana, mut ana_known) = (start.clone(), start.clone());
        let (mut ben, mut ben_known) = (start.clone(), start.clone());
        edit(&mut ana, 1, "The slow beam sweeps the water.");
        edit(&mut ben, 1, "The beam sweeps the black water.");
        let from_ana = diff(&ana_known, &ana);
        ana_known = ana.clone();
        let from_ben = diff(&ben_known, &ben);
        ben_known = ben.clone();
        let out_ana = host_takes(&mut host, from_ana);
        let out_ben = host_takes(&mut host, from_ben);
        for (local, known) in [(&mut ana, &mut ana_known), (&mut ben, &mut ben_known)] {
            writer_takes(local, known, &out_ana);
            writer_takes(local, known, &out_ben);
        }
        assert_eq!(texts(&host), vec!["The slow beam sweeps the black water."]);
        assert_eq!(ana, host);
        assert_eq!(ben, host);
    }

    #[test]
    fn an_unsent_edit_survives_a_co_writers_change_arriving() {
        let start = script(&[(1, "One two three.")]);
        let (mut local, mut known) = (start.clone(), start.clone());
        edit(&mut local, 1, "One two three four.");
        let from_host = vec![Change::Paragraph { block: Block { id: 1, ..Block::new(ACTION, "Zero one two three.") }, base: None }];
        writer_takes(&mut local, &mut known, &from_host);
        assert_eq!(texts(&local), vec!["Zero one two three four."]);
        assert_eq!(diff(&known, &local).len(), 1);
    }

    #[test]
    fn paragraphs_added_and_removed_by_two_writers_end_up_the_same_everywhere() {
        let start = script(&[(1, "One."), (2, "Two."), (3, "Three.")]);
        let mut host = start.clone();
        let (mut ana, mut ana_known) = (start.clone(), start.clone());
        let (mut ben, mut ben_known) = (start.clone(), start.clone());
        ana.blocks.insert(1, Block { id: 101, ..Block::new(DIALOGUE, "Ana's line.") });
        ben.blocks.remove(1);
        ben.blocks.push(Block { id: 201, ..Block::new(ACTION, "Ben's ending.") });
        let from_ana = diff(&ana_known, &ana);
        ana_known = ana.clone();
        let from_ben = diff(&ben_known, &ben);
        ben_known = ben.clone();
        let out_ana = host_takes(&mut host, from_ana);
        let out_ben = host_takes(&mut host, from_ben);
        for (local, known) in [(&mut ana, &mut ana_known), (&mut ben, &mut ben_known)] {
            writer_takes(local, known, &out_ana);
            writer_takes(local, known, &out_ben);
        }
        assert_eq!(texts(&host), vec!["One.", "Ana's line.", "Three.", "Ben's ending."]);
        assert_eq!(ana, host);
        assert_eq!(ben, host);
    }

    #[test]
    fn moving_scenes_keeps_paragraphs_others_just_added() {
        let mut host = script(&[(1, "A"), (2, "B"), (3, "C"), (9, "new after B")]);
        host.blocks.swap(2, 3);
        apply(&mut host, Change::Order { ids: vec![3, 1, 2] });
        assert_eq!(texts(&host), vec!["C", "A", "B", "new after B"]);
    }

    #[test]
    fn script_settings_travel_without_the_paragraphs() {
        let start = script(&[(1, "One.")]);
        let mut changed = start.clone();
        changed.title = "Lighthouse".into();
        let changes = diff(&start, &changed);
        assert!(matches!(&changes[..], [Change::Meta { script, .. }] if script.blocks.is_empty() && script.title == "Lighthouse"));
        let mut other = start.clone();
        apply(&mut other, changes[0].clone());
        assert_eq!(other, changed);
    }

    #[test]
    fn two_writers_changes_to_different_settings_are_both_kept() {
        use crate::model::Beat;
        let mut start = script(&[(1, "One.")]);
        start.notes = vec!["Budget".into(), "Cast".into()];
        start.beats = vec![Beat { id: 10, title: "Opening".into(), ..Beat::default() }, Beat { id: 11, title: "Midpoint".into(), ..Beat::default() }];
        let mut host = start.clone();
        let (mut ana, mut ben) = (start.clone(), start.clone());
        ana.title = "Lighthouse".into();
        ana.notes[0] = "Budget: small".into();
        ana.beats[0].title = "Cold open".into();
        ana.beats.push(Beat { id: 1_000_001, title: "Ana's beat".into(), ..Beat::default() });
        ana.character_voices.insert("MARA".into(), "Zira".into());
        ben.options.scene_numbers = true;
        ben.notes[1] = "Cast: two".into();
        ben.beats.remove(1);
        ben.beats.push(Beat { id: 2_000_001, title: "Ben's beat".into(), ..Beat::default() });
        ben.character_colors.insert("MARA".into(), [1, 2, 3]);
        let out_ana = host_takes(&mut host, diff(&start, &ana));
        let out_ben = host_takes(&mut host, diff(&start, &ben));
        assert_eq!(host.title, "Lighthouse");
        assert!(host.options.scene_numbers);
        assert_eq!(host.notes, vec!["Budget: small", "Cast: two"]);
        assert_eq!(host.beats.iter().map(|beat| beat.title.as_str()).collect::<Vec<_>>(), vec!["Cold open", "Ana's beat", "Ben's beat"]);
        assert_eq!((host.character_voices.len(), host.character_colors.len()), (1, 1));
        let (mut ana_known, mut ben_known) = (ana.clone(), ben.clone());
        for (local, known) in [(&mut ana, &mut ana_known), (&mut ben, &mut ben_known)] {
            writer_takes(local, known, &out_ana);
            writer_takes(local, known, &out_ben);
        }
        assert_eq!(ana, host);
        assert_eq!(ben, host);
    }

    #[test]
    fn changes_survive_being_sent_as_json() {
        let start = script(&[(1, "One.")]);
        let mut changed = start.clone();
        changed.blocks[0].styles[0].bold = true;
        changed.blocks.push(Block { id: 2, ..Block::new(ACTION, "Two.") });
        for change in diff(&start, &changed) {
            let sent: Change = serde_json::from_str(&serde_json::to_string(&change).unwrap()).unwrap();
            let mut copy = start.clone();
            let mut expected = start.clone();
            apply(&mut copy, sent);
            apply(&mut expected, change);
            assert_eq!(copy, expected);
        }
    }
}
