use crate::frequency;
use crate::orp;
use crate::tokenizer::Token;

/// Computed timing for a single word (spec §10.3)
#[derive(Debug, Clone, Copy)]
pub struct WordTiming {
    /// Display duration in milliseconds
    pub duration_ms: u64,
    /// 1-indexed ORP character position
    pub orp_index: usize,
}

/// Minimum display duration in milliseconds (spec §2.6)
pub const MIN_DURATION_MS: u64 = 30;

/// Length scaling factor sigma_L (spec §2.3)
pub fn sigma_l(n: usize) -> f64 {
    1.0 + (0.1 * (n as f64 - 6.0)).max(0.0)
}

/// Punctuation delay delta_P in milliseconds (spec §2.5 + §11.6).
/// `punct_scale` is the configurable multiplier (default 1.0).
pub fn delta_p(token: &Token, punct_scale: f64) -> u64 {
    let scale = punct_scale.max(0.0);
    let from_punct = (token.trailing_punct.delay_ms() as f64 * scale).round() as u64;
    if token.has_paragraph_break_after {
        let para_scaled = (900.0 * scale).round() as u64;
        from_punct.max(para_scaled)
    } else {
        from_punct
    }
}

/// Compute the total word timing for `token` at `wpm` words per minute (spec §2.6).
///
/// `punct_scale` is the punctuation delay multiplier from config §11.6 (default 1.0).
/// All intermediate arithmetic is in f64; duration is rounded to u64 only at the end.
pub fn compute(token: &Token, wpm: u32, punct_scale: f64) -> WordTiming {
    let n = token.length;
    let orp_index = orp::orp_index(n);

    // D_base = 60,000 / WPM  (milliseconds, full f64 precision)
    let d_base: f64 = 60_000.0 / (wpm.max(1) as f64);

    let sl = sigma_l(n);
    let r = frequency::rank(&token.clean);
    let sf = frequency::sigma_f(r);
    let dp = delta_p(token, punct_scale) as f64;

    let d_total = (d_base * sl * sf) + dp;

    // Floor at 30ms
    let duration_ms = (d_total.round() as u64).max(MIN_DURATION_MS);

    WordTiming {
        duration_ms,
        orp_index,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokenizer::{tokenize, Punctuation};

    fn make_token(word: &str) -> Token {
        let (mut tokens, _, _) = tokenize(word);
        tokens.remove(0)
    }

    #[test]
    fn sigma_l_floor_at_one() {
        for n in 0..=6 {
            assert!(
                (sigma_l(n) - 1.0).abs() < 1e-9,
                "sigma_l({n}) should be 1.0"
            );
        }
    }

    #[test]
    fn sigma_l_values() {
        assert!((sigma_l(7) - 1.1).abs() < 1e-9);
        assert!((sigma_l(8) - 1.2).abs() < 1e-9);
        assert!((sigma_l(10) - 1.4).abs() < 1e-9);
        assert!((sigma_l(12) - 1.6).abs() < 1e-9);
        assert!((sigma_l(15) - 1.9).abs() < 1e-9);
    }

    #[test]
    fn sigma_f_known_ranks() {
        // sigma_f = 0.8 + 0.1 * log10(r)
        assert!((frequency::sigma_f(1) - 0.8).abs() < 1e-9);
        assert!((frequency::sigma_f(100) - 1.0).abs() < 1e-9);
        assert!((frequency::sigma_f(1000) - 1.1).abs() < 1e-9);
        assert!((frequency::sigma_f(10000) - 1.2).abs() < 1e-9);
        // default rank 25000 => 0.8 + 0.1*log10(25000) ≈ 0.8 + 0.1*4.398 ≈ 1.24
        let sf25k = frequency::sigma_f(25_000);
        assert!((sf25k - 1.2398).abs() < 0.001, "sigma_f(25000) ≈ 1.24, got {sf25k}");
    }

    #[test]
    fn punctuation_delays() {
        assert_eq!(Punctuation::None.delay_ms(), 0);
        assert_eq!(Punctuation::Period.delay_ms(), 400);
        assert_eq!(Punctuation::Exclamation.delay_ms(), 400);
        assert_eq!(Punctuation::Question.delay_ms(), 400);
        assert_eq!(Punctuation::Comma.delay_ms(), 175);
        assert_eq!(Punctuation::Semicolon.delay_ms(), 225);
        assert_eq!(Punctuation::Colon.delay_ms(), 225);
        assert_eq!(Punctuation::Quote.delay_ms(), 50);
        assert_eq!(Punctuation::EmDash.delay_ms(), 150);
        assert_eq!(Punctuation::Ellipsis.delay_ms(), 350);
    }

    #[test]
    fn paragraph_break_overrides_punct_delay() {
        let (tokens, _, _) = tokenize("hello.\n\nworld");
        // First token has period + paragraph break → max(400*1.0, 900*1.0) = 900
        assert_eq!(delta_p(&tokens[0], 1.0), 900);
    }

    #[test]
    fn thirty_ms_floor() {
        let tok = make_token("a");
        let timing = compute(&tok, 50_000, 1.0);
        assert!(timing.duration_ms >= 30);
    }

    #[test]
    fn d_total_integration() {
        let tok = make_token("hello");
        let timing = compute(&tok, 300, 1.0);
        let r = frequency::rank("hello");
        let expected = (200.0 * sigma_l(5) * frequency::sigma_f(r)).round() as u64;
        assert_eq!(timing.duration_ms, expected.max(MIN_DURATION_MS));
    }

    #[test]
    fn f64_precision_vs_integer() {
        let tok = make_token("the");
        let _ = compute(&tok, 350, 1.0);
    }

    #[test]
    fn punct_scale_zero_suppresses_delays() {
        let (tokens, _, _) = tokenize("hello.\n\nworld");
        // With scale=0.0 all delays vanish
        assert_eq!(delta_p(&tokens[0], 0.0), 0);
    }

    #[test]
    fn punct_scale_half_halves_delays() {
        let (tokens, _, _) = tokenize("hello,");
        // comma = 175ms * 0.5 = 87ms (rounded)
        assert_eq!(delta_p(&tokens[0], 0.5), 88); // 175 * 0.5 = 87.5 → 88
    }

    #[test]
    fn punct_scale_default_unchanged() {
        let (tokens, _, _) = tokenize("hello.");
        assert_eq!(delta_p(&tokens[0], 1.0), 400);
    }
}
