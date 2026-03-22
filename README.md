# Spritzerli

A high-performance RSVP (Rapid Serial Visual Presentation) speed-reading CLI tool written in Rust. Words stream one at a time, each aligned to its **Optimal Recognition Point (ORP)** — the character that minimizes lexical processing effort — while per-word timing adapts dynamically to word length, Zipfian frequency rank, and syntactic punctuation boundaries.

> **This project was written 100% by AI.** Every line of Rust, every algorithm, every data structure, and every configuration contract was implemented by an AI coding assistant (Cursor / Claude). No human wrote or edited source code. See [How This Was Built](#how-this-was-built) for details on the development methodology.


---

## Features

- **ORP alignment** — every word is positioned so its focal character anchors at a fixed center column, minimizing eye movement
- **Zipfian timing** — rare words display longer; high-frequency function words flash by faster; WPM changes take effect immediately on the next word
- **Punctuation delays** — periods, commas, em-dashes, and paragraph breaks each add calibrated cognitive wrap-up pauses
- **Full HUD** — sentence context above the focal word, focal guide tick marks, live WPM readout, word position, elapsed/remaining time, and a progress bar
- **Multi-level navigation** — jump by word / sentence / paragraph in both directions, during playback or while paused; playback continues without interruption when navigating during play
- **Auto-resume** — position saved per-file (SHA-256 content hash); subsequent launches resume exactly where you stopped
- **Multiple input formats** — plain text, Markdown, HTML, EPUB, PDF, URL fetch, stdin pipe, or system clipboard (`--clipboard`)
- **Config file** — `~/.spritzrc` (TOML) for WPM, step size, punctuation scale, colors, and log path
- **Session log** — append-only TSV at `~/.spritzerli_log` recording every session's words read, elapsed time, and effective WPM

---

## Install

Requires Rust 1.70+:

```bash
cargo install --path .
```

Or copy the release binary directly (single statically-linked binary, no runtime dependencies):

```bash
cp target/release/spritzerli /usr/local/bin/
```

---

## Usage

```bash
spritzerli document.txt                    # read a text file at default WPM (300)
spritzerli -w 450 chapter.md              # read Markdown at 450 WPM
spritzerli book.epub                       # read an EPUB
spritzerli paper.pdf                       # extract text layer and read a PDF
cat article.txt | spritzerli               # pipe from stdin (fully buffered before playback)
spritzerli --url https://example.com       # fetch and read a URL
spritzerli --clipboard                     # read from system clipboard
spritzerli --from-start document.txt       # ignore saved position, start from beginning
```

The application starts **paused** on the first word. Press `Space` to begin.

---

## Keybindings

| Key | Action |
|---|---|
| `Space` | Play / Pause |
| `↑` | Increase WPM by step (default 25) |
| `↓` | Decrease WPM by step |
| `→` | Next word |
| `←` | Previous word |
| `Shift+→` | Next sentence |
| `Shift+←` | Previous sentence |
| `Ctrl+→` | Next paragraph |
| `Ctrl+←` | Previous paragraph |
| `Home` | Jump to beginning |
| `End` | Jump to end (shows summary screen) |
| `q` / `Esc` | Quit (saves position, restores terminal) |

All bindings are active in both playing and paused states. Navigation during playback does not interrupt the stream.

---

## HUD Layout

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

The ORP character (the focal letter, shown here as the first `e` in "comprehend") is rendered in bold red. Focal guide ticks (╷ ╵) persist at all times to anchor your gaze.

---

## Configuration

`~/.spritzerlirc` (all fields optional):

```toml
wpm = 300
wpm_step = 25
punct_scale = 1.0   # 1.0 = canonical delays, 0.0 = suppress all punctuation pauses

[colors]
orp_fg = "red"
orp_bold = true
word_fg = "white"
context_fg = "gray"
progress_bar = "blue"
progress_bg = "darkgray"
status_fg = "white"

session_log = "~/.spritzerli_log"
```

---

## Technical Notes

- **ORP formula:** `ceil(n/3)` for words ≤ 12 characters; `floor(2.5 × log₁₀(n) + 1.5)` for longer words — derived from psycholinguistic research on the Optimal Viewing Position
- **Timing formula:** `D_total = (D_base × σ_L × σ_f) + δ_P` — base duration scaled by word length and Zipf frequency rank, plus punctuation delay; minimum floor of 30ms
- **Frequency corpus:** 50,000-entry English word frequency list embedded at compile time via `phf` — O(1) lookup, no runtime files
- **Timing loop:** event-driven using `crossterm::event::poll` with `D_total` as timeout — no spin loop; drift compensation maintains aggregate WPM accuracy
- **Clock:** monotonic clock throughout; no wall-clock drift
- **All arithmetic:** `f64` throughout; durations rounded to `u64` ms only at the timing loop boundary
- **Terminal safety:** restored on all exit paths — normal completion, quit, error, panic, and signals — via Drop guard and panic hook
- **Single binary:** statically linked, no shared libraries, no data files, no runtime

---

## How This Was Built

This project was developed using a **specification-first, AI-implemented** methodology:

1. **The spec came first.** [`specification.md`](specification.md) was written as a complete, binding technical contract before any code was produced. It defines every algorithm (ORP formula, timing equations, tokenization rules), every data structure, every rendering detail, and every platform behavior down to exact millisecond values.

2. **The spec is sacrosanct.** A Cursor AI rule enforces that `specification.md` is the single source of truth. The AI coding assistant is instructed to never write code that violates the spec, to treat it as always current, and — critically — to update the spec atomically with every code change. Any behavioral change, no matter how small, must be reflected in the spec in the same response as the implementation. If a requested change conflicts with the spec, the assistant must stop, quote the conflict, propose two remedies, and wait for a decision before writing code.

3. **100% AI implementation.** Given the spec as a contract, the AI wrote all Rust source code, designed the module architecture, implemented every algorithm, chose dependencies, and handled edge cases — without any human-authored source edits.

This approach demonstrates that a rigorous written specification can serve as the complete interface between a human designer and an AI implementer, with the spec acting as both the design document and the verification oracle.

---

## Platform

- **OS:** Linux (kernel 4.x+) and macOS (10.15+)
- **Terminal:** Any ANSI-compatible terminal emulator; 256-color recommended; minimum 80×24
- **Startup:** < 100ms for files up to 1MB
- **Memory:** < 50MB for files up to 1MB
- **CPU:** < 5% of a single core during playback
