//! NVH post-processing core for the shvyac Stage-5 `rust-nvh-octave` app.
//!
//! The crate synthesizes or imports engine RPM-sweep data, computes Hann-windowed
//! AutoPower spectra, integrates IEC 61260 1/3- and 1/1-octave bands, applies
//! IEC 61672 A-weighting, and extracts energetic band sums and engine-order cuts.

pub mod analysis;
pub mod fft;
pub mod import;
pub mod octave;
pub mod synth;
pub mod weighting;

pub use analysis::{AnalysisResult, SweepSpectra};
pub use import::{load_any, ImportError};
pub use octave::{octave_bands, third_octave_bands, Band};
pub use synth::{synthesize_demo, DemoKind, ENGINE};
pub use weighting::{a_weight_db, A_WEIGHT_1KHZ_OFFSET_DB};

/// Lowest tachometer speed of the built-in sweep (rpm).
pub const RPM_MIN: f64 = 500.0;
/// Highest tachometer speed of the built-in sweep (rpm).
pub const RPM_MAX: f64 = 6000.0;
/// Default acoustic reference pressure (Pa), 20 µPa.
pub const P_REF_PA: f64 = 20.0e-6;

/// Convert a mean-square quantity to decibels relative to `ref_rms²`.
#[inline]
pub fn ms_to_db(mean_square: f64, ref_rms: f64) -> f64 {
    let floor = (ref_rms * ref_rms) * 1.0e-30;
    10.0 * (mean_square.max(floor) / (ref_rms * ref_rms)).log10()
}

/// Energetic sum of band levels: `10 log10(Σ 10^(L_i/10))`.
pub fn energetic_sum_db(levels_db: &[f64]) -> f64 {
    let mut acc = 0.0;
    for &l in levels_db {
        if l.is_finite() {
            acc += 10f64.powf(l / 10.0);
        }
    }
    if acc <= 0.0 {
        f64::NEG_INFINITY
    } else {
        10.0 * acc.log10()
    }
}

/// Linear interpolation of `ys` sampled at monotonically increasing `xs`.
pub fn interp_linear(xs: &[f64], ys: &[f64], x: f64) -> f64 {
    if xs.is_empty() || ys.is_empty() {
        return 0.0;
    }
    if x <= xs[0] {
        return ys[0];
    }
    let last = xs.len() - 1;
    if x >= xs[last] {
        return ys[last.min(ys.len() - 1)];
    }
    let mut lo = 0usize;
    let mut hi = last;
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if xs[mid] <= x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let dx = xs[hi] - xs[lo];
    if dx.abs() < 1e-18 {
        return ys[lo];
    }
    let t = (x - xs[lo]) / dx;
    ys[lo] + t * (ys[hi] - ys[lo])
}
