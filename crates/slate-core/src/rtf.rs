use crate::model::Script;
use crate::paginate::{column, paginate};

fn escape(text: &str) -> String {
    let mut output = String::new();
    for character in text.chars() {
        match character {
            '\\' | '{' | '}' => {
                output.push('\\');
                output.push(character);
            }
            other if (other as u32) < 128 => output.push(other),
            other => {
                let mut units = [0u16; 2];
                for unit in other.encode_utf16(&mut units) {
                    output.push_str(&format!("\\u{}?", *unit as i16));
                }
            }
        }
    }
    output
}

pub fn export(script: &Script) -> String {
    let (width, height) = script.options.page.inches();
    let twips = |inches: f32| (inches * 1440.0).round() as i32;
    let pages: Vec<String> = paginate(script, false)
        .pages
        .iter()
        .enumerate()
        .map(|(number, page)| {
            let mut rows: Vec<String> = Vec::new();
            if number > 0 {
                rows.push(format!("\\pard\\qr {}.\\par\n\\pard\\par", escape(&page.number)));
            } else {
                rows.push("\\pard\\par\n\\pard\\par".to_string());
            }
            let mut line = 1;
            for entry in &page.entries {
                while line < entry.line {
                    rows.push("\\pard\\par".to_string());
                    line += 1;
                }
                for (offset, text) in entry.lines.iter().enumerate() {
                    let mut runs = String::new();
                    let characters: Vec<char> = text.chars().collect();
                    let styles = &entry.styles[offset];
                    let mut start = 0;
                    while start < characters.len() {
                        let style = styles.get(start).copied().unwrap_or_default();
                        let end = (start..characters.len()).find(|at| styles.get(*at).copied().unwrap_or_default() != style).unwrap_or(characters.len());
                        let codes = format!(
                            "{}{}{}{}",
                            if style.bold { "\\b" } else { "\\b0" },
                            if style.italic { "\\i" } else { "\\i0" },
                            if style.underline { "\\ul" } else { "\\ul0" },
                            if style.strike { "\\strike" } else { "\\strike0" }
                        );
                        runs.push_str(&format!("{codes} {}", escape(&characters[start..end].iter().collect::<String>())));
                        start = end;
                    }
                    rows.push(format!("\\pard\\li{} {runs}\\b0\\i0\\ul0\\strike0\\par", column(entry, text) * 144));
                    line += 1;
                }
            }
            rows.join("\n")
        })
        .collect();
    format!(
        "{{\\rtf1\\ansi\\deff0\\uc1{{\\fonttbl{{\\f0\\fmodern Courier Prime;}}}}\\paperw{}\\paperh{}\\margl{}\\margr{}\\margt{}\\margb{}\\f0\\fs24\\sl240\\slmult0\n{}}}",
        twips(width),
        twips(height),
        twips(1.5),
        twips(width - 7.5),
        twips(0.5),
        twips(0.5),
        pages.join("\n\\page\n")
    )
}
