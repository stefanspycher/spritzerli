use super::FormatConverter;
use anyhow::{Context, Result};

pub struct PdfConverter;

impl FormatConverter for PdfConverter {
    fn to_plain_text(&self, input: &[u8]) -> Result<String> {
        pdf_extract::extract_text_from_mem(input)
            .context("PDF text extraction failed – file may be image-only")
            .map_err(|e| {
                eprintln!("Warning: {e}");
                e
            })
    }
}
