use crossterm::style::Color;
use dirs::home_dir;
use serde::Deserialize;
use std::path::PathBuf;

/// Resolved application configuration (spec §11.9)
#[derive(Debug, Clone)]
pub struct Config {
    pub wpm: u32,
    pub wpm_step: u32,
    /// Punctuation delay scale factor (spec §11.6). Default 1.0.
    pub punct_scale: f64,
    pub colors: ColorConfig,
    pub session_log: Option<PathBuf>,
}

/// Color configuration
#[derive(Debug, Clone)]
pub struct ColorConfig {
    pub orp_fg: Color,
    pub orp_bold: bool,
    pub word_fg: Color,
    pub context_fg: Color,
    pub progress_bar: Color,
    pub progress_bg: Color,
    pub status_fg: Color,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            wpm: 300,
            wpm_step: 25,
            punct_scale: 1.0,
            colors: ColorConfig::default(),
            session_log: home_dir().map(|h| h.join(".spritzerli_log")),
        }
    }
}

impl Default for ColorConfig {
    fn default() -> Self {
        ColorConfig {
            orp_fg: Color::Red,
            orp_bold: true,
            word_fg: Color::White,
            context_fg: Color::DarkGrey,
            progress_bar: Color::Blue,
            progress_bg: Color::DarkGrey,
            status_fg: Color::White,
        }
    }
}

/// Raw TOML deserialization (all fields optional)
#[derive(Deserialize, Default)]
struct RawConfig {
    wpm: Option<u32>,
    wpm_step: Option<u32>,
    punct_scale: Option<f64>,
    colors: Option<RawColorConfig>,
    session_log: Option<String>,
}

#[derive(Deserialize, Default)]
struct RawColorConfig {
    orp_fg: Option<String>,
    orp_bold: Option<bool>,
    word_fg: Option<String>,
    context_fg: Option<String>,
    progress_bar: Option<String>,
    progress_bg: Option<String>,
    status_fg: Option<String>,
}

fn parse_color(s: &str) -> Color {
    match s.to_lowercase().as_str() {
        "red" => Color::Red,
        "green" => Color::Green,
        "blue" => Color::Blue,
        "yellow" => Color::Yellow,
        "white" => Color::White,
        "black" => Color::Black,
        "cyan" => Color::Cyan,
        "magenta" => Color::Magenta,
        "gray" | "grey" => Color::Grey,
        "darkgray" | "darkgrey" | "dark_gray" | "dark_grey" => Color::DarkGrey,
        "darkred" | "dark_red" => Color::DarkRed,
        "darkgreen" | "dark_green" => Color::DarkGreen,
        "darkblue" | "dark_blue" => Color::DarkBlue,
        "darkyellow" | "dark_yellow" => Color::DarkYellow,
        "darkcyan" | "dark_cyan" => Color::DarkCyan,
        "darkmagenta" | "dark_magenta" => Color::DarkMagenta,
        other => {
            // Try parsing as 256-color index
            if let Ok(n) = other.parse::<u8>() {
                Color::AnsiValue(n)
            } else {
                Color::White
            }
        }
    }
}

/// Load configuration from `~/.spritzerlirc`, applying defaults for missing fields.
/// A missing file is not an error; a malformed file warns to stderr and uses defaults.
pub fn load() -> Config {
    let path = match home_dir() {
        Some(h) => h.join(".spritzerlirc"),
        None => return Config::default(),
    };

    if !path.exists() {
        return Config::default();
    }

    let content = match std::fs::read_to_string(&path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Warning: could not read ~/.spritzerlirc: {e}");
            return Config::default();
        }
    };

    let raw: RawConfig = match toml::from_str(&content) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("Warning: malformed ~/.spritzerlirc: {e} — using defaults");
            return Config::default();
        }
    };

    let defaults = Config::default();
    let default_colors = ColorConfig::default();

    let colors = if let Some(rc) = raw.colors {
        ColorConfig {
            orp_fg: rc.orp_fg.as_deref().map(parse_color).unwrap_or(default_colors.orp_fg),
            orp_bold: rc.orp_bold.unwrap_or(default_colors.orp_bold),
            word_fg: rc.word_fg.as_deref().map(parse_color).unwrap_or(default_colors.word_fg),
            context_fg: rc
                .context_fg
                .as_deref()
                .map(parse_color)
                .unwrap_or(default_colors.context_fg),
            progress_bar: rc
                .progress_bar
                .as_deref()
                .map(parse_color)
                .unwrap_or(default_colors.progress_bar),
            progress_bg: rc
                .progress_bg
                .as_deref()
                .map(parse_color)
                .unwrap_or(default_colors.progress_bg),
            status_fg: rc
                .status_fg
                .as_deref()
                .map(parse_color)
                .unwrap_or(default_colors.status_fg),
        }
    } else {
        default_colors
    };

    let session_log = match raw.session_log.as_deref() {
        Some("") => None,
        Some(p) => {
            let expanded = if p.starts_with("~/") {
                home_dir()
                    .map(|h| h.join(&p[2..]))
                    .unwrap_or_else(|| PathBuf::from(p))
            } else {
                PathBuf::from(p)
            };
            Some(expanded)
        }
        None => defaults.session_log,
    };

    Config {
        wpm: raw.wpm.unwrap_or(defaults.wpm),
        wpm_step: raw.wpm_step.unwrap_or(defaults.wpm_step),
        punct_scale: raw.punct_scale.unwrap_or(defaults.punct_scale).max(0.0),
        colors,
        session_log,
    }
}

/// Apply CLI override: if `cli_wpm` is Some, override config wpm.
pub fn apply_cli_overrides(mut config: Config, cli_wpm: Option<u32>) -> Config {
    if let Some(w) = cli_wpm {
        config.wpm = w;
    }
    config
}

/// Return the path to `~/.spritzerlirc` for informational purposes.
pub fn config_path() -> Option<PathBuf> {
    home_dir().map(|h| h.join(".spritzerlirc"))
}
