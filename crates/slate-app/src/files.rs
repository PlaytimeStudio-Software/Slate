use serde::{Deserialize, Serialize};
use slate_core::paginate::plain_text;
use slate_core::{fdx, fountain, pdf, Script};
use std::fs;
use std::path::{Path, PathBuf};

const APP: &str = "Slate";

fn data_directory() -> Option<PathBuf> {
    let variable = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
    if cfg!(windows) {
        variable("APPDATA").map(|base| base.join(APP))
    } else if cfg!(target_os = "macos") {
        variable("HOME").map(|home| home.join("Library/Application Support").join(APP))
    } else {
        variable("XDG_DATA_HOME").or_else(|| variable("HOME").map(|home| home.join(".local/share"))).map(|base| base.join("slate"))
    }
}

fn data_file(name: &str) -> Option<PathBuf> {
    let directory = data_directory()?;
    fs::create_dir_all(&directory).ok()?;
    Some(directory.join(name))
}

fn load<T: for<'de> Deserialize<'de>>(name: &str) -> Option<T> {
    serde_json::from_str(&fs::read_to_string(data_file(name)?).ok()?).ok()
}

fn store<T: Serialize>(name: &str, value: &T) {
    if let (Some(path), Ok(text)) = (data_file(name), serde_json::to_string(value)) {
        let _ = fs::write(path, text);
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub dark: bool,
    pub navigator: bool,
    pub notes: bool,
    pub welcome: bool,
    pub zoom: f32,
    pub recent: Vec<PathBuf>,
    pub parentheses: bool,
    pub smart_quotes: bool,
    pub smart_dashes: bool,
    pub spelling: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { dark: false, navigator: true, notes: true, welcome: true, zoom: 1.0, recent: Vec::new(), parentheses: true, smart_quotes: false, smart_dashes: false, spelling: true }
    }
}

impl Settings {
    pub fn load() -> Self {
        load("settings.json").unwrap_or_default()
    }

    pub fn save(&self) {
        store("settings.json", self);
    }

    pub fn remember(&mut self, path: &Path) {
        self.recent.retain(|known| known != path);
        self.recent.insert(0, path.to_path_buf());
        self.recent.truncate(8);
    }
}

#[derive(Serialize, Deserialize)]
pub struct Session {
    pub script: Script,
    pub path: Option<PathBuf>,
    pub dirty: bool,
}

impl Session {
    pub fn load() -> Option<Self> {
        load::<Session>("session.json").filter(|session| !session.script.blocks.is_empty())
    }

    pub fn save(&self) {
        store("session.json", self);
    }
}

fn extension(path: &Path) -> String {
    path.extension().map(|extension| extension.to_string_lossy().to_lowercase()).unwrap_or_default()
}

pub fn read(path: &Path) -> Result<(Script, bool), String> {
    let name = path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    let source = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let (script, native) = match extension(path).as_str() {
        "slate" => (Script::from_json(&source)?, true),
        "fdx" => (fdx::parse(&source, &name)?, false),
        "fountain" | "spmd" | "txt" => (fountain::parse(&source, &name), false),
        _ => return Err("Choose a Slate, Final Draft, Fountain or plain text file.".to_string()),
    };
    if script.blocks.is_empty() {
        return Err("The file contains no screenplay paragraphs.".to_string());
    }
    Ok((script, native))
}

pub fn export(script: &Script, extension: &str) -> Vec<u8> {
    match extension {
        "fdx" => fdx::format(script).into_bytes(),
        "fountain" => fountain::format(script).into_bytes(),
        "pdf" => pdf::export(script),
        _ => plain_text(script).into_bytes(),
    }
}

fn file_name(title: &str) -> String {
    let cleaned: String = title.chars().filter(|character| !"<>:\"/\\|?*".contains(*character) && !character.is_control()).collect();
    let cleaned = cleaned.trim().trim_end_matches(['.', ' ']);
    if cleaned.is_empty() { "Screenplay".to_string() } else { cleaned.to_string() }
}

pub fn pick_open() -> Option<PathBuf> {
    rfd::FileDialog::new().add_filter("Scripts", &["slate", "fdx", "fountain", "spmd", "txt"]).pick_file()
}

pub fn pick_save(title: &str, label: &str, extension: &str) -> Option<PathBuf> {
    rfd::FileDialog::new().add_filter(label, &[extension]).set_file_name(format!("{}.{extension}", file_name(title))).save_file()
}
