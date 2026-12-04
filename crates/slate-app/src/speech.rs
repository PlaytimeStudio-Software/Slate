use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::sync::OnceLock;

// Text arrives as UTF-8 lines of "voice<TAB>words"; an empty voice means the system's default.
#[cfg(windows)]
const SPEAK: &str = "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; $default = $s.Voice.Name; $text = (New-Object IO.StreamReader([Console]::OpenStandardInput(), [Text.Encoding]::UTF8)).ReadToEnd(); foreach ($line in $text -split [char]10) { $part = $line -split [char]9, 2; if ($part.Count -lt 2) { continue }; $voice = if ($part[0]) { $part[0] } else { $default }; try { $s.SelectVoice($voice) } catch { $s.SelectVoice($default) }; $s.Speak($part[1]) }";

static VOICES: OnceLock<Vec<String>> = OnceLock::new();

// spd-say -w returns once the line has been spoken, so the lines are read in order.
#[cfg(not(windows))]
const SPEAK: &str = r#"tab=$(printf '\t'); while IFS= read -r line; do voice=${line%%"$tab"*}; words=${line#*"$tab"}; if [ -n "$voice" ]; then spd-say -w -y "$voice" -- "$words"; else spd-say -w -- "$words"; fi; done"#;

#[cfg(windows)]
fn speaker() -> Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut command = Command::new("powershell");
    command.args(["-NoProfile", "-NonInteractive", "-Command", SPEAK]);
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

#[cfg(not(windows))]
fn speaker() -> Command {
    let mut command = Command::new("sh");
    command.args(["-c", SPEAK]);
    command
}

/// The names Windows speech knows its installed voices by, read from the registry where it lists them.
#[cfg(windows)]
fn installed() -> Vec<String> {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::*;
    let wide = |text: &str| text.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    const TOKENS: &str = "SOFTWARE\\Microsoft\\Speech\\Voices\\Tokens";
    let mut names = Vec::new();
    unsafe {
        let mut tokens: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, wide(TOKENS).as_ptr(), 0, KEY_READ, &mut tokens) != ERROR_SUCCESS {
            crate::log::error("Listing voices: Windows has no list of speech voices.");
            return names;
        }
        for index in 0.. {
            let mut token = [0u16; 256];
            let mut length = token.len() as u32;
            if RegEnumKeyExW(tokens, index, token.as_mut_ptr(), &mut length, std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) != ERROR_SUCCESS {
                break;
            }
            let attributes = format!("{}\\Attributes", String::from_utf16_lossy(&token[..length as usize]));
            let mut name = [0u16; 256];
            let mut size = std::mem::size_of_val(&name) as u32;
            if RegGetValueW(tokens, wide(&attributes).as_ptr(), wide("Name").as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), name.as_mut_ptr().cast(), &mut size) == ERROR_SUCCESS {
                let name = String::from_utf16_lossy(&name[..(size as usize / 2).saturating_sub(1)]);
                if !name.is_empty() && !names.contains(&name) {
                    names.push(name);
                }
            }
        }
        RegCloseKey(tokens);
    }
    if names.is_empty() {
        crate::log::error("Listing voices: Windows lists no speech voices.");
    }
    names
}

/// The voices Speech Dispatcher lists for its default synthesizer.
#[cfg(not(windows))]
fn installed() -> Vec<String> {
    let language = std::env::var("LANG").unwrap_or_default().split('.').next().unwrap_or_default().replace('_', "-");
    let names = match Command::new("spd-say").arg("-L").output() {
        Ok(output) if output.status.success() => voice_names(&String::from_utf8_lossy(&output.stdout), &language),
        _ => Vec::new(),
    };
    if names.is_empty() {
        crate::log::error("Listing voices: Speech Dispatcher lists no voices.");
    }
    names
}

// spd-say -L prints a heading and then one voice a line as NAME LANGUAGE VARIANT; a name can hold spaces.
// espeak-ng lists about a hundred variants of every language, so only the desktop's own language keeps its variants.
#[cfg(not(windows))]
fn voice_names(listing: &str, language: &str) -> Vec<String> {
    let mut names = Vec::new();
    for line in listing.lines().skip(1) {
        let words: Vec<&str> = line.split_whitespace().collect();
        if words.len() < 3 {
            continue;
        }
        let (voice_language, variant) = (words[words.len() - 2], words[words.len() - 1]);
        let name = words[..words.len() - 2].join(" ");
        if (variant == "none" || voice_language.eq_ignore_ascii_case(language)) && !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// The installed voices, once they have been read in the background; `None` until then.
pub fn voices(context: &eframe::egui::Context) -> Option<&'static [String]> {
    static STARTED: OnceLock<()> = OnceLock::new();
    if STARTED.set(()).is_ok() {
        let context = context.clone();
        std::thread::spawn(move || {
            let _ = VOICES.set(installed());
            context.request_repaint();
        });
    }
    VOICES.get().map(Vec::as_slice)
}

pub fn lines(parts: &[(String, String)]) -> String {
    let clean = |text: &str| text.replace(['\t', '\n', '\r'], " ");
    parts.iter().map(|(voice, words)| format!("{}\t{}\n", clean(voice), clean(words))).collect()
}

#[derive(Default)]
pub struct Reader {
    child: Option<Child>,
}

impl Reader {
    pub fn speak(&mut self, parts: &[(String, String)]) -> Result<(), String> {
        self.stop();
        let failed = if cfg!(windows) { "Windows speech could not be started." } else { "Speech Dispatcher could not be started. Install speech-dispatcher-utils." };
        let mut child = speaker().stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|_| failed.to_string())?;
        if let Some(mut input) = child.stdin.take() {
            let payload = lines(parts).into_bytes();
            std::thread::spawn(move || {
                let _ = input.write_all(&payload);
            });
        }
        self.child = Some(child);
        Ok(())
    }

    pub fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let running = matches!(child.try_wait(), Ok(None));
            let _ = child.kill();
            let _ = child.wait();
            // The line being spoken belongs to Speech Dispatcher, not to the stopped loop, so it is cancelled there.
            if running && cfg!(not(windows)) {
                let _ = Command::new("spd-say").arg("-C").stdout(Stdio::null()).stderr(Stdio::null()).status();
            }
        }
    }

    pub fn speaking(&mut self) -> bool {
        match &mut self.child {
            Some(child) => matches!(child.try_wait(), Ok(None)),
            None => false,
        }
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn each_part_is_one_line_with_its_voice() {
        let parts = [(String::new(), "INT. HOUSE\tNIGHT".to_string()), ("Microsoft Zira Desktop".to_string(), "Run!\nNow.".to_string())];
        assert_eq!(super::lines(&parts), "\tINT. HOUSE NIGHT\nMicrosoft Zira Desktop\tRun! Now.\n");
    }

    #[cfg(not(windows))]
    #[test]
    fn reads_the_voice_names_from_speech_dispatcher() {
        let listing = "                NAME                LANGUAGE        VARIANT\n           Afrikaans                      af           none\n      Afrikaans+Adam                      af           Adam\n     English (America)          en-US           none\n English (America)+Alicia          en-US         Alicia\n           Afrikaans                      af           none\n";
        assert_eq!(super::voice_names(listing, "en-US"), ["Afrikaans", "English (America)", "English (America)+Alicia"]);
    }

    #[cfg(not(windows))]
    #[test]
    fn hands_each_line_to_spd_say_with_its_voice() {
        let folder = std::env::temp_dir().join(format!("slate-spd-say-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let log = folder.join("calls");
        let fake = folder.join("spd-say");
        std::fs::write(&fake, format!("#!/bin/sh\nprintf '%s|' \"$@\" >> '{}'\necho >> '{}'\n", log.display(), log.display())).unwrap();
        std::fs::set_permissions(&fake, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let path = format!("{}:{}", folder.display(), std::env::var("PATH").unwrap_or_default());
        let mut child = super::speaker().env("PATH", path).stdin(std::process::Stdio::piped()).spawn().unwrap();
        let parts = [(String::new(), "-INT. HOUSE".to_string()), ("English (Great Britain)".to_string(), "Run!".to_string())];
        std::io::Write::write_all(&mut child.stdin.take().unwrap(), super::lines(&parts).as_bytes()).unwrap();
        child.wait().unwrap();
        assert_eq!(std::fs::read_to_string(&log).unwrap(), "-w|--|-INT. HOUSE|\n-w|-y|English (Great Britain)|--|Run!|\n");
        std::fs::remove_dir_all(folder).unwrap();
    }
}
