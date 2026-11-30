//! Tests that drive the real window: the same panels, ribbon and windows the app shows, with clicks and keys.

use super::*;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

fn slate() -> Harness<'static, App> {
    let mut harness = Harness::builder().with_size(Vec2::new(1400.0, 900.0)).build_eframe(|context| {
        let mut app = App::new(context, None);
        app.splash = None;
        app.modal = Modal::None;
        app.settings.update_auto = false;
        app.settings.appearance = Appearance::Light;
        app
    });
    harness.run_steps(3);
    harness
}

fn tab(harness: &mut Harness<'static, App>, name: &str) {
    let index = TABS.iter().position(|tab| *tab == name).expect("a ribbon tab");
    harness.state_mut().tab = index;
    harness.run_steps(3);
}

fn press(harness: &mut Harness<'static, App>, role: Role, label: &str) {
    harness.get_by_role_and_label(role, label).click();
    harness.run_steps(3);
}

#[test]
fn typing_on_the_page_reaches_the_script() {
    let mut harness = slate();
    harness.get_by_label("Screenplay pages").type_text("int. kitchen - night");
    harness.run_steps(3);
    harness.key_press(Key::Enter);
    harness.run_steps(3);
    harness.get_by_label("Screenplay pages").type_text("Rain.");
    harness.run_steps(3);
    let script = &harness.state().editor.script;
    assert_eq!(script.blocks.iter().map(|block| (block.kind.as_str(), block.text.as_str())).collect::<Vec<_>>(), vec![(SCENE_HEADING, "INT. KITCHEN - NIGHT"), (ACTION, "Rain.")]);
    assert!(harness.state().dirty());
}

#[test]
fn the_help_tab_opens_about_and_its_notices() {
    let mut harness = slate();
    tab(&mut harness, "Help");
    press(&mut harness, Role::Button, "About Slate");
    assert!(harness.state().modal == Modal::About);
    harness.get_by_label(&format!("Slate {}", env!("CARGO_PKG_VERSION")));
    press(&mut harness, Role::Button, "Third-Party Notices");
    assert!(harness.state().modal == Modal::Notices);
    harness.run_steps(8);
    let close = harness.get_by_role_and_label(Role::Button, "Close");
    assert!(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1400.0, 900.0)).contains_rect(close.rect()) && close.rect().center().x > 700.0, "the close button is at {:?}", close.rect());
    close.click();
    harness.run_steps(3);
    assert!(harness.state().modal == Modal::None);
}

#[test]
fn f1_opens_help_and_search_finds_a_guide() {
    let mut harness = slate();
    harness.key_press(Key::F1);
    harness.run_steps(3);
    assert!(harness.state().modal == Modal::Help);
    harness.state_mut().help_search = "firewall".into();
    harness.run_steps(3);
    assert!(harness.query_by_role_and_label(Role::Button, "Live session").is_some());
    assert!(harness.query_by_role_and_label(Role::Button, "Writing and formatting").is_none());
    harness.key_press(Key::Escape);
    harness.run_steps(3);
    assert!(harness.state().modal == Modal::None);
}

#[test]
fn appearance_switches_to_dark_and_changes_the_accent() {
    let mut harness = slate();
    tab(&mut harness, "View");
    press(&mut harness, Role::Button, "Appearance");
    harness.get_by_label("Dark").click();
    harness.run_steps(3);
    harness.get_by_label("Teal").click();
    harness.run_steps(3);
    let app = harness.state();
    assert!(app.settings.appearance == Appearance::Dark && app.settings.accent == 1);
    assert!(app.dark_applied == Some((true, 1)));
}

#[test]
fn rejecting_all_changes_from_the_production_tab_restores_the_text() {
    let mut harness = slate();
    {
        let app = harness.state_mut();
        let blocks = vec![Block::new(ACTION, "The quiet beam sweeps.")];
        app.load(Script { blocks, revisions: vec![Default::default()], ..Script::default() }, None);
        app.editor.script.options.marking = Some(0);
    }
    harness.run_steps(3);
    {
        let app = harness.state_mut();
        app.editor.select(Pos { block: 0, offset: 4 }, Pos { block: 0, offset: 10 });
        app.editor.erase(false);
    }
    harness.run_steps(3);
    assert_eq!(harness.state().editor.script.blocks[0].deleted.len(), 1);
    tab(&mut harness, "Production");
    press(&mut harness, Role::Button, "Reject all");
    let block = &harness.state().editor.script.blocks[0];
    assert_eq!((block.text.as_str(), block.deleted.len()), ("The quiet beam sweeps.", 0));
}

#[test]
fn the_live_session_window_offers_hosting_and_joining() {
    let mut harness = slate();
    tab(&mut harness, "File");
    press(&mut harness, Role::Button, "Live session");
    assert!(harness.state().modal == Modal::Live);
    harness.get_by_role_and_label(Role::Button, "Start hosting");
    harness.get_by_role_and_label(Role::Button, "Join");
}

fn fill(harness: &mut Harness<'static, App>, label: &str, text: &str) {
    harness.get_by_role_and_label(Role::TextInput, label).click();
    harness.run_steps(3);
    harness.get_by_role_and_label(Role::TextInput, label).type_text(text);
    harness.run_steps(3);
}

fn open(harness: &mut Harness<'static, App>, blocks: Vec<Block>) {
    harness.state_mut().load(Script { blocks, ..Script::default() }, None);
    harness.run_steps(3);
}

fn kitchen() -> Vec<Block> {
    vec![
        Block::new(SCENE_HEADING, "INT. KITCHEN - NIGHT"),
        Block::new(ACTION, "Rain on the window. More rain."),
        Block::new(CHARACTER, "BOB"),
        Block::new(DIALOGUE, "It will not stop."),
    ]
}

#[test]
fn the_title_page_window_writes_its_fields_into_the_script() {
    let mut harness = slate();
    tab(&mut harness, "File");
    press(&mut harness, Role::Button, "Title page");
    assert!(harness.state().modal == Modal::TitlePage);
    fill(&mut harness, "Author", "Ann Lee");
    let page = harness.state().editor.script.title_page.clone().expect("a title page");
    assert_eq!(page.author, "Ann Lee");
    assert!(harness.state().dirty());
}

#[test]
fn page_setup_changes_the_paper_and_the_format() {
    let mut harness = slate();
    tab(&mut harness, "File");
    press(&mut harness, Role::Button, "Page setup");
    harness.get_by_label("A4 (210 x 297 mm)").click();
    harness.run_steps(3);
    harness.get_by_label("Stage play").click();
    harness.run_steps(3);
    let options = &harness.state().editor.script.options;
    assert!(options.page == PageSize::A4 && options.format == Format::StagePlay);
}

#[test]
fn the_pdf_window_keeps_its_options_and_cancel_closes_it() {
    let mut harness = slate();
    tab(&mut harness, "File");
    press(&mut harness, Role::Button, "PDF");
    assert!(harness.state().modal == Modal::PdfOptions(false));
    let before = harness.state().pdf.title_page;
    harness.get_by_label("Include the title page").click();
    harness.run_steps(3);
    fill(&mut harness, "Watermark", "DRAFT");
    assert!(harness.state().pdf.title_page != before && harness.state().pdf.watermark == "DRAFT");
    press(&mut harness, Role::Button, "Cancel");
    assert!(harness.state().modal == Modal::None);
    press(&mut harness, Role::Button, "Print");
    assert!(harness.state().modal == Modal::PdfOptions(true));
    assert_eq!(harness.get_all_by_role_and_label(Role::Button, "Print").count(), 2);
}

#[test]
fn find_and_replace_counts_matches_and_replaces_them_all() {
    let mut harness = slate();
    open(&mut harness, kitchen());
    tab(&mut harness, "Edit");
    press(&mut harness, Role::Button, "Find and replace");
    assert!(harness.state().finding);
    fill(&mut harness, "Find", "rain");
    harness.get_by_label("2 matches");
    fill(&mut harness, "Replace", "snow");
    press(&mut harness, Role::Button, "Replace all");
    assert_eq!(harness.state().editor.script.blocks[1].text, "snow on the window. More snow.");
}

#[test]
fn the_characters_window_renames_a_character_and_jumps_to_them() {
    let mut harness = slate();
    open(&mut harness, kitchen());
    tab(&mut harness, "Tools");
    press(&mut harness, Role::Button, "Characters");
    assert!(harness.state().modal == Modal::Characters);
    harness.get_by_label("BOB");
    harness.state_mut().renames.insert("BOB".into(), "Robert".into());
    harness.run_steps(3);
    press(&mut harness, Role::Button, "Rename");
    assert_eq!(harness.state().editor.script.blocks[2].text, "ROBERT");
    press(&mut harness, Role::Button, "Jump");
    assert!(harness.state().modal == Modal::None && harness.state().editor.caret.block == 2);
}

#[test]
fn statistics_lists_the_speaking_parts() {
    let mut harness = slate();
    open(&mut harness, kitchen());
    tab(&mut harness, "Tools");
    press(&mut harness, Role::Button, "Statistics");
    assert!(harness.state().modal == Modal::Statistics);
    harness.get_by_label("BOB · 1 speech");
    harness.get_by_label("speaking parts");
}

#[test]
fn reports_switch_tables_and_show_the_locations() {
    let mut harness = slate();
    open(&mut harness, kitchen());
    tab(&mut harness, "Production");
    press(&mut harness, Role::Button, "Reports");
    assert!(harness.state().modal == Modal::Reports);
    harness.get_by_label("Locations").click();
    harness.run_steps(3);
    assert_eq!(harness.state().report, 1);
    harness.get_by_label("INT. KITCHEN");
}

#[test]
fn revision_sets_adds_a_set_and_marks_with_it() {
    let mut harness = slate();
    tab(&mut harness, "Production");
    press(&mut harness, Role::Button, "Revision sets");
    let count = harness.state().editor.script.revisions.len();
    press(&mut harness, Role::Button, "Add set");
    let script = &harness.state().editor.script;
    assert_eq!(script.revisions.len(), count + 1);
    assert_eq!(script.options.marking, Some(count));
}

#[test]
fn typing_options_change_the_script_and_the_settings() {
    let mut harness = slate();
    tab(&mut harness, "Format");
    press(&mut harness, Role::Button, "Typing options");
    let (contd, dashes) = (harness.state().editor.script.options.auto_contd, harness.state().settings.smart_dashes);
    harness.get_by_label("Add (CONT'D) when a character speaks again in the same scene").click();
    harness.run_steps(3);
    harness.get_by_label("Turn two hyphens into a dash").click();
    harness.run_steps(3);
    assert!(harness.state().editor.script.options.auto_contd != contd && harness.state().settings.smart_dashes != dashes);
}

#[test]
fn the_symbol_window_inserts_a_symbol_and_closes() {
    let mut harness = slate();
    tab(&mut harness, "Insert");
    press(&mut harness, Role::Button, "Symbol");
    assert!(harness.state().modal == Modal::Symbols);
    press(&mut harness, Role::Button, SYMBOLS[0]);
    assert!(harness.state().modal == Modal::None);
    assert!(harness.state().editor.script.blocks.iter().any(|block| block.text.contains(SYMBOLS[0])));
}

#[test]
fn custom_elements_adds_an_element() {
    let mut harness = slate();
    tab(&mut harness, "Format");
    press(&mut harness, Role::Button, "Custom elements");
    press(&mut harness, Role::Button, "Add element");
    let elements = &harness.state().editor.script.custom_elements;
    assert_eq!(elements.iter().map(|element| element.name.as_str()).collect::<Vec<_>>(), vec!["Element 1"]);
}

#[test]
fn the_versions_window_explains_itself() {
    let mut harness = slate();
    tab(&mut harness, "File");
    press(&mut harness, Role::Button, "Versions");
    assert!(harness.state().modal == Modal::Versions);
    harness.get_by_label("Slate keeps a copy of this script every five minutes while you write. Restoring a version can be undone.");
}

#[test]
fn a_new_script_over_unsaved_changes_asks_first() {
    let mut harness = slate();
    harness.get_by_label("Screenplay pages").type_text("Unsaved words.");
    harness.run_steps(3);
    assert!(harness.state().dirty());
    let template = &slate_core::templates::TEMPLATES[0];
    let label = format!("{}\n{} ", template.name, template.description);
    tab(&mut harness, "File");
    press(&mut harness, Role::Button, "New");
    assert!(harness.state().modal == Modal::Templates);
    press(&mut harness, Role::Button, &label);
    assert!(matches!(harness.state().modal, Modal::Discard(_)));
    press(&mut harness, Role::Button, "Cancel");
    assert!(harness.state().modal == Modal::None);
    assert!(harness.state().editor.script.blocks.iter().any(|block| block.text.to_lowercase().contains("unsaved")));
    press(&mut harness, Role::Button, "New");
    press(&mut harness, Role::Button, &label);
    press(&mut harness, Role::Button, "Discard changes");
    assert!(harness.state().modal == Modal::None && !harness.state().dirty());
    assert!(!harness.state().editor.script.blocks.iter().any(|block| block.text.to_lowercase().contains("unsaved")));
}


/// A stand-in for Windows' font folder, made once and shared by every test run.
fn windows_fonts() -> std::path::PathBuf {
    let folder = std::env::temp_dir().join("slate-test-fonts");
    std::fs::create_dir_all(&folder).unwrap();
    if !folder.join("msyh.ttc").exists() {
        // Copied under a name of its own and then renamed, so a test running alongside never reads half a file.
        let partial = folder.join(format!("msyh-{}.part", std::process::id()));
        std::fs::copy("/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc", &partial).unwrap();
        std::fs::rename(&partial, folder.join("msyh.ttc")).unwrap();
    }
    folder
}

#[test]
fn chinese_and_japanese_come_from_the_windows_fonts() {
    let folder = windows_fonts();
    let context = egui::Context::default();
    context.set_fonts(fonts(&[folder.join("msyh.ttc")]));
    context.begin_pass(Default::default());
    for family in [FontFamily::Proportional, FontFamily::Monospace, FontFamily::Name("script".into()), FontFamily::Name("script-bold".into())] {
        assert!(context.fonts_mut(|fonts| fonts.has_glyphs(&egui::FontId::new(12.0, family.clone()), "中文かな")), "{family:?}");
    }
    context.end_pass().textures_delta.clear();
}

#[test]
fn input_method_text_lands_on_the_page_except_for_guests_who_watch() {
    let mut harness = slate();
    harness.ctx.set_fonts(fonts(&[windows_fonts().join("msyh.ttc")]));
    open(&mut harness, vec![Block::new(ACTION, "")]);
    harness.get_by_label("Screenplay pages").focus();
    harness.run_steps(3);
    harness.event(egui::Event::Ime(egui::ImeEvent::Preedit { text: "ni".into(), active_range_chars: None }));
    harness.run_steps(3);
    harness.event(egui::Event::Ime(egui::ImeEvent::Commit("你好".into())));
    harness.run_steps(3);
    assert_eq!(harness.state().editor.script.blocks[0].text, "你好");
    harness.state_mut().pages.read_only = true;
    harness.event(egui::Event::Ime(egui::ImeEvent::Commit("再见".into())));
    harness.run_steps(3);
    assert_eq!(harness.state().editor.script.blocks[0].text, "你好");
}

#[test]
fn the_tools_tab_sets_the_script_language() {
    let mut harness = slate();
    tab(&mut harness, "Tools");
    harness.get_by_role(Role::ComboBox).click();
    harness.run_steps(3);
    harness.get_by_label("French").click();
    harness.run_steps(3);
    assert_eq!(harness.state().editor.script.options.language, "fr");
    assert!(harness.state().dirty());
}
