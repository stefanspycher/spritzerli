use anyhow::Result;
use std::path::Path;

pub mod epub;
pub mod html;
pub mod markdown;
pub mod pdf;
pub mod plain;

/// All format converters implement this trait.
pub trait FormatConverter {
    fn to_plain_text(&self, input: &[u8]) -> Result<String>;
}

/// Detected input format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    PlainText,
    Markdown,
    Html,
    Epub,
    Pdf,
}

/// Detect format from file extension; fallback to content sniffing.
pub fn detect(path: &Path, data: &[u8]) -> Format {
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        match ext.to_lowercase().as_str() {
            "txt" => return Format::PlainText,
            "md" | "markdown" => return Format::Markdown,
            "html" | "htm" => return Format::Html,
            "epub" => return Format::Epub,
            "pdf" => return Format::Pdf,
            _ => {}
        }
    }
    // Content sniffing
    if data.starts_with(b"%PDF") {
        return Format::Pdf;
    }
    if data.starts_with(b"PK") {
        // ZIP archive → probably EPUB
        return Format::Epub;
    }
    Format::PlainText
}

/// Convert the given bytes to plain text using the specified format.
pub fn convert(format: Format, data: &[u8]) -> Result<String> {
    match format {
        Format::PlainText => plain::PlainConverter.to_plain_text(data),
        Format::Markdown => markdown::MarkdownConverter.to_plain_text(data),
        Format::Html => html::HtmlConverter.to_plain_text(data),
        Format::Epub => epub::EpubConverter.to_plain_text(data),
        Format::Pdf => pdf::PdfConverter.to_plain_text(data),
    }
}
