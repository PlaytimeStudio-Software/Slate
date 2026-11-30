use base64::Engine;
use eframe::egui;
use ed25519_dalek::{Signature, VerifyingKey};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub const DEFAULT_SOURCE: &str = "https://huddle.playtime.studio/updates/slt-umrlzz831574jlrfktlzi4fv/latest.json";
pub const EVERY: f64 = 3.0 * 3600.0;
// The same Ed25519 key that signs Forge3D's updates; the "slate-update" prefix keeps the two products' feeds apart.
const PUBLIC_KEY: &str = "MCowBQYDK2VwAyEA9NtbYeGOK5aM3hfK04iglPLW+/3cGjqqOFvua9lS4zU=";
const SPKI_PREFIX: [u8; 12] = [0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00];

#[derive(Clone, Copy, PartialEq)]
enum Platform {
    Windows,
    Linux,
}

const PLATFORM: Platform = if cfg!(windows) { Platform::Windows } else { Platform::Linux };

#[derive(Clone, Default, Deserialize)]
pub struct Release {
    pub version: String,
    file: String,
    #[serde(default)]
    size: u64,
    sha256: String,
    signature: String,
    #[serde(default)]
    pub notes: String,
    #[serde(skip)]
    location: String,
}

#[derive(Clone)]
pub enum State {
    Idle,
    Checking,
    Latest(String),
    Available(Release),
    Downloading(Release, f32),
    Ready(Release, PathBuf),
    Failed(String),
}

pub struct Updater {
    state: Arc<Mutex<State>>,
    pub quiet: bool,
    pub last_check: Option<f64>,
}

impl Default for Updater {
    fn default() -> Self {
        Self { state: Arc::new(Mutex::new(State::Idle)), quiet: true, last_check: None }
    }
}

fn parts(version: &str) -> Vec<u64> {
    version.trim().trim_start_matches(['v', 'V']).split(['.', '-', '+']).map(|part| part.parse().unwrap_or(0)).collect()
}

pub fn newer(candidate: &str, current: &str) -> bool {
    let (candidate, current) = (parts(candidate), parts(current));
    for index in 0..candidate.len().max(current.len()).max(3) {
        let (left, right) = (candidate.get(index).copied().unwrap_or(0), current.get(index).copied().unwrap_or(0));
        if left != right {
            return left > right;
        }
    }
    false
}

fn web(source: &str) -> bool {
    source.starts_with("https://") || source.starts_with("http://")
}

fn signed(release: &Release, public_key: &str) -> bool {
    let engine = base64::engine::general_purpose::STANDARD;
    let Ok(der) = engine.decode(public_key) else { return false };
    let Some(raw) = der.strip_prefix(&SPKI_PREFIX[..]).and_then(|raw| <[u8; 32]>::try_from(raw).ok()) else { return false };
    let Ok(key) = VerifyingKey::from_bytes(&raw) else { return false };
    let Some(signature) = engine.decode(&release.signature).ok().and_then(|bytes| Signature::from_slice(&bytes).ok()) else { return false };
    let text = format!("slate-update:1\n{}\n{}\n{}", release.version, release.file, release.sha256);
    key.verify_strict(text.as_bytes(), &signature).is_ok()
}

fn check(source: &str) -> Result<Release, String> {
    check_with(source, PUBLIC_KEY, PLATFORM)
}

// The Windows release fills the top of latest.json, as it did before there was a Linux one, and the Linux release sits under "linux".
fn check_with(source: &str, public_key: &str, platform: Platform) -> Result<Release, String> {
    let text = if web(source) {
        if !source.starts_with("https://") {
            return Err("The update address must start with https://, so the update cannot be changed on its way to you.".into());
        }
        let mut response = ureq::get(source).call().map_err(|error| format!("The update address could not be reached: {error}"))?;
        response.body_mut().read_to_string().map_err(|error| error.to_string())?
    } else {
        let path = Path::new(source);
        let file = if path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("json")) { path.to_path_buf() } else { path.join("latest.json") };
        fs::read_to_string(&file).map_err(|_| format!("No latest.json in {}", file.parent().unwrap_or(path).display()))?
    };
    let feed: serde_json::Value = serde_json::from_str(&text).map_err(|_| "The update source does not describe an update.".to_string())?;
    let entry = match platform {
        Platform::Windows => &feed,
        Platform::Linux => feed.get("linux").ok_or("The update source has no Linux version yet.")?,
    };
    let mut release = Release::deserialize(entry).map_err(|_| "The update source does not describe an update.".to_string())?;
    release.version = release.version.trim_start_matches(['v', 'V']).to_string();
    release.sha256 = release.sha256.trim_start_matches("sha256:").to_ascii_lowercase();
    let plain_name = !release.file.is_empty() && release.file.chars().all(|character| character.is_alphanumeric() || " ._()+-".contains(character));
    let installer = if platform == Platform::Windows { ".exe" } else { ".rpm" };
    if !plain_name || !release.file.to_ascii_lowercase().ends_with(installer) {
        return Err("The update source has no installer to download.".into());
    }
    if release.sha256.len() != 64 || !release.sha256.chars().all(|character| character.is_ascii_hexdigit()) {
        return Err("The update has no checksum, so it was refused.".into());
    }
    if !signed(&release, public_key) {
        return Err("The update is not signed by Playtime Studio, so it was refused.".into());
    }
    let names_the_feed = source.to_ascii_lowercase().ends_with(".json");
    release.location = if web(source) || names_the_feed {
        match source.rfind(['/', '\\']) {
            Some(end) => format!("{}{}", &source[..=end], release.file),
            None => release.file.clone(),
        }
    } else {
        Path::new(source).join(&release.file).to_string_lossy().into_owned()
    };
    Ok(release)
}

fn sha256_of(path: &Path) -> Result<String, String> {
    let mut file = fs::File::open(path).map_err(|error| error.to_string())?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 1 << 16];
    loop {
        let read = file.read(&mut buffer).map_err(|error| error.to_string())?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher.finalize().iter().map(|byte| format!("{byte:02x}")).collect())
}

fn download(release: &Release, progress: impl Fn(f32)) -> Result<PathBuf, String> {
    let directory = std::env::temp_dir().join("Slate updates");
    fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let destination = directory.join(&release.file);
    let (mut reader, total): (Box<dyn Read>, u64) = if web(&release.location) {
        let response = ureq::get(&release.location).call().map_err(|error| format!("The download failed: {error}"))?;
        let total = response.body().content_length().unwrap_or(release.size);
        (Box::new(response.into_body().into_reader()), total)
    } else {
        let file = fs::File::open(&release.location).map_err(|error| format!("The installer could not be read: {error}"))?;
        let total = file.metadata().map_or(release.size, |metadata| metadata.len());
        (Box::new(file), total)
    };
    let saved = (|| -> std::io::Result<()> {
        let mut output = fs::File::create(&destination)?;
        let mut buffer = vec![0; 1 << 16];
        let mut done = 0u64;
        loop {
            let read = reader.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            output.write_all(&buffer[..read])?;
            done += read as u64;
            if total > 0 {
                progress(done as f32 / total as f32);
            }
        }
        output.flush()
    })();
    if let Err(error) = saved {
        let _ = fs::remove_file(&destination);
        return Err(format!("The update could not be saved: {error}"));
    }
    if sha256_of(&destination)? != release.sha256 {
        let _ = fs::remove_file(&destination);
        return Err("The downloaded installer does not match its checksum, so it was deleted.".into());
    }
    Ok(destination)
}

#[cfg(windows)]
fn run_installer(path: &Path) -> std::io::Result<std::process::Child> {
    std::process::Command::new(path).spawn()
}

// Polkit asks for the password, dnf installs the package, and Slate opens again, updated or, if the password was refused, as it was.
#[cfg(not(windows))]
fn run_installer(path: &Path) -> std::io::Result<std::process::Child> {
    let slate = std::env::current_exe()?;
    std::process::Command::new("sh").args(["-c", r#"pkexec dnf install -y "$1"; exec "$2""#, "sh"]).arg(path).arg(slate).spawn()
}

impl Updater {
    pub fn state(&self) -> State {
        self.state.lock().expect("the update state lock is never poisoned").clone()
    }

    fn set(&self, state: State) {
        *self.state.lock().expect("the update state lock is never poisoned") = state;
    }

    pub fn busy(&self) -> bool {
        matches!(self.state(), State::Checking | State::Downloading(..))
    }

    pub fn check(&mut self, context: &egui::Context, source: &str, quiet: bool) {
        if self.busy() || matches!(self.state(), State::Ready(..)) {
            return;
        }
        self.quiet = quiet;
        self.last_check = Some(context.input(|input| input.time));
        self.set(State::Checking);
        let (state, context, source) = (self.state.clone(), context.clone(), source.trim().to_string());
        std::thread::spawn(move || {
            let result = match check(&source) {
                Ok(release) if newer(&release.version, env!("CARGO_PKG_VERSION")) => State::Available(release),
                Ok(release) => State::Latest(release.version),
                Err(error) => {
                    crate::log::error(&format!("Update check: {error}"));
                    State::Failed(error)
                }
            };
            *state.lock().expect("the update state lock is never poisoned") = result;
            context.request_repaint();
        });
    }

    pub fn download(&mut self, context: &egui::Context) {
        let State::Available(release) = self.state() else { return };
        self.quiet = false;
        self.set(State::Downloading(release.clone(), 0.0));
        let (state, context) = (self.state.clone(), context.clone());
        std::thread::spawn(move || {
            let report = |fraction: f32| {
                *state.lock().expect("the update state lock is never poisoned") = State::Downloading(release.clone(), fraction);
                context.request_repaint();
            };
            let result = match download(&release, report) {
                Ok(path) => State::Ready(release.clone(), path),
                Err(error) => {
                    crate::log::error(&format!("Update download: {error}"));
                    State::Failed(error)
                }
            };
            *state.lock().expect("the update state lock is never poisoned") = result;
            context.request_repaint();
        });
    }

    pub fn install(&mut self) -> bool {
        let State::Ready(release, path) = self.state() else { return false };
        let started = match sha256_of(&path) {
            Ok(sum) if sum == release.sha256 => run_installer(&path).map_err(|error| format!("The installer could not be started: {error}")),
            _ => Err("The downloaded installer changed after it was checked, so it was not run. Download the update again.".to_string()),
        };
        match started {
            Ok(_) => true,
            Err(error) => {
                crate::log::error(&format!("Update install: {error}"));
                self.set(State::Failed(error));
                false
            }
        }
    }

    pub fn dismiss(&mut self) {
        if !self.busy() && !matches!(self.state(), State::Ready(..)) {
            self.set(State::Idle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Made with Node's crypto.sign, as Forge3D's update-feed.cjs signs, from a throwaway key.
    const TEST_KEY: &str = "MCowBQYDK2VwAyEAzDoqPex9oCziwtR1uP7g4KAD2e3YaE+7IGnhD2MFv/4=";
    const TEST_SIGNATURE: &str = "J88zeOYzc+8k5i0D+GHrt73j+E4oBGJaHBD0qtmYropeod24j4IjB4Whh/CNfQWH+jhC8YMLKJv1Xyl0tW1ZDQ==";
    const TEST_LINUX_SIGNATURE: &str = "FYdMbIZzThIaxxZCaiWzMBbe5P95avjW1c4JKWekXkPga6Ja51hBPKZREerJ0N8Fc+yZg3G8SJjKzmsI2L+5CA==";

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("slate-feed-{name}-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn feed(sha256: &str) -> String {
        format!(r#"{{"version":"9.9.9","file":"Slate-Setup-9.9.9.exe","size":3,"sha256":"{sha256}","signature":"{TEST_SIGNATURE}","notes":"Fixes"}}"#)
    }

    #[test]
    fn compares_versions() {
        assert!(newer("1.0.2", "1.0.1"));
        assert!(newer("v1.1", "1.0.9"));
        assert!(newer("2.0.0", "1.10.0"));
        assert!(!newer("1.0.1", "1.0.1"));
        assert!(!newer("1.0.0", "1.0.1"));
    }

    #[test]
    fn accepts_a_feed_signed_like_forge3d() {
        let folder = folder("signed");
        fs::write(folder.join("latest.json"), feed(&"ab".repeat(32))).unwrap();
        let release = check_with(&folder.to_string_lossy(), TEST_KEY, Platform::Windows).unwrap();
        assert_eq!((release.version.as_str(), release.notes.as_str()), ("9.9.9", "Fixes"));
        assert_eq!(PathBuf::from(&release.location), folder.join("Slate-Setup-9.9.9.exe"));
        let dotted = folder.with_extension("v2");
        fs::create_dir_all(&dotted).unwrap();
        fs::write(dotted.join("latest.json"), feed(&"ab".repeat(32))).unwrap();
        assert_eq!(PathBuf::from(check_with(&dotted.to_string_lossy(), TEST_KEY, Platform::Windows).unwrap().location), dotted.join("Slate-Setup-9.9.9.exe"));
        fs::remove_dir_all(&dotted).unwrap();
        let tampered = feed(&"cd".repeat(32));
        fs::write(folder.join("latest.json"), tampered).unwrap();
        assert_eq!(check_with(&folder.join("latest.json").to_string_lossy(), TEST_KEY, Platform::Windows).err().unwrap(), "The update is not signed by Playtime Studio, so it was refused.");
        assert!(check(&folder.to_string_lossy()).is_err());
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn linux_reads_its_own_entry_and_windows_ignores_it() {
        let folder = folder("linux");
        let source = folder.to_string_lossy().into_owned();
        let sha256 = "ab".repeat(32);
        fs::write(folder.join("latest.json"), feed(&sha256)).unwrap();
        assert_eq!(check_with(&source, TEST_KEY, Platform::Linux).err().unwrap(), "The update source has no Linux version yet.");
        let linux = format!(r#"{{"version":"9.9.9","file":"slate-9.9.9-1.x86_64.rpm","size":3,"sha256":"{sha256}","signature":"{TEST_LINUX_SIGNATURE}","notes":"Fixes"}}"#);
        let both = format!(r#"{},"linux":{linux}}}"#, feed(&sha256).trim_end_matches('}'));
        fs::write(folder.join("latest.json"), &both).unwrap();
        assert_eq!(PathBuf::from(check_with(&source, TEST_KEY, Platform::Linux).unwrap().location), folder.join("slate-9.9.9-1.x86_64.rpm"));
        assert_eq!(PathBuf::from(check_with(&source, TEST_KEY, Platform::Windows).unwrap().location), folder.join("Slate-Setup-9.9.9.exe"));
        let swapped = both.replace(TEST_LINUX_SIGNATURE, TEST_SIGNATURE);
        fs::write(folder.join("latest.json"), swapped).unwrap();
        assert_eq!(check_with(&source, TEST_KEY, Platform::Linux).err().unwrap(), "The update is not signed by Playtime Studio, so it was refused.");
        let exe_for_linux = both.replace("slate-9.9.9-1.x86_64.rpm", "Slate-Setup-9.9.9.exe").replace(TEST_LINUX_SIGNATURE, TEST_SIGNATURE);
        fs::write(folder.join("latest.json"), exe_for_linux).unwrap();
        assert_eq!(check_with(&source, TEST_KEY, Platform::Linux).err().unwrap(), "The update source has no installer to download.");
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn refuses_a_feed_without_a_checksum() {
        let folder = folder("unsummed");
        fs::write(folder.join("latest.json"), r#"{"version":"9.9.9","file":"Slate-Setup-9.9.9.exe","sha256":"00","signature":""}"#).unwrap();
        assert_eq!(check_with(&folder.to_string_lossy(), PUBLIC_KEY, Platform::Windows).err().unwrap(), "The update has no checksum, so it was refused.");
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn downloads_only_a_matching_installer() {
        let folder = folder("download");
        fs::write(folder.join("Slate-Setup-9.9.9.exe"), b"abc").unwrap();
        let sum = sha256_of(&folder.join("Slate-Setup-9.9.9.exe")).unwrap();
        let mut release = Release { version: "9.9.9".into(), file: "Slate-Setup-9.9.9.exe".into(), size: 3, sha256: sum, location: folder.join("Slate-Setup-9.9.9.exe").to_string_lossy().into_owned(), ..Release::default() };
        let saved = download(&release, |_| {}).unwrap();
        assert_eq!(fs::read(&saved).unwrap(), b"abc");
        release.sha256 = "0".repeat(64);
        assert!(download(&release, |_| {}).is_err());
        assert!(!saved.exists());
        fs::remove_dir_all(&folder).unwrap();
    }
}
