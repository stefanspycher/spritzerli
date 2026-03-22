use crate::config::ColorConfig;
use crate::tokenizer::Token;
use anyhow::{bail, Result};
use crossterm::{
    cursor,
    style::{Attribute, Color, Print, SetAttribute, SetForegroundColor},
    terminal::{self, ClearType},
    ExecutableCommand, QueueableCommand,
};
use std::io::{stdout, Write};

/// Minimum terminal width required (spec §8.2)
pub const MIN_COLS: u16 = 40;

/// The renderer manages the terminal HUD.
pub struct Renderer {
    colors: ColorConfig,
}

impl Renderer {
    pub fn new(colors: ColorConfig) -> Result<Self> {
        let (cols, _rows) = terminal::size()?;
        if cols < MIN_COLS {
            bail!(
                "Terminal too narrow ({cols} columns). Spritzerli requires at least {MIN_COLS} columns."
            );
        }
        Ok(Renderer { colors })
    }

    /// Full-frame render: sentence context, focal word, status bar, progress bar.
    pub fn render_frame(
        &self,
        tokens: &[Token],
        current_idx: usize,
        wpm: u32,
        elapsed_secs: f64,
        is_paused: bool,
    ) -> Result<()> {
        let (cols, rows) = terminal::size()?;
        let mut out = stdout();

        // Clear screen
        out.execute(terminal::Clear(ClearType::All))?;
        out.execute(cursor::Hide)?;
        out.execute(cursor::MoveTo(0, 0))?;

        let focal_col = cols / 2;
        let total = tokens.len();
        let current = current_idx.min(total.saturating_sub(1));
        let tok = &tokens[current];

        // Layout (all relative to screen center):
        //   word_row - 3 : sentence context
        //   word_row - 2 : (blank)
        //   word_row - 1 : ╷  focal guide above
        //   word_row     : ORP word
        //   word_row + 1 : ╵  focal guide below
        let word_row = rows / 2;
        let focal_row = word_row - 1; // ╷ tick

        const CONTEXT_OFFSET: u16 = 3; // rows above the ORP word
        let context_row = word_row.saturating_sub(CONTEXT_OFFSET);

        // --- Sentence context ---
        self.render_sentence_context(&mut out, tokens, current, context_row, cols)?;

        // --- Focal guide: tick above ---
        out.queue(cursor::MoveTo(focal_col, focal_row))?;
        out.queue(SetForegroundColor(Color::DarkGrey))?;
        out.queue(Print("╷"))?;

        // --- Focal word ---
        self.render_focal_word(&mut out, tok, focal_col, word_row)?;

        // --- Focal guide: tick below ---
        let below_row = word_row + 1;
        out.queue(cursor::MoveTo(focal_col, below_row))?;
        out.queue(SetForegroundColor(Color::DarkGrey))?;
        out.queue(Print("╵"))?;

        // --- Status bar ---
        let status_row = rows.saturating_sub(3);
        self.render_status(
            &mut out,
            wpm,
            current + 1,
            total,
            elapsed_secs,
            is_paused,
            status_row,
            cols,
        )?;

        // --- Progress bar ---
        let progress_row = rows.saturating_sub(2);
        self.render_progress(&mut out, current + 1, total, progress_row, cols)?;

        out.queue(SetAttribute(Attribute::Reset))?;
        out.flush()?;
        Ok(())
    }

    fn render_sentence_context(
        &self,
        out: &mut impl Write,
        tokens: &[Token],
        current_idx: usize,
        context_row: u16,
        cols: u16,
    ) -> Result<()> {
        // Find the start of the current sentence
        let sent_idx = tokens[current_idx].sentence_index;
        let sent_start = tokens
            .iter()
            .position(|t| t.sentence_index == sent_idx && t.is_sentence_start)
            .unwrap_or(0);

        // Find the end of the current sentence
        let sent_end = tokens
            .iter()
            .enumerate()
            .skip(sent_start)
            .find(|(_, t)| t.sentence_index > sent_idx)
            .map(|(i, _)| i)
            .unwrap_or(tokens.len());

        // Build context string: dim all words, highlight current word
        let sentence_tokens = &tokens[sent_start..sent_end];
        let mut context = String::new();
        for (i, tok) in sentence_tokens.iter().enumerate() {
            let global_idx = sent_start + i;
            if global_idx == current_idx {
                // Mark the current word with brackets
                context.push('[');
                context.push_str(&tok.display);
                context.push(']');
            } else {
                context.push_str(&tok.display);
            }
            context.push(' ');
        }

        // Truncate to fit terminal width with some margin
        // Use character count, not byte count, for proper UTF-8 handling
        let max_len = (cols as usize).saturating_sub(4);
        let context_char_len = context.chars().count();
        let display_str: String = if context_char_len > max_len {
            // Try to center around the current word (using character counts)
            let prefix_char_len: usize = sentence_tokens
                .iter()
                .take(current_idx.saturating_sub(sent_start))
                .map(|t| t.display.chars().count() + 1)
                .sum();

            if prefix_char_len + max_len / 2 > context_char_len {
                context.chars().skip(context_char_len.saturating_sub(max_len)).collect()
            } else if prefix_char_len > max_len / 2 {
                let start_char = prefix_char_len - max_len / 2;
                let take_len = max_len.min(context_char_len - start_char);
                context.chars().skip(start_char).take(take_len).collect()
            } else {
                context.chars().take(max_len).collect()
            }
        } else {
            context.clone()
        };

        let left_pad = (cols as usize).saturating_sub(display_str.chars().count()) / 2;
        out.queue(cursor::MoveTo(0, context_row))?;
        out.queue(SetForegroundColor(self.colors.context_fg))?;
        out.queue(Print(format!(
            "{:pad$}{}",
            "",
            display_str,
            pad = left_pad
        )))?;

        Ok(())
    }

    fn render_focal_word(
        &self,
        out: &mut impl Write,
        tok: &Token,
        focal_col: u16,
        word_row: u16,
    ) -> Result<()> {
        let n = tok.length;
        let orp = crate::orp::orp_index(n);
        // orp is 1-indexed; first char at focal_col - (orp - 1)
        let start_col = (focal_col as isize) - (orp as isize - 1);

        let display = &tok.display;
        // Strip leading/trailing punctuation from the display for ORP alignment
        // but keep the full display for rendering
        let mut char_col = start_col;

        // We need to map visual positions: only length-counted chars participate in ORP offset,
        // but we render the full display string.
        // Count length chars to find the ORP character index in the display string.
        let orp_char_display_idx = find_orp_display_idx(display, orp);

        out.queue(cursor::MoveTo(0, word_row))?;

        // Move to the start column (may be negative → clip at 0)
        let render_start = start_col.max(0) as u16;
        out.queue(cursor::MoveTo(render_start, word_row))?;

        // Render character by character
        for (char_idx, ch) in display.chars().enumerate() {
            let col = char_col;
            char_col += 1;

            if col < 0 {
                continue;
            }
            if col >= focal_col as isize * 2 {
                break;
            }

            if char_idx == orp_char_display_idx {
                // ORP character: bold + orp color
                out.queue(SetForegroundColor(self.colors.orp_fg))?;
                if self.colors.orp_bold {
                    out.queue(SetAttribute(Attribute::Bold))?;
                }
                out.queue(Print(ch))?;
                out.queue(SetAttribute(Attribute::Reset))?;
                out.queue(SetForegroundColor(self.colors.word_fg))?;
            } else {
                out.queue(SetForegroundColor(self.colors.word_fg))?;
                out.queue(SetAttribute(Attribute::Reset))?;
                out.queue(Print(ch))?;
            }
        }

        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn render_status(
        &self,
        out: &mut impl Write,
        wpm: u32,
        current: usize,
        total: usize,
        elapsed_secs: f64,
        is_paused: bool,
        row: u16,
        cols: u16,
    ) -> Result<()> {
        let elapsed_min = elapsed_secs / 60.0;
        let elapsed_fmt = format_duration(elapsed_secs);

        let remaining_secs = if wpm > 0 && current <= total {
            ((total - current) as f64 / wpm as f64) * 60.0
        } else {
            0.0
        };
        let remaining_fmt = format_duration(remaining_secs);

        let pause_indicator = if is_paused { " ⏸" } else { " ▶" };

        let left = format!("{wpm} WPM{pause_indicator}");
        let center = format!("{} / {}", format_num(current), format_num(total));
        let right = format!("{elapsed_fmt} / ~{remaining_fmt}");

        let total_len = left.len() + center.len() + right.len();
        let padding = (cols as usize).saturating_sub(total_len);
        let left_pad = padding / 3;
        let right_pad = padding - left_pad * 2;

        out.queue(cursor::MoveTo(0, row))?;
        out.queue(SetForegroundColor(self.colors.status_fg))?;
        out.queue(Print(format!(
            "{}{}{:>lp$}{}{:>rp$}{}",
            left,
            " ".repeat(left_pad),
            center,
            " ".repeat(left_pad),
            right,
            " ".repeat(right_pad),
            lp = 0,
            rp = 0,
        )))?;

        let _ = elapsed_min;
        Ok(())
    }

    fn render_progress(
        &self,
        out: &mut impl Write,
        current: usize,
        total: usize,
        row: u16,
        cols: u16,
    ) -> Result<()> {
        let bar_width = (cols as usize).saturating_sub(4);
        let filled = if total > 0 {
            (current * bar_width / total).min(bar_width)
        } else {
            0
        };
        let empty = bar_width - filled;

        out.queue(cursor::MoveTo(2, row))?;
        out.queue(SetForegroundColor(self.colors.progress_bar))?;
        out.queue(Print("━".repeat(filled)))?;
        out.queue(SetForegroundColor(self.colors.progress_bg))?;
        out.queue(Print("░".repeat(empty)))?;

        Ok(())
    }

    /// Render just the focal column guides (called when state changes without word change)
    pub fn render_guides(&self, focal_col: u16, above_row: u16, below_row: u16) -> Result<()> {
        let mut out = stdout();
        out.queue(cursor::MoveTo(focal_col, above_row))?;
        out.queue(SetForegroundColor(Color::DarkGrey))?;
        out.queue(Print("╷"))?;
        out.queue(cursor::MoveTo(focal_col, below_row))?;
        out.queue(Print("╵"))?;
        out.flush()?;
        Ok(())
    }

    pub fn terminal_size() -> Result<(u16, u16)> {
        Ok(terminal::size()?)
    }
}

/// Find the index into the display string's chars where the ORP character lives.
/// ORP is 1-indexed and counts only length-chars (alpha + digit + hyphen + apostrophe).
fn find_orp_display_idx(display: &str, orp: usize) -> usize {
    if orp == 0 {
        return 0;
    }
    let mut count = 0;
    for (i, ch) in display.chars().enumerate() {
        if is_length_char(ch) {
            count += 1;
            if count == orp {
                return i;
            }
        }
    }
    // Fallback: return first length char position
    display
        .chars()
        .position(is_length_char)
        .unwrap_or(0)
}

fn is_length_char(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch.is_ascii_digit() || ch == '-' || ch == '\''
}

fn format_duration(secs: f64) -> String {
    let total = secs as u64;
    let m = total / 60;
    let s = total % 60;
    format!("{m:02}:{s:02}")
}

fn format_num(n: usize) -> String {
    // Insert thousands separators
    let s = n.to_string();
    let mut result = String::new();
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            result.push(',');
        }
        result.push(ch);
    }
    result.chars().rev().collect()
}
