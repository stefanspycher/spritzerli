use super::FormatConverter;
use anyhow::{Context, Result};

pub struct PlainConverter;

impl FormatConverter for PlainConverter {
    fn to_plain_text(&self, input: &[u8]) -> Result<String> {
        // Reject obvious binary (non-UTF-8)
        std::str::from_utf8(input)
            .context("File contains invalid UTF-8 – is this a binary file?")
            .map(|s| s.to_owned())
    }
}
