use slate_core::layout::{auto_contd, Align};
use slate_core::model::*;
use slate_core::paginate::{paginate, plain_text, Dual, Page};
use slate_core::{fountain, pdf, Script};
use std::fs;

fn fixture(name: &str) -> String {
    fs::read_to_string(format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn long() -> Script {
    fountain::parse(&fixture("long.fountain"), "Imported")
}

fn script(blocks: &[(&str, &str)]) -> Script {
    Script { title: "Test".into(), blocks: blocks.iter().map(|(kind, text)| Block::new(kind, text)).collect(), ..Script::default() }
}

fn render(script: &Script) -> String {
    paginate(script, false).pages.iter().map(|page| {
        let mut lines: Vec<String> = Vec::new();
        for entry in &page.entries {
            while lines.len() < entry.line - 1 {
                lines.push(String::new());
            }
            for line in &entry.lines {
                let extra = entry.settings.width.saturating_sub(line.chars().count());
                let pad = if entry.settings.align == Align::Right { extra } else { 0 };
                lines.push(" ".repeat(entry.settings.indent + pad) + line);
            }
        }
        format!("=== PAGE {} ({} lines) ===\n{}\n", page.number, lines.len(), lines.join("\n"))
    }).collect::<Vec<_>>().join("\n")
}

#[test]
fn pagination_matches_the_golden_file() {
    assert_eq!(render(&long()), fixture("long.golden.txt"));
}

#[test]
fn page_breaks_report_where_a_split_speech_continues() {
    let script = long();
    let result = paginate(&script, false);
    assert_eq!(result.breaks.len(), result.pages.len() - 1);
    let split = result.breaks.iter().find(|item| item.more).unwrap();
    assert_eq!(split.contd, "TOM (CONT'D)");
    let page = result.pages.iter().find(|page| page.number == split.number).unwrap();
    let continued = page.entries.iter().find(|entry| entry.index == Some(split.index)).unwrap();
    let rest: String = script.blocks[split.index].text.chars().skip(split.offset).collect();
    assert!(rest.starts_with(&continued.lines[0]));
    for item in &result.breaks {
        let position = result.pages.iter().position(|page| page.number == item.number).unwrap();
        assert_eq!(item.fill, result.lines as isize - result.pages[position - 1].used as isize);
    }
}

#[test]
fn a_character_who_speaks_again_in_the_same_scene_is_marked_continued() {
    let script = script(&[
        (SCENE_HEADING, "INT. ROOM - DAY"), (CHARACTER, "TOM"), (DIALOGUE, "One."), (ACTION, "He waits."),
        (CHARACTER, "TOM"), (DIALOGUE, "Two."), (CHARACTER, "ELLIS"), (DIALOGUE, "Three."),
        (SCENE_HEADING, "INT. HALL - DAY"), (CHARACTER, "ELLIS"), (DIALOGUE, "Four."),
    ]);
    assert_eq!([1, 4, 6, 9].map(|index| auto_contd(&script, index)), [false, true, false, false]);
    assert!(plain_text(&script).contains("TOM (CONT'D)\n          Two."));
    let mut off = script.clone();
    off.options.auto_contd = false;
    assert!(!auto_contd(&off, 4));
}

#[test]
fn dual_dialogue_prints_side_by_side() {
    let mut script = script(&[(CHARACTER, "TOM"), (DIALOGUE, "Left line."), (CHARACTER, "ELLIS"), (PARENTHETICAL, "(low)"), (DIALOGUE, "Right line."), (ACTION, "They stop.")]);
    script.blocks[2].dual = true;
    assert_eq!(plain_text(&script).split('\n').collect::<Vec<_>>(), vec![
        "        TOM                             ELLIS",
        "Left line.                          (low)",
        "                                Right line.",
        "",
        "They stop.",
    ]);
    assert_eq!(paginate(&script, false).duals, vec![Dual { start: 2, end: 4, left_lines: 3, right_lines: 4 }]);
}

#[test]
fn a_parenthetical_inside_a_speech_follows_the_dialogue_without_a_blank_line() {
    let script = script(&[(CHARACTER, "TOM"), (DIALOGUE, "One."), (PARENTHETICAL, "(beat)"), (DIALOGUE, "Two.")]);
    assert_eq!(plain_text(&script).split('\n').map(str::trim).collect::<Vec<_>>(), vec!["TOM", "One.", "(beat)", "Two."]);
}

#[test]
fn custom_elements_use_their_own_margins_and_capitals() {
    let mut script = script(&[("Lyric", "la la la")]);
    script.custom_elements.push(CustomElement { name: "Lyric".into(), indent: 10, width: 30, align: Placement::Left, uppercase: true });
    assert_eq!(plain_text(&script), "          LA LA LA");
}

#[test]
fn pdf_export_has_one_page_object_per_page() {
    let script = long();
    let bytes = pdf::export(&script);
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.starts_with("%PDF-1.4"));
    assert_eq!(text.matches("/Type /Page ").count(), paginate(&script, false).pages.len());
    assert!(text.contains("(TOM \\(CONT'D\\)) Tj"));
}

#[test]
fn an_omitted_scene_prints_only_its_number_and_omitted() {
    let mut script = script(&[(SCENE_HEADING, "INT. ONE - DAY"), (ACTION, "First."), (SCENE_HEADING, "INT. TWO - DAY"), (ACTION, "Gone."), (SCENE_HEADING, "INT. THREE - DAY")]);
    script.options.scene_numbers = true;
    script.blocks[2].omitted = true;
    assert_eq!(plain_text(&script), "INT. ONE - DAY\n\nFirst.\n\nOMITTED\n\nINT. THREE - DAY");
    let numbers: Vec<Option<String>> = paginate(&script, false).pages[0].entries.iter().map(|entry| entry.number.clone()).collect();
    assert_eq!(numbers, vec![Some("1".into()), None, Some("2".into()), Some("3".into())]);
}

#[test]
fn locked_pages_keep_their_numbers_and_new_material_gets_a_pages() {
    let mut script = long();
    slate_core::production::lock_pages(&mut script);
    let before: Vec<String> = paginate(&script, false).pages.iter().map(|page| page.number.clone()).collect();
    assert_eq!(before, vec!["1", "2", "3", "4", "5"]);
    let extra: Vec<Block> = (0..40).map(|line| Block::new(ACTION, &format!("New line {line}."))).collect();
    script.blocks.splice(2..2, extra);
    let after: Vec<String> = paginate(&script, false).pages.iter().map(|page| page.number.clone()).collect();
    assert_eq!(&after[..3], ["1", "1A", "1B"]);
    assert_eq!(&after[after.len() - 4..], ["2", "3", "4", "5"]);
}

#[test]
fn only_lines_with_revised_words_carry_a_mark() {
    let mut script = script(&[(ACTION, &"The beam sweeps the water while the gulls scatter from the iron rail. ".repeat(3))]);
    script.revisions.push(RevisionSet { name: "Blue".into(), color: 1, date: String::new() });
    script.blocks[0].mark_revised(75, 80, 0);
    let pagination = paginate(&script, false);
    let entry = &pagination.pages[0].entries[0];
    let marks: Vec<Option<usize>> = (0..entry.lines.len()).map(|line| entry.revision(line)).collect();
    assert_eq!(marks.iter().filter(|mark| mark.is_some()).count(), 1);
    assert_eq!(marks[1], Some(0));
}

#[test]
fn scene_cards_print_three_to_a_page() {
    let script = long();
    let bytes = pdf::cards(&script);
    let text = String::from_utf8_lossy(&bytes);
    assert_eq!(text.matches("/Type /Page ").count(), script.scenes().len().div_ceil(3));
    assert!(text.contains("(1. INT. LIGHTHOUSE GALLERY - NIGHT) Tj"));
}

#[test]
fn lines_that_lost_words_keep_their_revision_mark() {
    let mut block = Block::new(ACTION, "The beam sweeps the water.");
    block.deleted.push(Deletion { at: 9, text: "slowly ".into(), set: 1 });
    let next = Block { removed: vec![Block { revision: Some(2), ..Block::new(ACTION, "A gull cries.") }], ..Block::new(ACTION, "Waves.") };
    let script = Script { blocks: vec![block, next, Block::new(ACTION, "Rain.")], ..Script::default() };
    let pagination = paginate(&script, false);
    let marks: Vec<Option<usize>> = pagination.pages[0].entries.iter().map(|entry| entry.revision(0)).collect();
    assert_eq!(marks, vec![Some(1), Some(2), None]);
}

fn marked_paragraph() -> Block {
    let mut block = Block::new(ACTION, "The slow beam sweeps.");
    block.mark_revised(4, 9, 0);
    block.deleted.push(Deletion { at: 4, text: "quiet ".into(), set: 0 });
    block.deleted.push(Deletion { at: 21, text: " Rain.".into(), set: 0 });
    block
}

#[test]
fn changes_are_accepted_or_rejected_one_at_a_time() {
    let mut block = marked_paragraph();
    assert!(block.change_at(4) && block.change_at(6) && block.change_at(21) && !block.change_at(12));
    assert!(!block.resolve_change(12, true));
    assert!(block.resolve_change(4, false));
    assert_eq!((block.text.as_str(), block.deleted.len(), block.deleted[0].at), ("The quiet slow beam sweeps.", 1, 27));
    assert!(block.styles[4..10].iter().all(|style| style.revision.is_none()));
    assert!(block.resolve_change(12, false));
    assert_eq!((block.text.as_str(), block.deleted[0].at, block.revision), ("The quiet beam sweeps.", 22, Some(0)));
    assert!(block.resolve_change(22, true));
    assert_eq!((block.text.as_str(), block.deleted.len(), block.revision), ("The quiet beam sweeps.", 0, None));
    let mut block = marked_paragraph();
    assert!(block.resolve_change(7, true));
    assert_eq!(block.text, "The slow beam sweeps.");
    assert!(block.styles.iter().all(|style| style.revision.is_none()) && block.deleted.len() == 2);
}

#[test]
fn rejecting_all_changes_brings_back_the_script_as_it_was() {
    let mut added = Block::new(ACTION, "A new line.");
    added.mark_revised(0, 11, 0);
    let after = Block { removed: vec![Block { revision: Some(0), ..Block::new(ACTION, "A gull cries.") }], ..Block::new(ACTION, "Waves.") };
    let mut script = Script { blocks: vec![marked_paragraph(), added, after], revisions: vec![RevisionSet::default()], ..Script::default() };
    script.removed_end.push(Block::new(ACTION, "The end."));
    slate_core::production::reject_changes(&mut script);
    assert_eq!(script.blocks.iter().map(|block| block.text.as_str()).collect::<Vec<_>>(), vec!["The quiet beam sweeps. Rain.", "A gull cries.", "Waves.", "The end."]);
    assert!(script.removed_end.is_empty() && script.blocks.iter().all(|block| block.revision.is_none() && block.deleted.is_empty() && block.removed.is_empty() && block.styles.len() == block.text.chars().count() && block.styles.iter().all(|style| style.revision.is_none())));
}

#[test]
fn a_review_pdf_can_include_deleted_text_and_locked_pages_follow_it() {
    let mut block = Block { id: 5, ..Block::new(ACTION, "The beam sweeps.") };
    block.deleted.push(Deletion { at: 4, text: "quiet ".into(), set: 0 });
    let mut script = Script { blocks: vec![block], revisions: vec![RevisionSet::default()], ..Script::default() };
    script.removed_end.push(Block::new(SCENE_HEADING, "INT. GONE - DAY"));
    script.locked_pages.push(("1A".into(), 5, 9));
    let (shown, sources) = slate_core::production::with_deletions(&script, true);
    assert_eq!(shown.blocks.iter().map(|block| block.text.as_str()).collect::<Vec<_>>(), vec!["The quiet beam sweeps.", "INT. GONE - DAY"]);
    assert!(shown.blocks[0].styles[4..10].iter().all(|style| style.strike) && !shown.blocks[0].styles[10].strike);
    assert_eq!(shown.scenes().len(), 0);
    assert_eq!(shown.locked_pages[0].2, 15);
    assert_eq!((sources[0].block, sources[1].block), (Some(0), None));
    let plain = pdf::export_with(&script, &pdf::Options::default());
    let marked = pdf::export_with(&script, &pdf::Options { deleted_text: true, ..pdf::Options::default() });
    assert!(marked.len() > plain.len());
    let rules = |options: &pdf::Options| pdf::sheets(&script, options).pages.iter().flatten().filter(|draw| matches!(draw, pdf::Draw::Rule { .. })).count();
    assert_eq!((rules(&pdf::Options::default()), rules(&pdf::Options { deleted_text: true, ..pdf::Options::default() })), (0, 2));
}

#[test]
fn printed_sheets_carry_the_title_page_watermark_and_page_range() {
    let blocks: Vec<Block> = (0..120).map(|index| Block::new(ACTION, &format!("Line {index} of the long walk."))).collect();
    let script = Script { title: "Long Walk".into(), blocks, title_page: Some(TitlePage { author: "Ann Lee".into(), ..TitlePage::default() }), ..Script::default() };
    let all = pdf::sheets(&script, &pdf::Options { title_page: true, watermark: "DRAFT".into(), ..pdf::Options::default() });
    let text = |page: &[pdf::Draw]| page.iter().filter_map(|draw| if let pdf::Draw::Text { text, .. } = draw { Some(text.clone()) } else { None }).collect::<Vec<_>>();
    assert!(text(&all.pages[0]).contains(&"LONG WALK".to_string()));
    assert!(all.pages.len() > 3 && all.pages[1..].iter().all(|page| page.iter().any(|draw| matches!(draw, pdf::Draw::Watermark { text, .. } if text == "DRAFT"))));
    // The middle of the watermark's baseline, raised by half a capital, lands on the middle of the page.
    for word in ["DRAFT", "CONFIDENTIAL - DO NOT COPY"] {
        let sheets = pdf::sheets(&script, &pdf::Options { watermark: word.into(), ..pdf::Options::default() });
        let Some(pdf::Draw::Watermark { x, y, size, .. }) = sheets.pages[0].iter().find(|draw| matches!(draw, pdf::Draw::Watermark { .. })).cloned() else { panic!("no watermark") };
        let (along, step) = (word.chars().count() as f32 * 0.6 * size / 2.0, std::f32::consts::FRAC_1_SQRT_2);
        let (middle_x, middle_y) = (x + along * step - 0.3 * size * step, y + along * step + 0.3 * size * step);
        assert!((middle_x - 306.0).abs() < 0.5 && (middle_y - 396.0).abs() < 0.5, "{word} centers at {middle_x}, {middle_y}");
        assert!(size <= 144.0 && word.chars().count() as f32 * 0.6 * size <= 0.67 * 612f32.hypot(792.0));
    }
    let some = pdf::sheets(&script, &pdf::Options { first_page: 2, last_page: 3, ..pdf::Options::default() });
    assert_eq!(some.pages.len(), 2);
    assert!(text(&some.pages[0]).contains(&"2.".to_string()));
    assert_eq!((some.width, some.height), (612.0, 792.0));
}

#[test]
fn laying_out_only_what_changed_gives_the_same_pages_as_starting_over() {
    use slate_core::paginate::Paginator;
    let kinds = [SCENE_HEADING, ACTION, CHARACTER, DIALOGUE, PARENTHETICAL, TRANSITION];
    let texts = ["INT. HOUSE - DAY", "MARA", "BEN", "(quietly)", "She runs.", "A long line of dialogue that goes on and on until it has to wrap across several lines of the page, and then keeps going.", "", "CUT TO:", "x"];
    let rounds: u64 = std::env::var("SLATE_FUZZ_ROUNDS").ok().and_then(|rounds| rounds.parse().ok()).unwrap_or(30);
    for round in 0..rounds {
        let mut seed = 77 + round;
        let mut roll = |limit: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((seed >> 33) as usize) % limit.max(1)
        };
        let mut script = long();
        script.options.scene_numbers = round % 3 == 0;
        if round % 4 == 1 {
            slate_core::production::lock_scenes(&mut script);
        }
        if round % 5 == 2 {
            slate_core::production::lock_pages(&mut script);
        }
        let mut paginator = Paginator::default();
        paginator.update(&script, false);
        for step in 0..120 {
            let index = roll(script.blocks.len());
            match roll(10) {
                0..=2 => {
                    let block = &mut script.blocks[index];
                    let at = roll(block.len() + 1);
                    block.insert(at, texts[roll(texts.len())], Style::default());
                }
                3 => {
                    let block = &mut script.blocks[index];
                    let from = roll(block.len() + 1);
                    block.remove(from, from + roll(40));
                }
                4 => script.blocks.insert(index, Block::new(kinds[roll(kinds.len())], texts[roll(texts.len())])),
                5 if script.blocks.len() > 2 => {
                    script.blocks.remove(index);
                }
                6 => script.blocks[index].kind = kinds[roll(kinds.len())].to_string(),
                7 => script.blocks[index].dual = !script.blocks[index].dual,
                8 => script.blocks[index].omitted = !script.blocks[index].omitted,
                _ => script.blocks[index].page_break = roll(6) == 0,
            }
            script.ensure_ids();
            if roll(25) == 0 {
                script.options.format = if script.options.format == Format::Screenplay { Format::Multicam } else { Format::Screenplay };
            }
            let before = paginator.pagination().clone();
            let quick = paginator.update(&script, false).clone();
            // Pages outside the ones reported as redone are the old pages, moved along.
            if let slate_core::paginate::Redone::Pages { first, old_end, new_end, shift } = paginator.redone() {
                assert_eq!(quick.pages[..first], before.pages[..first], "round {round} step {step}");
                let moved: Vec<Page> = before.pages[old_end..].iter().cloned().map(|mut page| {
                    page.entries.iter_mut().for_each(|entry| entry.index = entry.index.map(|index| index.checked_add_signed(shift).unwrap()));
                    page
                }).collect();
                assert_eq!(quick.pages[new_end..], moved[..], "round {round} step {step}");
            }
            let full = paginate(&script, false);
            if quick != full {
                let page = (0..quick.pages.len().min(full.pages.len())).find(|page| quick.pages[*page] != full.pages[*page]);
                panic!("round {round} step {step}: after an edit at paragraph {index}, the pages differ from a full layout, first at page {page:?}");
            }
        }
    }
}
