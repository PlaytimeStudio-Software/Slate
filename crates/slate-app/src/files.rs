use serde::{Deserialize, Serialize};
use slate_core::paginate::plain_text;
use slate_core::{fdx, fountain, pdf, pdf_import, rtf, Script};
use std::time::{SystemTime, UNIX_EPOCH};
use std::fs;
use std::path::{Path, PathBuf};

const APP: &str = "Slate";

// Tests run without one, so they never read or overwrite the settings and draft of a copy of Slate in use.
pub fn data_directory() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    let present = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
    let base = if cfg!(windows) { present("APPDATA")? } else { present("XDG_DATA_HOME").or_else(|| present("HOME").map(|home| home.join(".local/share")))? };
    Some(base.join(APP))
}

fn data_file(name: &str) -> Option<PathBuf> {
    let directory = data_directory()?;
    fs::create_dir_all(&directory).ok()?;
    Some(directory.join(name))
}

fn load<T: for<'de> Deserialize<'de>>(name: &str) -> Option<T> {
    serde_json::from_str(&fs::read_to_string(data_file(name)?).ok()?).ok()
}

/// Writes to a sibling temporary file, flushes it to disk, and renames it over `path` so a crash or power cut mid-write cannot truncate the target file.
pub fn write_atomic(path: &Path, bytes: impl AsRef<[u8]>) -> std::io::Result<()> {
    use std::io::Write;
    let mut name = path.as_os_str().to_os_string();
    name.push(format!(".{}.part", std::process::id()));
    let partial = PathBuf::from(name);
    let mut file = fs::File::create(&partial)?;
    if let Err(error) = file.write_all(bytes.as_ref()).and_then(|()| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(&partial);
        return Err(error);
    }
    drop(file);
    if let Err(error) = fs::rename(&partial, path) {
        let _ = fs::remove_file(&partial);
        return Err(error);
    }
    Ok(())
}

fn store<T: Serialize>(name: &str, value: &T) {
    if let (Some(path), Ok(text)) = (data_file(name), serde_json::to_string(value)) {
        let _ = write_atomic(&path, text);
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub appearance: Appearance,
    pub accent: usize,
    pub interface_size: f32,
    pub navigator: bool,
    pub notes: bool,
    pub welcome: bool,
    pub zoom: f32,
    pub recent: Vec<PathBuf>,
    pub parentheses: bool,
    pub smart_quotes: bool,
    pub smart_dashes: bool,
    pub spelling: bool,
    pub typewriter: bool,
    pub show_deleted: bool,
    pub narrator_voice: String,
    pub words: Vec<String>,
    pub live_name: String,
    pub live_address: String,
    pub update_source: String,
    pub update_auto: bool,
    pub update_skipped: String,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Appearance {
    Light,
    Dark,
    System,
}

impl Default for Settings {
    fn default() -> Self {
        Self { appearance: Appearance::System, accent: 0, interface_size: 1.0, navigator: true, notes: true, welcome: true, zoom: 1.0, recent: Vec::new(), parentheses: true, smart_quotes: false, smart_dashes: false, spelling: true, typewriter: false, show_deleted: true, narrator_voice: String::new(), words: Vec::new(), live_name: std::env::var(if cfg!(windows) { "USERNAME" } else { "USER" }).unwrap_or_default(), live_address: String::new(), update_source: crate::update::DEFAULT_SOURCE.to_string(), update_auto: true, update_skipped: String::new() }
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

/// Keeps the draft on disk from a thread of its own, so a long script never makes typing wait for the disk.
pub struct DraftSaver {
    drafts: Option<std::sync::mpsc::Sender<Session>>,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl Default for DraftSaver {
    fn default() -> Self {
        let (drafts, waiting) = std::sync::mpsc::channel::<Session>();
        let worker = std::thread::spawn(move || {
            while let Ok(mut draft) = waiting.recv() {
                while let Ok(newer) = waiting.try_recv() {
                    draft = newer;
                }
                draft.save();
            }
        });
        Self { drafts: Some(drafts), worker: Some(worker) }
    }
}

impl DraftSaver {
    pub fn keep(&self, draft: Session) {
        if let Some(drafts) = &self.drafts {
            let _ = drafts.send(draft);
        }
    }

    /// Keeps the last draft and waits until it is on disk, for when Slate closes.
    pub fn finish(&mut self, draft: Session) {
        self.keep(draft);
        self.drafts = None;
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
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
    if extension(path) == "pdf" {
        let bytes = fs::read(path).map_err(|error| error.to_string())?;
        return Ok((pdf_import::parse(&bytes, &name)?, false));
    }
    let source = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let (script, native) = match extension(path).as_str() {
        "slate" => (Script::from_json(&source)?, true),
        "fdx" => (fdx::parse(&source, &name)?, false),
        "fountain" | "spmd" | "txt" => (fountain::parse(&source, &name), false),
        _ => return Err("Choose a Slate, Final Draft, Fountain, plain text or PDF file.".to_string()),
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
        "rtf" => rtf::export(script).into_bytes(),
        _ => plain_text(script).into_bytes(),
    }
}

fn file_name(title: &str) -> String {
    let cleaned: String = title.chars().filter(|character| !"<>:\"/\\|?*".contains(*character) && !character.is_control()).collect();
    let cleaned = cleaned.trim().trim_end_matches(['.', ' ']);
    if cleaned.is_empty() { "Screenplay".to_string() } else { cleaned.to_string() }
}

pub fn pick_open() -> Option<PathBuf> {
    rfd::FileDialog::new().add_filter("Scripts", &["slate", "fdx", "fountain", "spmd", "txt", "pdf"]).pick_file()
}

pub fn pick_save(title: &str, label: &str, extension: &str) -> Option<PathBuf> {
    rfd::FileDialog::new().add_filter(label, &[extension]).set_file_name(format!("{}.{extension}", file_name(title))).save_file()
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs())
}

fn versions_directory(key: &str) -> Option<PathBuf> {
    let directory = data_directory()?.join("versions").join(file_name(key));
    fs::create_dir_all(&directory).ok()?;
    Some(directory)
}

const KEPT_VERSIONS: usize = 40;

pub fn snapshot(script: &Script, key: &str) {
    let Some(directory) = versions_directory(key) else { return };
    let _ = fs::write(directory.join(format!("{}.slate", now())), script.to_json());
    for (_, stale) in versions(key).into_iter().skip(KEPT_VERSIONS) {
        let _ = fs::remove_file(stale);
    }
}

pub fn versions(key: &str) -> Vec<(u64, PathBuf)> {
    let Some(directory) = versions_directory(key) else { return Vec::new() };
    let mut found: Vec<(u64, PathBuf)> = fs::read_dir(directory)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| Some((entry.path().file_stem()?.to_str()?.parse().ok()?, entry.path())))
        .collect();
    found.sort_by_key(|(saved, _)| std::cmp::Reverse(*saved));
    found
}

pub fn age(seconds: u64) -> String {
    let elapsed = now().saturating_sub(seconds);
    let (amount, unit) = match elapsed {
        0..60 => return "Just now".to_string(),
        60..3600 => (elapsed / 60, "minute"),
        3600..86400 => (elapsed / 3600, "hour"),
        _ => (elapsed / 86400, "day"),
    };
    format!("{amount} {unit}{} ago", if amount == 1 { "" } else { "s" })
}

pub fn open_pdf(name: &str, bytes: &[u8]) -> Result<(), String> {
    let path = std::env::temp_dir().join(format!("{}.pdf", file_name(name)));
    fs::write(&path, bytes).map_err(|error| error.to_string())?;
    open::that_detached(&path).map_err(|error| error.to_string())
}
