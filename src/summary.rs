use anyhow::Result;
use crossterm::{
    cursor,
    event::{self, Event},
    style::{Color, Print, SetForegroundColor},
    terminal::{self, ClearType},
    ExecutableCommand, QueueableCommand,
};
use std::io::{stdout, Write};

/// Display the end-of-session summary screen and wait for any keypress.
/// Returns when a key is pressed (spec §11.3).
pub fn show(
    source: &str,
    total_words: usize,
    elapsed_secs: f64,
    effective_wpm: f64,
) -> Result<()> {
    let mut out = stdout();
    out.execute(terminal::Clear(ClearType::All))?;
    out.execute(cursor::Hide)?;

    let (cols, rows) = terminal::size()?;
    let center_row = rows / 2;

    let lines: &[(&str, String)] = &[
        ("", "".into()),
        ("", "Reading Complete".into()),
        ("", "".into()),
        ("Source:", truncate(source, 40)),
        ("Total words:", format_num(total_words)),
        ("Elapsed:", format_duration(elapsed_secs)),
        ("Effective WPM:", format!("{effective_wpm:.0}")),
        ("", "".into()),
        ("", "Press any key to exit".into()),
        ("", "".into()),
    ];

    let start_row = center_row.saturating_sub(lines.len() as u16 / 2);

    for (i, (label, value)) in lines.iter().enumerate() {
        let row = start_row + i as u16;
        if row >= rows {
            break;
        }

        if label.is_empty() && value.is_empty() {
            continue;
        }

        if label.is_empty() {
            // Centered single line (title / footer)
            let left_pad = (cols as usize).saturating_sub(value.len()) / 2;
            out.queue(cursor::MoveTo(0, row))?;
            out.queue(SetForegroundColor(Color::White))?;
            out.queue(Print(format!("{:>pad$}{}", "", value, pad = left_pad)))?;
        } else {
            // Label: value pair, left-padded
            let left_pad = (cols as usize).saturating_sub(42) / 2;
            out.queue(cursor::MoveTo(0, row))?;
            out.queue(SetForegroundColor(Color::DarkGrey))?;
            out.queue(Print(format!("{:>pad$}{:<20}", "", label, pad = left_pad)))?;
            out.queue(SetForegroundColor(Color::White))?;
            out.queue(Print(value))?;
        }
    }

    out.flush()?;

    // Wait for any keypress
    loop {
        if event::poll(std::time::Duration::from_millis(200))? {
            if let Event::Key(_) = event::read()? {
                break;
            }
        }
    }

    Ok(())
}

fn format_duration(secs: f64) -> String {
    let total = secs as u64;
    let m = total / 60;
    let s = total % 60;
    format!("{m:02}:{s:02}")
}

fn format_num(n: usize) -> String {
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

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_owned()
    } else {
        format!("...{}", &s[s.len() - max + 3..])
    }
}
