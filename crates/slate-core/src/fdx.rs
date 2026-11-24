use crate::fountain::export_case;
use crate::model::*;
use roxmltree::{Document, Node};

const HIGHLIGHT: &str = "#FFFFFFFF0000";

fn style_of(run: Node) -> Style {
    let words: Vec<String> = run.attribute("Style").unwrap_or("").to_lowercase().split(['+', ',', ' ']).map(str::to_string).collect();
    let has = |word: &str| words.iter().any(|candidate| candidate == word);
    let background = run.attribute("Background").map(str::to_uppercase);
    let highlight = background.is_some_and(|color| color != "#FFFFFFFFFFFF" && color != "#FFFFFF");
    Style { bold: has("bold"), italic: has("italic"), underline: has("underline"), strike: has("strikeout"), highlight }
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

fn paragraph(node: Node, dual: bool, revisions: &[String]) -> Block {
    let kind = node.attribute("Type").unwrap_or(ACTION);
    let mut block = Block::new(if valid_kind(kind) { kind } else { ACTION }, "");
    for run in elements(node, "Text") {
        let text = text_of(run);
        block.insert(block.len(), &text, style_of(run));
        if let Some(found) = run.attribute("RevisionID").and_then(|id| revisions.iter().position(|known| known == id)) {
            block.revision = Some(found);
        }
    }
    Block {
        dual,
        centered: node.attribute("Alignment") == Some("Center"),
        scene_number: node.attribute("Number").map(str::to_string),
        ..block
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

    let mut revision_ids = Vec::new();
    if let Some(revisions) = elements(root, "Revisions").next() {
        for revision in elements(revisions, "Revision") {
            let name = revision.attribute("Name").unwrap_or("Revision").to_string();
            let color = crate::production::REVISION_COLORS.iter().position(|(known, _)| name.to_lowercase().contains(&known.to_lowercase())).unwrap_or(0);
            script.revisions.push(RevisionSet { name, color, date: String::new() });
            revision_ids.push(revision.attribute("ID").unwrap_or("").to_string());
        }
    }
    if let Some(content) = elements(root, "Content").next() {
        for node in elements(content, "Paragraph") {
            match elements(node, "DualDialogue").next() {
                None => script.blocks.push(paragraph(node, false, &revision_ids)),
                Some(dual) => {
                    let mut cues = 0;
                    for line in elements(dual, "Paragraph") {
                        if line.attribute("Type") == Some(CHARACTER) {
                            cues += 1;
                        }
                        script.blocks.push(paragraph(line, line.attribute("Type") == Some(CHARACTER) && cues == 2, &revision_ids));
                    }
                }
            }
        }
    }
    script.normalize();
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
    [(style.bold, "Bold"), (style.italic, "Italic"), (style.underline, "Underline"), (style.strike, "Strikeout")].iter().filter(|(on, _)| *on).map(|(_, name)| *name).collect::<Vec<_>>().join("+")
}

fn paragraph_xml(block: &Block, attribute: Option<(&str, &str)>) -> String {
    let attribute = attribute.map(|(name, value)| format!(" {name}=\"{}\"", escape(value))).unwrap_or_default();
    let characters: Vec<char> = block.text.chars().collect();
    let mut runs = String::new();
    let mut start = 0;
    while start < characters.len() || (start == 0 && runs.is_empty()) {
        let style = block.style_at(start);
        let end = (start..characters.len()).find(|at| block.style_at(*at) != style).unwrap_or(characters.len());
        let named = style_name(&style);
        let named = if named.is_empty() { String::new() } else { format!(" Style=\"{named}\"") };
        let background = if style.highlight { format!(" Background=\"{HIGHLIGHT}\"") } else { String::new() };
        let revision = block.revision.map(|set| format!(" RevisionID=\"{}\"", set + 1)).unwrap_or_default();
        runs.push_str(&format!("<Text{named}{background}{revision}>{}</Text>", escape(&characters[start..end].iter().collect::<String>())));
        start = end.max(start + 1);
    }
    format!("<Paragraph Type=\"{}\"{attribute}>{runs}</Paragraph>", escape(&block.kind))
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
        output.push(paragraph_xml(&export_case(script, block), attribute));
    }
    if dual_open {
        output.push("</DualDialogue></Paragraph>".to_string());
    }
    let mut title_page = String::new();
    if let Some(page) = &script.title_page {
        let credit = if page.credit.is_empty() && !page.author.is_empty() { "Written by" } else { &page.credit };
        let draft = if page.draft_date.is_empty() { String::new() } else { format!("Draft date: {}", page.draft_date) };
        let rows = [(script.title.as_str(), "Center"), (credit, "Center"), (&page.author, "Center"), (&page.source, "Center"), (&page.contact, "Left"), (&draft, "Left")];
        let lines: String = rows.iter().filter(|(text, _)| !text.trim().is_empty()).map(|(text, alignment)| paragraph_xml(&Block::new(GENERAL, text), Some(("Alignment", alignment)))).collect();
        title_page = format!("<TitlePage><Content>{lines}</Content></TitlePage>");
    }
    let revisions: String = script
        .revisions
        .iter()
        .enumerate()
        .map(|(index, set)| format!("<Revision Color=\"#000000000000\" FullRevision=\"No\" ID=\"{}\" Mark=\"*\" Name=\"{}\" Style=\"\"/>", index + 1, escape(&set.name)))
        .collect();
    let revisions = if revisions.is_empty() { String::new() } else { format!("<Revisions ActiveSet=\"{}\" Location=\"7.75\" RevisionMode=\"No\" RevisionsShown=\"Active\" ShowAllMarks=\"No\" ShowAllSets=\"No\">{revisions}</Revisions>", script.revisions.len()) };
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?>\n<FinalDraft DocumentType=\"Script\" Template=\"No\" Version=\"1\">{title_page}<Content>{}</Content>{revisions}</FinalDraft>", output.join("\n"))
}
