/// Compute the Optimal Recognition Point (ORP) index for a word of length `n`.
///
/// Returns a 1-indexed character position clamped to [1, n].
/// Returns 0 for n = 0 (degenerate/skip).
///
/// Spec §2.1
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normative_verification_table() {
        // spec §2.1 — these values are normative
        let cases: &[(usize, usize)] = &[
            (1, 1),
            (2, 1),
            (3, 1),
            (4, 2),
            (5, 2),
            (6, 2),
            (7, 3),
            (8, 3),
            (9, 3),
            (10, 4),
            (11, 4),
            (12, 4),
            (13, 4),
            (15, 4),
            (20, 4),
            (25, 4),
        ];
        for &(n, expected) in cases {
            assert_eq!(
                orp_index(n),
                expected,
                "orp_index({n}) should be {expected}"
            );
        }
    }

    #[test]
    fn zero_returns_zero() {
        assert_eq!(orp_index(0), 0);
    }

    #[test]
    fn always_clamped_to_range() {
        for n in 1..=100 {
            let idx = orp_index(n);
            assert!(idx >= 1 && idx <= n, "orp_index({n}) = {idx} out of range");
        }
    }

    #[test]
    fn large_values_no_panic() {
        let _ = orp_index(50);
        let _ = orp_index(100);
        let _ = orp_index(1000);
    }
}
