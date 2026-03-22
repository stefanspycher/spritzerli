use chrono::Utc;
use dirs::home_dir;
use std::path::PathBuf;

/// Return the path to `~/.spritzerli_history`.
fn history_path() -> Option<PathBuf> {
    home_dir().map(|h| h.join(".spritzerli_history"))
}

/// Load the most-recently-saved word index for `content_hash`.
/// Returns None if not found or if the history file does not exist.
pub fn load_position(content_hash: &str) -> Option<usize> {
    let path = history_path()?;
    let content = std::fs::read_to_string(&path).ok()?;

    // Scan for the last matching line (most recent wins)
    let mut result: Option<usize> = None;
    for line in content.lines() {
        let mut parts = line.splitn(4, '\t');
        let hash = parts.next()?;
        let idx_str = parts.next()?;
        if hash == content_hash {
            if let Ok(idx) = idx_str.parse::<usize>() {
                result = Some(idx);
            }
        }
    }
    result
}

/// Append a position entry to `~/.spritzerli_history`.
/// Does nothing if `content_hash` is None (stdin sessions).
pub fn save_position(content_hash: &str, word_index: usize, file_path: &str) {
    let path = match history_path() {
        Some(p) => p,
        None => return,
    };
    let timestamp = Utc::now().to_rfc3339();
    let line = format!("{content_hash}\t{word_index}\t{timestamp}\t{file_path}\n");
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = f.write_all(line.as_bytes());
    }
}
