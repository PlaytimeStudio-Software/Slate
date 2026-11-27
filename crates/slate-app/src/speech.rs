use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::sync::OnceLock;

// Run with no console, so the streams are opened as UTF-8 directly instead of through [Console] encodings, which need one.
// Text arrives as UTF-8 lines of "voice<TAB>words"; an empty voice means the Windows default.
const SPEAK: &str = "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; $default = $s.Voice.Name; $text = (New-Object IO.StreamReader([Console]::OpenStandardInput(), [Text.Encoding]::UTF8)).ReadToEnd(); foreach ($line in $text -split [char]10) { $part = $line -split [char]9, 2; if ($part.Count -lt 2) { continue }; $voice = if ($part[0]) { $part[0] } else { $default }; try { $s.SelectVoice($voice) } catch { $s.SelectVoice($default) }; $s.Speak($part[1]) }";
const LIST: &str = "Add-Type -AssemblyName System.Speech; $out = New-Object IO.StreamWriter([Console]::OpenStandardOutput(), (New-Object Text.UTF8Encoding $false)); (New-Object System.Speech.Synthesis.SpeechSynthesizer).GetInstalledVoices() | Where-Object { $_.Enabled } | ForEach-Object { $out.WriteLine($_.VoiceInfo.Name) }; $out.Flush()";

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

/// The voices installed in Windows, once they have been read in the background; `None` until then.
pub fn voices(context: &eframe::egui::Context) -> Option<&'static [String]> {
    static STARTED: OnceLock<()> = OnceLock::new();
    if STARTED.set(()).is_ok() {
        let context = context.clone();
        std::thread::spawn(move || {
            let found = powershell(LIST).stdin(Stdio::null()).stderr(Stdio::null()).output().map(|output| String::from_utf8_lossy(&output.stdout).lines().map(str::trim).filter(|name| !name.is_empty()).map(String::from).collect()).unwrap_or_default();
            let _ = VOICES.set(found);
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
