use crate::layout::speaker;
use crate::model::*;
use crate::paginate::{paginate, scene_eighths};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Speaker {
    pub name: String,
    pub speeches: usize,
    pub words: usize,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Statistics {
    pub pages: usize,
    pub words: usize,
    pub speakers: Vec<Speaker>,
    pub interior: usize,
    pub exterior: usize,
    pub both: usize,
    pub day: usize,
    pub night: usize,
    pub other_time: usize,
    pub scenes: Vec<(usize, String, usize)>,
}

const DAY: [&str; 5] = ["DAY", "MORNING", "AFTERNOON", "DAWN", "SUNRISE"];
const NIGHT: [&str; 5] = ["NIGHT", "EVENING", "DUSK", "SUNSET", "LATE NIGHT"];

pub fn compute(script: &Script) -> Statistics {
    let pagination = paginate(script, false);
    let mut statistics = Statistics { pages: pagination.pages.len(), words: script.word_count(), ..Statistics::default() };
    let mut current: Option<usize> = None;
    for block in &script.blocks {
        match block.kind.as_str() {
            CHARACTER => {
                let name = speaker(&block.text);
                current = if name.is_empty() {
                    None
                } else {
                    let position = statistics.speakers.iter().position(|known| known.name == name).unwrap_or_else(|| {
                        statistics.speakers.push(Speaker { name, ..Speaker::default() });
                        statistics.speakers.len() - 1
                    });
                    statistics.speakers[position].speeches += 1;
                    Some(position)
                };
            }
            DIALOGUE => {
                if let Some(position) = current {
                    statistics.speakers[position].words += block.text.split_whitespace().count();
                }
            }
            PARENTHETICAL => {}
            _ => current = None,
        }
    }
    statistics.speakers.sort_by(|left, right| right.words.cmp(&left.words).then(left.name.cmp(&right.name)));
    for scene in script.scenes() {
        let heading = scene.title.as_str();
        let both = ["INT./EXT", "EXT./INT", "INT/EXT", "EXT/INT", "I/E"].iter().any(|intro| heading.starts_with(intro));
        if both {
            statistics.both += 1;
        } else if heading.starts_with("INT") {
            statistics.interior += 1;
        } else if heading.starts_with("EXT") {
            statistics.exterior += 1;
        }
        let time = heading.rsplit(" - ").next().filter(|_| heading.contains(" - ")).unwrap_or("").trim();
        if DAY.contains(&time) {
            statistics.day += 1;
        } else if NIGHT.contains(&time) {
            statistics.night += 1;
        } else {
            statistics.other_time += 1;
        }
        statistics.scenes.push((scene.number, scene.title.clone(), scene_eighths(&pagination, &scene)));
    }
    statistics
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_speakers_settings_and_times() {
        let blocks = [
            (SCENE_HEADING, "INT. ROOM - DAY"), (CHARACTER, "TOM"), (DIALOGUE, "One two three."), (CHARACTER, "ELLIS (V.O.)"), (DIALOGUE, "Four."),
            (SCENE_HEADING, "EXT. PIER - NIGHT"), (CHARACTER, "TOM"), (PARENTHETICAL, "(quiet)"), (DIALOGUE, "Five six."),
            (SCENE_HEADING, "INT./EXT. CAR - CONTINUOUS"), (ACTION, "They drive."),
        ];
        let script = Script { blocks: blocks.iter().map(|(kind, text)| Block::new(kind, text)).collect(), ..Script::default() };
        let statistics = compute(&script);
        assert_eq!(statistics.speakers, vec![Speaker { name: "TOM".into(), speeches: 2, words: 5 }, Speaker { name: "ELLIS".into(), speeches: 1, words: 1 }]);
        assert_eq!((statistics.interior, statistics.exterior, statistics.both), (1, 1, 1));
        assert_eq!((statistics.day, statistics.night, statistics.other_time), (1, 1, 1));
        assert_eq!(statistics.scenes.len(), 3);
    }
}
