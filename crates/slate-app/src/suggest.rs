use slate_core::layout::speaker;
use slate_core::model::*;
use slate_core::Script;

const INTROS: [&str; 4] = ["INT. ", "EXT. ", "INT./EXT. ", "I/E. "];
const INTRO_PREFIXES: [&str; 8] = ["INT./EXT.", "EXT./INT.", "INT/EXT.", "I/E.", "INT.", "EXT.", "EST.", "INT"];
const TIMES: [&str; 10] = ["DAY", "NIGHT", "MORNING", "EVENING", "DAWN", "DUSK", "LATER", "CONTINUOUS", "MOMENTS LATER", "SAME"];
const TRANSITIONS: [&str; 8] = ["CUT TO:", "FADE IN:", "FADE OUT.", "FADE TO BLACK.", "DISSOLVE TO:", "SMASH CUT TO:", "MATCH CUT TO:", "INTERCUT WITH:"];
const EXTENSIONS: [&str; 4] = ["V.O.", "O.S.", "O.C.", "CONT'D"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    pub items: Vec<String>,
    pub from: usize,
    pub suffix: &'static str,
    pub complete: bool,
}

fn starting(list: impl IntoIterator<Item = String>, prefix: &str, minimum: usize) -> Vec<String> {
    if prefix.chars().count() < minimum {
        return Vec::new();
    }
    list.into_iter().filter(|item| item.starts_with(prefix) && item != prefix).collect()
}

fn speakers(script: &Script, index: usize) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for distance in 1..script.blocks.len() {
        for position in [index.checked_sub(distance), Some(index + distance)].into_iter().flatten() {
            let Some(block) = script.blocks.get(position) else { continue };
            let name = if block.kind == CHARACTER { speaker(&block.text) } else { String::new() };
            if !name.is_empty() && !names.contains(&name) {
                names.push(name);
            }
        }
    }
    // In a two-person exchange the next speaker is usually the one before last.
    if names.len() > 1 {
        names.swap(0, 1);
    }
    names
}

fn intro_length(upper: &str) -> Option<usize> {
    INTRO_PREFIXES.iter().find_map(|intro| {
        let rest = upper.strip_prefix(intro)?;
        let spaces = rest.chars().take_while(|character| *character == ' ').count();
        (spaces > 0).then(|| intro.chars().count() + spaces)
    })
}

fn locations(script: &Script) -> Vec<String> {
    let mut places: Vec<String> = Vec::new();
    for block in script.blocks.iter().filter(|block| block.kind == SCENE_HEADING) {
        let upper = block.text.to_uppercase();
        let rest: String = upper.chars().skip(intro_length(&upper).unwrap_or(0)).collect();
        let place = rest.split(" - ").next().unwrap_or("").trim().to_string();
        if !place.is_empty() && !places.contains(&place) {
            places.push(place);
        }
    }
    places
}

pub fn candidates(script: &Script, index: usize, caret: usize) -> Option<Suggestion> {
    let block = script.blocks.get(index)?;
    let text: Vec<char> = block.text.chars().collect();
    let after: String = text[caret.min(text.len())..].iter().collect();
    if caret != text.len() && !(block.kind == CHARACTER && after == ")") {
        return None;
    }
    let upper = block.text.to_uppercase();
    let before: String = upper.chars().take(caret).collect();
    let owned = |list: &[&str]| list.iter().map(|item| item.to_string()).collect::<Vec<_>>();
    let found = match block.kind.as_str() {
        CHARACTER => match before.rfind('(') {
            Some(bracket) => {
                let from = before[..bracket].chars().count() + 1;
                Suggestion { items: starting(owned(&EXTENSIONS), &before[bracket + 1..], 0), from, suffix: ")", complete: true }
            }
            None => Suggestion { items: starting(speakers(script, index), &before, 1), from: 0, suffix: "", complete: true },
        },
        TRANSITION => {
            let mut list = owned(&TRANSITIONS);
            for used in script.blocks.iter().filter(|other| other.kind == TRANSITION).map(|other| other.text.trim().to_uppercase()) {
                if !used.is_empty() && !list.contains(&used) {
                    list.push(used);
                }
            }
            Suggestion { items: starting(list, &before, 1), from: 0, suffix: "", complete: true }
        }
        SCENE_HEADING => {
            if let Some(dash) = before.rfind(" - ") {
                let from = before[..dash].chars().count() + 3;
                Suggestion { items: starting(owned(&TIMES), &before[dash + 3..], 0), from, suffix: "", complete: true }
            } else if let Some(length) = intro_length(&before) {
                let typed: String = before.chars().skip(length).collect();
                Suggestion { items: starting(locations(script), &typed, 1), from: length, suffix: "", complete: false }
            } else {
                Suggestion { items: starting(owned(&INTROS), &before, 1), from: 0, suffix: "", complete: false }
            }
        }
        _ => return None,
    };
    (!found.items.is_empty()).then_some(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn script(blocks: &[(&str, &str)]) -> Script {
        Script { blocks: blocks.iter().map(|(kind, text)| Block::new(kind, text)).collect(), ..Script::default() }
    }

    #[test]
    fn names_offer_the_other_speaker_first() {
        let script = script(&[(CHARACTER, "ELLIS"), (DIALOGUE, "One."), (CHARACTER, "TOM"), (DIALOGUE, "Two."), (CHARACTER, "")]);
        let found = candidates(&script, 4, 0);
        assert_eq!(found, None);
        let mut script = script;
        script.blocks[4].text = "E".into();
        assert_eq!(candidates(&script, 4, 1).unwrap().items, vec!["ELLIS"]);
        script.blocks[4].text = "T".into();
        assert_eq!(candidates(&script, 4, 1).unwrap().items, vec!["TOM"]);
        assert_eq!(speakers(&script, 4), vec!["ELLIS", "TOM"]);
    }

    #[test]
    fn extensions_complete_inside_brackets() {
        let script = script(&[(CHARACTER, "TOM (V")]);
        let found = candidates(&script, 0, 6).unwrap();
        assert_eq!((found.items, found.from, found.suffix), (vec!["V.O.".to_string()], 5, ")"));
    }

    #[test]
    fn headings_offer_intros_locations_and_times() {
        let script = script(&[(SCENE_HEADING, "EXT. LIGHTHOUSE - NIGHT"), (SCENE_HEADING, "I")]);
        assert_eq!(candidates(&script, 1, 1).unwrap().items, vec!["INT. ", "INT./EXT. ", "I/E. "]);
        let script = self::script(&[(SCENE_HEADING, "EXT. LIGHTHOUSE - NIGHT"), (SCENE_HEADING, "INT. L")]);
        let found = candidates(&script, 1, 6).unwrap();
        assert_eq!((found.items, found.from, found.complete), (vec!["LIGHTHOUSE".to_string()], 5, false));
        let script = self::script(&[(SCENE_HEADING, "INT. LIGHTHOUSE - D")]);
        assert_eq!(candidates(&script, 0, 19).unwrap().items, vec!["DAY", "DAWN", "DUSK"]);
    }

    #[test]
    fn nothing_is_offered_mid_line_or_in_action() {
        let script = script(&[(TRANSITION, "CUT"), (ACTION, "C")]);
        assert_eq!(candidates(&script, 0, 1), None);
        assert_eq!(candidates(&script, 0, 3).unwrap().items, vec!["CUT TO:"]);
        assert_eq!(candidates(&script, 1, 1), None);
    }
}
