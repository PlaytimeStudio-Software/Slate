use spellbook::Dictionary;
use std::collections::HashMap;
use std::sync::OnceLock;

static DICTIONARY: OnceLock<Dictionary> = OnceLock::new();

pub fn load_in_background() {
    std::thread::spawn(|| DICTIONARY.get_or_init(|| Dictionary::new(include_str!("../assets/en_US.aff"), include_str!("../assets/en_US.dic")).expect("the bundled dictionary parses")));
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
}

impl Speller {
    pub fn ready() -> bool {
        DICTIONARY.get().is_some()
    }

    pub fn wrong(&mut self, word: &str, extra: &[String]) -> bool {
        let Some(dictionary) = DICTIONARY.get() else { return false };
        if extra != self.extra.as_slice() {
            self.extra = extra.to_vec();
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

    pub fn suggestions(word: &str) -> Vec<String> {
        let Some(dictionary) = DICTIONARY.get() else { return Vec::new() };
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
        while !Speller::ready() {
            std::thread::yield_now();
        }
        let mut speller = Speller::default();
        assert!(!speller.wrong("lighthouse", &[]));
        assert!(speller.wrong("lighthoose", &[]));
        assert!(!speller.wrong("ELLIS", &[]));
        assert!(!speller.wrong("Morrow", &["Morrow".to_string()]));
        assert!(Speller::suggestions("lighthoose").contains(&"lighthouse".to_string()));
    }
}
