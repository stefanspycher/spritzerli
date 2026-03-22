use anyhow::{bail, Result};
use clap::Parser;
use crossterm::{
    cursor,
    event::{DisableMouseCapture, EnableMouseCapture},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use spritzerli_lib::{config, history, input, renderer::Renderer, tokenizer};
use std::io::stdout;
use std::panic;
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "spritzerli",
    about = "RSVP speed reader – display one word at a time, aligned to the Optimal Recognition Point",
    version
)]
struct Cli {
    /// File to read (.txt, .md, .html, .epub, .pdf)
    file: Option<PathBuf>,

    /// Target words per minute
    #[arg(short, long)]
    wpm: Option<u32>,

    /// Fetch and read text from a URL
    #[arg(short = 'u', long)]
    url: Option<String>,

    /// Start from beginning, ignoring any saved position
    #[arg(long)]
    from_start: bool,

    /// Read text from system clipboard
    #[arg(short = 'c', long)]
    clipboard: bool,
}

fn main() {
    if let Err(e) = run() {
        // Ensure terminal is restored before printing error
        let _ = disable_raw_mode();
        let _ = execute!(stdout(), LeaveAlternateScreen, cursor::Show, DisableMouseCapture);
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();

    // Load and apply config
    let config = config::load();
    let config = config::apply_cli_overrides(config, cli.wpm);

    // Resolve input source (precedence: file > url > clipboard > stdin)
    let source = match (cli.file, cli.url, cli.clipboard) {
        (Some(path), _, _) => input::InputSource::File(path),
        (None, Some(url), _) => input::InputSource::Url(url),
        (None, None, true) => input::InputSource::Clipboard,
        (None, None, false) => {
            // Check if stdin is a TTY — if so, show help
            if atty::is(atty::Stream::Stdin) {
                bail!("No input provided. Pass a file path, --url, --clipboard, or pipe text via stdin.\n\nUsage: spritzerli [OPTIONS] [FILE]");
            }
            input::InputSource::Stdin
        }
    };

    let loaded = source.load()?;

    // Tokenize
    let (tokens, sentence_starts, paragraph_starts) = tokenizer::tokenize(&loaded.text);

    if tokens.is_empty() {
        eprintln!("Notice: No words found in input.");
        std::process::exit(0);
    }

    // Load saved position (unless --from-start)
    let initial_word = if cli.from_start {
        0
    } else if let Some(ref hash) = loaded.content_hash {
        history::load_position(hash).unwrap_or(0)
    } else {
        0
    };

    // Set up panic hook to restore terminal
    let default_panic = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let _ = disable_raw_mode();
        let _ = execute!(stdout(), LeaveAlternateScreen, cursor::Show, DisableMouseCapture);
        default_panic(info);
    }));

    // Enter raw/alternate screen mode
    enable_raw_mode()?;
    let mut out = stdout();
    execute!(out, EnterAlternateScreen, EnableMouseCapture, cursor::Hide)?;

    // Build renderer (validates terminal width)
    let renderer = match Renderer::new(config.colors.clone()) {
        Ok(r) => r,
        Err(e) => {
            disable_raw_mode()?;
            execute!(out, LeaveAlternateScreen, cursor::Show, DisableMouseCapture)?;
            bail!("{e}");
        }
    };

    // Build and run player
    let player = spritzerli_lib::player::Player::new(
        tokens,
        sentence_starts,
        paragraph_starts,
        config,
        loaded.content_hash,
        loaded.source_label,
        initial_word,
    );

    let result = player.run(&renderer);

    // Always restore terminal
    let _ = disable_raw_mode();
    let _ = execute!(out, LeaveAlternateScreen, cursor::Show, DisableMouseCapture);

    result
}
