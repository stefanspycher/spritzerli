use super::html::html_to_text;
use super::FormatConverter;
use anyhow::{Context, Result};

pub struct EpubConverter;

impl FormatConverter for EpubConverter {
    fn to_plain_text(&self, input: &[u8]) -> Result<String> {
        let cursor = std::io::Cursor::new(input);
        let mut doc = epub::doc::EpubDoc::from_reader(cursor)
            .context("Failed to parse EPUB file")?;

        let mut output = String::new();
        let spine_len = doc.spine.len();

        for i in 0..spine_len {
            doc.set_current_chapter(i);
            if let Some((content, _mime)) = doc.get_current() {
                let text = String::from_utf8_lossy(&content);
                let plain = html_to_text(&text);
                if !output.is_empty() {
                    output.push_str("\n\n");
                }
                output.push_str(&plain);
            }
        }

        Ok(output)
    }
}
