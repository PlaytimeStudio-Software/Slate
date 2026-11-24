use crate::model::*;
use pdf_extract::{Document, MediaBox, OutputDev, OutputError, Transform};

struct Glyph {
    x: f64,
    y: f64,
    text: String,
}

#[derive(Default)]
struct Collector {
    pages: Vec<Vec<Glyph>>,
    height: f64,
}

impl OutputDev for Collector {
    fn begin_page(&mut self, _page: u32, media_box: &MediaBox, _art_box: Option<(f64, f64, f64, f64)>) -> Result<(), OutputError> {
        self.height = media_box.ury - media_box.lly;
        self.pages.push(Vec::new());
        Ok(())
    }

    fn end_page(&mut self) -> Result<(), OutputError> {
        Ok(())
    }

    fn output_character(&mut self, trm: &Transform, _width: f64, _spacing: f64, _font_size: f64, text: &str) -> Result<(), OutputError> {
        let (x, y) = (trm.m31, self.height - trm.m32);
        if let Some(page) = self.pages.last_mut() {
            page.push(Glyph { x, y, text: text.to_string() });
        }
        Ok(())
    }

    fn begin_word(&mut self) -> Result<(), OutputError> {
        Ok(())
    }

    fn end_word(&mut self) -> Result<(), OutputError> {
        Ok(())
    }

    fn end_line(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
}

struct Line {
    indent: f64,
    y: f64,
    right: f64,
    text: String,
}

const CHARACTER_WIDTH: f64 = 7.2;

fn lines(glyphs: &[Glyph]) -> Vec<Line> {
    let mut rows: Vec<(f64, Vec<&Glyph>)> = Vec::new();
    for glyph in glyphs.iter().filter(|glyph| !glyph.text.trim().is_empty() || glyph.text == " ") {
        match rows.iter_mut().find(|(y, _)| (y - glyph.y).abs() < 2.0) {
            Some((_, row)) => row.push(glyph),
            None => rows.push((glyph.y, vec![glyph])),
        }
    }
    rows.sort_by(|left, right| left.0.total_cmp(&right.0));
    rows.into_iter()
        .filter_map(|(y, mut row)| {
            row.sort_by(|left, right| left.x.total_cmp(&right.x));
            let visible: Vec<&&Glyph> = row.iter().filter(|glyph| !glyph.text.trim().is_empty()).collect();
            let indent = visible.first()?.x;
            let mut text = String::new();
            let mut column = 0.0;
            for glyph in visible.iter() {
                let wanted = ((glyph.x - indent) / CHARACTER_WIDTH).round();
                while column < wanted - 0.5 {
                    text.push(' ');
                    column += 1.0;
                }
                text.push_str(&glyph.text);
                column += glyph.text.chars().count() as f64;
            }
            let right = indent + column * CHARACTER_WIDTH;
            Some(Line { indent, y, right, text: text.trim_end().to_string() })
        })
        .collect()
}

fn heading(text: &str) -> bool {
    let upper = text.to_uppercase();
    ["INT.", "EXT.", "INT/", "EXT/", "I/E", "EST."].iter().any(|intro| upper.starts_with(intro))
}

fn is_page_furniture(line: &Line, height: f64) -> bool {
    let text = line.text.trim();
    let top = line.y < 0.85 * 72.0 || line.y > height - 0.6 * 72.0;
    (top && text.trim_end_matches('.').chars().all(|character| character.is_ascii_alphanumeric()) && text.chars().any(|character| character.is_ascii_digit()))
        || text == "(MORE)"
        || text.trim_matches(['(', ')', ':']).eq_ignore_ascii_case("CONTINUED")
}

fn kind_of(line: &Line, margin: f64) -> &'static str {
    let indent = (line.indent - margin) / 72.0;
    let upper = line.text == line.text.to_uppercase() && line.text.chars().any(char::is_alphabetic);
    if indent < 0.4 {
        return if heading(&line.text) { SCENE_HEADING } else { ACTION };
    }
    if upper && (line.text.ends_with(':') || line.right > margin + 5.9 * 72.0) && indent > 2.5 {
        return TRANSITION;
    }
    if indent >= 1.8 && upper {
        return CHARACTER;
    }
    if indent >= 1.3 && line.text.starts_with('(') {
        return PARENTHETICAL;
    }
    if indent >= 0.7 {
        return DIALOGUE;
    }
    ACTION
}

pub fn parse(bytes: &[u8], name: &str) -> Result<Script, String> {
    let document = Document::load_mem(bytes).map_err(|_| "This PDF could not be read.".to_string())?;
    let mut collector = Collector::default();
    pdf_extract::output_doc(&document, &mut collector).map_err(|_| "The text in this PDF could not be read.".to_string())?;
    let height = collector.height;
    let mut pages: Vec<Vec<Line>> = collector.pages.iter().map(|page| lines(page).into_iter().filter(|line| !is_page_furniture(line, height)).collect()).collect();
    let margin = pages.iter().flatten().map(|line| line.indent).fold(f64::INFINITY, f64::min);
    if !margin.is_finite() {
        return Err("This PDF has no text that Slate can read. It may be a scanned image.".to_string());
    }
    let mut script = Script::new(name);
    let title_page = pages.first().is_some_and(|page| page.iter().all(|line| !matches!(kind_of(line, margin), SCENE_HEADING | CHARACTER)) && page.len() < 25);
    if title_page && pages.len() > 1 {
        let page = pages.remove(0);
        if let Some(first) = page.first() {
            script.title = first.text.trim().to_string();
        }
    }
    let mut previous: Option<(&'static str, f64)> = None;
    let mut continued_speech = false;
    for (number, page) in pages.iter().enumerate() {
        for (position, line) in page.iter().enumerate() {
            let mut kind = kind_of(line, margin);
            let text = line.text.trim().to_string();
            if kind == CHARACTER && position == 0 && number > 0 && (text.ends_with("(CONT'D)") || text.ends_with("(CONT’D)")) && continued_speech {
                previous = Some((DIALOGUE, line.y));
                continue;
            }
            if kind == TRANSITION && previous.is_some_and(|(kind, _)| kind == CHARACTER || kind == PARENTHETICAL) {
                kind = DIALOGUE;
            }
            let joins = previous.is_some_and(|(last, y)| last == kind && line.y - y < 14.0 && kind != CHARACTER && kind != SCENE_HEADING) && !script.blocks.is_empty();
            if joins {
                let block = script.blocks.last_mut().unwrap();
                let separator = if block.text.ends_with('-') { "" } else { " " };
                let joined = format!("{}{separator}{text}", block.text);
                block.set_text(&joined);
            } else {
                script.blocks.push(Block::new(kind, &text));
            }
            previous = Some((kind, line.y));
        }
        continued_speech = page.last().is_some_and(|line| kind_of(line, margin) == DIALOGUE);
        previous = previous.map(|(kind, _)| (kind, -100.0));
    }
    if script.blocks.is_empty() {
        return Err("The file contains no screenplay paragraphs.".to_string());
    }
    Ok(script)
}
