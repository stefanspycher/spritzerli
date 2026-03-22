# Spritzerli -- Technical Specification

> This document specifies the algorithmic, data, rendering, platform, and user-facing contracts for the Spritzerli RSVP engine.

---

## 1. Domain Definition

Spritzerli is a **Rapid Serial Visual Presentation (RSVP) engine** for Latin-script text. It presents words one at a time at a fixed screen position, aligned to a computed Optimal Recognition Point (ORP), with per-word display durations derived from word length, lexical frequency, and syntactic punctuation.

The system operates in a monospaced terminal environment where character-width uniformity is guaranteed.

---

## 2. Algorithmic Specification

### 2.1 ORP Index Calculation

The ORP index determines which character (1-indexed) within a word is aligned to the fixed focal column. It is computed as a function of word length `n` (character count, excluding leading/trailing punctuation).

**Canonical formula:**

| Condition | Formula |
|---|---|
| n = 0 | 0 (degenerate, skip) |
| 1 <= n <= 12 | ceil(n / 3) |
| n >= 13 | floor(2.5 * log10(n) + 1.5) |

**Post-condition:** The result MUST be clamped to the range [1, n]. The ORP index must never exceed the word length or fall below 1 for non-empty words.

**Verification table (derived from theory):**

| n | Expected ORP Index |
|---|---|
| 1 | 1 |
| 2 | 1 |
| 3 | 1 |
| 4 | 2 |
| 5 | 2 |
| 6 | 2 |
| 7 | 3 |
| 8 | 3 |
| 9 | 3 |
| 10 | 4 |
| 11 | 4 |
| 12 | 4 |
| 13 | 4 |
| 15 | 4 |
| 20 | 4 |
| 25 | 4 |

These values are normative. The implementation MUST produce these exact outputs for these inputs.

### 2.2 Base Duration

The base display duration for a single word is derived from the target words-per-minute (WPM) rate:

```
D_base = 60,000 / WPM    (milliseconds)
```

At 300 WPM, D_base = 200ms. At 500 WPM, D_base = 120ms.

### 2.3 Length Scaling Factor (sigma_L)

Words exceeding 6 characters incur a multiplicative timing penalty to compensate for the increased retinal eccentricity of peripheral letters:

```
sigma_L = 1 + max(0, 0.1 * (n - 6))
```

| n | sigma_L |
|---|---|
| 1-6 | 1.0 |
| 7 | 1.1 |
| 8 | 1.2 |
| 10 | 1.4 |
| 12 | 1.6 |
| 15 | 1.9 |

For words of length 6 or fewer, sigma_L is exactly 1.0 (no penalty).

### 2.4 Frequency Scaling Factor (sigma_f)

Each word's display duration is scaled by its lexical frequency rank according to Zipf's Law. The scaling factor is a logarithmic function of the word's rank `r` in a frequency corpus:

```
sigma_f = 0.8 + 0.1 * log10(r)
```

**Frequency tier mapping:**

| Tier | Rank Range | sigma_f Range |
|---|---|---|
| Function words | 1-100 | 0.80 - 1.00 |
| Core vocabulary | 101-1,000 | 1.00 - 1.10 |
| Standard lexicon | 1,001-5,000 | 1.10 - 1.17 |
| Low frequency | 5,001-20,000 | 1.17 - 1.23 |
| Rare words | 20,001+ | 1.23+ |

**Unknown word default:** Words not found in the frequency corpus MUST be assigned a default rank of 25,000 (sigma_f ~ 1.24), placing them in the rare tier.

**Corpus requirement:** The system must embed a frequency-ranked English word list of at least 30,000 entries. The list must be indexed by lowercase word form.

### 2.5 Punctuation Delay (delta_P)

Punctuation marks trailing a word trigger an additive delay to allow cognitive wrap-up processing. The delay is an absolute millisecond value added after the multiplicative scaling.

| Trailing Mark | delta_P (ms) |
|---|---|
| Period (.) | 400 |
| Exclamation (!) | 400 |
| Question mark (?) | 400 |
| Comma (,) | 175 |
| Semicolon (;) | 225 |
| Colon (:) | 225 |
| Paragraph break | 900 |
| Quotation mark (" or ') | 50 |
| Em-dash (--) | 150 |
| Ellipsis (...) | 350 |
| None | 0 |

When multiple trailing punctuation marks are present (e.g., `?"`), only the mark with the **largest** delta_P applies. Delays are not cumulative.

**Paragraph break interaction:** When a token has `has_paragraph_break_after = true`, the timing engine MUST compute the effective delay as `max(delta_P_from_trailing_punct, 900)`. For example, a token ending with a period (delta_P = 400) that also precedes a paragraph break receives `max(400, 900) = 900ms`, not `400 + 900 = 1300ms`.

### 2.6 Total Duration Formula

The final display duration for word `w_i` is:

```
D_total = (D_base * sigma_L * sigma_f) + delta_P
```

All intermediate arithmetic MUST be performed in floating-point (f64). The final D_total is rounded to the nearest integer millisecond only at the point of consumption by the timing loop.

**Minimum duration floor:** D_total MUST NOT fall below 30ms regardless of scaling factor outcomes. This prevents imperceptible flash presentation.

### 2.7 Word Length Definition

The "length" `n` of a word for ORP and sigma_L calculations is the count of the following character types within the token:

- **Alphabetic characters** (a-z, A-Z)
- **Numeric characters** (0-9)
- **Hyphens** within compound words (e.g., "well-known" has n=10)
- **Apostrophes** within contractions (e.g., "don't" has n=5)

The following are excluded from the length count:

- Leading punctuation (quotes, brackets, etc.)
- Trailing punctuation (periods, commas, etc.)

All four character types listed above are eligible ORP candidates. The ORP index may land on any of them, including hyphens and apostrophes.

---

## 3. Tokenization Specification

### 3.1 Token Structure

Each token produced by the tokenizer carries the following fields:

| Field | Type | Description |
|---|---|---|
| display | string | The verbatim text to render, including punctuation |
| clean | string | Lowercase form for frequency lookup: alphanumeric characters plus internal hyphens and apostrophes (see Section 3.2 rules 5-6) |
| length | integer | Character count per Section 2.7 (alpha + digit + hyphen + apostrophe) |
| trailing_punct | enum | Punctuation classification of trailing characters |
| has_paragraph_break_after | boolean | True if followed by a paragraph break (two or more newlines) |
| is_paragraph_start | boolean | True if preceded by one or more blank lines |

### 3.2 Tokenization Rules

1. **Splitting:** Input text is split on whitespace boundaries. Consecutive whitespace collapses to a single split.
2. **Paragraph detection:** Two or more consecutive newlines (`\n\n` or more) signal a paragraph break. The first token after a paragraph break has `is_paragraph_start = true`, and the preceding token has `has_paragraph_break_after = true`. The timing engine uses `has_paragraph_break_after` to compute the effective delay (see Section 2.5).
3. **Punctuation stripping:** Leading and trailing punctuation is identified but preserved in the `display` field. The `clean` field contains only the word stem (lowercased, punctuation removed).
4. **Empty tokens:** Tokens whose `clean` field is empty after stripping (e.g., standalone punctuation like `---`) MUST be merged into the preceding token's trailing punctuation or skipped entirely.
5. **Hyphenated compounds:** Tokens containing hyphens (e.g., "well-known") are treated as single tokens. The hyphen is included in the length count.
6. **Contractions:** Apostrophes within words (e.g., "don't", "it's") are preserved. The full form including apostrophe is the clean word for frequency lookup.
7. **Numeric tokens:** Strings of digits (e.g., "2024", "3.14") are valid tokens. They receive sigma_f at the unknown-word default rank.
8. **Numeric literal periods:** A period within a token is considered internal (not trailing punctuation) when it appears as part of a numeric literal matching the pattern `\d+\.\d+` (one or more digits, a period, one or more digits). For example, "3.14" has an internal period and no trailing punctuation. A trailing period after a numeric literal (e.g., the last character of "3.14." in source text split as the token "3.14.") is treated as trailing punctuation normally.

---

## 4. Frequency Corpus Specification

### 4.1 Data Format

The frequency corpus is a text file with one entry per line in the format:

```
<word>\t<rank>
```

Where `<word>` is a lowercase word form and `<rank>` is a positive integer (1 = most frequent).

### 4.2 Minimum Coverage

The corpus MUST contain at least 30,000 entries. Recommended: 50,000 entries for adequate coverage of low-frequency vocabulary.

### 4.3 Source Candidates

Acceptable public-domain or freely-licensed sources include:
- SUBTLEX-US (subtitle-based frequency norms)
- Google Books Ngram unigrams (aggregated)
- COCA (Corpus of Contemporary American English) frequency list
- BNC (British National Corpus) frequency list

### 4.4 Embedding

The corpus MUST be embedded into the binary at compile time. There must be no runtime dependency on external data files. Lookup MUST be O(1) amortized.

---

## 5. Rendering Specification

### 5.1 Focal Alignment

The terminal display has a single fixed **focal column** at the horizontal center of the rendering area. Every word is positioned such that its ORP character occupies this column.

Formally, if the focal column is at screen position `F` and the ORP index is `k` (1-indexed), then the first character of the word is rendered at column `F - (k - 1)`.

### 5.2 ORP Highlighting

The ORP character MUST be visually distinguished from the remaining characters. The specification requires:

- The ORP character is rendered in **bold** weight and a **distinct foreground color** (red is the canonical choice, but the specific color is a user requirement decision).
- All other characters in the word are rendered in the terminal's default foreground color.
- A **focal guide** (a static visual marker at the focal column) MUST be visible at all times, including between words and when paused. This anchors the reader's gaze.

### 5.3 Monospace Invariant

The renderer MUST assume and require a monospaced font environment. Each character occupies exactly one column cell. Full-width Unicode characters (CJK, etc.) are out of scope for this specification.

### 5.4 Display Clearing

Between words, the previous word MUST be fully cleared before the next word is rendered. There must be no visual overlap or ghosting of characters from the prior frame.

### 5.5 Minimum Display Area

The rendering area MUST accommodate words of at least 30 characters without truncation. If the terminal width is insufficient, the system MUST either warn or gracefully degrade.

---

## 6. Timing Specification

### 6.1 Precision Requirement

The timing loop MUST achieve a target precision of +/- 5ms for each word's display duration. At 500 WPM (D_base = 120ms), a 5ms jitter represents ~4% variance, which is at the threshold of perceptibility.

### 6.2 Event-Driven Timing

The timing loop MUST be event-driven, not spin-loop based. The implementation should use the platform's event polling mechanism with the computed D_total as the timeout interval. This allows the system to:

- Advance to the next word when the timeout expires
- Respond to keyboard input within the same loop iteration
- Avoid burning CPU cycles during idle wait

### 6.3 Clock Source

Durations MUST be measured using a monotonic clock (not wall-clock time) to avoid drift from system clock adjustments.

### 6.4 Drift Compensation

If a word's actual display duration exceeds D_total (due to rendering overhead or input processing), the overshoot SHOULD be subtracted from the next word's timeout to maintain the target aggregate WPM. This drift compensation MUST NOT reduce the next word's duration below the 30ms floor.

---

## 7. Platform Specification

### 7.1 Target Environments

- Linux (kernel 4.x+, any terminal emulator supporting ANSI escape sequences)
- macOS (10.15+, Terminal.app, iTerm2, or any ANSI-compatible terminal)

### 7.2 Terminal Requirements

- ANSI color support (minimum 16 colors; 256-color recommended)
- Raw mode / alternate screen capability
- UTF-8 encoding
- Minimum 80x24 terminal dimensions

### 7.3 Distribution

The system MUST compile to a single statically-linked binary with no runtime dependencies (no shared libraries, no data files, no language runtime).

### 7.4 Performance Envelope

- Startup time (load to first word rendered): < 100ms for files up to 1MB
- Memory usage: < 50MB for files up to 1MB
- CPU usage during playback: < 5% of a single core on modern hardware

---

## 8. Error Handling Specification

### 8.1 Input Errors

| Condition | Behavior |
|---|---|
| File not found | Exit with code 1, stderr message |
| File not readable (permissions) | Exit with code 1, stderr message |
| Empty input (zero tokens) | Exit with code 0, stderr notice |
| Binary / non-text file detected | Exit with code 1, stderr message |
| URL fetch failure (if supported) | Exit with code 1, stderr message with HTTP status |

### 8.2 Terminal Errors

| Condition | Behavior |
|---|---|
| Terminal too narrow (< 40 cols) | Exit with code 1, stderr message |
| Raw mode entry failure | Exit with code 1, stderr message |
| Signal received (SIGINT, SIGTERM) | Restore terminal state, exit with code 130/143 |

### 8.3 Terminal Restoration

On **any** exit path -- normal completion, error, panic, or signal -- the terminal MUST be restored to its original state (cooked mode, visible cursor, main screen buffer). Failure to restore the terminal is a critical defect.

---

## 9. Algorithmic Boundary Conditions

These edge cases MUST be handled correctly:

| Input | Expected Behavior |
|---|---|
| Single-character word ("I", "a") | ORP index = 1, sigma_L = 1.0, display at focal column |
| Single-word input | Display word, then terminate normally |
| Word longer than 30 characters | ORP calculated normally, rendered with possible left overflow |
| All-punctuation token ("...", "---") | Skip or merge into adjacent token's delay |
| Numbers ("42", "3.14") | Treat as words, ORP calculated on digit count |
| Mixed case ("iPhone", "McDonald's") | Display as-is, frequency lookup on lowercase form |
| Hyphenated ("state-of-the-art") | Single token, length includes hyphens |
| Repeated whitespace | Collapsed during tokenization, no empty tokens produced |
| Trailing newline only | No paragraph break detected |
| Input is only whitespace | Zero tokens, exit with code 0 |

---

## 10. Module Contracts

### 10.1 Tokenizer

```
Input:  &str (raw text)
Output: Vec<Token>
```

Pure function. No side effects. No I/O. Deterministic for identical inputs.

### 10.2 ORP Calculator

```
Input:  usize (word length n)
Output: usize (1-indexed character position)
```

Pure function. Stateless. Must satisfy the verification table in Section 2.1.

### 10.3 Timing Engine

```
Input:  Token, u32 (WPM)
Output: WordTiming { duration_ms: u64, orp_index: usize }
```

Pure function. Computes `D_base = 60_000.0 / WPM` internally as f64 to maintain full precision through intermediate arithmetic. Composes ORP calculation, frequency lookup, length scaling, and punctuation delay into a single timing result. Called on-demand per word (not precomputed), so WPM changes take effect immediately.

### 10.4 Frequency Lookup

```
Input:  &str (lowercase word)
Output: u32 (frequency rank)
```

Pure function. O(1) lookup. Returns default rank for unknown words.

### 10.5 Renderer

```
Input:  &str (display word), usize (ORP index), terminal dimensions
Effect: Writes styled characters to terminal buffer
```

Stateful (holds terminal handle). Idempotent for the same input within the same frame.

### 10.6 Player

```
Input:  Vec<Token>, sentence/paragraph indices, renderer handle, timing engine, initial WPM
Effect: Drives the event loop, consumes keyboard input, advances word index
```

Stateful. Owns the playback lifecycle. Computes word timing on-demand via the timing engine at the current WPM, so WPM adjustments take effect immediately on the next word. Must guarantee terminal restoration on all exit paths.

---

## 11. User Requirements

### 11.1 Content and Input

The system accepts mixed content types with no dominant format. The input layer MUST support the following formats, listed by implementation priority:

| Tier | Format | Handling |
|---|---|---|
| Core | Plain text (.txt) | Direct tokenization, no preprocessing |
| Core | Markdown (.md) | Strip formatting (headings, emphasis, links). Remove fenced and indented code blocks entirely. Preserve inline code (backtick spans) as plain text within prose. |
| Standard | HTML (.html) | Extract body text, strip tags and scripts, preserve paragraph structure |
| Standard | EPUB (.epub) | Unzip, extract XHTML spine documents in reading order, strip markup |
| Best-effort | PDF (.pdf) | Extract text layer; warn if scanned/image-only; layout reconstruction is best-effort |
| Nice-to-have | URL fetch | HTTP GET, extract article text (basic readability extraction); not required for v1 ship but included |
| Core | Clipboard (`--clipboard`) | Read text from system clipboard; direct tokenization, no preprocessing |

Format detection MUST be automatic based on file extension and/or content sniffing. The user should not need to specify the format explicitly.

### 11.2 Stdin Handling

- **Default behavior:** Buffer the entire stdin input into memory before beginning playback. This enables accurate progress display and full navigation.
- **Streaming mode:** Deferred to v2. In v1, stdin is always fully buffered before playback begins.

### 11.2.1 Clipboard Handling

The `--clipboard` (or `-c`) flag reads text content from the system clipboard.

- **Behavior:** The clipboard text is read once at startup and buffered into memory. Playback then proceeds identically to stdin input.
- **Position persistence:** Like stdin, clipboard input does not support position persistence (no stable identity). Clipboard sessions always start from the beginning.
- **Error conditions:**
  - If the clipboard is empty, the system exits with code 1 and the message "Clipboard is empty".
  - If the clipboard contains non-text content (e.g., images, files), the system exits with code 1 and an appropriate error message.
  - If clipboard access fails (e.g., no display server, permission denied), the system exits with code 1.
- **Precedence:** When multiple input sources are specified, the precedence is: file > URL > clipboard > stdin.
- **Source label:** Clipboard sessions are logged with the source label `<clipboard>`.

### 11.3 Playback Lifecycle

**Startup:** The application starts in a **paused** state. The first word is displayed with ORP highlighting, the HUD is fully rendered, and the system waits for the user to press Space to begin playback.

**Completion:** When the final word has been displayed, the application transitions to a **summary screen** showing:

- Total words read
- Elapsed wall-clock time
- Effective WPM (total words / elapsed minutes)
- File name or input source

The summary screen persists until any key is pressed, then the application exits with code 0.

**Interruption:** On quit (q / Esc) or signal (SIGINT), the current position is saved (see 11.8) and the terminal is restored before exit.

### 11.4 WPM Control

- **Range:** Uncapped. No artificial minimum or maximum. The engine computes honest timings at any WPM value; if the user requests 1500 WPM, the system honors it.
- **Default:** 300 WPM (configurable via config file).
- **Adjustment:** Fixed-step increment of **25 WPM** per keypress. Up arrow increases, Down arrow decreases.
- **Floor:** The effective WPM cannot drop below 1 (D_base = 60,000ms). This is a natural consequence of the formula, not an explicit clamp.

### 11.5 Navigation

Navigation operates at three granularity levels during playback or while paused:

| Level | Forward | Backward | Binding |
|---|---|---|---|
| Word | Next word | Previous word | Right / Left arrow |
| Sentence | Start of next sentence | Start of current or previous sentence | Shift + Right / Shift + Left |
| Paragraph | Start of next paragraph | Start of current or previous paragraph | Ctrl + Right / Ctrl + Left |

**Sentence detection:** A sentence boundary is defined as a token whose trailing punctuation is a period (.), exclamation (!), or question mark (?), followed by a token that begins with an uppercase letter or is the start of a new paragraph.

**Abbreviation exclusion:** Tokens whose clean form matches a known abbreviation list MUST NOT trigger a sentence boundary on a trailing period, even if followed by an uppercase letter. The built-in exclusion list is: `mr`, `mrs`, `ms`, `dr`, `prof`, `sr`, `jr`, `vs`, `etc`, `approx`, `dept`, `est`, `vol`, `gen`, `gov`, `sgt`, `cpl`, `pvt`, `lt`, `col`, `st`. This list is not configurable in v1. Exclamation and question marks are not subject to abbreviation exclusion.

**Paragraph detection:** As defined in Section 3.2 -- two or more consecutive newlines in the source text.

When navigating backward past the first word, the position clamps to word index 0. When navigating forward past the last word, the summary screen is shown.

### 11.6 Timing Scaling

`sigma_L` and `sigma_f` are **always active** and are not user-configurable. The algorithm is the product; the user controls only WPM.

`delta_P` (punctuation delay) is scaled by a configurable multiplier `punct_scale` (see §11.9). The effective punctuation delay is:

```
delta_P_effective = delta_P_base * punct_scale
```

Where `delta_P_base` is the value from the §2.5 punctuation table and `punct_scale` is a non-negative floating-point multiplier. The default value of `punct_scale = 1.0` preserves the canonical delays exactly. Setting `punct_scale = 0.0` suppresses all punctuation delays. The multiplier applies uniformly to all punctuation types, preserving the relative ratios defined in §2.5.

The paragraph-break interaction rule from §2.5 still applies to `delta_P_effective`: when `has_paragraph_break_after = true`, the effective delay is `max(delta_P_effective, 900 * punct_scale)`.

### 11.7 Visual Design

#### 11.7.1 HUD Layout

The display is a full-screen terminal UI with the following regions:

```
┌──────────────────────────────────────────────────┐
│                                                  │
│   ...the dim context of the current sentence...  │
│                                                  │
│                                                  │
│              ╷                                   │
│         c o m p r e h e n d                      │
│              ╵                                   │
│                                                  │
│   420 WPM        137 / 2,841     02:14 / ~08:30  │
│   ━━━━━━━━━━━━━━━━━░░░░░░░░░░░░░░░░░░░░░░░░░░░  │
└──────────────────────────────────────────────────┘
```

The sentence context is positioned exactly **3 rows above the ORP word row**, with one blank row between the context line and the `╷` focal guide:

```
word_row - 3 : sentence context
word_row - 2 : (blank)
word_row - 1 : ╷  focal guide above
word_row     : ORP word
word_row + 1 : ╵  focal guide below
```

| Region | Content |
|---|---|
| Sentence context | The current sentence rendered in a dim/muted style, with the active word highlighted or omitted to avoid duplication. Positioned 3 rows above the ORP word row. |
| Focal word | The current word, ORP-aligned to the focal column. |
| Focal guide | Small tick marks (╷ above, ╵ below) at the focal column. Visible at all times, including when paused. |
| Status bar | Current WPM, word position (current / total), elapsed time, estimated time remaining. Estimated remaining is computed as `(total_words - current_word) / current_WPM * 60` seconds. This is a simple approximation that responds immediately to WPM changes. |
| Progress bar | Proportional bar showing reading progress. |

#### 11.7.2 ORP Highlight Style

- The ORP character is rendered in **bold** weight with a **red** foreground color (default).
- All other characters in the word are rendered in the terminal's default foreground color at normal weight.
- The specific red value and all other colors are configurable (see 11.9).

#### 11.7.3 Focal Guide Style

Minimal tick marks: a small Unicode marker (╷) directly above the focal column and (╵) directly below. These persist at all times regardless of playback state.

### 11.8 Position Persistence (Auto-Resume)

The system silently saves the current word index on every exit (normal, quit, or signal). On subsequent launch with the same input, playback resumes from the saved position without prompting.

**Identity key:** Positions are keyed by a hash of the file's content (e.g., first 8 bytes of SHA-256). This ensures that modified files do not resume into stale positions.

**Storage location:** `~/.spritzerli_history` (or a dedicated file alongside the config). Format: one entry per line, `<content_hash>\t<word_index>\t<timestamp>\t<file_path>`.

**Stdin:** Position saving is not available for stdin input (no stable identity). Stdin sessions always start from the beginning.

**Override:** A `--from-start` flag forces playback from word 0 regardless of saved state.

**Growth:** The history file is append-only and grows without bound in v1. Each entry is ~100 bytes, so even thousands of sessions produce a negligibly small file. Deduplication and rotation are deferred to v2.

### 11.9 Configuration

Persistent configuration is stored in **`~/.spritzerlirc`** in TOML format. CLI flags override config file values.

**Config schema:**

```toml
# Default words per minute
wpm = 300

# WPM adjustment step per keypress
wpm_step = 25

# Punctuation delay scale factor (1.0 = canonical delays, 0.0 = no delays)
punct_scale = 1.0

# Colors (ANSI color names or 256-color codes)
[colors]
orp_fg = "red"
orp_bold = true
word_fg = "white"
context_fg = "gray"
progress_bar = "blue"
progress_bg = "darkgray"
status_fg = "white"

# Session log path (empty string to disable)
session_log = "~/.spritzerli_log"
```

All fields are optional. Missing fields use built-in defaults. Unknown fields are ignored (forward-compatible).

### 11.10 Session Logging

Each completed or interrupted reading session is appended to a log file as a single tab-separated line:

```
<ISO-8601 timestamp>\t<file_path_or_stdin>\t<total_words>\t<words_read>\t<elapsed_seconds>\t<effective_wpm>
```

**Default location:** `~/.spritzerli_log` (configurable via `session_log` in config).

**Disable:** Setting `session_log = ""` in the config file disables logging entirely.

The log file is append-only. Spritzerli never reads, modifies, or rotates this file. External tools (grep, awk, a future `spritzerli stats` subcommand) can consume it.

### 11.11 Keybinding Summary

| Key | Action |
|---|---|
| Space | Play / Pause toggle |
| Up | Increase WPM by step |
| Down | Decrease WPM by step |
| Right | Skip forward one word |
| Left | Skip backward one word |
| Shift + Right | Skip to next sentence |
| Shift + Left | Skip to previous sentence |
| Ctrl + Right | Skip to next paragraph |
| Ctrl + Left | Skip to previous paragraph |
| q / Esc | Quit (save position, restore terminal) |
| Home | Jump to beginning of text |
| End | Jump to end of text (triggers summary) |

All bindings are active in both Playing and Paused states. Word/sentence/paragraph navigation while Playing does not pause playback; the new position begins playing immediately.

### 11.12 Scope and Deferral

The following are explicitly **in scope** for v1:

- All input formats (txt, md, html, epub, pdf, url)
- Full HUD with sentence context
- Multi-level navigation
- Auto-resume
- Config file
- Session log

The following are explicitly **deferred** to future versions:

- Streaming stdin mode (`--stream` flag for incremental playback without full buffering)
- Accessibility profiles (dyslexia mode, low-vision mode, screen reader compatibility)
- Built-in `spritzerli stats` subcommand for reading history analytics
- Adaptive WPM (auto-adjust based on word difficulty)
- Multi-language frequency corpora (non-English)
- Custom keybinding remapping via config
- History file rotation/compaction (see Section 11.8)

---

## Appendix A: Formula Reference Card

```
ORP(n)    = ceil(n/3)                      if 1 <= n <= 12
            floor(2.5 * log10(n) + 1.5)    if n >= 13

D_base    = 60,000 / WPM

sigma_L   = 1 + max(0, 0.1 * (n - 6))

sigma_f   = 0.8 + 0.1 * log10(r)

D_total   = (D_base * sigma_L * sigma_f) + delta_P

D_total   >= 30ms (floor)
```

## Appendix B: Glossary

| Term | Definition |
|---|---|
| RSVP | Rapid Serial Visual Presentation -- displaying text one word at a time at a fixed position |
| OVP | Optimal Viewing Position -- the fixation point that minimizes word recognition time in natural reading |
| ORP | Optimal Recognition Point -- the engineered equivalent of OVP used in RSVP software to align words |
| Focal column | The fixed screen column where the ORP character is always placed |
| D_base | Base display duration in milliseconds, derived from target WPM |
| sigma_L | Length scaling factor -- multiplicative penalty for long words |
| sigma_f | Frequency scaling factor -- multiplicative adjustment based on word rarity |
| delta_P | Punctuation delay -- additive milliseconds for cognitive wrap-up at syntactic boundaries |
| Saccade | A rapid eye movement between fixation points during natural reading |
| Fovea | The central region of the retina providing highest visual acuity (~2 degrees) |
| Zipf's Law | The observation that word frequency is inversely proportional to rank |
