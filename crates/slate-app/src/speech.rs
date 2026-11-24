use std::io::Write;
use std::process::{Child, Command, Stdio};

#[derive(Default)]
pub struct Reader {
    child: Option<Child>,
}

fn commands() -> Vec<Command> {
    if cfg!(windows) {
        let mut command = Command::new("powershell");
        command.args(["-NoProfile", "-Command", "Add-Type -AssemblyName System.Speech; (New-Object System.Speech.Synthesis.SpeechSynthesizer).Speak([Console]::In.ReadToEnd())"]);
        vec![command]
    } else if cfg!(target_os = "macos") {
        vec![Command::new("say")]
    } else {
        let mut espeak_ng = Command::new("espeak-ng");
        espeak_ng.arg("--stdin");
        let mut espeak = Command::new("espeak");
        espeak.arg("--stdin");
        let mut dispatcher = Command::new("spd-say");
        dispatcher.args(["-e", "-w"]);
        vec![espeak_ng, espeak, dispatcher]
    }
}

impl Reader {
    pub fn speak(&mut self, text: &str) -> Result<(), String> {
        self.stop();
        for mut command in commands() {
            let Ok(mut child) = command.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else { continue };
            if let Some(mut input) = child.stdin.take() {
                input.write_all(text.as_bytes()).map_err(|error| error.to_string())?;
            }
            self.child = Some(child);
            return Ok(());
        }
        Err("No speech program was found on this computer.".to_string())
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
