use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::sync::OnceLock;

// Text arrives as UTF-8 lines of "voice<TAB>words"; an empty voice means the Windows default.
const SPEAK: &str = "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; $default = $s.Voice.Name; $text = (New-Object IO.StreamReader([Console]::OpenStandardInput(), [Text.Encoding]::UTF8)).ReadToEnd(); foreach ($line in $text -split [char]10) { $part = $line -split [char]9, 2; if ($part.Count -lt 2) { continue }; $voice = if ($part[0]) { $part[0] } else { $default }; try { $s.SelectVoice($voice) } catch { $s.SelectVoice($default) }; $s.Speak($part[1]) }";

static VOICES: OnceLock<Vec<String>> = OnceLock::new();

fn powershell(script: &str) -> Command {
    let mut command = Command::new("powershell");
    command.args(["-NoProfile", "-NonInteractive", "-Command", script]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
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

#[cfg(not(windows))]
fn installed() -> Vec<String> {
    Vec::new()
}

/// The voices installed in Windows, once they have been read in the background; `None` until then.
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
        let mut child = powershell(SPEAK).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|_| "Windows speech could not be started.".to_string())?;
        if let Some(mut input) = child.stdin.take() {
            input.write_all(lines(parts).as_bytes()).map_err(|error| error.to_string())?;
        }
        self.child = Some(child);
        Ok(())
    }

    pub fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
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
}
