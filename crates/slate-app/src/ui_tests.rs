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
