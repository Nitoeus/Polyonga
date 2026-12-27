//! Technical details of problems. A program with a window has no console, so the editor
//! also writes them to a file.

use crate::paths::data_dir;
use std::fmt::Display;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_SIZE: u64 = 256 * 1024;

static FILE: Mutex<Option<File>> = Mutex::new(None);

pub fn file() -> PathBuf {
    data_dir().join("polyonga.log")
}

/// Writes to the log file from now on. A file that became too long starts again.
pub fn start() {
    let path = file();
    let is_long = path.metadata().is_ok_and(|m| m.len() > MAX_SIZE);
    let open = || {
        std::fs::create_dir_all(data_dir())?;
        OpenOptions::new().create(true).write(true).append(!is_long).truncate(is_long).open(&path)
    };
    match open() {
        Ok(file) => *FILE.lock().unwrap_or_else(PoisonError::into_inner) = Some(file),
        Err(e) => write(format!("could not open {}: {e}", path.display())),
    }
}

pub fn write(text: impl Display) {
    eprintln!("polyonga: {text}");
    if let Some(file) = &mut *FILE.lock().unwrap_or_else(PoisonError::into_inner) {
        let seconds = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        // There is no other place left to report that writing a report failed.
        let _ = writeln!(file, "{} {text}", timestamp(seconds));
    }
}

/// UTC date and time of a Unix time.
fn timestamp(seconds: u64) -> String {
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    // Counts from March 1st of the year 0, so that leap days come last.
    let days = days + 719_468;
    let (era, day_of_era) = (days / 146_097, days % 146_097);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 { shifted + 3 } else { shifted - 9 };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    format!("{year}-{month:02}-{day:02} {:02}:{:02}:{:02}", rest / 3600, rest / 60 % 60, rest % 60)
}

#[cfg(test)]
mod tests {
    use super::timestamp;

    #[test]
    fn dates_are_right() {
        assert_eq!(timestamp(0), "1970-01-01 00:00:00");
        assert_eq!(timestamp(951_782_399), "2000-02-28 23:59:59");
        assert_eq!(timestamp(951_782_400), "2000-02-29 00:00:00");
        assert_eq!(timestamp(1_798_329_600), "2026-12-27 00:00:00");
    }
}
