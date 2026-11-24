use slate_core::model::*;
use slate_core::{fdx, fountain, Script, Style, TitlePage};
use std::fs;

fn fixture(name: &str) -> String {
    fs::read_to_string(format!("{}/../../tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn shape(script: &Script) -> Vec<(String, String, Style, bool, bool, bool, Option<String>)> {
    script.blocks.iter().map(|block| (block.kind.clone(), block.text.clone(), block.style, block.dual, block.centered, block.page_break, block.scene_number.clone())).collect()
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
    styled.2 = Style { bold: true, italic: false, underline: true };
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
