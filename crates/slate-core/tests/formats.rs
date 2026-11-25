use slate_core::model::*;
use slate_core::{fdx, fountain, Script, Style, TitlePage};
use std::fs;

fn fixture(name: &str) -> String {
    fs::read_to_string(format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn shape(script: &Script) -> Vec<(String, String, Style, bool, bool, bool, Option<String>)> {
    script.blocks.iter().map(|block| (block.kind.clone(), block.text.clone(), block.style_at(0), block.dual, block.centered, block.page_break, block.scene_number.clone())).collect()
}

fn row(kind: &str, text: &str) -> (String, String, Style, bool, bool, bool, Option<String>) {
    (kind.to_string(), text.to_string(), Style::default(), false, false, false, None)
}

#[test]
fn fountain_import_reads_the_title_page_and_every_element() {
    let script = fountain::parse(&fixture("sample.fountain"), "Imported");
    assert_eq!(script.title, "Night Ferry");
    assert_eq!(script.title_page, Some(TitlePage { credit: "Written by".into(), author: "Ada Reyes".into(), draft_date: "3 March 2026".into(), ..TitlePage::default() }));
    let mut heading = row(SCENE_HEADING, "EXT. HARBOR - NIGHT");
    heading.6 = Some("1".into());
    let mut dual = row(CHARACTER, "MARA");
    dual.3 = true;
    let mut end = row(ACTION, "THE END");
    end.4 = true;
    let mut page_break = row(ACTION, "");
    page_break.5 = true;
    let mut bold = row(ACTION, "The radio hisses.");
    bold.2.bold = true;
    assert_eq!(shape(&script), vec![
        heading,
        row(ACTION, "Rain needles the black water. A ferry horn sounds somewhere in the fog."),
        row(CHARACTER, "MARA"),
        row(PARENTHETICAL, "(under her breath)"),
        row(DIALOGUE, "Last boat."),
        row(ACTION, "She runs."),
        row(CHARACTER, "JONAH"),
        row(DIALOGUE, "You're late."),
        dual,
        row(DIALOGUE, "You're early."),
        row(TRANSITION, "CUT TO:"),
        row(SCENE_HEADING, "BELOW DECK"),
        row(ACTION, "A single bulb swings."),
        end,
        page_break,
        row(SCENE_HEADING, "INT. WHEELHOUSE - LATER"),
        bold,
    ]);
}

#[test]
fn fountain_export_reads_back_unchanged() {
    let script = fountain::parse(&fixture("sample.fountain"), "Imported");
    let again = fountain::parse(&fountain::format(&script), "Imported");
    assert_eq!(again, script);
}

#[test]
fn final_draft_import_reads_the_title_page_and_every_element() {
    let script = fdx::parse(&fixture("sample.fdx"), "Imported").unwrap();
    assert_eq!(script.title, "Night Ferry");
    assert_eq!(script.title_page, Some(TitlePage { credit: "Written by".into(), author: "Ada Reyes".into(), draft_date: "3 March 2026".into(), ..TitlePage::default() }));
    let mut heading = row(SCENE_HEADING, "EXT. HARBOR - NIGHT");
    heading.6 = Some("1".into());
    let mut styled = row(DIALOGUE, "Last boat.");
    styled.2 = Style { bold: true, underline: true, ..Style::default() };
    let mut dual = row(CHARACTER, "MARA");
    dual.3 = true;
    let mut end = row(ACTION, "THE END");
    end.4 = true;
    assert_eq!(shape(&script), vec![
        heading,
        row(ACTION, "Rain needles the black water & the pier. A horn sounds."),
        row(CHARACTER, "MARA"),
        row(PARENTHETICAL, "(under her breath)"),
        styled,
        row(CHARACTER, "JONAH"),
        row(DIALOGUE, "You're late."),
        dual,
        row(DIALOGUE, "You're early."),
        row(TRANSITION, "CUT TO:"),
        end,
    ]);
}

#[test]
fn final_draft_keeps_styling_inside_a_paragraph() {
    let script = fdx::parse(&fixture("sample.fdx"), "Imported").unwrap();
    let action = &script.blocks[1];
    let italic_from = action.text.chars().position(|character| character == 'A').unwrap();
    assert!(!action.style_at(italic_from - 1).italic && action.style_at(italic_from).italic && action.style_at(action.len() - 1).italic);
}

fn mixed() -> Script {
    let mut block = Block::new(ACTION, "");
    let italic = Style { italic: true, ..Style::default() };
    let bold = Style { bold: true, ..Style::default() };
    let underline = Style { underline: true, ..Style::default() };
    for (text, style) in [("Plain ", Style::default()), ("leaning", italic), (" then ", Style::default()), ("heavy", bold), (" and ", Style::default()), ("lined", underline), (" *star*.", Style::default())] {
        block.insert(block.len(), text, style);
    }
    let mut script = Script::new("Mixed");
    script.blocks = vec![block];
    script.normalize();
    script
}

#[test]
fn styling_inside_a_paragraph_survives_fountain() {
    let script = mixed();
    let text = fountain::format(&script);
    assert!(text.contains("!Plain *leaning* then **heavy** and _lined_ \\*star\\*."), "{text}");
    assert_eq!(fountain::parse(&text, "Mixed").blocks, script.blocks);
}

#[test]
fn styling_inside_a_paragraph_survives_final_draft() {
    let mut script = mixed();
    script.blocks[0].set_style(0, 5, |style| {
        style.strike = true;
        style.highlight = true;
    });
    assert_eq!(fdx::parse(&fdx::format(&script), "Mixed").unwrap().blocks, script.blocks);
}

#[test]
fn final_draft_export_reads_back_unchanged() {
    let script = fdx::parse(&fixture("sample.fdx"), "Imported").unwrap();
    let again = fdx::parse(&fdx::format(&script), "Imported").unwrap();
    assert_eq!(again, script);
}

#[test]
fn final_draft_import_rejects_malformed_xml() {
    assert_eq!(fdx::parse("<FinalDraft><Content>", "Imported"), Err("Invalid Final Draft XML".to_string()));
    assert_eq!(fdx::parse("<Other/>", "Imported"), Err("Invalid Final Draft XML".to_string()));
}

#[test]
fn headings_and_cues_export_in_capitals() {
    let mut script = Script::new("Test");
    script.blocks = vec![Block::new(SCENE_HEADING, "int. room - day"), Block::new(CHARACTER, "tom"), Block::new(DIALOGUE, "Quiet line.")];
    assert!(fountain::format(&script).contains(".INT. ROOM - DAY\n\n@TOM\nQuiet line."));
    let xml = fdx::format(&script);
    assert!(xml.contains("<Text>INT. ROOM - DAY</Text>") && xml.contains("<Text>TOM</Text>") && xml.contains("<Text>Quiet line.</Text>"));
}

#[test]
fn native_files_read_back_unchanged() {
    let script = fountain::parse(&fixture("sample.fountain"), "Imported");
    assert_eq!(Script::from_json(&script.to_json()).unwrap(), script);
}

#[test]
fn older_native_files_with_one_style_per_paragraph_still_open() {
    let source = r#"{"title":"Old","blocks":[{"kind":"Action","text":"Loud\tline","style":{"bold":true}}]}"#;
    let block = &Script::from_json(source).unwrap().blocks[0];
    assert_eq!(block.text, "Loud    line");
    assert!(block.styles.iter().all(|style| style.bold) && block.len() == 12);
}

#[test]
fn a_slate_pdf_reads_back_as_the_same_screenplay() {
    let script = fountain::parse(&fixture("long.fountain"), "Long Watch");
    let read = slate_core::pdf_import::parse(&slate_core::pdf::export(&script), "Long Watch").unwrap();
    let pairs = |script: &Script| script.blocks.iter().filter(|block| !block.page_break).map(|block| (block.kind.clone(), block.text.to_uppercase())).collect::<Vec<_>>();
    assert_eq!(pairs(&read), pairs(&script));
}

#[test]
fn rtf_export_has_one_page_break_between_pages() {
    let script = fountain::parse(&fixture("long.fountain"), "Long Watch");
    let rtf = slate_core::rtf::export(&script);
    assert!(rtf.starts_with("{\\rtf1") && rtf.ends_with('}'));
    assert_eq!(rtf.matches("\\page\n").count() + 1, slate_core::paginate::paginate(&script, false).pages.len());
    assert!(rtf.contains("TOM (CONT'D)"));
}

#[test]
fn templates_start_with_their_own_structure() {
    let hour = slate_core::templates::create("TV one-hour");
    assert_eq!(hour.blocks.iter().filter(|block| block.kind == "Act Break").count(), 12);
    let play = slate_core::templates::create("Stage play");
    assert_eq!(play.options.format, slate_core::model::Format::StagePlay);
    let mut letter = slate_core::templates::create("Screenplay");
    letter.options.page = slate_core::model::PageSize::A4;
    assert!(String::from_utf8_lossy(&slate_core::pdf::export(&letter)).contains("/MediaBox [0 0 595 842]"));
}

#[test]
fn scenes_move_with_everything_under_their_heading() {
    let mut script = Script::new("Order");
    script.blocks = ["ONE", "TWO", "THREE"].iter().flat_map(|name| [Block::new(SCENE_HEADING, &format!("INT. {name} - DAY")), Block::new(ACTION, name)]).collect();
    script.blocks.insert(0, Block::new(TRANSITION, "FADE IN:"));
    let order = |script: &Script| script.blocks.iter().map(|block| block.text.clone()).collect::<Vec<_>>().join(",");
    assert_eq!(script.move_scene(0, 3), 2);
    assert_eq!(order(&script), "FADE IN:,INT. TWO - DAY,TWO,INT. THREE - DAY,THREE,INT. ONE - DAY,ONE");
    assert_eq!(script.move_scene(2, 0), 0);
    assert_eq!(order(&script), "FADE IN:,INT. ONE - DAY,ONE,INT. TWO - DAY,TWO,INT. THREE - DAY,THREE");
    assert_eq!(script.move_scene(1, 2), 1);
}

#[test]
fn every_paragraph_and_beat_gets_its_own_id() {
    let mut script = Script::new("Ids");
    script.blocks = vec![Block::new(SCENE_HEADING, "A"), Block::new(SCENE_HEADING, "B")];
    script.blocks[1].id = 5;
    script.beats.push(slate_core::Beat { id: 5, ..Default::default() });
    script.ensure_ids();
    let mut ids: Vec<u32> = script.blocks.iter().map(|block| block.id).chain(script.beats.iter().map(|beat| beat.id)).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 3);
    assert!(!ids.contains(&0));
}

#[test]
fn revisions_survive_final_draft() {
    let mut script = fountain::parse(&fixture("sample.fountain"), "Imported");
    script.revisions.push(slate_core::model::RevisionSet { name: "Blue Revision".into(), color: 1, date: String::new() });
    script.blocks[1].mark_revised(6, 13, 0);
    let again = fdx::parse(&fdx::format(&script), "Imported").unwrap();
    assert_eq!(again.revisions, script.revisions);
    assert_eq!(again.blocks.iter().map(|block| block.revision).collect::<Vec<_>>(), script.blocks.iter().filter(|block| !block.page_break).map(|block| block.revision).collect::<Vec<_>>());
    let marked: Vec<bool> = again.blocks[1].styles.iter().map(|style| style.revision.is_some()).collect();
    assert_eq!(marked.iter().position(|on| *on), Some(6));
    assert_eq!(marked.iter().filter(|on| **on).count(), 7);
}

#[test]
fn final_draft_revision_colors_come_from_the_file() {
    let source = r##"<?xml version="1.0"?><FinalDraft DocumentType="Script" Version="4"><Content><Paragraph Type="Action"><Text RevisionID="2">Changed.</Text></Paragraph></Content>
    <Revisions ActiveSet="2"><Revision Color="#FFFF00000000" ID="1" Name="First Revision" PageColor="#FFFFFFFFFFFF"/><Revision Color="#000000000000" ID="2" Name="Second Revision" PageColor="#FAFADCDCEAEA"/></Revisions></FinalDraft>"##;
    let script = fdx::parse(source, "Colors").unwrap();
    assert_eq!(script.revisions.iter().map(|set| set.color).collect::<Vec<_>>(), vec![8, 2]);
    assert_eq!(script.blocks[0].revision, Some(1));
    assert!(fdx::format(&script).contains("PageColor=\"#FAFADCDCEAEA\""));
}

#[test]
fn renumbering_ids_keeps_links_tags_and_locked_pages_attached() {
    let mut script = Script { blocks: vec![Block { id: 4_000_000_000, ..Block::new(SCENE_HEADING, "INT. A") }, Block { id: 7, ..Block::new(ACTION, "One.") }], ..Script::default() };
    script.beats = vec![Beat { id: 3_000_000_000, scene: Some(4_000_000_000), links: vec![9], ..Beat::default() }, Beat { id: 9, ..Beat::default() }];
    script.tags.push(Tag { category: "Props".into(), name: "LAMP".into(), block: 7 });
    script.locked_pages.push(("2".into(), 7, 0));
    script.renumber_ids();
    assert_eq!(script.blocks.iter().map(|block| block.id).collect::<Vec<_>>(), vec![1, 2]);
    assert_eq!((script.beats[0].id, script.beats[0].scene, script.beats[0].links.clone(), script.beats[1].id), (3, Some(1), vec![4], 4));
    assert_eq!((script.tags[0].block, script.locked_pages[0].1), (2, 2));
}

#[test]
fn awkward_text_survives_every_format() {
    let pieces = ["", " ", "A", "<b>&amp;\"quotes\"</b>", "naïve café — “smart” …", "日本語のセリフ", "  leading and trailing  ", "*stars* _under_ **bold**", "INT. HOUSE - DAY", "(beat)", "CUT TO:", ">centered<", "====", "@NAME", "!forced", "~lyric", "[[note]]", "/* boneyard */", "a\tb", "x".repeat(400).as_str()].map(String::from);
    let mut seed = 99u64;
    let mut roll = |limit: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) as usize) % limit
    };
    for _ in 0..200 {
        let blocks: Vec<Block> = (0..1 + roll(40))
            .map(|_| {
                let mut block = Block::new(KINDS[roll(KINDS.len())], &pieces[roll(pieces.len())]);
                let length = block.len();
                if length > 0 {
                    let (from, bold) = (roll(length), roll(2) == 0);
                    for style in &mut block.styles[from..] {
                        style.bold = bold;
                        style.italic = !bold;
                        style.revision = Some(1);
                    }
                }
                block.dual = roll(9) == 0;
                block.omitted = roll(11) == 0;
                block
            })
            .collect();
        let mut script = Script { blocks, title: pieces[roll(pieces.len())].clone(), revisions: vec![RevisionSet::default(), RevisionSet::default()], ..Script::default() };
        script.options.scene_numbers = roll(2) == 0;
        script.normalize();
        let final_draft = fdx::parse(&fdx::format(&script), "Fuzz").expect("Slate reads the Final Draft files it writes");
        // Cues, headings and transitions are written in capitals, as Final Draft keeps them.
        let texts = |script: &Script| script.blocks.iter().filter(|block| !block.text.trim().is_empty()).map(|block| block.text.trim().to_uppercase()).collect::<Vec<_>>();
        assert_eq!(texts(&final_draft), texts(&script));
        fountain::parse(&fountain::format(&script), "Fuzz");
        assert!(slate_core::pdf::export(&script).starts_with(b"%PDF"));
        assert!(slate_core::pdf::cards(&script).starts_with(b"%PDF"));
        assert!(slate_core::rtf::export(&script).starts_with("{\\rtf"));
        let json = Script::from_json(&script.to_json()).expect("Slate reads the scripts it saves");
        assert_eq!(json, script);
        slate_core::stats::compute(&script);
    }
}
