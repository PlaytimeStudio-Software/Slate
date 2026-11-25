use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

const LIMIT: u64 = 1 << 20;

pub fn folder() -> Option<PathBuf> {
    let folder = crate::files::data_directory()?.join("logs");
    fs::create_dir_all(&folder).ok()?;
    Some(folder)
}

fn stamp(seconds: u64) -> String {
    let days = (seconds / 86400) as i64;
    let era = (days + 719_468).div_euclid(146_097);
    let day_of_era = (days + 719_468).rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 { shifted_month + 3 } else { shifted_month - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    let time = seconds % 86400;
    format!("{year}-{month:02}-{day:02} {:02}:{:02}:{:02} UTC", time / 3600, time / 60 % 60, time % 60)
}

pub fn error(message: &str) {
    let Some(path) = folder().map(|folder| folder.join("errors.log")) else { return };
    if fs::metadata(&path).is_ok_and(|metadata| metadata.len() > LIMIT) {
        let _ = fs::rename(&path, path.with_extension("old.log"));
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "[{}] Slate {}: {message}", stamp(crate::files::now()), env!("CARGO_PKG_VERSION"));
    }
}

pub fn catch_panics() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let backtrace = std::backtrace::Backtrace::force_capture();
        error(&format!("Crash: {info}\n{backtrace}"));
        previous(info);
    }));
}

#[cfg(test)]
mod tests {
    #[test]
    fn stamps_in_utc() {
        assert_eq!(super::stamp(0), "1970-01-01 00:00:00 UTC");
        assert_eq!(super::stamp(1_795_574_096), "2026-11-25 02:34:56 UTC");
    }
}
