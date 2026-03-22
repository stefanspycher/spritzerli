/// Default rank for unknown words (spec §2.4)
pub const DEFAULT_RANK: u32 = 25_000;

include!(concat!(env!("OUT_DIR"), "/word_freq.rs"));

/// Look up the frequency rank for a lowercase word.
/// Returns DEFAULT_RANK for unknown words.
pub fn rank(word: &str) -> u32 {
    WORD_FREQ.get(word).copied().unwrap_or(DEFAULT_RANK)
}

/// Zipfian frequency scaling factor (spec §2.4).
/// sigma_f = 0.8 + 0.1 * log10(r)
pub fn sigma_f(r: u32) -> f64 {
    let r = r.max(1) as f64;
    0.8 + 0.1 * r.log10()
}
