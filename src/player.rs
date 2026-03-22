use crate::config::Config;
use crate::history;
use crate::renderer::Renderer;
use crate::session_log::{self, SessionEntry};
use crate::timing::{self, MIN_DURATION_MS};
use crate::tokenizer::Token;
use anyhow::Result;
use chrono::Utc;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyModifiers};
use std::time::{Duration, Instant};

/// Player state machine states
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Paused,
    Playing,
    Summary,
}

/// The main playback engine (spec §10.6)
pub struct Player {
    tokens: Vec<Token>,
    sentence_starts: Vec<usize>,
    paragraph_starts: Vec<usize>,
    current: usize,
    wpm: u32,
    wpm_step: u32,
    state: State,
    config: Config,
    content_hash: Option<String>,
    source_label: String,
    play_start: Option<Instant>,
    total_play_secs: f64,
    words_advanced: usize,
}

impl Player {
    pub fn new(
        tokens: Vec<Token>,
        sentence_starts: Vec<usize>,
        paragraph_starts: Vec<usize>,
        config: Config,
        content_hash: Option<String>,
        source_label: String,
        initial_word: usize,
    ) -> Self {
        let wpm = config.wpm;
        let wpm_step = config.wpm_step;
        Player {
            tokens,
            sentence_starts,
            paragraph_starts,
            current: initial_word,
            wpm,
            wpm_step,
            state: State::Paused,
            config,
            content_hash,
            source_label,
            play_start: None,
            total_play_secs: 0.0,
            words_advanced: 0,
        }
    }

    /// Run the event loop until the player exits.
    pub fn run(mut self, renderer: &Renderer) -> Result<()> {
        // Set up panic hook for terminal restoration (spec §8.3)
        // The outer main.rs drop-guard handles actual terminal cleanup.

        let total = self.tokens.len();
        if total == 0 {
            return Ok(());
        }

        // Initial render (paused, show first word)
        renderer.render_frame(
            &self.tokens,
            self.current,
            self.wpm,
            self.elapsed_secs(),
            true,
        )?;

        let mut drift_carry: i64 = 0; // accumulated overshoot in ms

        loop {
            match self.state {
                State::Playing => {
                    let tok = &self.tokens[self.current];
                    let timing = timing::compute(tok, self.wpm, self.config.punct_scale);
                    let raw_timeout = timing.duration_ms as i64 - drift_carry;
                    let timeout_ms = raw_timeout.max(MIN_DURATION_MS as i64) as u64;
                    let timeout = Duration::from_millis(timeout_ms);

                    let word_start = Instant::now();

                    // Poll for events with the word duration as timeout
                    if event::poll(timeout)? {
                        // User input arrived before timeout expired
                        if let Event::Key(key) = event::read()? {
                            let elapsed_ms = word_start.elapsed().as_millis() as i64;
                            // The word was displayed for less than intended — no overshoot
                            drift_carry = 0;
                            self.handle_key(key, renderer)?;
                            if self.state == State::Summary {
                                break;
                            }
                            if matches!(self.state, State::Paused) {
                                // Re-render paused state
                                renderer.render_frame(
                                    &self.tokens,
                                    self.current,
                                    self.wpm,
                                    self.elapsed_secs(),
                                    true,
                                )?;
                            }
                            let _ = elapsed_ms;
                        }
                    } else {
                        // Timeout fired: advance to next word
                        let actual_ms = word_start.elapsed().as_millis() as i64;
                        // Drift compensation: overshoot beyond intended timeout
                        drift_carry = (actual_ms - timeout_ms as i64).max(0);

                        self.words_advanced += 1;
                        self.current += 1;

                        if self.current >= total {
                            self.state = State::Summary;
                            break;
                        }

                        renderer.render_frame(
                            &self.tokens,
                            self.current,
                            self.wpm,
                            self.elapsed_secs(),
                            false,
                        )?;
                    }
                }

                State::Paused => {
                    // Wait indefinitely for a key
                    if let Event::Key(key) = event::read()? {
                        self.handle_key(key, renderer)?;
                        if self.state == State::Summary {
                            break;
                        }
                        if self.state != State::Playing {
                            renderer.render_frame(
                                &self.tokens,
                                self.current,
                                self.wpm,
                                self.elapsed_secs(),
                                true,
                            )?;
                        }
                    }
                }

                State::Summary => break,
            }
        }

        self.on_exit(true)
    }

    fn handle_key(&mut self, key: KeyEvent, renderer: &Renderer) -> Result<()> {
        let total = self.tokens.len();

        match key.code {
            // Play / Pause
            KeyCode::Char(' ') => {
                if self.state == State::Paused {
                    self.state = State::Playing;
                    self.play_start = Some(Instant::now());
                    renderer.render_frame(
                        &self.tokens,
                        self.current,
                        self.wpm,
                        self.elapsed_secs(),
                        false,
                    )?;
                } else if self.state == State::Playing {
                    self.accumulate_play_time();
                    self.state = State::Paused;
                }
            }

            // WPM control
            KeyCode::Up => {
                self.wpm = self.wpm.saturating_add(self.wpm_step).max(1);
            }
            KeyCode::Down => {
                self.wpm = self.wpm.saturating_sub(self.wpm_step).max(1);
            }

            // Word navigation
            KeyCode::Right if key.modifiers == KeyModifiers::NONE => {
                self.current = (self.current + 1).min(total.saturating_sub(1));
                if self.current + 1 >= total {
                    self.state = State::Summary;
                }
                if self.state != State::Summary {
                    renderer.render_frame(
                        &self.tokens,
                        self.current,
                        self.wpm,
                        self.elapsed_secs(),
                        self.state == State::Paused,
                    )?;
                }
            }
            KeyCode::Left if key.modifiers == KeyModifiers::NONE => {
                if self.current > 0 {
                    self.current -= 1;
                }
                renderer.render_frame(
                    &self.tokens,
                    self.current,
                    self.wpm,
                    self.elapsed_secs(),
                    self.state == State::Paused,
                )?;
            }

            // Sentence navigation (Shift + arrow)
            KeyCode::Right if key.modifiers == KeyModifiers::SHIFT => {
                self.current = self.next_sentence();
                if self.current >= total {
                    self.state = State::Summary;
                } else {
                    renderer.render_frame(
                        &self.tokens,
                        self.current,
                        self.wpm,
                        self.elapsed_secs(),
                        self.state == State::Paused,
                    )?;
                }
            }
            KeyCode::Left if key.modifiers == KeyModifiers::SHIFT => {
                self.current = self.prev_sentence();
                renderer.render_frame(
                    &self.tokens,
                    self.current,
                    self.wpm,
                    self.elapsed_secs(),
                    self.state == State::Paused,
                )?;
            }

            // Paragraph navigation (Ctrl + arrow)
            KeyCode::Right if key.modifiers == KeyModifiers::CONTROL => {
                self.current = self.next_paragraph();
                if self.current >= total {
                    self.state = State::Summary;
                } else {
                    renderer.render_frame(
                        &self.tokens,
                        self.current,
                        self.wpm,
                        self.elapsed_secs(),
                        self.state == State::Paused,
                    )?;
                }
            }
            KeyCode::Left if key.modifiers == KeyModifiers::CONTROL => {
                self.current = self.prev_paragraph();
                renderer.render_frame(
                    &self.tokens,
                    self.current,
                    self.wpm,
                    self.elapsed_secs(),
                    self.state == State::Paused,
                )?;
            }

            // Home / End
            KeyCode::Home => {
                self.current = 0;
                renderer.render_frame(
                    &self.tokens,
                    self.current,
                    self.wpm,
                    self.elapsed_secs(),
                    self.state == State::Paused,
                )?;
            }
            KeyCode::End => {
                self.state = State::Summary;
            }

            // Quit
            KeyCode::Char('q') | KeyCode::Esc => {
                if self.state == State::Playing {
                    self.accumulate_play_time();
                }
                self.on_exit(false)?;
                std::process::exit(0);
            }

            _ => {}
        }

        Ok(())
    }

    fn next_sentence(&self) -> usize {
        let cur_sent = self.tokens[self.current].sentence_index;
        self.sentence_starts
            .iter()
            .copied()
            .find(|&idx| idx > self.current && self.tokens.get(idx).map(|t| t.sentence_index).unwrap_or(cur_sent) > cur_sent)
            .unwrap_or(self.tokens.len().saturating_sub(1))
    }

    fn prev_sentence(&self) -> usize {
        let cur_sent = self.tokens[self.current].sentence_index;
        // If we're at or very near the start of a sentence, go to previous one
        let at_start = self.sentence_starts.contains(&self.current);
        let target_sent = if at_start && cur_sent > 0 {
            cur_sent - 1
        } else {
            cur_sent
        };

        self.sentence_starts
            .iter()
            .copied()
            .filter(|&idx| self.tokens.get(idx).map(|t| t.sentence_index).unwrap_or(0) == target_sent)
            .next()
            .unwrap_or(0)
    }

    fn next_paragraph(&self) -> usize {
        let cur_para = self.tokens[self.current].paragraph_index;
        self.paragraph_starts
            .iter()
            .copied()
            .find(|&idx| self.tokens.get(idx).map(|t| t.paragraph_index).unwrap_or(cur_para) > cur_para)
            .unwrap_or(self.tokens.len().saturating_sub(1))
    }

    fn prev_paragraph(&self) -> usize {
        let cur_para = self.tokens[self.current].paragraph_index;
        let at_start = self.paragraph_starts.contains(&self.current);
        let target_para = if at_start && cur_para > 0 {
            cur_para - 1
        } else {
            cur_para
        };

        self.paragraph_starts
            .iter()
            .copied()
            .filter(|&idx| self.tokens.get(idx).map(|t| t.paragraph_index).unwrap_or(0) == target_para)
            .next()
            .unwrap_or(0)
    }

    fn accumulate_play_time(&mut self) {
        if let Some(start) = self.play_start.take() {
            self.total_play_secs += start.elapsed().as_secs_f64();
        }
    }

    fn elapsed_secs(&self) -> f64 {
        self.total_play_secs
            + self
                .play_start
                .map(|s| s.elapsed().as_secs_f64())
                .unwrap_or(0.0)
    }

    fn on_exit(&mut self, completed: bool) -> Result<()> {
        self.accumulate_play_time();

        // Save position
        if let Some(hash) = &self.content_hash {
            history::save_position(hash, self.current, &self.source_label);
        }

        // Write session log
        let elapsed = self.elapsed_secs();
        let words_read = if completed {
            self.tokens.len()
        } else {
            self.words_advanced
        };
        let effective_wpm = if elapsed > 0.0 {
            (words_read as f64 / elapsed) * 60.0
        } else {
            0.0
        };

        let entry = SessionEntry {
            timestamp: Utc::now(),
            source: self.source_label.clone(),
            total_words: self.tokens.len(),
            words_read,
            elapsed_seconds: elapsed,
            effective_wpm,
        };
        session_log::log_session(self.config.session_log.as_deref(), &entry);

        // Show summary if completed
        if completed {
            crate::summary::show(
                &self.source_label,
                self.tokens.len(),
                elapsed,
                effective_wpm,
            )?;
        }

        Ok(())
    }
}
