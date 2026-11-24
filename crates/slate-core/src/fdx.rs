use crate::fountain::export_case;
use crate::model::*;
use roxmltree::{Document, Node};

fn style_of(value: Option<&str>) -> Style {
    let words: Vec<String> = value.unwrap_or("").to_lowercase().split(['+', ',', ' ']).map(str::to_string).collect();
    let has = |word: &str| words.iter().any(|candidate| candidate == word);
    Style { bold: has("bold"), italic: has("italic"), underline: has("underline") }
}

fn elements<'a, 'input>(node: Node<'a, 'input>, name: &'a str) -> impl Iterator<Item = Node<'a, 'input>> {
    node.children().filter(move |child| child.is_element() && child.tag_name().name() == name)
}

fn text_of(node: Node) -> String {
    node.descendants().filter(|child| child.is_text()).filter_map(|child| child.text()).collect()
}

fn valid_kind(kind: &str) -> bool {
    let mut characters = kind.chars();
    let first_ok = characters.next().is_some_and(char::is_alphanumeric);
    first_ok && kind.chars().count() <= 61 && characters.all(|character| character.is_alphanumeric() || " ()_.-".contains(character))
}

fn paragraph(node: Node, dual: bool) -> Block {
    let kind = node.attribute("Type").unwrap_or(ACTION);
    let runs: Vec<(String, Style)> = elements(node, "Text").map(|run| (text_of(run), style_of(run.attribute("Style")))).collect();
    let every = |pick: fn(&Style) -> bool| !runs.is_empty() && runs.iter().all(|(_, style)| pick(style));
    Block {
        kind: if valid_kind(kind) { kind.to_string() } else { ACTION.to_string() },
        text: runs.iter().map(|(text, _)| text.as_str()).collect(),
        style: Style { bold: every(|style| style.bold), italic: every(|style| style.italic), underline: every(|style| style.underline) },
        dual,
        centered: node.attribute("Alignment") == Some("Center"),
        page_break: false,
        scene_number: node.attribute("Number").map(str::to_string),
    }
}

fn is_credit(line: &str) -> bool {
    ["written by", "by", "screenplay by", "teleplay by", "story by"].contains(&line.to_lowercase().as_str())
}

pub fn parse(source: &str, name: &str) -> Result<Script, String> {
    let invalid = || "Invalid Final Draft XML".to_string();
    let document = Document::parse(source).map_err(|_| invalid())?;
    let root = document.root_element();
    if root.tag_name().name() != "FinalDraft" {
        return Err(invalid());
    }
    let mut script = Script::new(name);
    let title_lines: Vec<Node> = elements(root, "TitlePage").next().and_then(|page| elements(page, "Content").next()).map(|content| content.children().filter(Node::is_element).collect()).unwrap_or_default();
    let centered: Vec<String> = title_lines.iter().filter(|line| line.attribute("Alignment") == Some("Center")).map(|line| text_of(*line).trim().to_string()).filter(|line| !line.is_empty()).collect();
    let mut page: Option<TitlePage> = None;
    if let Some(title) = centered.first() {
        script.title = title.clone();
    }
    if let Some(credit) = centered.iter().enumerate().position(|(index, line)| index > 0 && is_credit(line)) {
        page = Some(TitlePage {
            credit: centered[credit].clone(),
            author: centered.get(credit + 1).cloned().unwrap_or_default(),
            source: centered.get(credit + 2..).map(|rest| rest.join("\n")).unwrap_or_default(),
            ..TitlePage::default()
        });
    } else if centered.len() > 1 {
        page = Some(TitlePage { author: centered[1].clone(), source: centered[2..].join("\n"), ..TitlePage::default() });
    }
    let mut plain: Vec<String> = title_lines.iter().filter(|line| line.attribute("Alignment") != Some("Center")).map(|line| text_of(*line).trim().to_string()).filter(|line| !line.is_empty()).collect();
    if !plain.is_empty() {
        let page = page.get_or_insert_default();
        let last = plain.last().unwrap();
        if last.to_lowercase().starts_with("draft date:") {
            page.draft_date = last["draft date:".len()..].trim().to_string();
            plain.pop();
        }
        page.contact = plain.join("\n");
    }
    script.title_page = page;

    if let Some(content) = elements(root, "Content").next() {
        for node in elements(content, "Paragraph") {
            match elements(node, "DualDialogue").next() {
                None => script.blocks.push(paragraph(node, false)),
                Some(dual) => {
                    let mut cues = 0;
                    for line in elements(dual, "Paragraph") {
                        if line.attribute("Type") == Some(CHARACTER) {
                            cues += 1;
                        }
                        script.blocks.push(paragraph(line, line.attribute("Type") == Some(CHARACTER) && cues == 2));
                    }
                }
            }
        }
    }
    Ok(script)
}

fn escape(value: &str) -> String {
    let mut output = String::new();
    for character in value.chars() {
        match character {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '"' => output.push_str("&quot;"),
            '\'' => output.push_str("&#39;"),
            '\n' => output.push_str("&#10;"),
            control if (control as u32) < 0x20 && control != '\t' && control != '\r' => {}
            other => output.push(other),
        }
    }
    output
}

fn style_name(style: &Style) -> String {
    [(style.bold, "Bold"), (style.italic, "Italic"), (style.underline, "Underline")].iter().filter(|(on, _)| *on).map(|(_, name)| *name).collect::<Vec<_>>().join("+")
}

fn paragraph_xml(kind: &str, text: &str, style: &Style, attribute: Option<(&str, &str)>) -> String {
    let attribute = attribute.map(|(name, value)| format!(" {name}=\"{}\"", escape(value))).unwrap_or_default();
    let styled = style_name(style);
    let styled = if styled.is_empty() { String::new() } else { format!(" Style=\"{styled}\"") };
    format!("<Paragraph Type=\"{}\"{attribute}><Text{styled}>{}</Text></Paragraph>", escape(kind), escape(text))
}

pub fn format(script: &Script) -> String {
    let mut output: Vec<String> = Vec::new();
    let mut last_speech: Option<usize> = None;
    let mut dual_open = false;
    for block in &script.blocks {
        if block.page_break {
            continue;
        }
        if block.kind == CHARACTER && !block.dual {
            if dual_open {
                output.push("</DualDialogue></Paragraph>".to_string());
            }
            last_speech = Some(output.len());
            dual_open = false;
        } else if block.kind == CHARACTER && block.dual && last_speech.is_some() && !dual_open {
            output.insert(last_speech.unwrap(), "<Paragraph><DualDialogue>".to_string());
            dual_open = true;
        } else if ![CHARACTER, DIALOGUE, PARENTHETICAL].contains(&block.kind.as_str()) {
            if dual_open {
                output.push("</DualDialogue></Paragraph>".to_string());
            }
            last_speech = None;
            dual_open = false;
        }
        let number = block.scene_number.as_deref().filter(|_| block.kind == SCENE_HEADING);
        let attribute = number.map(|number| ("Number", number)).or(block.centered.then_some(("Alignment", "Center")));
        output.push(paragraph_xml(&block.kind, &export_case(block), &block.style, attribute));
    }
    if dual_open {
        output.push("</DualDialogue></Paragraph>".to_string());
    }
    let mut title_page = String::new();
    if let Some(page) = &script.title_page {
        let credit = if page.credit.is_empty() && !page.author.is_empty() { "Written by" } else { &page.credit };
        let draft = if page.draft_date.is_empty() { String::new() } else { format!("Draft date: {}", page.draft_date) };
        let rows = [(script.title.as_str(), "Center"), (credit, "Center"), (&page.author, "Center"), (&page.source, "Center"), (&page.contact, "Left"), (&draft, "Left")];
        let lines: String = rows.iter().filter(|(text, _)| !text.trim().is_empty()).map(|(text, alignment)| paragraph_xml(GENERAL, text, &Style::default(), Some(("Alignment", alignment)))).collect();
        title_page = format!("<TitlePage><Content>{lines}</Content></TitlePage>");
    }
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?>\n<FinalDraft DocumentType=\"Script\" Template=\"No\" Version=\"1\">{title_page}<Content>{}</Content></FinalDraft>", output.join("\n"))
}
