use crate::model::*;
use regex::Regex;
use std::sync::LazyLock;

static COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)/\*.*?\*/").unwrap());
static FIELD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([\w ]+):\s*(.*)$").unwrap());
static HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(?:INT\.?\s*/\s*EXT\.?|EXT\.?\s*/\s*INT\.?|I/E\.?|INT\.?|EXT\.?|EST\.?)(?:\s|$)").unwrap());
static SCENE_NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+#([\w.-]+)#$").unwrap());
static CUE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[\p{Lu}\d][\p{Lu}\d .’'_-]*(?:\s*\([^)]*\))?\s*\^?$").unwrap());
static SECTION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^#{1,6}\s+").unwrap());
static ESCAPED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\\([\\*_])").unwrap());
static EMPHASIS: LazyLock<[(Regex, Style); 5]> = LazyLock::new(|| {
    let style = |bold, italic, underline| Style { bold, italic, underline };
    [
        (Regex::new(r"(?s)^_(.+)_$").unwrap(), style(false, false, true)),
        (Regex::new(r"(?s)^\*\*\*(.+)\*\*\*$").unwrap(), style(true, true, false)),
        (Regex::new(r"(?s)^\*\*(.+)\*\*$").unwrap(), style(true, false, false)),
        (Regex::new(r"(?s)^\*([^*].*)\*$").unwrap(), style(false, true, false)),
        (Regex::new(r"(?s)^_(.+)_$").unwrap(), style(false, false, true)),
    ]
});

const FIELDS: [(&str, &str); 5] = [("credit", "Credit"), ("author", "Author"), ("source", "Source"), ("draftdate", "Draft date"), ("contact", "Contact")];

fn whole_emphasis(value: &str) -> (String, Style) {
    let mut style = Style::default();
    let mut text = value.to_string();
    for (pattern, add) in EMPHASIS.iter() {
        if let Some(found) = pattern.captures(&text) {
            let inner = found[1].to_string();
            text = inner;
            style.bold |= add.bold;
            style.italic |= add.italic;
            style.underline |= add.underline;
        }
    }
    (ESCAPED.replace_all(&text, "$1").into_owned(), style)
}

fn title_field<'a>(page: &'a mut TitlePage, key: &str) -> Option<&'a mut String> {
    match key {
        "credit" => Some(&mut page.credit),
        "author" | "authors" => Some(&mut page.author),
        "source" => Some(&mut page.source),
        "draftdate" => Some(&mut page.draft_date),
        "contact" => Some(&mut page.contact),
        _ => None,
    }
}

fn block(kind: &str, value: &str) -> Block {
    let (text, style) = whole_emphasis(value);
    Block { kind: kind.to_string(), text, style, ..Block::default() }
}

fn is_forced_heading(line: &str) -> bool {
    let mut characters = line.chars();
    characters.next() == Some('.') && characters.next().is_some_and(|second| second != '.' && !second.is_whitespace())
}

pub fn parse(source: &str, name: &str) -> Script {
    let cleaned = COMMENT.replace_all(source.trim_start_matches('\u{feff}'), "");
    let lines: Vec<&str> = cleaned.split('\n').map(|line| line.strip_suffix('\r').unwrap_or(line)).collect();
    let mut script = Script::new(name);
    let mut page = TitlePage::default();
    let mut has_page = false;
    let mut title: Option<String> = None;
    let mut current: Option<String> = None;
    let mut offset = 0;
    while offset < lines.len() {
        let line = lines[offset];
        let key = FIELD.captures(line).map(|found| (found[1].to_lowercase().replace(' ', ""), found[2].to_string()));
        let supported = key.as_ref().is_some_and(|(key, _)| key == "title" || title_field(&mut page, key).is_some());
        if let (true, Some((key, value))) = (supported, key) {
            if key == "title" {
                title = Some(value);
            } else {
                *title_field(&mut page, &key).unwrap() = value;
                has_page = true;
            }
            current = Some(key);
        } else if line.starts_with(char::is_whitespace) && !line.trim().is_empty() && current.is_some() {
            let key = current.as_deref().unwrap();
            let target = if key == "title" { title.get_or_insert_default() } else { title_field(&mut page, key).unwrap() };
            *target = [target.as_str(), line.trim()].iter().filter(|part| !part.is_empty()).copied().collect::<Vec<_>>().join("\n");
        } else {
            break;
        }
        offset += 1;
    }
    if offset > 0 {
        if let Some(title) = title.filter(|title| !title.is_empty()) {
            script.title = title;
        }
        if has_page {
            script.title_page = Some(page);
        }
    }

    let mut dialogue = false;
    let mut previous_blank = true;
    for index in offset..lines.len() {
        let raw = lines[index];
        let mut line = raw.trim().to_string();
        if line.is_empty() {
            if dialogue && raw.len() >= 2 && raw.chars().all(|character| character == ' ') {
                script.blocks.push(block(DIALOGUE, ""));
            } else {
                dialogue = false;
            }
            previous_blank = !dialogue;
            continue;
        }
        let next = lines.get(index + 1).map(|next| next.trim()).unwrap_or("");
        if line.starts_with("[[") && line.ends_with("]]") && line.len() >= 4 {
            script.notes.push(line[2..line.len() - 2].trim().to_string());
            continue;
        }
        if line.len() >= 3 && line.chars().all(|character| character == '=') {
            script.blocks.push(Block { page_break: true, ..Block::new(ACTION, "") });
            dialogue = false;
            previous_blank = true;
            continue;
        }
        if SECTION.is_match(&line) {
            script.beats.push(Beat { title: line.trim_start_matches('#').trim_start().to_string(), ..Beat::default() });
            continue;
        }
        if line.starts_with('=') && !line[1..].trim().is_empty() && !script.beats.is_empty() {
            let beat = script.beats.last_mut().unwrap();
            let addition = line[1..].trim_start();
            beat.text = if beat.text.is_empty() { addition.to_string() } else { format!("{}\n{addition}", beat.text) };
            continue;
        }
        let upper_cue = CUE.is_match(&line) && line.chars().any(char::is_uppercase);
        if dialogue && !previous_blank {
            let inner = whole_emphasis(&line).0;
            let parenthetical = inner.len() > 2 && inner.starts_with('(') && inner.ends_with(')');
            script.blocks.push(block(if parenthetical { PARENTHETICAL } else { DIALOGUE }, &line));
        } else if line.starts_with('!') {
            script.blocks.push(block(ACTION, raw.trim_start().strip_prefix('!').unwrap_or(raw)));
            dialogue = false;
        } else if HEADING.is_match(&line) || is_forced_heading(&line) {
            let number = SCENE_NUMBER.captures(&line).map(|found| (found.get(0).unwrap().start(), found[1].to_string()));
            if let Some((at, _)) = &number {
                line.truncate(*at);
            }
            let mut heading = block(SCENE_HEADING, line.strip_prefix('.').unwrap_or(&line));
            heading.scene_number = number.map(|(_, value)| value);
            script.blocks.push(heading);
            dialogue = false;
        } else if line.starts_with('>') && line.ends_with('<') && line.len() >= 2 {
            script.blocks.push(Block { centered: true, ..block(ACTION, line[1..line.len() - 1].trim()) });
            dialogue = false;
        } else if line.starts_with('>') || (previous_blank && next.is_empty() && line.ends_with("TO:") && line == line.to_uppercase()) {
            script.blocks.push(block(TRANSITION, line.strip_prefix('>').map(str::trim_start).unwrap_or(&line)));
            dialogue = false;
        } else if line.starts_with('@') || (previous_blank && !next.is_empty() && upper_cue) {
            let dual = line.ends_with('^');
            let name = line.strip_prefix('@').unwrap_or(&line).trim_end_matches('^').trim_end();
            script.blocks.push(Block { dual, ..block(CHARACTER, name) });
            dialogue = true;
        } else {
            script.blocks.push(block(ACTION, &raw.replace('\t', "    ")));
        }
        previous_blank = false;
    }
    script
}

pub fn export_case(block: &Block) -> String {
    if block.is_capitalized() { block.text.to_uppercase() } else { block.text.clone() }
}

fn emphasis(text: &str, style: &Style) -> String {
    let mut value = String::new();
    for character in text.chars() {
        if matches!(character, '\\' | '*' | '_') {
            value.push('\\');
        }
        value.push(character);
    }
    let stars = "*".repeat(if style.bold { 2 } else { 0 } + if style.italic { 1 } else { 0 });
    if !value.is_empty() && !stars.is_empty() {
        value = format!("{stars}{value}{stars}");
    }
    if !value.is_empty() && style.underline { format!("_{value}_") } else { value }
}

pub fn format(script: &Script) -> String {
    let mut title_page = vec![format!("Title: {}", script.title.replace('\n', " "))];
    if let Some(page) = &script.title_page {
        let mut page = page.clone();
        for (key, label) in FIELDS {
            let value = title_field(&mut page, key).unwrap().clone();
            if value.trim().is_empty() {
                continue;
            }
            title_page.push(if value.contains('\n') { format!("{label}:\n    {}", value.replace('\n', "\n    ")) } else { format!("{label}: {value}") });
        }
    }
    let mut chunks: Vec<Vec<String>> = Vec::new();
    let mut in_speech = false;
    for block in &script.blocks {
        let text = export_case(block);
        let styled = emphasis(&text, &block.style);
        if block.page_break {
            chunks.push(vec!["===".to_string()]);
        } else if block.kind == CHARACTER {
            chunks.push(vec![format!("@{styled}{}", if block.dual { " ^" } else { "" })]);
            in_speech = true;
            continue;
        } else if in_speech && block.kind == DIALOGUE {
            chunks.last_mut().unwrap().push(if styled.is_empty() { "  ".to_string() } else { styled });
            continue;
        } else if in_speech && block.kind == PARENTHETICAL {
            let wrapped = if text.starts_with('(') && text.ends_with(')') { text } else { format!("({text})") };
            chunks.last_mut().unwrap().push(emphasis(&wrapped, &block.style));
            continue;
        } else if block.kind == SCENE_HEADING {
            let number = block.scene_number.as_ref().map(|number| format!(" #{number}#")).unwrap_or_default();
            chunks.push(vec![format!(".{styled}{number}")]);
        } else if block.kind == TRANSITION {
            chunks.push(vec![format!("> {styled}")]);
        } else if block.centered {
            chunks.push(vec![format!("> {styled} <")]);
        } else {
            chunks.push(vec![format!("!{styled}")]);
        }
        in_speech = false;
    }
    let mut outline = Vec::new();
    for beat in script.beats.iter().filter(|beat| !beat.archived) {
        outline.push(format!("# {}", if beat.title.is_empty() { "Beat".to_string() } else { beat.title.replace('\n', " ") }));
        outline.extend(beat.text.split('\n').filter(|line| !line.is_empty()).map(|line| format!("= {line}")));
    }
    let notes: Vec<String> = script.notes.iter().filter(|note| !note.trim().is_empty()).map(|note| format!("[[{}]]", note.replace('\n', " ").replace("]]", "] ]"))).collect();
    let body = chunks.iter().map(|chunk| chunk.join("\n")).collect::<Vec<_>>().join("\n\n");
    let parts = [title_page.join("\n"), outline.join("\n"), body, notes.join("\n")];
    parts.iter().filter(|part| !part.is_empty()).cloned().collect::<Vec<_>>().join("\n\n") + "\n"
}
