use chrono::{DateTime, Utc};
use std::io::Write;
use std::path::Path;

/// A single session log entry (spec §11.10)
pub struct SessionEntry {
    pub timestamp: DateTime<Utc>,
    pub source: String,
    pub total_words: usize,
    pub words_read: usize,
    pub elapsed_seconds: f64,
    pub effective_wpm: f64,
}

/// Append a session entry to `path`.
/// Does nothing if `path` is None (logging disabled).
pub fn log_session(path: Option<&Path>, entry: &SessionEntry) {
    let path = match path {
        Some(p) => p,
        None => return,
    };

    let line = format!(
        "{}\t{}\t{}\t{}\t{:.1}\t{:.1}\n",
        entry.timestamp.to_rfc3339(),
        entry.source,
        entry.total_words,
        entry.words_read,
        entry.elapsed_seconds,
        entry.effective_wpm,
    );

    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = f.write_all(line.as_bytes());
    }
}
