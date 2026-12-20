//! IEC 61260 base-10 octave and fractional-octave bands.

use serde::{Deserialize, Serialize};

/// One IEC 61260 band with exact mid-band frequency and edges.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Band {
    pub index: i32,
    pub nominal_hz: f64,
    pub exact_hz: f64,
    pub lower_hz: f64,
    pub upper_hz: f64,
    pub label: String,
}

const NOMINAL_THIRD: [f64; 30] = [
    25.0, 31.5, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0, 315.0, 400.0, 500.0,
    630.0, 800.0, 1000.0, 1250.0, 1600.0, 2000.0, 2500.0, 3150.0, 4000.0, 5000.0, 6300.0, 8000.0,
    10000.0, 12500.0, 16000.0, 20000.0,
];

const NOMINAL_OCTAVE: [f64; 10] = [
    31.5, 63.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

fn format_label(nominal: f64) -> String {
    if nominal >= 1000.0 {
        let k = nominal / 1000.0;
        if (k - k.round()).abs() < 1e-9 {
            format!("{}k", k.round() as i32)
        } else if (k * 10.0 - (k * 10.0).round()).abs() < 1e-6 {
            format!("{:.1}k", k)
        } else {
            format!("{:.2}k", k)
        }
    } else if (nominal - nominal.round()).abs() < 1e-9 {
        format!("{}", nominal.round() as i32)
    } else {
        format!("{nominal}")
    }
}

fn band_from_index(x: i32, fraction: i32, nominal: f64) -> Band {
    // Base-10: f_m = 1000 * 10^(x / 10) for 1/3-octave (x counted in 1/3-octave steps
    // from 1 kHz). For 1/1-octave the same x is every third 1/3-octave index.
    let exact = 1000.0 * 10f64.powf(x as f64 / 10.0);
    let half_width_decades = 0.05 * (3.0 / fraction as f64); // 1/20 decade for 1/3, 3/20 for 1/1
    let lower = exact * 10f64.powf(-half_width_decades);
    let upper = exact * 10f64.powf(half_width_decades);
    Band {
        index: x,
        nominal_hz: nominal,
        exact_hz: exact,
        lower_hz: lower,
        upper_hz: upper,
        label: format_label(nominal),
    }
}

/// IEC 61260 1/3-octave bands from 25 Hz to 20 kHz (30 bands).
pub fn third_octave_bands() -> Vec<Band> {
    // 25 Hz is x = -16 relative to 1 kHz; 20 kHz is x = +13.
    (0..30)
        .map(|i| {
            let x = -16 + i as i32;
            band_from_index(x, 3, NOMINAL_THIRD[i])
        })
        .collect()
}

/// IEC 61260 1/1-octave bands from 31.5 Hz to 16 kHz (10 bands).
pub fn octave_bands() -> Vec<Band> {
    // 1 kHz is x = 0; 31.5 Hz is x = -15; 16 kHz is x = +12, stepping by 3.
    (0..10)
        .map(|i| {
            let x = -15 + 3 * i as i32;
            band_from_index(x, 1, NOMINAL_OCTAVE[i])
        })
        .collect()
}

/// Integrate a one-sided AutoPower spectrum into band mean-squares.
///
/// Each FFT bin occupies `[f − df/2, f + df/2]`. Power is split across IEC
/// bands in proportion to the overlap, so a 1/3-octave band narrower than `df`
/// (notably 40 Hz at Δf ≈ 11.7 Hz) still receives the energy that falls inside
/// its edges.
pub fn integrate_bands(freq_hz: &[f64], power_ms: &[f64], bands: &[Band]) -> Vec<f64> {
    let mut out = vec![0.0; bands.len()];
    let n = freq_hz.len().min(power_ms.len());
    if n == 0 {
        return out;
    }
    let df = if n >= 2 {
        (freq_hz[1] - freq_hz[0]).abs().max(1e-12)
    } else {
        1.0
    };
    for i in 0..n {
        let p = power_ms[i];
        if p <= 0.0 {
            continue;
        }
        let f = freq_hz[i];
        let bin_lo = (f - 0.5 * df).max(0.0);
        let bin_hi = f + 0.5 * df;
        let bin_w = (bin_hi - bin_lo).max(1e-12);
        for (b, band) in bands.iter().enumerate() {
            let lo = bin_lo.max(band.lower_hz);
            let hi = bin_hi.min(band.upper_hz);
            if hi > lo {
                out[b] += p * (hi - lo) / bin_w;
            }
        }
    }
    out
}

/// Apply A-weighting to each narrowband bin (power domain).
pub fn a_weight_spectrum(freq_hz: &[f64], power_ms: &[f64]) -> Vec<f64> {
    freq_hz
        .iter()
        .zip(power_ms.iter())
        .map(|(&f, &p)| p * crate::weighting::a_weight_power_gain(f))
        .collect()
}

/// Sum AutoPower bins whose centres lie in `[f_lo, f_hi)`.
pub fn integrate_range(freq_hz: &[f64], power_ms: &[f64], f_lo: f64, f_hi: f64) -> f64 {
    let n = freq_hz.len().min(power_ms.len());
    let mut acc = 0.0;
    for i in 0..n {
        let f = freq_hz[i];
        if f >= f_lo && f < f_hi {
            acc += power_ms[i];
        }
    }
    acc
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fft::welch_autopower;
    use crate::ms_to_db;
    use crate::P_REF_PA;
    use std::f64::consts::PI;

    #[test]
    fn thirty_third_octave_bands() {
        let b = third_octave_bands();
        assert_eq!(b.len(), 30);
        assert_eq!(b[0].nominal_hz, 25.0);
        assert_eq!(b[29].nominal_hz, 20000.0);
        assert!((b[16].exact_hz - 1000.0).abs() < 1e-9);
        // 250 Hz and 315 Hz nominal bands used as the default selection.
        assert_eq!(b[10].nominal_hz, 250.0);
        assert_eq!(b[11].nominal_hz, 315.0);
        assert!(b[10].lower_hz < 250.0 && b[10].upper_hz > 250.0);
        // 40 Hz band is narrower than an 11.7 Hz FFT bin; overlap integration
        // must still collect energy.
        let df = 48000.0 / 4096.0;
        let freq: Vec<f64> = (0..80).map(|k| k as f64 * df).collect();
        let mut power = vec![0.0; freq.len()];
        power[3] = 1.0; // 35.16 Hz bin straddles the 40 Hz band
        power[4] = 1.0; // 46.88 Hz bin
        let ms = integrate_bands(&freq, &power, &b);
        assert!(ms[1] > 0.2, "40 Hz band mean-square {}", ms[1]);
    }

    #[test]
    fn ten_octave_bands() {
        let b = octave_bands();
        assert_eq!(b.len(), 10);
        assert_eq!(b[0].nominal_hz, 31.5);
        assert_eq!(b[9].nominal_hz, 16000.0);
    }

    #[test]
    fn third_octave_captures_1khz_tone() {
        let nfft = 4096;
        let fs = 48000.0;
        let amp = 0.2; // Pa peak
        let samples: Vec<f64> = (0..nfft * 6)
            .map(|i| amp * (2.0 * PI * 1000.0 * i as f64 / fs).sin())
            .collect();
        let (freq, power) = welch_autopower(&samples, fs, nfft);
        let bands = third_octave_bands();
        let ms = integrate_bands(&freq, &power, &bands);
        let idx = bands.iter().position(|b| b.nominal_hz == 1000.0).unwrap();
        let band_ms = ms[idx];
        let expected = 0.5 * amp * amp;
        let rel = (band_ms - expected).abs() / expected;
        assert!(
            rel < 0.06,
            "1 kHz 1/3-octave band mean-square {band_ms} vs {expected}"
        );
        let db = ms_to_db(band_ms, P_REF_PA);
        // 0.2/√2 Pa RMS → 20 log10(0.14142 / 20e-6) ≈ 77.0 dB
        assert!((db - 77.0).abs() < 0.6, "band level {db} dB");
        let leakage: f64 = ms.iter().enumerate().filter(|(i, _)| *i != idx).map(|(_, v)| *v).sum();
        assert!(leakage / expected < 0.08, "out-of-band leakage {leakage}");
    }
}
