//! Sweep-level NVH analysis: colormap, octave spectra, overalls, band sums, order cuts.

use serde::{Deserialize, Serialize};

use crate::octave::{
    a_weight_spectrum, integrate_bands, integrate_range, octave_bands, third_octave_bands, Band,
};
use crate::synth::{synthesize_demo, DemoKind, SweepRaw};
use crate::{energetic_sum_db, interp_linear, ms_to_db, P_REF_PA};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AnalysisMeta {
    pub title: String,
    pub source: String,
    pub unit: String,
    pub ref_rms: f64,
    pub fs_hz: f64,
    pub nfft: usize,
    pub rpm_min: f64,
    pub rpm_max: f64,
}

/// Precomputed spectra for one RPM-frequency sweep.
#[derive(Clone, Debug)]
pub struct SweepSpectra {
    pub meta: AnalysisMeta,
    pub rpm: Vec<f64>,
    pub freq_hz: Vec<f64>,
    /// Row-major AutoPower mean-square, length `rpm.len() * freq.len()`.
    pub power: Vec<f64>,
    pub third: Vec<Band>,
    pub octave: Vec<Band>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RpmSlice {
    pub rpm: f64,
    pub third_l_db: Vec<f64>,
    pub third_a_db: Vec<f64>,
    pub octave_l_db: Vec<f64>,
    pub octave_a_db: Vec<f64>,
    pub overall_l_db: f64,
    pub overall_a_db: f64,
}

impl SweepSpectra {
    pub fn from_raw(raw: SweepRaw, title: &str, source: &str, unit: &str, ref_rms: f64) -> Self {
        Self {
            meta: AnalysisMeta {
                title: title.to_string(),
                source: source.to_string(),
                unit: unit.to_string(),
                ref_rms,
                fs_hz: raw.fs,
                nfft: raw.nfft,
                rpm_min: raw.rpm.first().copied().unwrap_or(crate::RPM_MIN),
                rpm_max: raw.rpm.last().copied().unwrap_or(crate::RPM_MAX),
            },
            rpm: raw.rpm,
            freq_hz: raw.freq_hz,
            power: raw.power,
            third: third_octave_bands(),
            octave: octave_bands(),
        }
    }

    pub fn from_demo(kind: DemoKind) -> Self {
        let raw = synthesize_demo(kind, 50.0);
        Self::from_raw(raw, kind.title(), "demo", "Pa", P_REF_PA)
    }

    pub fn n_rpm(&self) -> usize {
        self.rpm.len()
    }

    pub fn n_freq(&self) -> usize {
        self.freq_hz.len()
    }

    fn row(&self, i: usize) -> &[f64] {
        let n = self.n_freq();
        &self.power[i * n..(i + 1) * n]
    }

    pub fn nearest_rpm_index(&self, rpm: f64) -> usize {
        if self.rpm.is_empty() {
            return 0;
        }
        let mut best = 0usize;
        let mut best_d = (self.rpm[0] - rpm).abs();
        for (i, &r) in self.rpm.iter().enumerate() {
            let d = (r - rpm).abs();
            if d < best_d {
                best_d = d;
                best = i;
            }
        }
        best
    }

    pub fn colormap_db(&self) -> Vec<f32> {
        let pref = self.meta.ref_rms;
        self.power
            .iter()
            .map(|&p| ms_to_db(p, pref) as f32)
            .collect()
    }

    pub fn slice_at_index(&self, i: usize) -> RpmSlice {
        let i = i.min(self.n_rpm().saturating_sub(1));
        let power = self.row(i);
        let a_power = a_weight_spectrum(&self.freq_hz, power);
        let third_l = integrate_bands(&self.freq_hz, power, &self.third);
        let third_a = integrate_bands(&self.freq_hz, &a_power, &self.third);
        let oct_l = integrate_bands(&self.freq_hz, power, &self.octave);
        let oct_a = integrate_bands(&self.freq_hz, &a_power, &self.octave);
        let pref = self.meta.ref_rms;
        let to_db = |ms: &[f64]| ms.iter().map(|&v| ms_to_db(v, pref)).collect::<Vec<_>>();
        // Overall over the 20 Hz–20 kHz engineering audio band.
        let overall_l = ms_to_db(integrate_range(&self.freq_hz, power, 20.0, 20_000.0), pref);
        let overall_a = ms_to_db(integrate_range(&self.freq_hz, &a_power, 20.0, 20_000.0), pref);
        RpmSlice {
            rpm: self.rpm[i],
            third_l_db: to_db(&third_l),
            third_a_db: to_db(&third_a),
            octave_l_db: to_db(&oct_l),
            octave_a_db: to_db(&oct_a),
            overall_l_db: overall_l,
            overall_a_db: overall_a,
        }
    }

    pub fn slice_at_rpm(&self, rpm: f64) -> RpmSlice {
        self.slice_at_index(self.nearest_rpm_index(rpm))
    }

    pub fn overall_vs_rpm(&self, a_weighted: bool) -> Vec<f64> {
        (0..self.n_rpm())
            .map(|i| {
                let s = self.slice_at_index(i);
                if a_weighted {
                    s.overall_a_db
                } else {
                    s.overall_l_db
                }
            })
            .collect()
    }

    /// Energetic sum of selected 1/3- or 1/1-octave bands versus RPM.
    pub fn band_sum_vs_rpm(&self, mask: &[u8], third: bool, a_weighted: bool) -> Vec<f64> {
        (0..self.n_rpm())
            .map(|i| {
                let s = self.slice_at_index(i);
                let levels = match (third, a_weighted) {
                    (true, false) => &s.third_l_db,
                    (true, true) => &s.third_a_db,
                    (false, false) => &s.octave_l_db,
                    (false, true) => &s.octave_a_db,
                };
                let selected: Vec<f64> = levels
                    .iter()
                    .enumerate()
                    .filter(|(k, _)| mask.get(*k).copied().unwrap_or(0) != 0)
                    .map(|(_, &v)| v)
                    .collect();
                if selected.is_empty() {
                    f64::NAN
                } else {
                    energetic_sum_db(&selected)
                }
            })
            .collect()
    }

    /// Engine-order cut: interpolate the narrowband AutoPower (dB) at `f = order * rpm / 60`.
    pub fn order_cut_db(&self, order: f64) -> Vec<f64> {
        let pref = self.meta.ref_rms;
        (0..self.n_rpm())
            .map(|i| {
                let f = order * self.rpm[i] / 60.0;
                let p = interp_linear(&self.freq_hz, self.row(i), f);
                ms_to_db(p, pref)
            })
            .collect()
    }

    pub fn export_third_csv(&self, rpm: f64) -> String {
        let s = self.slice_at_rpm(rpm);
        let mut out = String::from("band_hz,level_db_L,level_db_A\n");
        for (i, b) in self.third.iter().enumerate() {
            out.push_str(&format!(
                "{},{:.4},{:.4}\n",
                b.nominal_hz, s.third_l_db[i], s.third_a_db[i]
            ));
        }
        out.push_str(&format!(
            "overall_L,{:.4},\noverall_A,,{:.4}\n",
            s.overall_l_db, s.overall_a_db
        ));
        out
    }

    pub fn export_band_sum_csv(&self, mask: &[u8], third: bool) -> String {
        let sum_l = self.band_sum_vs_rpm(mask, third, false);
        let sum_a = self.band_sum_vs_rpm(mask, third, true);
        let oa = self.overall_vs_rpm(true);
        let ol = self.overall_vs_rpm(false);
        let mut out = String::from("rpm,band_sum_L_db,band_sum_A_db,overall_L_db,overall_A_dBA\n");
        for i in 0..self.n_rpm() {
            out.push_str(&format!(
                "{:.2},{:.4},{:.4},{:.4},{:.4}\n",
                self.rpm[i], sum_l[i], sum_a[i], ol[i], oa[i]
            ));
        }
        out
    }

    pub fn db_range(&self) -> (f64, f64) {
        let pref = self.meta.ref_rms;
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        for &p in &self.power {
            let db = ms_to_db(p, pref);
            if db.is_finite() {
                lo = lo.min(db);
                hi = hi.max(db);
            }
        }
        if !lo.is_finite() {
            (0.0, 90.0)
        } else {
            (lo, hi)
        }
    }
}

pub type AnalysisResult = SweepSpectra;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::octave::third_octave_bands;
    use crate::weighting::a_weight_db;
    use crate::{energetic_sum_db, RPM_MAX, RPM_MIN};

    #[test]
    fn demo_sweep_respects_rpm_bounds() {
        let spec = SweepSpectra::from_demo(DemoKind::SingleCylinder);
        assert_eq!(spec.rpm.first().copied(), Some(RPM_MIN));
        assert_eq!(spec.rpm.last().copied(), Some(RPM_MAX));
        assert!(spec.n_rpm() >= 100);
        assert!(spec.n_freq() > 100);
        let (lo, hi) = spec.db_range();
        assert!(hi > lo);
        assert!(hi < 140.0 && lo > -40.0, "unexpected dB range {lo}..{hi}");
    }

    #[test]
    fn energetic_sum_matches_two_equal_bands() {
        let s = energetic_sum_db(&[80.0, 80.0]);
        assert!((s - 83.0103).abs() < 1e-3);
    }

    #[test]
    fn default_250_315_sum_is_finite() {
        let spec = SweepSpectra::from_demo(DemoKind::SlapFocus);
        let bands = third_octave_bands();
        let mut mask = vec![0u8; bands.len()];
        for (i, b) in bands.iter().enumerate() {
            if b.nominal_hz == 250.0 || b.nominal_hz == 315.0 {
                mask[i] = 1;
            }
        }
        let sum = spec.band_sum_vs_rpm(&mask, true, false);
        assert_eq!(sum.len(), spec.n_rpm());
        assert!(sum.iter().all(|v| v.is_finite()));
        let slice = spec.slice_at_rpm(3500.0);
        assert!((slice.rpm - 3500.0).abs() < 1.0);
        assert_eq!(slice.third_l_db.len(), 30);
        assert!(slice.overall_a_db.is_finite());
        assert!(slice.overall_l_db.is_finite());
        assert!(
            slice.third_l_db[1].is_finite() && slice.third_l_db[1] > 0.0,
            "40 Hz 1/3-octave band must not be empty, got {}",
            slice.third_l_db[1]
        );
        assert!(slice.third_l_db.iter().all(|v| v.is_finite() && *v > -50.0));
    }

    #[test]
    fn a_weight_1khz_still_zero() {
        assert!(a_weight_db(1000.0).abs() < 0.05);
    }

    #[test]
    fn order_cut_tracks_second_order() {
        let spec = SweepSpectra::from_demo(DemoKind::Inline4);
        let cut = spec.order_cut_db(2.0);
        assert_eq!(cut.len(), spec.n_rpm());
        assert!(cut.iter().filter(|v| v.is_finite()).count() > 50);
    }
}
