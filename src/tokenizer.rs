/// Trailing punctuation classification (spec §2.5)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Punctuation {
    #[default]
    None,
    Period,
    Exclamation,
    Question,
    Comma,
    Semicolon,
    Colon,
    Quote,
    EmDash,
    Ellipsis,
}

impl Punctuation {
    /// Additive punctuation delay in milliseconds (spec §2.5)
    pub fn delay_ms(self) -> u64 {
        match self {
            Punctuation::None => 0,
            Punctuation::Period => 400,
            Punctuation::Exclamation => 400,
            Punctuation::Question => 400,
            Punctuation::Comma => 175,
            Punctuation::Semicolon => 225,
            Punctuation::Colon => 225,
            Punctuation::Quote => 50,
            Punctuation::EmDash => 150,
            Punctuation::Ellipsis => 350,
        }
    }

    /// Return the punctuation with the larger delay.
    pub fn max_delay(self, other: Punctuation) -> Punctuation {
        if other.delay_ms() > self.delay_ms() {
            other
        } else {
            self
        }
    }
}

/// A single display unit produced by the tokenizer (spec §3.1)
#[derive(Debug, Clone)]
pub struct Token {
    /// Verbatim text including all punctuation
    pub display: String,
    /// Lowercase stem for frequency lookup (no leading/trailing punct)
    pub clean: String,
    /// Character count per spec §2.7 (alpha + digit + hyphen + apostrophe)
    pub length: usize,
    /// Trailing punctuation classification
    pub trailing_punct: Punctuation,
    /// True if a paragraph break follows this token
    pub has_paragraph_break_after: bool,
    /// True if this token begins a new paragraph
    pub is_paragraph_start: bool,
    /// True if this token begins a new sentence
    pub is_sentence_start: bool,
    /// 0-based index of the sentence this token belongs to
    pub sentence_index: usize,
    /// 0-based index of the paragraph this token belongs to
    pub paragraph_index: usize,
}

/// Known abbreviations that should not trigger a sentence boundary (spec §11.5)
const ABBREVIATIONS: &[&str] = &[
    "mr", "mrs", "ms", "dr", "prof", "sr", "jr", "vs", "etc", "approx", "dept", "est", "vol",
    "gen", "gov", "sgt", "cpl", "pvt", "lt", "col", "st",
];

fn is_abbreviation(clean: &str) -> bool {
    ABBREVIATIONS.contains(&clean)
}

/// Returns true if `ch` is a leading punctuation character.
fn is_leading_punct(ch: char) -> bool {
    matches!(
        ch,
        '"' | '\'' | '\u{201C}' | '\u{2018}' | '(' | '[' | '{' | '<' | '«' | '`'
    )
}

/// Returns true if `ch` is a trailing punctuation character.
fn is_trailing_punct(ch: char) -> bool {
    matches!(
        ch,
        '.' | ',' | '!' | '?' | ';' | ':' | '"' | '\'' | '\u{201D}' | '\u{2019}' | ')' | ']'
            | '}' | '>' | '»' | '-'
    )
}

/// Returns true if `ch` counts toward the word length (spec §2.7).
fn is_length_char(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch.is_ascii_digit() || ch == '-' || ch == '\''
}

/// Detect trailing punctuation type from the trailing characters of a raw token.
/// Returns the classification with the largest delta_P when multiple trailing chars.
fn classify_trailing(raw: &str) -> Punctuation {
    // Handle ellipsis first (three or more dots)
    if raw.ends_with("...") {
        return Punctuation::Ellipsis;
    }
    // Em-dash
    if raw.ends_with("--") {
        return Punctuation::EmDash;
    }

    let mut best = Punctuation::None;
    for ch in raw.chars().rev() {
        if !is_trailing_punct(ch) {
            break;
        }
        let p = match ch {
            '.' => Punctuation::Period,
            '!' => Punctuation::Exclamation,
            '?' => Punctuation::Question,
            ',' => Punctuation::Comma,
            ';' => Punctuation::Semicolon,
            ':' => Punctuation::Colon,
            '"' | '\'' | '\u{201D}' | '\u{2019}' => Punctuation::Quote,
            '-' => Punctuation::EmDash,
            _ => Punctuation::None,
        };
        best = best.max_delay(p);
    }
    best
}

/// Strip leading and trailing punctuation from a raw word and return the
/// lowercase clean form.
fn clean_word(raw: &str) -> String {
    // Trim leading punct
    let trimmed = raw.trim_start_matches(is_leading_punct);

    // Handle ellipsis at end (don't double-strip)
    let trimmed = if trimmed.ends_with("...") {
        trimmed.trim_end_matches('.')
    } else if trimmed.ends_with("--") {
        trimmed.trim_end_matches('-')
    } else {
        trimmed.trim_end_matches(is_trailing_punct)
    };

    // For numeric literals like "3.14" the period is internal, not trailing.
    // We already stripped trailing punct above; for "3.14" nothing is stripped.
    trimmed.to_lowercase()
}

/// Count the word length per spec §2.7.
fn word_length(clean: &str) -> usize {
    clean.chars().filter(|&c| is_length_char(c)).count()
}

/// Check whether the clean form is "all punctuation" (empty after stripping).
fn is_empty_token(clean: &str) -> bool {
    clean.chars().all(|c| !c.is_alphanumeric() && c != '-' && c != '\'')
}

/// Determine if the period in a numeric literal is internal.
/// Pattern: one-or-more digits, dot, one-or-more digits.
fn numeric_period_is_internal(raw: &str) -> bool {
    let re_like: &str = raw;
    // Simple state machine: digits . digits
    let bytes = re_like.as_bytes();
    let n = bytes.len();
    if n < 3 {
        return false;
    }
    // Find a dot somewhere in the middle
    for i in 1..n - 1 {
        if bytes[i] == b'.' {
            let before = &re_like[..i];
            let after = &re_like[i + 1..];
            if before.chars().all(|c| c.is_ascii_digit())
                && after.chars().all(|c| c.is_ascii_digit())
            {
                return true;
            }
        }
    }
    false
}

/// Tokenize raw text into a `Vec<Token>` plus auxiliary index vectors.
///
/// Returns `(tokens, sentence_starts, paragraph_starts)`.
pub fn tokenize(text: &str) -> (Vec<Token>, Vec<usize>, Vec<usize>) {
    // Split into "chunks" separated by paragraph breaks (two or more newlines).
    // Single newlines are treated as whitespace.
    let paragraphs: Vec<&str> = split_paragraphs(text);

    let mut tokens: Vec<Token> = Vec::new();
    let mut sentence_starts: Vec<usize> = Vec::new();
    let mut paragraph_starts: Vec<usize> = Vec::new();

    let mut sentence_index = 0usize;

    for (para_idx, paragraph) in paragraphs.iter().enumerate() {
        let words: Vec<&str> = paragraph
            .split_whitespace()
            .filter(|s| !s.is_empty())
            .collect();

        let para_start_token = tokens.len();
        let mut para_tokens: Vec<Token> = Vec::new();

        for raw in &words {
            // Check for numeric literal with internal period
            let adjusted_raw = if numeric_period_is_internal(raw) {
                // Treat as-is — the period is internal, not trailing
                *raw
            } else {
                *raw
            };

            let clean = clean_word(adjusted_raw);

            if is_empty_token(&clean) {
                // All-punctuation token: merge into preceding token's trailing punct
                if let Some(last) = para_tokens.last_mut() {
                    let extra = classify_trailing(adjusted_raw);
                    last.trailing_punct = last.trailing_punct.max_delay(extra);
                    // Check for paragraph/ellipsis special cases
                    if adjusted_raw.ends_with("...") {
                        last.trailing_punct = last.trailing_punct.max_delay(Punctuation::Ellipsis);
                    }
                }
                continue;
            }

            let trailing = if numeric_period_is_internal(adjusted_raw) {
                // Check if there's a trailing period AFTER the decimal literal
                // e.g., "3.14." — the last char is a trailing period
                let last_char = adjusted_raw.chars().last().unwrap_or(' ');
                if last_char == '.' {
                    // Check if removing the last char gives a numeric literal
                    let without_last = &adjusted_raw[..adjusted_raw.len() - 1];
                    if numeric_period_is_internal(without_last) {
                        Punctuation::Period
                    } else {
                        Punctuation::None
                    }
                } else {
                    Punctuation::None
                }
            } else {
                classify_trailing(adjusted_raw)
            };

            let length = word_length(&clean);

            para_tokens.push(Token {
                display: adjusted_raw.to_string(),
                clean,
                length,
                trailing_punct: trailing,
                has_paragraph_break_after: false,
                is_paragraph_start: false,
                is_sentence_start: false,
                sentence_index: 0,
                paragraph_index: para_idx,
            });
        }

        if para_tokens.is_empty() {
            continue;
        }

        // Mark paragraph start
        para_tokens[0].is_paragraph_start = true;
        // Mark paragraph break after last token of previous paragraph
        if !tokens.is_empty() {
            if let Some(last) = tokens.last_mut() {
                last.has_paragraph_break_after = true;
            }
        }

        tokens.extend(para_tokens);
        paragraph_starts.push(para_start_token);
    }

    // --- Sentence boundary detection (spec §11.5) ---
    // Build sentence_starts and assign sentence_index to each token.
    // A sentence boundary: token with trailing punct `.` `!` `?`
    // followed by a token that starts with uppercase OR is a paragraph start.
    // Abbreviations on trailing `.` are excluded.
    if !tokens.is_empty() {
        // Ensure we start a sentence at token 0
        sentence_starts.push(0);
        tokens[0].is_sentence_start = true;
        tokens[0].sentence_index = 0;
        sentence_index = 0;
    }

    let n = tokens.len();
    let mut i = 0;
    while i < n {
        let is_boundary = match tokens[i].trailing_punct {
            Punctuation::Period => {
                // Abbreviation exclusion: only applies to Period
                !is_abbreviation(&tokens[i].clean)
            }
            Punctuation::Exclamation | Punctuation::Question => true,
            _ => false,
        };

        if is_boundary && i + 1 < n {
            let next = &tokens[i + 1];
            let triggers = next.is_paragraph_start
                || next
                    .display
                    .chars()
                    .next()
                    .map(|c| c.is_uppercase())
                    .unwrap_or(false);
            if triggers {
                sentence_index += 1;
                if i + 1 < n {
                    sentence_starts.push(i + 1);
                    tokens[i + 1].is_sentence_start = true;
                    tokens[i + 1].sentence_index = sentence_index;
                }
            }
        } else if tokens[i].is_paragraph_start && i > 0 {
            // Paragraph start also begins a sentence if no boundary was detected
            // (only if this paragraph start wasn't already marked)
            if !tokens[i].is_sentence_start {
                sentence_index += 1;
                sentence_starts.push(i);
                tokens[i].is_sentence_start = true;
                tokens[i].sentence_index = sentence_index;
            }
        }

        if i > 0 && !tokens[i].is_sentence_start {
            tokens[i].sentence_index = sentence_index;
        }

        i += 1;
    }

    // Fill in paragraph_index based on paragraph_starts
    for (pi, &start) in paragraph_starts.iter().enumerate() {
        let end = paragraph_starts
            .get(pi + 1)
            .copied()
            .unwrap_or(tokens.len());
        for tok in &mut tokens[start..end] {
            tok.paragraph_index = pi;
        }
    }

    (tokens, sentence_starts, paragraph_starts)
}

/// Split text on paragraph boundaries (two or more consecutive newlines).
fn split_paragraphs(text: &str) -> Vec<&str> {
    // We need to split on "\n\n" or more.
    // A single trailing newline does NOT count.
    let mut paragraphs = Vec::new();
    let mut start = 0;
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let mut i = 0;

    while i < n {
        if chars[i] == '\n' {
            // Count consecutive newlines
            let mut j = i;
            while j < n && chars[j] == '\n' {
                j += 1;
            }
            let newline_count = j - i;
            if newline_count >= 2 {
                // Paragraph break
                let slice = &text[start..byte_offset(&chars, i)];
                if !slice.trim().is_empty() {
                    paragraphs.push(slice);
                }
                start = byte_offset(&chars, j);
                i = j;
                continue;
            }
        }
        i += 1;
    }

    // Remainder
    let remaining = &text[start..];
    if !remaining.trim().is_empty() {
        paragraphs.push(remaining);
    }

    paragraphs
}

fn byte_offset(chars: &[char], char_idx: usize) -> usize {
    chars[..char_idx].iter().map(|c| c.len_utf8()).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whitespace_collapsed() {
        let (tokens, _, _) = tokenize("hello   world");
        assert_eq!(tokens.len(), 2);
        assert_eq!(tokens[0].display, "hello");
        assert_eq!(tokens[1].display, "world");
    }

    #[test]
    fn paragraph_break_detection() {
        let (tokens, _, _) = tokenize("first\n\nsecond");
        assert_eq!(tokens.len(), 2);
        assert!(tokens[0].has_paragraph_break_after);
        assert!(tokens[1].is_paragraph_start);
    }

    #[test]
    fn three_newlines_is_one_paragraph_break() {
        let (tokens, _, _) = tokenize("a\n\n\nb");
        assert_eq!(tokens.len(), 2);
        assert!(tokens[0].has_paragraph_break_after);
        assert!(tokens[1].is_paragraph_start);
    }

    #[test]
    fn trailing_newline_only_no_paragraph_break() {
        let (tokens, _, _) = tokenize("hello\n");
        assert_eq!(tokens.len(), 1);
        assert!(!tokens[0].has_paragraph_break_after);
    }

    #[test]
    fn only_whitespace_produces_no_tokens() {
        let (tokens, _, _) = tokenize("   \n\n   ");
        assert!(tokens.is_empty());
    }

    #[test]
    fn clean_is_lowercase() {
        let (tokens, _, _) = tokenize("Hello");
        assert_eq!(tokens[0].clean, "hello");
    }

    #[test]
    fn leading_punct_preserved_in_display_stripped_from_clean() {
        let (tokens, _, _) = tokenize("(hello)");
        assert_eq!(tokens[0].display, "(hello)");
        assert_eq!(tokens[0].clean, "hello");
        assert_eq!(tokens[0].length, 5);
    }

    #[test]
    fn hyphenated_compound_single_token() {
        let (tokens, _, _) = tokenize("well-known");
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].clean, "well-known");
        assert_eq!(tokens[0].length, 10); // w-e-l-l + hyphen + k-n-o-w-n = 10
    }

    #[test]
    fn contraction_preserved() {
        let (tokens, _, _) = tokenize("don't");
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].clean, "don't");
        assert_eq!(tokens[0].length, 5);
    }

    #[test]
    fn numeric_token() {
        let (tokens, _, _) = tokenize("2024");
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].length, 4);
    }

    #[test]
    fn numeric_decimal_internal_period() {
        let (tokens, _, _) = tokenize("3.14");
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].trailing_punct, Punctuation::None);
    }

    #[test]
    fn mixed_case_preserved_in_display() {
        let (tokens, _, _) = tokenize("iPhone");
        assert_eq!(tokens[0].display, "iPhone");
        assert_eq!(tokens[0].clean, "iphone");
    }

    #[test]
    fn sentence_boundary_period_uppercase() {
        let (tokens, sentence_starts, _) = tokenize("End. Start");
        assert_eq!(tokens.len(), 2);
        assert!(tokens[1].is_sentence_start, "second token should start sentence");
        assert_eq!(sentence_starts.len(), 2);
    }

    #[test]
    fn abbreviation_no_sentence_boundary() {
        let (tokens, sentence_starts, _) = tokenize("Mr. Smith");
        // Mr. should not trigger a sentence boundary
        assert_eq!(sentence_starts.len(), 1, "should be only one sentence");
        assert!(!tokens[1].is_sentence_start);
    }

    #[test]
    fn dr_abbreviation_no_boundary() {
        let (tokens, sentence_starts, _) = tokenize("Dr. Watson said hello");
        assert_eq!(sentence_starts.len(), 1);
        let _ = tokens;
    }

    #[test]
    fn multiple_trailing_punct_largest_delay() {
        let (tokens, _, _) = tokenize("word?\"");
        assert_eq!(tokens[0].trailing_punct, Punctuation::Question);
    }

    #[test]
    fn trailing_punct_period() {
        let (tokens, _, _) = tokenize("hello.");
        assert_eq!(tokens[0].trailing_punct, Punctuation::Period);
    }
}
