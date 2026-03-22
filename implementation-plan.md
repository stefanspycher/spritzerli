# Spritz CLI Implementation Plan

**Overview:** Build a Rust-based RSVP speed-reading CLI application implementing the ORP alignment, Zipfian frequency scaling, and punctuation-aware timing algorithms. This plan is derived from and subordinate to `specification.md`.

---

## Language Choice: Rust

The core technical constraint from the theory is **precise millisecond-level timing**. At 500 WPM, the base duration is 120ms per word -- timing jitter from garbage collection or interpreter overhead becomes perceptible. Here is how the candidates compare:

- **Rust** -- Sub-ms timing (no GC), best terminal UI ecosystem (`ratatui` + `crossterm`), single static binary, compile-time word frequency embedding via `phf`, excellent Unicode handling. **Recommended.**
- **Go** -- Single binary, fast dev cycle, good TUI (`bubbletea`), but GC pauses (1-5ms) are a concern for precise temporal control.
- **Python** -- Fastest prototyping, rich NLP ecosystem, but GIL + interpreter jitter, requires runtime, painful distribution.
- **C** -- Maximum timing control, ncurses is solid, but no modern package management, manual memory management, much more development effort.

Rust wins because the domain is inherently systems-level: tight timing loops, terminal raw mode, signal handling, and the value proposition depends entirely on precise temporal control.

---

## Architecture

```mermaid
flowchart TD
    subgraph input [Input Layer]
        FileReader["File Reader"]
        StdinReader["Stdin Pipe"]
        UrlFetcher["URL Fetcher"]
    end

    subgraph format [Format Conversion Layer]
        PlainText["Plain Text passthrough"]
        MarkdownStrip["Markdown stripper"]
        HtmlExtract["HTML text extractor"]
        EpubExtract["EPUB spine extractor"]
        PdfExtract["PDF text extractor"]
    end

    subgraph core [Core Engine]
        Tokenizer["Tokenizer"]
        SentenceIndex["Sentence/Paragraph Indexer"]
        OrpCalc["ORP Calculator"]
        FreqLookup["Frequency Lookup"]
        TimingEngine["Timing Engine"]
    end

    subgraph presentation [Presentation Layer]
        Player["Player State Machine"]
        Renderer["Terminal Renderer"]
        Summary["Summary Screen"]
    end

    subgraph persistence [Persistence Layer]
        Config["Config ~/.spritzrc"]
        History["Position History ~/.spritz_history"]
        SessionLog["Session Log ~/.spritz_log"]
    end

    FileReader --> PlainText
    FileReader --> MarkdownStrip
    FileReader --> HtmlExtract
    FileReader --> EpubExtract
    FileReader --> PdfExtract
    StdinReader --> PlainText
    UrlFetcher --> HtmlExtract

    PlainText --> Tokenizer
    MarkdownStrip --> Tokenizer
    HtmlExtract --> Tokenizer
    EpubExtract --> Tokenizer
    PdfExtract --> Tokenizer

    Tokenizer --> SentenceIndex
    Tokenizer --> OrpCalc
    Tokenizer --> FreqLookup
    SentenceIndex --> Player
    OrpCalc --> TimingEngine
    FreqLookup --> TimingEngine
    TimingEngine --> Player
    Player --> Renderer
    Player --> Summary

    Config --> Player
    Config --> Renderer
    History --> Player
    Player --> History
    Player --> SessionLog
```

### Player State Machine

```mermaid
stateDiagram-v2
    [*] --> Paused: Launch (show first word)
    Paused --> Playing: Space
    Playing --> Paused: Space
    Playing --> Playing: Timer fires (next word)
    Playing --> Playing: Up/Down (adjust WPM)
    Playing --> Playing: Navigation keys (jump)
    Paused --> Paused: Navigation keys (jump)
    Playing --> Summary: Last word displayed
    Playing --> Summary: End key
    Paused --> Summary: End key
    Summary --> [*]: Any key (exit)
    Playing --> [*]: q / Esc (save + exit)
    Paused --> [*]: q / Esc (save + exit)
```

### Per-Word Data Flow

```mermaid
flowchart LR
    Word["word_i"] --> Length["n = len"]
    Word --> Punct["delta_P = punct delay"]
    Word --> Rank["r = freq rank"]
    Length --> SigmaL["sigma_L = 1 + max(0, 0.1*(n-6))"]
    Length --> ORP["I_ORP = ceil(n/3) or log formula"]
    Rank --> SigmaF["sigma_f = 0.8 + 0.1*log10(r)"]
    SigmaL --> Dtotal["D_total = D_base * sigma_L * sigma_f + delta_P"]
    SigmaF --> Dtotal
    Punct --> Dtotal
    ORP --> Render["Render: left | ORP_char | right"]
    Dtotal --> Render
```

---

## Project Structure

```
spritz/
├── Cargo.toml
├── build.rs                     # Generates phf map from word frequency data
├── README.md
├── data/
│   └── en_word_freq.txt         # Top 50k English word frequencies (embedded at compile time)
├── src/
│   ├── main.rs                  # CLI entry point, clap argument parsing
│   ├── lib.rs                   # Public API re-exports
│   ├── orp.rs                   # ORP/OVP calculation engine
│   ├── frequency.rs             # Word frequency lookup (compile-time phf::Map)
│   ├── timing.rs                # Word timing engine (sigma_L, sigma_f, delta_P)
│   ├── tokenizer.rs             # Text parsing, punctuation detection, sentence/paragraph boundaries
│   ├── format/
│   │   ├── mod.rs               # Format detection and dispatch
│   │   ├── plain.rs             # Plain text passthrough
│   │   ├── markdown.rs          # Markdown stripping
│   │   ├── html.rs              # HTML text extraction
│   │   ├── epub.rs              # EPUB spine extraction
│   │   └── pdf.rs               # PDF text extraction (best-effort)
│   ├── input.rs                 # Input source abstraction (file, stdin, URL)
│   ├── config.rs                # ~/.spritzrc TOML parsing with defaults
│   ├── history.rs               # Position persistence (auto-resume via content hash)
│   ├── session_log.rs           # Append-only session logging
│   ├── player.rs                # Playback state machine with multi-level navigation
│   ├── renderer.rs              # Terminal rendering: HUD, focal word, sentence context
│   └── summary.rs               # End-of-session summary screen
└── tests/
    ├── orp_test.rs
    ├── timing_test.rs
    ├── tokenizer_test.rs
    ├── format_test.rs
    ├── config_test.rs
    ├── history_test.rs
    ├── session_log_test.rs
    ├── player_test.rs
    ├── renderer_test.rs
    ├── error_test.rs
    ├── input_test.rs
    ├── boundary_test.rs
    └── integration_test.rs
```

---

## Dependencies

| Crate | Purpose | Phase |
|---|---|---|
| `ratatui` | Terminal UI framework | 4 |
| `crossterm` | Terminal backend (raw mode, events, colors) | 4 |
| `clap` (derive) | CLI argument parsing | 1 |
| `phf` / `phf_codegen` | Compile-time perfect hash map for word frequencies | 1 |
| `unicode-segmentation` | Word boundary detection | 2 |
| `toml` + `serde` + `serde_derive` | Config file parsing (~/.spritzrc) | 3 |
| `sha2` | Content hashing for auto-resume identity keys | 3 |
| `dirs` | Home directory / XDG path resolution | 3 |
| `chrono` | ISO-8601 timestamps for session log | 3 |
| `pulldown-cmark` | Markdown to plain text conversion | 2 |
| `scraper` | HTML text extraction (CSS selector based) | 2 |
| `epub` | EPUB spine extraction | 2 |
| `pdf-extract` | PDF text layer extraction (best-effort) | 2 |
| `reqwest` (blocking) | URL fetching | 2 |

---

## Phase 1: Project Scaffold and Core Math

### Cargo.toml and build.rs

Initialize the Rust project with all dependencies. The `build.rs` script reads `data/en_word_freq.txt` and generates a `phf::Map<&str, u32>` written to `$OUT_DIR/word_freq.rs`, which is `include!`-ed into `frequency.rs`.

### src/orp.rs -- ORP Calculator

Implements the unified formula (spec Section 2.1):

```rust
pub fn orp_index(n: usize) -> usize {
    match n {
        0 => 0,
        1..=12 => {
            let raw = ((n as f64) / 3.0).ceil() as usize;
            raw.clamp(1, n)
        }
        _ => {
            let raw = (2.5 * (n as f64).log10() + 1.5).floor() as usize;
            raw.clamp(1, n)
        }
    }
}
```

The ORP index is 1-indexed. The clamp to `[1, n]` satisfies the spec's post-condition. Must satisfy the normative verification table from spec Section 2.1 (note: n=25 → 4, not 5).

### src/frequency.rs -- Word Frequency Lookup

Compile-time `phf::Map<&str, u32>` mapping lowercase words to frequency ranks. Exposes:

```rust
pub fn rank(word: &str) -> u32;
pub fn sigma_f(rank: u32) -> f64 { 0.8 + 0.1 * (rank as f64).log10() }
```

Unknown words default to rank 25,000 (spec Section 2.4).

### src/timing.rs -- Timing Engine

Combines all three scaling factors (spec Section 2.6):

```rust
pub struct WordTiming {
    pub duration_ms: u64,
    pub orp_index: usize,
}

pub fn compute(token: &Token, wpm: u32) -> WordTiming;
```

The timing engine computes `D_base = 60_000.0 / wpm as f64` internally to maintain full f64 precision.

Formula: `D_total = (D_base * sigma_L * sigma_f) + delta_P`

- `sigma_L = 1 + max(0, 0.1 * (n - 6))`
- `sigma_f = 0.8 + 0.1 * log10(r)`
- `delta_P` per spec Section 2.5 punctuation table; when `token.has_paragraph_break_after` is true, effective delay = `max(delta_P_from_trailing_punct, 900)`
- 30ms minimum floor enforced

All intermediate math in f64, rounded to u64 only at the output boundary. Called on-demand per word (not precomputed), so WPM changes take effect immediately.

---

## Phase 2: Tokenizer, Format Conversion, and Input

### src/tokenizer.rs

Token structure per spec Section 3.1, extended with sentence/paragraph boundary tracking:

```rust
pub struct Token {
    pub display: String,
    pub clean: String,
    pub length: usize,
    pub trailing_punct: Punctuation,
    pub has_paragraph_break_after: bool,
    pub is_paragraph_start: bool,
    pub is_sentence_start: bool,
    pub sentence_index: usize,
    pub paragraph_index: usize,
}
```

The tokenizer also builds two auxiliary index vectors:

- `sentence_starts: Vec<usize>` -- word indices where each sentence begins
- `paragraph_starts: Vec<usize>` -- word indices where each paragraph begins

These are consumed by the player for multi-level navigation (spec Section 11.5).

**Sentence detection:** A sentence boundary is a token whose trailing punctuation is `.`, `!`, or `?`, followed by a token that begins with an uppercase letter or is a paragraph start (spec Section 11.5). Tokens whose clean form matches the built-in abbreviation exclusion list (see spec Section 11.5) do NOT trigger a sentence boundary on a trailing period.

Tokenization rules follow spec Section 3.2 (splitting, paragraph detection, punctuation stripping, empty token merging, hyphenated compounds, contractions, numeric tokens, numeric literal period detection via `\d+\.\d+` pattern).

### src/format/ -- Format Conversion

All format converters implement a common trait:

```rust
pub trait FormatConverter {
    fn to_plain_text(&self, input: &[u8]) -> Result<String>;
}
```

| Module | Input | Strategy |
|---|---|---|
| `plain.rs` | .txt, stdin | Passthrough (UTF-8 validation only) |
| `markdown.rs` | .md | `pulldown-cmark` parse + walk events, emit text nodes, collapse formatting. Remove fenced and indented code blocks entirely. Preserve inline code (backtick spans) as plain text. |
| `html.rs` | .html | `scraper` parse, extract `<body>` text, strip `<script>`/`<style>`, preserve `<p>` as paragraph breaks |
| `epub.rs` | .epub | Unzip, read OPF spine order, extract XHTML documents in sequence, pipe each through HTML converter |
| `pdf.rs` | .pdf | `pdf-extract` text layer; warn to stderr if no text layer found |

Format detection (spec Section 11.1): automatic based on file extension. Fallback to content sniffing (magic bytes for EPUB zip, PDF header `%PDF`). Stdin is always treated as plain text.

### src/input.rs

Input source abstraction:

- `InputSource::File(PathBuf)` -- read file, detect format, convert to plain text
- `InputSource::Stdin` -- buffer entire stdin before playback begins (streaming mode deferred to v2)
- `InputSource::Url(String)` -- HTTP GET via `reqwest`, pipe through HTML extractor

All sources produce a `String` that feeds into the tokenizer. The `File` variant also computes a SHA-256 content hash (first 8 bytes) for position persistence keying.

---

## Phase 3: Configuration and Persistence

### src/config.rs

Parses `~/.spritzrc` (TOML) with serde. All fields optional, defaults applied for missing fields.

```rust
pub struct Config {
    pub wpm: u32,              // default: 300
    pub wpm_step: u32,         // default: 25
    pub colors: ColorConfig,
    pub session_log: Option<PathBuf>,  // default: ~/.spritz_log, None to disable
}

pub struct ColorConfig {
    pub orp_fg: Color,         // default: Red
    pub orp_bold: bool,        // default: true
    pub word_fg: Color,        // default: White
    pub context_fg: Color,     // default: Gray
    pub progress_bar: Color,   // default: Blue
    pub progress_bg: Color,    // default: DarkGray
    pub status_fg: Color,      // default: White
}
```

CLI flags override config values. Config file is loaded once at startup. Missing file is not an error (use all defaults). Malformed file is a warning to stderr, then defaults.

### src/history.rs

Position persistence per spec Section 11.8.

```rust
pub fn load_position(content_hash: &str) -> Option<usize>;
pub fn save_position(content_hash: &str, word_index: usize, file_path: &str);
```

Storage: `~/.spritz_history`, one TSV line per entry: `<content_hash>\t<word_index>\t<ISO-8601 timestamp>\t<file_path>`.

On load, scan file for matching hash and return the most recent word index. On save, append a new line (do not deduplicate; the most recent line for a hash wins on next load).

Stdin input has no content hash; position saving is skipped.

The `--from-start` CLI flag bypasses position loading.

### src/session_log.rs

Append-only session logging per spec Section 11.10.

```rust
pub fn log_session(path: &Path, entry: &SessionEntry);

pub struct SessionEntry {
    pub timestamp: DateTime<Utc>,
    pub source: String,
    pub total_words: usize,
    pub words_read: usize,
    pub elapsed_seconds: f64,
    pub effective_wpm: f64,
}
```

Output format: TSV, one line per session. Disabled when `session_log` config is empty string.

---

## Phase 4: Terminal Rendering and Player

### src/renderer.rs -- Terminal UI

Uses `ratatui` with `crossterm` backend. Full HUD layout per spec Section 11.7.1:

```
┌──────────────────────────────────────────────────┐
│                                                  │
│   ...the dim context of the current sentence...  │
│                                                  │
│              ╷                                   │
│         c o m p r e h e n d                      │
│              ╵                                   │
│                                                  │
│   420 WPM        137 / 2,841     02:14 / ~08:30  │
│   ━━━━━━━━━━━━━━━━━░░░░░░░░░░░░░░░░░░░░░░░░░░░  │
└──────────────────────────────────────────────────┘
```

| Region | Implementation |
|---|---|
| Sentence context | Render the tokens of the current sentence in dim/muted color (`context_fg`). The active word is highlighted or bolded within the sentence to show position. |
| Focal word | ORP-aligned to the focal column (horizontal center). ORP character in bold + `orp_fg` color. Remaining characters in `word_fg`. |
| Focal guide | Unicode tick marks: ╷ above, ╵ below the focal column. Rendered at all times. |
| Status bar | Left: current WPM. Center: word position (current / total). Right: elapsed / estimated remaining. |
| Progress bar | Proportional fill bar using `━` (filled) and `░` (empty) in `progress_bar` / `progress_bg` colors. |

Colors are sourced from the loaded `Config`. The renderer accepts a `&ColorConfig` reference.

Immediate-mode rendering: redraw only when word changes or on user input (WPM change, resize). No fixed-tick redraw loop.

### src/summary.rs -- Summary Screen

Rendered after the final word is displayed or when End is pressed (spec Section 11.3):

```
┌──────────────────────────────────────────────────┐
│                                                  │
│                Reading Complete                  │
│                                                  │
│   Source:       chapter-03.txt                   │
│   Total words:  2,841                            │
│   Elapsed:      08:27                            │
│   Effective WPM: 336                             │
│                                                  │
│              Press any key to exit               │
│                                                  │
└──────────────────────────────────────────────────┘
```

Waits for any keypress, then triggers session log write and exit.

### src/player.rs -- Playback State Machine

States: **Paused** (initial), **Playing**, **Summary** (terminal).

Keybindings per spec Section 11.11:

| Key | Action |
|---|---|
| Space | Play / Pause toggle |
| Up | Increase WPM by `wpm_step` |
| Down | Decrease WPM by `wpm_step` |
| Right | Skip forward 1 word |
| Left | Skip backward 1 word |
| Shift + Right | Skip to next sentence start |
| Shift + Left | Skip to current/previous sentence start |
| Ctrl + Right | Skip to next paragraph start |
| Ctrl + Left | Skip to current/previous paragraph start |
| Home | Jump to word index 0 |
| End | Jump to end, trigger Summary |
| q / Esc | Save position, log session, restore terminal, exit |

Navigation while Playing does not pause; playback continues from the new position.

**Timing mechanism:** `crossterm::event::poll()` with the computed `D_total` as the timeout. The poll timeout IS the word duration. Drift compensation per spec Section 6.4: if actual display exceeds D_total, the overshoot is subtracted from the next word's timeout (minimum 30ms floor).

**On all exit paths** (quit, completion, signal, panic), the player MUST:
1. Save position to history (unless stdin)
2. Write session log entry
3. Restore terminal state (cooked mode, visible cursor, main screen buffer)

Terminal restoration uses a drop guard / panic hook to guarantee execution.

### src/main.rs -- CLI Entry Point

```
spritz [OPTIONS] [FILE]

Arguments:
  [FILE]  File to read (.txt, .md, .html, .epub, .pdf) or pipe via stdin

Options:
  -w, --wpm <WPM>         Words per minute [default: from config or 300]
  -u, --url <URL>          Fetch text from URL
      --from-start         Start from beginning, ignoring saved position
```

Startup sequence:
1. Parse CLI args (clap)
2. Load config from `~/.spritzrc` (merge with CLI overrides)
3. Resolve input source (file / stdin / URL)
4. Read and convert input to plain text (format detection + conversion)
5. Tokenize (build token vector, sentence/paragraph indices)
6. Compute content hash (file inputs only)
7. Load saved position from history (unless `--from-start` or stdin)
8. Enter alternate screen, raw mode
9. Render initial frame (first word or resumed position, paused) — word timing computed on-demand at current WPM
10. Enter event loop — each word's timing computed on-demand via `timing::compute(token, wpm)`

---

## Phase 5: Build System and Data

### build.rs

Reads `data/en_word_freq.txt` at compile time and generates a `phf::Map<&str, u32>` written to `$OUT_DIR/word_freq.rs`. This gets `include!`-ed into `frequency.rs` so the binary is fully self-contained.

### data/en_word_freq.txt

Top 50,000 English words by frequency. Sourced from SUBTLEX-US or equivalent public-domain frequency list. Format: `word\trank` per line.

---

## Phase 6: Testing

### Test Infrastructure

Test files live in `tests/`. Modules that depend on terminal interaction (player, renderer) use trait-abstracted backends so tests can inject mock terminals and synthetic input events without a real TTY.

### 6.1 Mathematical Core (tests/orp_test.rs, tests/timing_test.rs)

ORP calculation:

- `orp_index` matches every row of the normative verification table (spec Section 2.1): n = 1..12, 13, 15, 20, 25 (note: n=25 → 4)
- `orp_index(0)` returns 0
- Result is always clamped to [1, n] for non-zero n
- Large n values (50, 100) return sane indices without panic

Length scaling:

- `sigma_L` returns exactly 1.0 for n = 1 through 6
- `sigma_L` returns 1.1 for n = 7, 1.2 for n = 8, 1.4 for n = 10, 1.6 for n = 12, 1.9 for n = 15

Frequency scaling:

- `sigma_f` for rank 1 = 0.8
- `sigma_f` for rank 100 = 1.0
- `sigma_f` for rank 1000 = 1.1
- `sigma_f` for rank 10000 = 1.2
- Unknown word default rank (25000) produces sigma_f ~ 1.24

Punctuation delays:

- Each punctuation type matches the spec Section 2.5 table (period=400, comma=175, semicolon=225, colon=225, question=400, exclamation=400, quote=50, em-dash=150, ellipsis=350, paragraph=900, none=0)
- Multiple trailing punctuation (e.g., `?"`) resolves to the largest delta_P only; delays are not cumulative

Total duration:

- `D_total` integration test with hand-computed inputs: pass WPM=300, combine a known word length, known rank, and known punctuation, verify the output matches `(60000/300 * sigma_L * sigma_f) + delta_P`
- D_base precision: verify `compute(token, 350)` produces a different (more precise) result than manually truncating `60000/350` to integer first
- 30ms minimum floor: construct a scenario where the formula would produce < 30ms (very high WPM, short common word, no punctuation) and verify the output is clamped to 30
- All intermediate arithmetic is f64; verify no integer truncation artifacts by comparing a case where f64 vs integer math would diverge
- Paragraph break interaction: token with trailing period and `has_paragraph_break_after = true` receives `max(400, 900) = 900ms` delay, not cumulative 1300ms

### 6.2 Tokenizer (tests/tokenizer_test.rs)

Basic tokenization:

- Whitespace collapsing: `"hello   world"` produces two tokens
- Paragraph boundary detection: `"first\n\nsecond"` marks second token as `is_paragraph_start = true` and first token as `has_paragraph_break_after = true`
- Three or more newlines still count as a single paragraph break
- Trailing newline only (`"hello\n"`) does NOT produce a paragraph break
- Input that is only whitespace produces zero tokens

Sentence detection:

- Period followed by uppercase: `"End. Start"` produces a sentence boundary
- Period followed by lowercase: `"e.g. example"` does NOT produce a sentence boundary
- Exclamation and question marks trigger sentence boundaries when followed by uppercase
- Sentence boundary at paragraph start is detected correctly
- Abbreviation exclusion: `"Mr. Smith"` does NOT produce a sentence boundary (period after known abbreviation)
- Abbreviation exclusion: `"Dr. Watson said"` does NOT produce a sentence boundary
- Non-abbreviated word: `"End. Start"` still produces a sentence boundary

Punctuation handling:

- Leading punctuation preserved in `display`, stripped from `clean`: `"(hello)"` → display=`"(hello)"`, clean=`"hello"`
- Trailing punctuation classified correctly for each type in the delta_P table
- Multiple trailing punctuation: `'word?"'` classifies as question mark (larger delta_P), not quotation mark

Token fields:

- `clean` is always lowercase: `"Hello"` → clean=`"hello"`
- `length` counts only the clean form: `"(hello)"` → length=5
- Hyphenated compounds are single tokens: `"well-known"` → one token, length includes hyphen
- Contractions preserved: `"don't"` → single token, clean=`"don't"`
- Numeric tokens: `"2024"` → valid token, length=4
- Numeric with decimal: `"3.14"` → valid token (period is internal per `\d+\.\d+` pattern, not trailing punctuation)
- Numeric at end of sentence: `"3.14."` → period after the decimal literal is trailing punctuation (delta_P = 400)
- Mixed case: `"iPhone"` → display=`"iPhone"`, clean=`"iphone"`

Empty/degenerate tokens:

- All-punctuation token `"---"` is merged into preceding token's delay or skipped
- Standalone `"..."` is merged or skipped, not emitted as a zero-length token

Index vectors:

- `sentence_starts` and `paragraph_starts` vectors contain correct word indices for a multi-sentence, multi-paragraph input
- Single-sentence input: `sentence_starts` has one entry at index 0
- Single-paragraph input: `paragraph_starts` has one entry at index 0

### 6.3 Format Conversion (tests/format_test.rs)

Markdown:

- Headings stripped, text preserved: `"# Title\nBody"` → `"Title\nBody"` (or equivalent)
- Emphasis stripped: `"**bold** and *italic*"` → `"bold and italic"`
- Links stripped to text: `"[click](url)"` → `"click"`
- Fenced code blocks removed entirely: ````\n```python\nprint('hi')\n```\n```` → empty (no tokens)
- Indented code blocks (4+ spaces) removed entirely
- Inline code preserved: `` "use the `transform` function" `` → `"use the transform function"`
- Paragraph structure (blank lines) preserved through conversion

HTML:

- `<script>` and `<style>` elements removed entirely
- `<p>` tags produce paragraph breaks
- Nested tags stripped: `"<div><p><b>text</b></p></div>"` → `"text"`
- HTML entities decoded: `"&amp;"` → `"&"`

EPUB:

- Spine order respected: chapters extracted in reading order, not filesystem order
- XHTML content stripped to plain text through the HTML converter
- Multiple spine documents concatenated with paragraph breaks between them

PDF:

- Text extraction from a known test PDF with a text layer
- Graceful handling (warning, not crash) when PDF has no text layer

Format detection:

- `.txt` routes to plain text
- `.md` routes to markdown
- `.html` routes to HTML
- `.epub` routes to EPUB
- `.pdf` routes to PDF
- Unknown extension falls back to content sniffing (ZIP magic bytes → EPUB, `%PDF` header → PDF)
- Stdin always treated as plain text regardless of content

### 6.4 Persistence (tests/config_test.rs, tests/history_test.rs, tests/session_log_test.rs)

Config:

- Missing file returns all defaults (wpm=300, wpm_step=25, default colors)
- Partial TOML: only `wpm = 450` present → wpm=450, all other fields at defaults
- Malformed TOML: warns to stderr, returns all defaults
- Unknown fields are silently ignored (forward-compatibility)
- CLI flags override config values: config says wpm=300, CLI says --wpm=500 → 500 wins

History:

- Save/load round-trip: save position 42 for hash "abc123", load returns 42
- Most recent entry wins: save position 10, then save position 50 for same hash → load returns 50
- Missing file returns None
- Different content hash returns None (modified file does not resume into stale position)
- Stdin input: no content hash, save is a no-op, load returns None
- `--from-start` flag: saved position exists but is ignored, playback starts at 0

Session log:

- Append-only: two sessions produce two lines
- Correct TSV format: timestamp, source, total words, words read, elapsed, effective WPM all present and tab-separated
- Disabled when `session_log = ""` in config: no file written or appended
- Missing log file is created on first write

### 6.5 Player State Machine (tests/player_test.rs)

Uses a mock terminal backend and synthetic key event injection.

State transitions:

- Initial state is Paused; first word is displayed
- Space transitions Paused → Playing
- Space transitions Playing → Paused
- Displaying the last word transitions Playing → Summary
- End key from Paused transitions to Summary
- End key from Playing transitions to Summary
- q key from Playing saves position and exits
- q key from Paused saves position and exits
- Esc behaves identically to q

WPM control:

- Up arrow increases WPM by `wpm_step` (default 25)
- Down arrow decreases WPM by `wpm_step`
- WPM cannot go below 1 (D_base = 60,000ms natural floor)
- WPM change mid-playback takes effect on the next word

Navigation:

- Right arrow advances one word
- Left arrow retreats one word
- Left arrow at word 0 stays at word 0 (clamp)
- Right arrow past last word triggers Summary
- Shift+Right jumps to the start of the next sentence
- Shift+Left jumps to the start of the current sentence (or previous if already at a sentence start)
- Ctrl+Right jumps to the start of the next paragraph
- Ctrl+Left jumps to the start of the current paragraph (or previous if already at a paragraph start)
- Home jumps to word 0
- End triggers Summary
- Navigation while Playing does NOT pause; playback continues from the new position

Timing:

- Word durations match on-demand timing engine output for each token at the current WPM
- Drift compensation: if a word displays for D_total + 20ms, the next word's timeout is reduced by 20ms
- Drift compensation respects the 30ms floor: overshoot of 200ms on a word with D_total = 40ms → next word timeout = max(30, next_D_total - 200)

Exit invariants:

- On q/Esc: position is saved to history, session log entry is written
- On completion (Summary → any key): session log entry is written with full word count
- On interrupted session (quit mid-file): session log records words_read < total_words

### 6.6 Renderer (tests/renderer_test.rs)

Uses a mock terminal buffer to capture output without a real TTY.

Focal alignment:

- Word with ORP index `k` is positioned so character `k` occupies the focal column: first character at column `F - (k - 1)`
- Single-character word is centered on the focal column
- Long word (30+ characters) renders with left overflow beyond column 0 if necessary

ORP highlighting:

- The ORP character is emitted with bold + configured ORP color
- All other characters are emitted with normal weight + configured word color
- Colors respect the loaded ColorConfig

HUD elements:

- Status bar contains WPM, word position (current / total), elapsed time, estimated remaining time
- Progress bar fill proportion matches `current_word / total_words`
- Sentence context renders the current sentence in dim/context color with the active word highlighted

Display clearing:

- After rendering word N, rendering word N+1 fully clears word N's characters (no ghosting)

Terminal dimensions:

- Terminal narrower than 40 columns is rejected (error, not crash)
- Terminal resize mid-playback triggers a re-render at the new dimensions

### 6.7 Error Handling (tests/error_test.rs)

Input errors:

- File not found → exit code 1, stderr contains the file path
- File not readable (permissions) → exit code 1, stderr message
- Empty input (zero tokens after tokenization) → exit code 0, stderr notice
- Binary file detected (non-UTF-8 content) → exit code 1, stderr message
- URL fetch failure → exit code 1, stderr includes HTTP status or connection error

Terminal errors:

- Terminal too narrow (< 40 columns) → exit code 1, stderr message

Terminal restoration:

- After normal exit: terminal is in cooked mode, cursor visible, main screen buffer
- After error exit: terminal is restored before the error message prints
- After panic: drop guard restores terminal (test via `std::panic::catch_unwind` or equivalent)
- After SIGINT: terminal state is restored (test via signal injection if feasible, otherwise document as manual verification)

### 6.8 Input Source (tests/input_test.rs)

- File input: reads file, detects format by extension, converts to plain text, computes SHA-256 content hash
- Stdin input: buffers entire input, treats as plain text, content hash is None
- URL input: fetches HTTP, pipes through HTML extractor
- Content hash: same content produces same hash; different content produces different hash
- Content hash: only first 8 bytes of SHA-256 are used as the identity key

### 6.9 Boundary Conditions (tests/boundary_test.rs)

End-to-end tests for the normative edge cases in spec Section 9:

- Single-character word ("I", "a"): ORP=1, sigma_L=1.0, renders at focal column
- Single-word input: displays one word, then transitions to Summary
- Word longer than 30 characters: ORP calculated normally, no panic, rendered with left overflow
- All-punctuation token ("...", "---"): skipped or merged, does not produce a zero-length display
- Numbers ("42", "3.14"): treated as words, ORP on digit count, sigma_f at default rank
- Mixed case ("iPhone", "McDonald's"): display preserves case, frequency lookup uses lowercase
- Hyphenated ("state-of-the-art"): single token, length includes hyphens
- Repeated whitespace: collapsed, no empty tokens
- Trailing newline only: no paragraph break detected
- Input is only whitespace: zero tokens, exits with code 0

### 6.10 Integration Tests (tests/integration_test.rs)

Full-pipeline tests that exercise the complete path from input to player behavior:

- **Read and resume:** Load a file, advance to word 50, quit. Relaunch with same file → playback resumes at word 50.
- **Read with `--from-start`:** Saved position exists at word 50, launch with `--from-start` → starts at word 0.
- **Format pipeline:** Feed a markdown file through the full pipeline (input → format conversion → tokenizer → timing), verify token count and first/last token content.
- **Config override:** Config file sets wpm=350, CLI passes `--wpm 500` → timing engine receives WPM=500, computes D_base = 120ms internally.
- **Session log written on completion:** Run a full session to completion, verify a log entry was appended with correct field count and plausible values.
- **Session log written on quit:** Quit mid-file, verify a log entry was appended with `words_read < total_words`.

---

## Key Design Decisions

1. **Frequency data embedded at compile time** -- no external files needed at runtime; the binary is fully self-contained
2. **`ratatui` immediate-mode rendering** -- redraws only when word changes, not on a fixed tick, saving CPU
3. **Timing via `crossterm::event::poll` with timeout** -- the poll timeout IS the word duration, so the event loop naturally advances words while staying responsive to input
4. **All math in `f64`** -- timing engine accepts WPM as `u32` and computes `D_base` internally as f64, ensuring full precision through intermediate arithmetic; final durations rounded to `u64` ms only at the rendering boundary
5. **Monospaced font assumption** -- ORP alignment relies on character-width being uniform, which is guaranteed in terminal environments
6. **Scaling factors always on** -- no user-facing knobs for sigma_L, sigma_f, or delta_P; the algorithm is the product
7. **Format conversion as a distinct layer** -- each format converter is isolated behind a trait, making new formats additive
8. **Drop-guard terminal restoration** -- a Rust Drop impl on the player guarantees terminal cleanup even on panic or signal
9. **On-demand timing** -- word timings are computed per-word at the current WPM rather than precomputed, so WPM changes via up/down arrows take effect immediately on the next word without recomputing a timing vector

---

## CLI Surface (Final)

```bash
spritz document.txt                    # read file at default WPM (300 or config)
spritz -w 450 chapter.md              # read markdown at 450 WPM
spritz book.epub                       # read EPUB
spritz paper.pdf                       # read PDF (best-effort)
cat article.txt | spritz               # pipe from stdin
curl -s https://example.com | spritz   # pipe fetched content
spritz --url https://example.com       # fetch and read
spritz --from-start document.txt       # ignore saved position
```

---

## Implementation Todos

- [ ] Create Cargo.toml, build.rs, project structure, and full dependency manifest
- [ ] Implement ORP/OVP calculation engine in src/orp.rs
- [ ] Source word frequency list and build compile-time phf map via build.rs
- [ ] Implement timing engine (sigma_L, sigma_f, delta_P, 30ms floor) in src/timing.rs
- [ ] Implement tokenizer with sentence/paragraph boundary tracking in src/tokenizer.rs
- [ ] Implement format conversion layer: plain, markdown, HTML, EPUB, PDF in src/format/
- [ ] Implement input source abstraction (file, stdin, URL) with format detection in src/input.rs
- [ ] Implement config loading (~/.spritzrc TOML) in src/config.rs
- [ ] Implement position persistence (auto-resume via content hash) in src/history.rs
- [ ] Implement session logging (append-only TSV) in src/session_log.rs
- [ ] Build terminal renderer: HUD, sentence context, focal guide, progress bar in src/renderer.rs
- [ ] Implement summary screen in src/summary.rs
- [ ] Implement player state machine with multi-level navigation and drift compensation in src/player.rs
- [ ] Wire up CLI entry point with clap argument parsing and startup sequence in src/main.rs
- [ ] Write unit tests for ORP, timing, tokenizer, format conversion, and persistence modules
- [ ] Write player state machine tests with mock terminal and synthetic key events
- [ ] Write renderer tests with mock terminal buffer (focal alignment, ORP highlighting, HUD)
- [ ] Write error handling tests (input errors, terminal errors, terminal restoration)
- [ ] Write input source tests (file, stdin, URL, content hashing, format detection)
- [ ] Write boundary condition tests for all spec Section 9 edge cases
- [ ] Write integration tests (resume, --from-start, format pipeline, config override, session log)
