use crate::model::*;
use crate::paginate::{column, paginate};

const FONTS: [&str; 4] = ["Courier", "Courier-Bold", "Courier-Oblique", "Courier-BoldOblique"];
const COLUMN: f32 = 7.2;
const LEFT: f32 = 108.0;

fn windows_1252(character: char) -> u8 {
    match character {
        '€' => 0x80, '‚' => 0x82, 'ƒ' => 0x83, '„' => 0x84, '…' => 0x85, '†' => 0x86, '‡' => 0x87, 'ˆ' => 0x88, '‰' => 0x89,
        'Š' => 0x8a, '‹' => 0x8b, 'Œ' => 0x8c, 'Ž' => 0x8e, '‘' => 0x91, '’' => 0x92, '“' => 0x93, '”' => 0x94, '•' => 0x95,
        '–' => 0x96, '—' => 0x97, '˜' => 0x98, '™' => 0x99, 'š' => 0x9a, '›' => 0x9b, 'œ' => 0x9c, 'ž' => 0x9e, 'Ÿ' => 0x9f,
        other if (other as u32) < 0x80 || (0xa0..=0xff).contains(&(other as u32)) => other as u8,
        _ => b'?',
    }
}

fn text_at(stream: &mut Vec<u8>, font: usize, x: f32, y: f32, text: &str) {
    stream.extend(format!("BT /F{} 12 Tf {x:.2} {y:.2} Td (", font + 1).bytes());
    for byte in text.chars().map(windows_1252) {
        if matches!(byte, b'(' | b')' | b'\\') {
            stream.push(b'\\');
        }
        stream.push(byte);
    }
    stream.extend(b") Tj ET\n");
}

/// One step in drawing a page, in points from the page's lower left corner, so the same pages can go to a PDF or to a printer.
#[derive(Clone, Debug, PartialEq)]
pub enum Draw {
    /// A filled rectangle with its lower left corner at `x`, `y`.
    Fill { x: f32, y: f32, width: f32, height: f32, color: [u8; 3] },
    /// Courier text at 12 points with its baseline starting at `x`, `y`. `font` is 0 regular, 1 bold, 2 italic, 3 bold italic.
    Text { font: usize, x: f32, y: f32, text: String },
    /// A thin rule under or through text.
    Rule { from: f32, to: f32, y: f32 },
    /// Pale bold text at `size` points along the page's diagonal, its baseline starting at `x`, `y` and rising at 45 degrees.
    Watermark { x: f32, y: f32, size: f32, text: String },
}

/// The pages of a script as drawing steps, and their size in points.
pub struct Sheets {
    pub width: f32,
    pub height: f32,
    pub pages: Vec<Vec<Draw>>,
}

fn text(draws: &mut Vec<Draw>, font: usize, x: f32, y: f32, text: &str) {
    draws.push(Draw::Text { font, x, y, text: text.to_string() });
}

fn centered(draws: &mut Vec<Draw>, font: usize, y: f32, line: &str) {
    text(draws, font, LEFT + 216.0 - line.chars().count() as f32 * COLUMN / 2.0, y, line);
}

fn title_sheet(script: &Script, page: &TitlePage, height: f32) -> Vec<Draw> {
    let mut draws = Vec::new();
    let mut y = height - 252.0;
    centered(&mut draws, 1, y, &script.title.to_uppercase());
    y -= 36.0;
    let credit = if page.credit.is_empty() && !page.author.is_empty() { "Written by" } else { &page.credit };
    for line in [credit, &page.author].into_iter().chain(page.source.split('\n')) {
        if !line.trim().is_empty() {
            centered(&mut draws, 0, y, line);
            y -= 24.0;
        }
    }
    let draft = if page.draft_date.is_empty() { String::new() } else { format!("Draft date: {}", page.draft_date) };
    let details: Vec<&str> = page.contact.split('\n').chain([draft.as_str()]).filter(|line| !line.trim().is_empty()).collect();
    for (row, line) in details.iter().enumerate() {
        text(&mut draws, 0, LEFT, 72.0 + (details.len() - 1 - row) as f32 * 12.0, line);
    }
    draws
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    pub watermark: String,
    pub header: String,
    pub footer: String,
    pub first_page: usize,
    pub last_page: usize,
    pub revision_colors: bool,
    pub title_page: bool,
    /// Prints the text deleted while changes were marked, struck through, for a marked-up review copy.
    pub deleted_text: bool,
}

pub fn export(script: &Script) -> Vec<u8> {
    export_with(script, &Options { title_page: true, ..Options::default() })
}

fn escape_into(stream: &mut Vec<u8>, text: &str) {
    for byte in text.chars().map(windows_1252) {
        if matches!(byte, b'(' | b')' | b'\\') {
            stream.push(b'\\');
        }
        stream.push(byte);
    }
}

pub fn sheets(script: &Script, options: &Options) -> Sheets {
    let marked_up = options.deleted_text.then(|| crate::production::with_deletions(script, true).0);
    let script = marked_up.as_ref().unwrap_or(script);
    let (width, height) = script.options.page.inches();
    let (width, height) = (width * 72.0, height * 72.0);
    let first_baseline = height - 81.5;
    let mut pages = Vec::new();
    if let (Some(page), true) = (&script.title_page, options.title_page) {
        pages.push(title_sheet(script, page, height));
    }
    let latest = script.revisions.len().checked_sub(1);
    for (position, page) in paginate(script, false).pages.iter().enumerate() {
        let number = position + 1;
        if (options.first_page > 0 && number < options.first_page) || (options.last_page > 0 && number > options.last_page) {
            continue;
        }
        let mut draws = Vec::new();
        let revised = latest.filter(|latest| page.entries.iter().any(|entry| (0..entry.lines.len()).any(|line| entry.revision(line) == Some(*latest))));
        if let (Some(set), true) = (revised, options.revision_colors) {
            let color = crate::production::PAPER[script.revisions[set].color % crate::production::PAPER.len()];
            draws.push(Draw::Fill { x: 0.0, y: 0.0, width, height, color });
        }
        if !options.watermark.is_empty() {
            draws.push(watermark(&options.watermark, width, height));
        }
        let mut header = options.header.clone();
        if let Some(set) = revised {
            let revision = &script.revisions[set];
            let note = format!("{} {}", revision.name, revision.date).trim().to_string();
            header = [header, note].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join("  ");
        }
        if !header.is_empty() {
            text(&mut draws, 0, LEFT, height - 42.0, &header);
        }
        if !options.footer.is_empty() {
            text(&mut draws, 0, LEFT, 36.0, &options.footer);
        }
        if position > 0 {
            let label = format!("{}.", page.number);
            text(&mut draws, 0, LEFT + 432.0 - label.chars().count() as f32 * COLUMN, height - 42.0, &label);
        }
        for entry in &page.entries {
            for (offset, line) in entry.lines.iter().enumerate() {
                let x = LEFT + column(entry, line) as f32 * COLUMN;
                let y = first_baseline - (entry.line - 1 + offset) as f32 * 12.0;
                let characters: Vec<char> = line.chars().collect();
                let styles = &entry.styles[offset];
                let mut start = 0;
                while start < characters.len() {
                    let style = styles.get(start).copied().unwrap_or_default();
                    let end = (start..characters.len()).find(|at| styles.get(*at).copied().unwrap_or_default() != style).unwrap_or(characters.len());
                    let (left, right) = (x + start as f32 * COLUMN, x + end as f32 * COLUMN);
                    if style.highlight {
                        draws.push(Draw::Fill { x: left, y: y - 3.0, width: right - left, height: 12.0, color: [0xff, 0xed, 0x73] });
                    }
                    text(&mut draws, usize::from(style.bold) + 2 * usize::from(style.italic), left, y, &characters[start..end].iter().collect::<String>());
                    for (on, lift) in [(style.underline, -1.5), (style.strike, 3.5)] {
                        if on {
                            draws.push(Draw::Rule { from: left, to: right, y: y + lift });
                        }
                    }
                    start = end;
                }
                if let (0, Some(number)) = (offset, &entry.number) {
                    text(&mut draws, 0, LEFT - 5.0 * COLUMN, y, number);
                    text(&mut draws, 0, LEFT + 61.0 * COLUMN, y, number);
                }
                if entry.revision(offset).is_some() {
                    text(&mut draws, 0, LEFT + 64.0 * COLUMN, y, "*");
                }
            }
        }
        pages.push(draws);
    }
    Sheets { width, height, pages }
}

/// Centers the watermark on the page, across about two thirds of the diagonal, at no more than 144 points.
fn watermark(text: &str, width: f32, height: f32) -> Draw {
    let length = text.chars().count().max(1) as f32;
    let size = (0.66 * width.hypot(height) / (0.6 * length)).min(144.0);
    let (along, half_cap) = (length * 0.6 * size / 2.0, 0.3 * size);
    let step = std::f32::consts::FRAC_1_SQRT_2;
    // Back half the text's length along the diagonal, then down half the capital height across it.
    let x = width / 2.0 - along * step + half_cap * step;
    let y = height / 2.0 - along * step - half_cap * step;
    Draw::Watermark { x, y, size, text: text.to_string() }
}

fn stream(draws: &[Draw]) -> Vec<u8> {
    let mut stream = Vec::new();
    for draw in draws {
        match draw {
            Draw::Fill { x, y, width, height, color: [red, green, blue] } => {
                stream.extend(format!("{:.3} {:.3} {:.3} rg {x:.2} {y:.2} {width:.2} {height:.2} re f 0 g\n", f32::from(*red) / 255.0, f32::from(*green) / 255.0, f32::from(*blue) / 255.0).bytes());
            }
            Draw::Text { font, x, y, text } => text_at(&mut stream, *font, *x, *y, text),
            Draw::Rule { from, to, y } => stream.extend(format!("0.6 w {from:.2} {y:.2} m {to:.2} {y:.2} l S\n").bytes()),
            Draw::Watermark { x, y, size, text } => {
                stream.extend(format!("BT /F2 {size:.1} Tf 0.85 g 0.7071 0.7071 -0.7071 0.7071 {x:.1} {y:.1} Tm (").bytes());
                escape_into(&mut stream, text);
                stream.extend(b") Tj ET 0 g\n");
            }
        }
    }
    stream
}

pub fn export_with(script: &Script, options: &Options) -> Vec<u8> {
    let sheets = sheets(script, options);
    let streams: Vec<Vec<u8>> = sheets.pages.iter().map(|draws| stream(draws)).collect();
    document(&streams, sheets.width, sheets.height)
}

fn document(streams: &[Vec<u8>], width: f32, height: f32) -> Vec<u8> {
    let mut objects: Vec<Vec<u8>> = Vec::new();
    let page_ids: Vec<usize> = (0..streams.len()).map(|page| 3 + FONTS.len() + page * 2).collect();
    objects.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    let kids = page_ids.iter().map(|id| format!("{id} 0 R")).collect::<Vec<_>>().join(" ");
    objects.push(format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", streams.len()).into_bytes());
    for font in FONTS {
        objects.push(format!("<< /Type /Font /Subtype /Type1 /BaseFont /{font} /Encoding /WinAnsiEncoding >>").into_bytes());
    }
    let resources = (0..FONTS.len()).map(|font| format!("/F{} {} 0 R", font + 1, font + 3)).collect::<Vec<_>>().join(" ");
    for (page, stream) in streams.iter().enumerate() {
        objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width:.0} {height:.0}] /Resources << /Font << {resources} >> >> /Contents {} 0 R >>", page_ids[page] + 1).into_bytes());
        let mut content = format!("<< /Length {} >>\nstream\n", stream.len()).into_bytes();
        content.extend(stream);
        content.extend(b"endstream");
        objects.push(content);
    }

    let mut output = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(output.len());
        output.extend(format!("{} 0 obj\n", index + 1).bytes());
        output.extend(object);
        output.extend(b"\nendobj\n");
    }
    let xref = output.len();
    output.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
    for offset in offsets {
        output.extend(format!("{offset:010} 00000 n \n").bytes());
    }
    output.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1).bytes());
    output
}

pub fn cards(script: &Script) -> Vec<u8> {
    let (width, height) = script.options.page.inches();
    let (width, height) = (width * 72.0, height * 72.0);
    let pagination = crate::paginate::paginate(script, false);
    let labels = crate::production::scene_labels(script);
    let scenes = script.scenes();
    let card_width = 5.5 * 72.0;
    let card_height = 3.25 * 72.0;
    let left = (width - card_width) / 2.0;
    let gap = (height - 3.0 * card_height) / 4.0;
    let mut streams = Vec::new();
    for group in scenes.chunks(3) {
        let mut stream = Vec::new();
        for (slot, scene) in group.iter().enumerate() {
            let top = height - gap - slot as f32 * (card_height + gap);
            let bottom = top - card_height;
            let block = &script.blocks[scene.index];
            let [red, green, blue] = block.color.unwrap_or([0x9a, 0xa0, 0xa8]);
            stream.extend(format!("{:.3} {:.3} {:.3} rg {left:.2} {:.2} {card_width:.2} 8 re f 0 g\n", f32::from(red) / 255.0, f32::from(green) / 255.0, f32::from(blue) / 255.0, top - 8.0).bytes());
            stream.extend(format!("0.75 w 0.6 G {left:.2} {bottom:.2} {card_width:.2} {card_height:.2} re S 0 G\n").bytes());
            let label = labels[scene.index].clone().unwrap_or_else(|| scene.number.to_string());
            let columns = ((card_width - 28.0) / COLUMN) as usize;
            let mut y = top - 30.0;
            for row in crate::layout::wrap_rows(&format!("{label}. {}", scene.title), columns).iter().take(2) {
                text_at(&mut stream, 1, left + 14.0, y, &row.text);
                y -= 14.0;
            }
            let eighths = crate::paginate::scene_eighths(&pagination, scene);
            text_at(&mut stream, 0, left + 14.0, y, &format!("Page {} - {eighths}/8", pagination.page_by_block[scene.index]));
            y -= 22.0;
            for row in crate::layout::wrap_rows(&block.summary, columns).iter().take(((y - bottom - 12.0) / 14.0) as usize) {
                text_at(&mut stream, 2, left + 14.0, y, &row.text);
                y -= 14.0;
            }
        }
        streams.push(stream);
    }
    if streams.is_empty() {
        streams.push(Vec::new());
    }
    document(&streams, width, height)
}
