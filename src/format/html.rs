use super::FormatConverter;
use anyhow::{Context, Result};
use scraper::{Html, Selector};

pub struct HtmlConverter;

impl FormatConverter for HtmlConverter {
    fn to_plain_text(&self, input: &[u8]) -> Result<String> {
        let text = std::str::from_utf8(input).context("Invalid UTF-8 in HTML file")?;
        Ok(html_to_text(text))
    }
}

pub fn html_to_text(html: &str) -> String {
    let document = Html::parse_document(html);

    let remove_sel = Selector::parse("script, style, head").unwrap();
    let block_sel = Selector::parse(
        "p, div, h1, h2, h3, h4, h5, h6, li, blockquote, article, section, tr",
    )
    .unwrap();

    // Collect all text nodes that are not inside script/style
    let mut output = String::new();

    // Walk nodes using the tree
    for node in document.tree.nodes() {
        use scraper::node::Node;
        match node.value() {
            Node::Element(el) => {
                let name = el.name();
                if name == "script" || name == "style" || name == "head" {
                    continue;
                }
                if block_sel.matches(&scraper::ElementRef::wrap(node).unwrap_or_else(|| {
                    // fallback: won't match
                    document.root_element()
                })) {
                    if !output.ends_with("\n\n") && !output.is_empty() {
                        output.push_str("\n\n");
                    }
                }
            }
            Node::Text(text) => {
                // Check if any ancestor is script/style
                let in_skip = node
                    .ancestors()
                    .filter_map(|a| a.value().as_element())
                    .any(|el| matches!(el.name(), "script" | "style" | "head"));

                if !in_skip {
                    let s = text.trim();
                    if !s.is_empty() {
                        output.push_str(s);
                        output.push(' ');
                    }
                }
            }
            _ => {}
        }
    }

    let _ = remove_sel; // kept for documentation clarity

    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_script_and_style() {
        let out = html_to_text("<html><body><script>alert(1)</script><p>text</p></body></html>");
        assert!(out.contains("text"));
        assert!(!out.contains("alert"));
    }

    #[test]
    fn nested_tags_stripped() {
        let out = html_to_text("<div><p><b>text</b></p></div>");
        assert!(out.contains("text"));
    }
}
