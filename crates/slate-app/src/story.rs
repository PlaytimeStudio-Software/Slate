use crate::editor::Editor;
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use slate_core::paginate::{paginate, scene_eighths, Pagination};
use std::rc::Rc;
use slate_core::{Beat, Script};

const CARD: Vec2 = Vec2::new(210.0, 120.0);
const PLAIN: [u8; 3] = [0x9a, 0xa0, 0xa8];
const SWATCHES: [[u8; 3]; 8] = [[0x9a, 0xa0, 0xa8], [0xd6, 0x5a, 0x5a], [0xe0, 0x9a, 0x3a], [0xd9, 0xc2, 0x3f], [0x5f, 0xa8, 0x6b], [0x4f, 0x8f, 0xd1], [0x8b, 0x6c, 0xc8], [0xc8, 0x6c, 0xa8]];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Script,
    Board,
    Cards,
    Outline,
    Structure,
}

#[derive(Default)]
pub struct Story {
    pub message: Option<String>,
    /// A guest in a live session may not export or print the host's script.
    pub no_export: bool,
    paged: Option<((u64, u64), Rc<Pagination>)>,
    beat: Option<u32>,
    scene: Option<usize>,
    archived: bool,
}

type Change = Box<dyn FnOnce(&mut Script)>;

fn rgb(color: [u8; 3]) -> Color32 {
    Color32::from_rgb(color[0], color[1], color[2])
}

fn swatches(ui: &mut egui::Ui, current: Option<[u8; 3]>) -> Option<Option<[u8; 3]>> {
    let mut chosen = None;
    ui.horizontal(|ui| {
        for color in SWATCHES {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
            ui.painter().circle_filled(rect.center(), 8.0, rgb(color));
            if current.unwrap_or(PLAIN) == color {
                ui.painter().circle_stroke(rect.center(), 9.5, Stroke::new(1.5, ui.visuals().text_color()));
            }
            if response.clicked() {
                chosen = Some((color != PLAIN).then_some(color));
            }
        }
    });
    chosen
}

fn card(ui: &mut egui::Ui, color: Option<[u8; 3]>, selected: bool, title: &str, lines: &[String]) -> Rect {
    let (rect, _) = ui.allocate_exact_size(CARD, Sense::hover());
    let visuals = ui.visuals();
    let fill = if visuals.dark_mode { Color32::from_rgb(0x2b, 0x2e, 0x32) } else { Color32::WHITE };
    let line = if selected { visuals.text_color() } else { visuals.widgets.noninteractive.bg_stroke.color };
    ui.painter().rect_filled(rect, 8.0, fill);
    ui.painter().rect_stroke(rect, 8.0, Stroke::new(if selected { 2.0 } else { 1.0 }, line), egui::StrokeKind::Inside);
    ui.painter().rect_filled(Rect::from_min_size(rect.min, Vec2::new(rect.width(), 6.0)), egui::CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 }, rgb(color.unwrap_or(PLAIN)));
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(Vec2::new(10.0, 8.0)).translate(Vec2::new(0.0, 4.0))).layout(egui::Layout::top_down(egui::Align::Min)));
    inner.set_clip_rect(rect.shrink(4.0));
    inner.add(egui::Label::new(RichText::new(title).strong()).truncate());
    for text in lines {
        inner.add(egui::Label::new(RichText::new(text).size(12.0)).wrap());
    }
    rect
}

fn scene_page(script: &Script, pagination: &slate_core::paginate::Pagination, id: u32) -> Option<String> {
    script.scene_by_id(id).map(|scene| pagination.page_by_block[scene.index].clone())
}

impl Story {
    pub fn board(&mut self, ui: &mut egui::Ui, editor: &mut Editor) -> Option<usize> {
        let mut change: Option<Change> = None;
        let mut jump = None;
        let script = &editor.script;
        let acts = script.act_names();
        let mut positions: Vec<(u32, Rect)> = Vec::new();
        ui.horizontal(|ui| {
            ui.heading("Beat board");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.checkbox(&mut self.archived, "Show archived beats");
                if ui.button("Add act").clicked() {
                    let mut names = acts.clone();
                    names.push(format!("Act {}", names.len() + 1));
                    change = Some(Box::new(move |script| script.acts = names));
                }
            });
        });
        ui.weak("Drag cards between acts to reorder them. Click a card to edit it.");
        ui.add_space(6.0);
        egui::Panel::right("beat-editor").resizable(false).exact_size(280.0).show(ui, |ui| {
            if let Some(found) = self.beat.and_then(|id| editor.script.beats.iter().position(|beat| beat.id == id)) {
                if let Some(edit) = self.beat_editor(ui, &editor.script, found, &mut jump) {
                    change = Some(edit);
                }
            } else {
                ui.weak("Select a card to edit it, or add a beat to an act.");
            }
        });
        egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            ui.horizontal_top(|ui| {
                for (act, name) in acts.iter().enumerate() {
                    let frame = egui::Frame::group(ui.style()).inner_margin(8.0);
                    let (_, dropped) = ui.dnd_drop_zone::<u32, _>(frame, |ui| ui.vertical(|ui| {
                        ui.set_width(CARD.x);
                        ui.set_min_height(320.0);
                        let mut name = name.clone();
                        if ui.add(egui::TextEdit::singleline(&mut name).font(egui::TextStyle::Heading).frame(egui::Frame::NONE).desired_width(CARD.x)).changed() {
                            let mut names = acts.clone();
                            names[act] = name;
                            change = Some(Box::new(move |script| script.acts = names));
                        }
                        for beat in editor.script.beats.iter().filter(|beat| beat.act == act && (self.archived || !beat.archived)) {
                            let id = egui::Id::unique(("beat", beat.id));
                            let response = ui.dnd_drag_source(id, beat.id, |ui| {
                                let mut lines = vec![beat.text.lines().next().unwrap_or("").to_string()];
                                if let Some(scene) = beat.scene.and_then(|scene| editor.script.scene_by_id(scene)) {
                                    lines.push(format!("Scene {}: {}", scene.number, scene.title));
                                }
                                if beat.archived {
                                    lines.push("Archived".to_string());
                                }
                                card(ui, beat.color, self.beat == Some(beat.id), if beat.title.is_empty() { "Untitled beat" } else { &beat.title }, &lines)
                            });
                            positions.push((beat.id, response.inner));
                            if response.response.clicked() {
                                self.beat = Some(beat.id);
                            }
                            ui.add_space(4.0);
                        }
                        if ui.button("Add beat").clicked() {
                            change = Some(Box::new(move |script| {
                                script.beats.push(Beat { title: "New beat".into(), act, ..Beat::default() });
                                script.ensure_ids();
                            }));
                            self.beat = None;
                        }
                    }));
                    if let Some(moved) = dropped {
                        let moved = *moved;
                        let before = ui.input(|input| input.pointer.interact_pos()).and_then(|pointer| {
                            positions.iter().filter(|(id, rect)| *id != moved && rect.center().y > pointer.y && editor.script.beats.iter().any(|beat| beat.id == *id && beat.act == act)).map(|(id, _)| *id).next()
                        });
                        change = Some(Box::new(move |script| {
                            let Some(from) = script.beats.iter().position(|beat| beat.id == moved) else { return };
                            let mut beat = script.beats.remove(from);
                            beat.act = act;
                            let at = before.and_then(|id| script.beats.iter().position(|other| other.id == id)).unwrap_or(script.beats.len());
                            script.beats.insert(at, beat);
                        }));
                    }
                }
            });
            let painter = ui.painter();
            for beat in &editor.script.beats {
                let Some(from) = positions.iter().find(|(id, _)| *id == beat.id).map(|(_, rect)| *rect) else { continue };
                for link in &beat.links {
                    let Some(to) = positions.iter().find(|(id, _)| id == link).map(|(_, rect)| *rect) else { continue };
                    let (start, end) = (Pos2::new(from.right(), from.center().y), Pos2::new(to.left(), to.center().y));
                    let stroke = Stroke::new(1.5, ui.visuals().weak_text_color());
                    painter.line_segment([start, end], stroke);
                    let direction = (end - start).normalized();
                    let side = Vec2::new(-direction.y, direction.x) * 4.0;
                    painter.line_segment([end, end - direction * 8.0 + side], stroke);
                    painter.line_segment([end, end - direction * 8.0 - side], stroke);
                }
            }
        });
        if let Some(change) = change {
            editor.edit_script(change);
        }
        jump
    }

    fn beat_editor(&mut self, ui: &mut egui::Ui, script: &Script, index: usize, jump: &mut Option<usize>) -> Option<Change> {
        let original = &script.beats[index];
        let mut beat = original.clone();
        let mut remove = false;
        ui.strong("Beat");
        ui.add(egui::TextEdit::singleline(&mut beat.title).hint_text("Title").desired_width(f32::INFINITY));
        ui.add(egui::TextEdit::multiline(&mut beat.text).hint_text("What happens").desired_rows(5).desired_width(f32::INFINITY));
        if let Some(color) = swatches(ui, beat.color) {
            beat.color = color;
        }
        ui.add_space(6.0);
        ui.weak("Linked scene");
        let scenes = script.scenes();
        let current = beat.scene.and_then(|id| script.scene_by_id(id)).map_or("None".to_string(), |scene| format!("{}. {}", scene.number, scene.title));
        let mut link_to: Option<Option<usize>> = None;
        egui::ComboBox::from_id_salt("beat-scene").width(250.0).selected_text(current).show_ui(ui, |ui| {
            if ui.selectable_label(beat.scene.is_none(), "None").clicked() {
                link_to = Some(None);
            }
            for scene in &scenes {
                if ui.selectable_label(beat.scene == Some(script.blocks[scene.index].id), format!("{}. {}", scene.number, scene.title)).clicked() {
                    link_to = Some(Some(scene.index));
                }
            }
        });
        if let Some(scene) = beat.scene.and_then(|id| script.scene_by_id(id)) {
            if ui.button("Go to scene").clicked() {
                *jump = Some(scene.index);
            }
        }
        ui.add_space(6.0);
        ui.weak("Leads to");
        for other in script.beats.iter().filter(|other| other.id != beat.id) {
            let mut on = beat.links.contains(&other.id);
            if ui.checkbox(&mut on, if other.title.is_empty() { "Untitled beat" } else { &other.title }).changed() {
                if on {
                    beat.links.push(other.id);
                } else {
                    beat.links.retain(|link| *link != other.id);
                }
            }
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.button(if beat.archived { "Restore" } else { "Archive" }).clicked() {
                beat.archived = !beat.archived;
            }
            if ui.button("Delete").clicked() {
                remove = true;
            }
        });
        let id = beat.id;
        if remove {
            self.beat = None;
            return Some(Box::new(move |script| {
                script.beats.retain(|beat| beat.id != id);
                for other in &mut script.beats {
                    other.links.retain(|link| *link != id);
                }
            }));
        }
        if let Some(target) = link_to {
            return Some(Box::new(move |script| {
                script.ensure_ids();
                let scene = target.map(|index| script.blocks[index].id);
                if let Some(found) = script.beats.iter_mut().find(|beat| beat.id == id) {
                    *found = Beat { scene, ..beat };
                }
            }));
        }
        (beat != *original).then(|| -> Change { Box::new(move |script| script.beats[index] = beat) })
    }

    /// The script's pages, worked out again only when the script has changed.
    fn pagination(&mut self, editor: &Editor) -> Rc<Pagination> {
        let key = (editor.serial, editor.revision);
        match &self.paged {
            Some((known, pages)) if *known == key => pages.clone(),
            _ => {
                let pages = Rc::new(paginate(&editor.script, false));
                self.paged = Some((key, pages.clone()));
                pages
            }
        }
    }

    pub fn cards(&mut self, ui: &mut egui::Ui, editor: &mut Editor) -> Option<usize> {
        let mut change: Option<Change> = None;
        let mut jump = None;
        let pagination = self.pagination(editor);
        let scenes = editor.script.scenes();
        ui.horizontal(|ui| {
            ui.heading("Scene cards");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add_enabled(!self.no_export, egui::Button::new("Export cards as PDF")).clicked() {
                    if let Some(path) = crate::files::pick_save(&format!("{} cards", editor.script.title), "PDF", "pdf") {
                        self.message = Some(match crate::files::write_atomic(&path, slate_core::pdf::cards(&editor.script)) {
                            Ok(()) => format!("Exported {}", path.display()),
                            Err(error) => format!("Could not export: {error}"),
                        });
                    }
                }
                if ui.add_enabled(!self.no_export, egui::Button::new("Print cards")).clicked() {
                    if let Err(error) = crate::files::open_pdf(&format!("{} cards", editor.script.title), &slate_core::pdf::cards(&editor.script)) {
                        self.message = Some(format!("Could not open the cards for printing: {error}"));
                    }
                }
            });
        });
        ui.weak("Drag a card onto another to move the scene before it. Double-click a card to open the scene. Cards print three to a page.");
        ui.add_space(6.0);
        egui::Panel::right("scene-editor").resizable(false).exact_size(280.0).show(ui, |ui| match self.scene.and_then(|scene| scenes.get(scene)) {
            Some(scene) => {
                let index = scene.index;
                let block = &editor.script.blocks[index];
                let (mut heading, mut summary) = (block.text.clone(), block.summary.clone());
                ui.strong(format!("Scene {}", scene.number));
                let heading_changed = ui.add(egui::TextEdit::singleline(&mut heading).desired_width(f32::INFINITY)).changed();
                let summary_changed = ui.add(egui::TextEdit::multiline(&mut summary).hint_text("Summary").desired_rows(5).desired_width(f32::INFINITY)).changed();
                if heading_changed || summary_changed {
                    change = Some(Box::new(move |script| {
                        script.blocks[index].set_text(&heading.to_uppercase());
                        script.blocks[index].summary = summary;
                    }));
                }
                if let Some(color) = swatches(ui, block.color) {
                    change = Some(Box::new(move |script| script.blocks[index].color = color));
                }
                ui.weak(format!("Page {} · {}/8 of a page", pagination.page_by_block[index], scene_eighths(&pagination, scene)));
                if ui.button("Open in the script").clicked() {
                    jump = Some(index);
                }
            }
            None => {
                ui.weak("Select a card to edit its heading, summary and color.");
            }
        });
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let columns = ((ui.available_width() + 12.0) / (CARD.x + 12.0)).floor().max(1.0) as usize;
            egui::Grid::new("scene-cards").spacing([12.0, 12.0]).show(ui, |ui| {
                for (position, scene) in scenes.iter().enumerate() {
                    let block = &editor.script.blocks[scene.index];
                    let (_, dropped) = ui.dnd_drop_zone::<usize, _>(egui::Frame::NONE, |ui| {
                        let response = ui.dnd_drag_source(egui::Id::unique(("scene", block.id, position)), position, |ui| {
                            let mut lines = vec![format!("Page {} · {}/8", pagination.page_by_block[scene.index], scene_eighths(&pagination, scene))];
                            if !block.summary.is_empty() {
                                lines.push(block.summary.clone());
                            }
                            card(ui, block.color, self.scene == Some(position), &format!("{}. {}", scene.number, scene.title), &lines)
                        });
                        if response.response.clicked() {
                            self.scene = Some(position);
                        }
                        if response.response.double_clicked() {
                            jump = Some(scene.index);
                        }
                    });
                    if let Some(moved) = dropped {
                        let moved = *moved;
                        if moved != position {
                            let before = if moved < position { position + 1 } else { position };
                            change = Some(Box::new(move |script| {
                                script.move_scene(moved, before);
                            }));
                            self.scene = Some(position);
                        }
                    }
                    if position % columns == columns - 1 {
                        ui.end_row();
                    }
                }
            });
            if scenes.is_empty() {
                ui.weak("Scene headings in the script appear here as cards.");
            }
        });
        if let Some(change) = change {
            editor.edit_script(change);
        }
        jump
    }

    pub fn outline(&mut self, ui: &mut egui::Ui, editor: &mut Editor) -> Option<usize> {
        let mut change: Option<Change> = None;
        let mut jump = None;
        let pagination = self.pagination(editor);
        let scenes = editor.script.scenes();
        ui.heading("Outline");
        ui.add_space(6.0);
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for (position, scene) in scenes.iter().enumerate() {
                let block = &editor.script.blocks[scene.index];
                let index = scene.index;
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(6.0, 20.0), Sense::hover());
                        ui.painter().rect_filled(rect, 2.0, rgb(block.color.unwrap_or(PLAIN)));
                        ui.strong(format!("{}.", scene.number));
                        let mut heading = block.text.clone();
                        if ui.add(egui::TextEdit::singleline(&mut heading).desired_width(360.0)).changed() {
                            change = Some(Box::new(move |script| script.blocks[index].set_text(&heading.to_uppercase())));
                        }
                        ui.weak(format!("p. {} · {}/8", pagination.page_by_block[index], scene_eighths(&pagination, scene)));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Open").clicked() {
                                jump = Some(index);
                            }
                            if ui.add_enabled(position + 1 < scenes.len(), egui::Button::new("Down")).clicked() {
                                change = Some(Box::new(move |script| {
                                    script.move_scene(position, position + 2);
                                }));
                            }
                            if ui.add_enabled(position > 0, egui::Button::new("Up")).clicked() {
                                change = Some(Box::new(move |script| {
                                    script.move_scene(position, position - 1);
                                }));
                            }
                        });
                    });
                    let mut summary = block.summary.clone();
                    if ui.add(egui::TextEdit::multiline(&mut summary).hint_text("Summary").desired_rows(1).desired_width(f32::INFINITY)).changed() {
                        change = Some(Box::new(move |script| script.blocks[index].summary = summary));
                    }
                    let beats: Vec<&Beat> = editor.script.beats.iter().filter(|beat| beat.scene == Some(block.id) && block.id != 0).collect();
                    for beat in beats {
                        ui.horizontal(|ui| {
                            let (rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                            ui.painter().circle_filled(rect.center(), 4.0, rgb(beat.color.unwrap_or(PLAIN)));
                            ui.label(RichText::new(format!("{} — {}", beat.title, beat.text.lines().next().unwrap_or(""))).size(12.0));
                        });
                    }
                });
            }
            if scenes.is_empty() {
                ui.weak("Scene headings in the script appear here.");
            }
        });
        if let Some(change) = change {
            editor.edit_script(change);
        }
        jump
    }

    pub fn structure(&mut self, ui: &mut egui::Ui, editor: &mut Editor) -> Option<usize> {
        let mut jump = None;
        let pagination = self.pagination(editor);
        let script = &editor.script;
        let total = pagination.pages.len().max(1) as f32;
        let page_of = |block: usize| pagination.page_by_block[block].trim_end_matches(|character: char| character.is_alphabetic()).parse::<f32>().unwrap_or(1.0);
        ui.heading("Story structure");
        ui.weak("Scenes across the length of the script, with each beat at the page of its linked scene.");
        ui.add_space(10.0);
        let width = ui.available_width() - 20.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 70.0), Sense::hover());
        let painter = ui.painter();
        let bar = Rect::from_min_size(rect.min + Vec2::new(0.0, 30.0), Vec2::new(width, 18.0));
        painter.rect_filled(bar, 4.0, ui.visuals().faint_bg_color);
        let x_of = |page: f32| bar.left() + (page - 1.0) / total * bar.width();
        let scenes = script.scenes();
        for (position, scene) in scenes.iter().enumerate() {
            let start = x_of(page_of(scene.index));
            let end = scenes.get(position + 1).map_or(bar.right(), |next| x_of(page_of(next.index)));
            let segment = Rect::from_min_max(Pos2::new(start, bar.top()), Pos2::new(end.max(start + 2.0), bar.bottom()));
            painter.rect_filled(segment.shrink2(Vec2::new(0.5, 0.0)), 2.0, rgb(script.blocks[scene.index].color.unwrap_or(PLAIN)));
        }
        for page in [0.25, 0.5, 0.75] {
            let x = bar.left() + bar.width() * page;
            painter.vline(x, bar.top() - 6.0..=bar.bottom() + 6.0, Stroke::new(1.0, ui.visuals().weak_text_color()));
        }
        for beat in script.beats.iter().filter(|beat| !beat.archived) {
            let Some(scene) = beat.scene.and_then(|id| script.scene_by_id(id)) else { continue };
            let x = x_of(page_of(scene.index));
            painter.circle_filled(Pos2::new(x, bar.top() - 10.0), 5.0, rgb(beat.color.unwrap_or(PLAIN)));
        }
        painter.text(bar.left_bottom() + Vec2::new(0.0, 4.0), egui::Align2::LEFT_TOP, "Page 1", egui::FontId::proportional(11.0), ui.visuals().weak_text_color());
        painter.text(bar.right_bottom() + Vec2::new(0.0, 4.0), egui::Align2::RIGHT_TOP, format!("Page {}", pagination.pages.len()), egui::FontId::proportional(11.0), ui.visuals().weak_text_color());
        ui.add_space(12.0);
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for (act, name) in script.act_names().iter().enumerate() {
                ui.strong(name);
                let beats: Vec<&Beat> = script.beats.iter().filter(|beat| beat.act == act && !beat.archived).collect();
                if beats.is_empty() {
                    ui.weak("No beats");
                }
                for beat in beats {
                    ui.horizontal(|ui| {
                        let (dot, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                        ui.painter().circle_filled(dot.center(), 4.0, rgb(beat.color.unwrap_or(PLAIN)));
                        ui.label(if beat.title.is_empty() { "Untitled beat" } else { &beat.title });
                        match beat.scene.and_then(|id| scene_page(script, &pagination, id).zip(script.scene_by_id(id))) {
                            Some((page, scene)) => {
                                if ui.link(format!("page {page}, scene {}", scene.number)).clicked() {
                                    jump = Some(scene.index);
                                }
                            }
                            None => {
                                ui.weak("not linked to a scene");
                            }
                        }
                    });
                }
                ui.add_space(6.0);
            }
        });
        jump
    }
}
