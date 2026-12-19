//! IEC 61672-1 frequency weighting.

/// Additive offset that normalizes A-weighting to 0 dB at 1 kHz.
pub const A_WEIGHT_1KHZ_OFFSET_DB: f64 = 2.00;

/// IEC 61672 analog A-weighting curve, in dB.
///
/// `A(f) = 20 log10(R_A(f)) + 2.00` with
/// `R_A(f) = 12194² f⁴ / [(f²+20.6²) √((f²+107.7²)(f²+737.9²)) (f²+12194²)]`.
pub fn a_weight_db(freq_hz: f64) -> f64 {
    let f = freq_hz.abs();
    if f < 1.0e-6 {
        return -150.0;
    }
    let f2 = f * f;
    let num = 12194.0 * 12194.0 * f2 * f2;
    let den = (f2 + 20.6 * 20.6)
        * ((f2 + 107.7 * 107.7) * (f2 + 737.9 * 737.9)).sqrt()
        * (f2 + 12194.0 * 12194.0);
    20.0 * (num / den).log10() + A_WEIGHT_1KHZ_OFFSET_DB
}

/// Linear power gain corresponding to [`a_weight_db`].
pub fn a_weight_power_gain(freq_hz: f64) -> f64 {
    10f64.powf(a_weight_db(freq_hz) / 10.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_weighting_is_zero_db_at_1khz() {
        let a = a_weight_db(1000.0);
        assert!(
            a.abs() < 0.05,
            "IEC 61672 A-weighting at 1 kHz must be 0.0 dB, got {a}"
        );
    }

    #[test]
    fn a_weighting_table_spots() {
        // IEC 61672 nominal values (rounded to 0.1 dB).
        let cases = [
            (31.5, -39.4),
            (63.0, -26.2),
            (125.0, -16.1),
            (250.0, -8.6),
            (500.0, -3.2),
            (1000.0, 0.0),
            (2000.0, 1.2),
            (4000.0, 1.0),
            (8000.0, -1.1),
            (16000.0, -6.6),
        ];
        for (f, expected) in cases {
            let got = a_weight_db(f);
            assert!(
                (got - expected).abs() < 0.25,
                "A({f}) = {got}, expected ≈ {expected}"
            );
        }
    }
}
