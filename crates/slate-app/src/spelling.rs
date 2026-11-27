use spellbook::Dictionary;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// The spelling languages, as stored in a script and as shown. English (US) is built in; the rest are files in the `dictionaries` folder beside Slate.
pub const LANGUAGES: [(&str, &str); 6] = [("", "English (US)"), ("en_GB", "English (UK)"), ("es", "Spanish"), ("fr", "French"), ("de", "German"), ("tl", "Tagalog")];

/// Each language once asked for: `None` while it loads, or for good if it could not be read.
static DICTIONARIES: Mutex<Option<HashMap<String, Option<Arc<Dictionary>>>>> = Mutex::new(None);

fn folder() -> PathBuf {
    let beside = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|parent| parent.join("dictionaries")));
    beside.filter(|folder| folder.is_dir()).unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("dictionaries"))
}

fn read(language: &str) -> Result<Dictionary, String> {
    if language.is_empty() {
        return Dictionary::new(include_str!("../assets/en_US.aff"), include_str!("../assets/en_US.dic")).map_err(|error| error.to_string());
    }
    let file = |extension: &str| std::fs::read_to_string(folder().join(format!("{language}.{extension}"))).map_err(|error| format!("{language}.{extension}: {error}"));
    Dictionary::new(&file("aff")?, &file("dic")?).map_err(|error| format!("{language}: {error}"))
}

/// The dictionary for `language`, or `None` while it loads in the background.
pub fn dictionary(language: &str) -> Option<Arc<Dictionary>> {
    let mut all = DICTIONARIES.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let all = all.get_or_insert_with(HashMap::new);
    if let Some(found) = all.get(language) {
        return found.clone();
    }
    all.insert(language.to_string(), None);
    let language = language.to_string();
    std::thread::spawn(move || match read(&language) {
        Ok(dictionary) => {
            if let Some(all) = DICTIONARIES.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).as_mut() {
                all.insert(language, Some(Arc::new(dictionary)));
            }
        }
        Err(error) => crate::log::error(&format!("Spelling dictionary: {error}")),
    });
    None
}

pub fn load_in_background() {
    dictionary("");
}

fn word_character(character: char) -> bool {
    character.is_alphabetic() || character == '\'' || character == '’'
}

pub fn words(text: &str) -> Vec<(usize, usize)> {
    let characters: Vec<char> = text.chars().collect();
    let mut found = Vec::new();
    let mut start = 0;
    while start < characters.len() {
        if !word_character(characters[start]) {
            start += 1;
            continue;
        }
        let mut end = start;
        while end < characters.len() && (word_character(characters[end]) || characters[end].is_ascii_digit()) {
            end += 1;
        }
        let (mut first, mut last) = (start, end);
        while first < last && !characters[first].is_alphabetic() {
            first += 1;
        }
        while last > first && !characters[last - 1].is_alphabetic() {
            last -= 1;
        }
        if last > first {
            found.push((first, last));
        }
        start = end;
    }
    found
}

#[derive(Default)]
pub struct Speller {
    known: HashMap<String, bool>,
    extra: Vec<String>,
    language: String,
}

impl Speller {
    pub fn ready(language: &str) -> bool {
        dictionary(language).is_some()
    }

    pub fn wrong(&mut self, word: &str, extra: &[String], language: &str) -> bool {
        let Some(dictionary) = dictionary(language) else { return false };
        if extra != self.extra.as_slice() || language != self.language {
            self.extra = extra.to_vec();
            self.language = language.to_string();
            self.known.clear();
        }
        let plain = word.replace('’', "'");
        // Names and headings are typed in capitals, so words in capitals are left alone.
        if plain.chars().any(|character| character.is_ascii_digit()) || (plain.chars().count() > 1 && plain.chars().all(|character| !character.is_lowercase())) {
            return false;
        }
        if let Some(known) = self.known.get(&plain) {
            return !known;
        }
        let lower = plain.to_lowercase();
        let ok = dictionary.check(&plain) || self.extra.iter().any(|entry| entry.to_lowercase() == lower);
        self.known.insert(plain, ok);
        !ok
    }

    pub fn suggestions(word: &str, language: &str) -> Vec<String> {
        let Some(dictionary) = dictionary(language) else { return Vec::new() };
        let mut found = Vec::new();
        dictionary.suggest(&word.replace('’', "'"), &mut found);
        found.truncate(6);
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_skip_punctuation_and_keep_apostrophes() {
        let text = "\"It's late,\" she said—twice.";
        let found: Vec<String> = words(text).into_iter().map(|(from, to)| text.chars().skip(from).take(to - from).collect()).collect();
        assert_eq!(found, vec!["It's", "late", "she", "said", "twice"]);
    }

    #[test]
    fn misspellings_are_found_and_capitals_and_added_words_are_left_alone() {
        load_in_background();
        while !Speller::ready("") {
            std::thread::yield_now();
        }
        let mut speller = Speller::default();
        assert!(!speller.wrong("lighthouse", &[], ""));
        assert!(speller.wrong("lighthoose", &[], ""));
        assert!(!speller.wrong("ELLIS", &[], ""));
        assert!(!speller.wrong("Morrow", &["Morrow".to_string()], ""));
        assert!(Speller::suggestions("lighthoose", "").contains(&"lighthouse".to_string()));
    }

    #[test]
    fn every_language_loads_and_knows_its_own_words() {
        let samples = [("en_GB", "colour", "color"), ("es", "corazón", "corazon"), ("fr", "château", "chateau"), ("de", "Straße", "Strase"), ("tl", "salamat", "salamt")];
        let started = std::time::Instant::now();
        while !samples.iter().all(|(language, _, _)| Speller::ready(language)) {
            assert!(started.elapsed() < std::time::Duration::from_secs(60), "a dictionary did not load");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let mut speller = Speller::default();
        for (language, right, wrong) in samples {
            assert!(!speller.wrong(right, &[], language), "{language} {right}");
            assert!(speller.wrong(wrong, &[], language), "{language} {wrong}");
        }
        assert!(!speller.wrong("colour", &[], "en_GB") && speller.wrong("colour", &[], ""));
    }
}
