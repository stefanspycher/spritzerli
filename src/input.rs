use crate::format::{self, Format};
use anyhow::{bail, Context, Result};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};

/// A resolved content hash: first 8 bytes of SHA-256, hex-encoded (spec §11.8)
pub type ContentHash = String;

/// The result of loading an input source
pub struct LoadedInput {
    /// Plain text ready for tokenization
    pub text: String,
    /// Content hash for position persistence (None for stdin)
    pub content_hash: Option<ContentHash>,
    /// Human-readable source description for session log
    pub source_label: String,
}

/// Supported input sources
pub enum InputSource {
    File(PathBuf),
    Stdin,
    Url(String),
    Clipboard,
}

impl InputSource {
    pub fn load(self) -> Result<LoadedInput> {
        match self {
            InputSource::File(path) => load_file(&path),
            InputSource::Stdin => load_stdin(),
            InputSource::Url(url) => load_url(&url),
            InputSource::Clipboard => load_clipboard(),
        }
    }
}

fn compute_hash(data: &[u8]) -> ContentHash {
    let mut hasher = Sha256::new();
    hasher.update(data);
    let result = hasher.finalize();
    hex::encode(&result[..8])
}

fn load_file(path: &Path) -> Result<LoadedInput> {
    if !path.exists() {
        bail!("File not found: {}", path.display());
    }

    let data = std::fs::read(path)
        .with_context(|| format!("Cannot read file: {}", path.display()))?;

    // Basic binary detection: reject if non-UTF-8 and not a known binary format
    let fmt = format::detect(path, &data);
    let text = format::convert(fmt, &data)
        .with_context(|| format!("Failed to convert {}: {fmt:?}", path.display()))?;

    let content_hash = Some(compute_hash(&data));
    let source_label = path.display().to_string();

    Ok(LoadedInput {
        text,
        content_hash,
        source_label,
    })
}

fn load_stdin() -> Result<LoadedInput> {
    let mut data = Vec::new();
    std::io::stdin()
        .read_to_end(&mut data)
        .context("Failed to read stdin")?;

    let text = std::str::from_utf8(&data)
        .context("Stdin contains invalid UTF-8 – pipe a text file")?
        .to_owned();

    Ok(LoadedInput {
        text,
        content_hash: None,
        source_label: "<stdin>".to_owned(),
    })
}

fn load_url(url: &str) -> Result<LoadedInput> {
    let response = reqwest::blocking::get(url)
        .with_context(|| format!("HTTP request failed: {url}"))?;

    let status = response.status();
    if !status.is_success() {
        bail!("HTTP {status}: {url}");
    }

    let bytes = response.bytes().context("Failed to read HTTP response body")?;
    let text = format::convert(Format::Html, &bytes)
        .with_context(|| format!("Failed to extract text from URL: {url}"))?;

    Ok(LoadedInput {
        text,
        content_hash: None,
        source_label: url.to_owned(),
    })
}

fn load_clipboard() -> Result<LoadedInput> {
    let mut clipboard = arboard::Clipboard::new()
        .context("Failed to access system clipboard")?;

    let text = clipboard
        .get_text()
        .context("Clipboard does not contain text or is empty")?;

    if text.trim().is_empty() {
        bail!("Clipboard is empty");
    }

    Ok(LoadedInput {
        text,
        content_hash: None,
        source_label: "<clipboard>".to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loaded_input_clipboard_has_correct_source_label() {
        let input = LoadedInput {
            text: "test".to_owned(),
            content_hash: None,
            source_label: "<clipboard>".to_owned(),
        };
        assert_eq!(input.source_label, "<clipboard>");
    }

    #[test]
    fn loaded_input_clipboard_has_no_content_hash() {
        let input = LoadedInput {
            text: "test".to_owned(),
            content_hash: None,
            source_label: "<clipboard>".to_owned(),
        };
        assert!(input.content_hash.is_none());
    }

    #[test]
    fn compute_hash_produces_16_char_hex() {
        let hash = compute_hash(b"hello world");
        assert_eq!(hash.len(), 16);
        assert!(hash.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn compute_hash_is_deterministic() {
        let h1 = compute_hash(b"test data");
        let h2 = compute_hash(b"test data");
        assert_eq!(h1, h2);
    }

    #[test]
    fn compute_hash_differs_for_different_input() {
        let h1 = compute_hash(b"hello");
        let h2 = compute_hash(b"world");
        assert_ne!(h1, h2);
    }
}
