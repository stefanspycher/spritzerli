use super::FormatConverter;
use anyhow::{Context, Result};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

pub struct MarkdownConverter;

impl FormatConverter for MarkdownConverter {
    fn to_plain_text(&self, input: &[u8]) -> Result<String> {
        let text = std::str::from_utf8(input).context("Invalid UTF-8 in Markdown file")?;

        let mut options = Options::empty();
        options.insert(Options::ENABLE_STRIKETHROUGH);

        let parser = Parser::new_ext(text, options);

        let mut output = String::with_capacity(text.len());
        let mut in_code_block = false;
        let mut skip_block = false;

        for event in parser {
            match event {
                // Fenced and indented code blocks — remove entirely (spec §11.1)
                Event::Start(Tag::CodeBlock(_)) => {
                    in_code_block = true;
                    skip_block = true;
                }
                Event::End(TagEnd::CodeBlock) => {
                    in_code_block = false;
                    skip_block = false;
                }

                // Inline code — preserve as plain text
                Event::Code(text) => {
                    if !skip_block {
                        output.push_str(&text);
                        output.push(' ');
                    }
                }

                // Text nodes
                Event::Text(text) => {
                    if !in_code_block && !skip_block {
                        output.push_str(&text);
                    }
                }

                // Soft breaks — single space
                Event::SoftBreak => {
                    if !skip_block {
                        output.push(' ');
                    }
                }

                // Hard breaks — newline
                Event::HardBreak => {
                    if !skip_block {
                        output.push('\n');
                    }
                }

                // Block-level endings — produce paragraph breaks
                Event::End(TagEnd::Paragraph)
                | Event::End(TagEnd::Heading(_))
                | Event::End(TagEnd::BlockQuote(_))
                | Event::End(TagEnd::Item)
                | Event::End(TagEnd::List(_)) => {
                    if !skip_block {
                        output.push_str("\n\n");
                    }
                }

                Event::Rule => {
                    if !skip_block {
                        output.push_str("\n\n");
                    }
                }

                _ => {}
            }
        }

        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn convert(s: &str) -> String {
        MarkdownConverter.to_plain_text(s.as_bytes()).unwrap()
    }

    #[test]
    fn heading_stripped() {
        let out = convert("# Title\nBody");
        assert!(out.contains("Title"));
        assert!(out.contains("Body"));
    }

    #[test]
    fn emphasis_stripped() {
        let out = convert("**bold** and *italic*");
        assert!(out.contains("bold"));
        assert!(out.contains("italic"));
        assert!(!out.contains("**"));
        assert!(!out.contains("*italic*"));
    }

    #[test]
    fn link_text_preserved() {
        let out = convert("[click](https://example.com)");
        assert!(out.contains("click"));
        assert!(!out.contains("https://example.com"));
    }

    #[test]
    fn fenced_code_block_removed() {
        let out = convert("prose\n\n```python\nprint('hi')\n```\n\nmore");
        assert!(out.contains("prose"));
        assert!(out.contains("more"));
        assert!(!out.contains("print"));
    }

    #[test]
    fn inline_code_preserved() {
        let out = convert("use the `transform` function");
        assert!(out.contains("transform"));
    }
}
