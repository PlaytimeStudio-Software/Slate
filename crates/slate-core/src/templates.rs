use crate::model::*;

pub struct Template {
    pub name: &'static str,
    pub description: &'static str,
}

pub const TEMPLATES: [Template; 5] = [
    Template { name: "Screenplay", description: "A feature or short film" },
    Template { name: "TV one-hour", description: "A drama with a teaser and five acts" },
    Template { name: "TV half-hour", description: "A single-camera comedy with a cold open and three acts" },
    Template { name: "Multicam sitcom", description: "Action in capitals, lettered scenes, act breaks" },
    Template { name: "Stage play", description: "Centered character names and indented stage directions" },
];

const ACT_BREAK: &str = "Act Break";

fn act_break() -> CustomElement {
    CustomElement { name: ACT_BREAK.to_string(), indent: 0, width: 60, align: Placement::Center, uppercase: true }
}

fn acts(script: &mut Script, names: &[&str]) {
    script.custom_elements.push(act_break());
    for name in names {
        script.blocks.push(Block::new(ACT_BREAK, name));
        script.blocks.push(Block::new(SCENE_HEADING, ""));
        script.blocks.push(Block::new(ACT_BREAK, &format!("END OF {name}")));
        script.blocks.push(Block { page_break: true, ..Block::new(ACTION, "") });
    }
    script.blocks.pop();
}

pub fn create(name: &str) -> Script {
    let mut script = Script::new(&format!("Untitled {name}"));
    match name {
        "TV one-hour" => acts(&mut script, &["TEASER", "ACT ONE", "ACT TWO", "ACT THREE", "ACT FOUR", "ACT FIVE"]),
        "TV half-hour" => acts(&mut script, &["COLD OPEN", "ACT ONE", "ACT TWO", "ACT THREE", "TAG"]),
        "Multicam sitcom" => {
            script.options.format = Format::Multicam;
            acts(&mut script, &["ACT ONE", "ACT TWO"]);
            for block in script.blocks.iter_mut().filter(|block| block.kind == SCENE_HEADING) {
                block.set_text("SCENE A");
            }
        }
        "Stage play" => {
            script.options.format = Format::StagePlay;
            script.blocks = vec![Block::new(SCENE_HEADING, "ACT ONE"), Block::new(SCENE_HEADING, "SCENE 1"), Block::new(ACTION, "")];
        }
        _ => script.blocks = vec![Block::new(TRANSITION, "FADE IN:"), Block::new(SCENE_HEADING, "")],
    }
    script
}
