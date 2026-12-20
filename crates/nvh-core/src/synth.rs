//! Physics-based 500–6000 rpm NVH sweep synthesizer coupled to the suite's
//! 86 mm flexible-piston engine.

use crate::fft::welch_autopower;
use crate::{RPM_MAX, RPM_MIN};

/// Geometry and combustion anchors shared with `mbd-rust` / `rust-piston-post`.
#[derive(Clone, Copy, Debug)]
pub struct EngineParams {
    pub bore_mm: f64,
    pub stroke_mm: f64,
    pub rod_mm: f64,
    pub peak_pressure_mpa: f64,
    pub peak_atdc_deg: f64,
}

pub const ENGINE: EngineParams = EngineParams {
    bore_mm: 86.0,
    stroke_mm: 86.0,
    rod_mm: 145.0,
    peak_pressure_mpa: 3.5,
    peak_atdc_deg: 12.0,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DemoKind {
    SingleCylinder,
    Inline4,
    SlapFocus,
}

impl DemoKind {
    pub fn parse(id: &str) -> Option<Self> {
        match id {
            "single" | "single-cylinder" | "fired-single" => Some(Self::SingleCylinder),
            "inline4" | "i4" | "inline-4" => Some(Self::Inline4),
            "slap" | "slap-focus" | "piston-slap" => Some(Self::SlapFocus),
            _ => None,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::SingleCylinder => "single",
            Self::Inline4 => "inline4",
            Self::SlapFocus => "slap",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::SingleCylinder => "86 mm Fired Single-Cylinder (4-stroke, 500–6000 rpm)",
            Self::Inline4 => "86 mm Inline-4 Fired Engine (500–6000 rpm)",
            Self::SlapFocus => "Piston Slap & Skirt Mode Focus (500–6000 rpm)",
        }
    }
}

#[derive(Clone, Copy)]
struct Resonance {
    f0: f64,
    bw: f64,
    peak: f64,
}

fn resonances(kind: DemoKind) -> &'static [Resonance] {
    match kind {
        DemoKind::SingleCylinder => &[
            Resonance { f0: 282.0, bw: 22.0, peak: 5.4 },  // skirt ovalization / slap
            Resonance { f0: 640.0, bw: 40.0, peak: 2.1 },  // pin-boss
            Resonance { f0: 1250.0, bw: 70.0, peak: 3.6 }, // crown / skirt bending
            Resonance { f0: 2180.0, bw: 110.0, peak: 2.0 },
            Resonance { f0: 4100.0, bw: 180.0, peak: 1.3 },
        ],
        DemoKind::Inline4 => &[
            Resonance { f0: 95.0, bw: 18.0, peak: 3.8 },   // intake boom
            Resonance { f0: 165.0, bw: 22.0, peak: 3.2 },  // exhaust boom
            Resonance { f0: 310.0, bw: 28.0, peak: 2.6 },
            Resonance { f0: 780.0, bw: 50.0, peak: 2.8 },  // block
            Resonance { f0: 1480.0, bw: 80.0, peak: 2.4 },
            Resonance { f0: 2650.0, bw: 140.0, peak: 1.6 },
        ],
        DemoKind::SlapFocus => &[
            Resonance { f0: 268.0, bw: 16.0, peak: 8.5 },
            Resonance { f0: 315.0, bw: 18.0, peak: 7.2 },
            Resonance { f0: 980.0, bw: 55.0, peak: 4.4 },
            Resonance { f0: 1280.0, bw: 60.0, peak: 6.0 },
            Resonance { f0: 1560.0, bw: 70.0, peak: 4.8 },
        ],
    }
}

fn orders(kind: DemoKind) -> &'static [(f64, f64)] {
    match kind {
        // (order, relative amplitude)
        DemoKind::SingleCylinder => &[
            (0.5, 0.72),
            (1.0, 1.00),
            (1.5, 0.78),
            (2.0, 0.92),
            (2.5, 0.48),
            (3.0, 0.42),
            (3.5, 0.22),
            (4.0, 0.38),
            (5.0, 0.18),
            (6.0, 0.26),
            (8.0, 0.12),
        ],
        DemoKind::Inline4 => &[
            (0.5, 0.12),
            (1.0, 0.22),
            (2.0, 1.25),
            (3.0, 0.18),
            (4.0, 0.95),
            (6.0, 0.62),
            (8.0, 0.34),
            (10.0, 0.16),
        ],
        DemoKind::SlapFocus => &[
            (0.5, 0.28),
            (1.0, 0.40),
            (1.5, 0.32),
            (2.0, 0.55),
            (3.0, 0.30),
            (4.0, 0.36),
            (6.0, 0.22),
        ],
    }
}

fn lorentz(f: f64, r: Resonance) -> f64 {
    let x = (f - r.f0) / r.bw;
    r.peak / (1.0 + x * x)
}

fn structural_gain(f: f64, kind: DemoKind) -> f64 {
    let mut g = 1.0;
    for r in resonances(kind) {
        g += lorentz(f, *r);
    }
    g
}

/// Deterministic xorshift64* noise in [-1, 1].
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed | 1)
    }
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545F4914F6CDD1D)
    }
    fn next_signed(&mut self) -> f64 {
        let u = (self.next_u64() >> 11) as f64 / ((1u64 << 53) as f64);
        u * 2.0 - 1.0
    }
}

fn rpm_gain(rpm: f64) -> f64 {
    let x = (rpm / 3000.0).clamp(0.15, 2.2);
    0.35 + 0.65 * x.powf(1.15)
}

/// Equivalent radiated pressure scale (Pa) from the 86 mm / 3.5 MPa engine.
fn pressure_scale(kind: DemoKind) -> f64 {
    match kind {
        DemoKind::SingleCylinder => 0.085,
        DemoKind::Inline4 => 0.11,
        DemoKind::SlapFocus => 0.07,
    }
}

/// Synthesize a stationary acoustic-equivalent pressure history at one RPM.
pub fn synthesize_pressure(kind: DemoKind, rpm: f64, fs: f64, n: usize, seed: u64) -> Vec<f64> {
    let f1 = rpm / 60.0;
    let gain = rpm_gain(rpm);
    let scale = pressure_scale(kind);
    let mut rng = Rng::new(seed ^ ((rpm * 10.0) as u64).wrapping_mul(0x9E3779B97F4A7C15));
    let ords = orders(kind);
    let flow = match kind {
        DemoKind::SlapFocus => 0.018,
        DemoKind::Inline4 => 0.030,
        DemoKind::SingleCylinder => 0.024,
    } * (rpm / 3000.0).powf(1.6);

    let mut y = vec![0.0; n];
    // Combustion pulse sharpness grows with peak pressure (suite 3.5 MPa).
    let comb = ENGINE.peak_pressure_mpa / 3.5;
    for i in 0..n {
        let t = i as f64 / fs;
        let mut s = 0.0;
        for &(ord, amp) in ords {
            let f = ord * f1;
            if f >= fs * 0.48 {
                continue;
            }
            let h = structural_gain(f, kind);
            let phase = 0.37 * ord + 0.11 * rpm / 1000.0;
            s += amp * comb * h * (2.0 * std::f64::consts::PI * f * t + phase).sin();
            // Weak second harmonic of each order for a less sterile spectrum.
            let f2 = 2.0 * f;
            if f2 < fs * 0.48 {
                s += 0.08 * amp * h * (2.0 * std::f64::consts::PI * f2 * t).sin();
            }
        }
        // Slap burst: short broadband pulse twice per revolution (TDC/BDC skirt contact).
        if matches!(kind, DemoKind::SlapFocus | DemoKind::SingleCylinder) {
            let rev = (t * rpm / 60.0).fract();
            let burst = slap_envelope(rev) + 0.65 * slap_envelope((rev + 0.5).fract());
            s += burst * (1.8 + 0.4 * comb) * rng.next_signed();
        }
        s += flow * rng.next_signed();
        y[i] = s * gain * scale;
    }
    y
}

fn slap_envelope(rev_frac: f64) -> f64 {
    // Narrow pulse around 8° and 188° crank (rev_frac 8/360 and 188/360).
    let d1 = circ_dist(rev_frac, 8.0 / 360.0);
    let d2 = circ_dist(rev_frac, 188.0 / 360.0);
    let w = 0.012;
    (-(d1 * d1) / (2.0 * w * w)).exp() + 0.8 * (-(d2 * d2) / (2.0 * w * w)).exp()
}

fn circ_dist(a: f64, b: f64) -> f64 {
    let mut d = (a - b).abs();
    if d > 0.5 {
        d = 1.0 - d;
    }
    d
}

/// RPM grid covering 500–6000 inclusive.
pub fn rpm_grid(step: f64) -> Vec<f64> {
    let step = step.max(10.0);
    let mut v = Vec::new();
    let mut rpm = RPM_MIN;
    while rpm < RPM_MAX - 1e-9 {
        v.push(rpm);
        rpm += step;
    }
    v.push(RPM_MAX);
    v
}

pub struct SweepRaw {
    pub rpm: Vec<f64>,
    pub freq_hz: Vec<f64>,
    /// Row-major `[rpm][freq]` AutoPower mean-square (Pa²).
    pub power: Vec<f64>,
    pub fs: f64,
    pub nfft: usize,
}

/// Generate a full 500–6000 rpm AutoPower waterfall for a demo case.
pub fn synthesize_demo(kind: DemoKind, rpm_step: f64) -> SweepRaw {
    let fs = 48_000.0;
    let nfft = 4096;
    let n_samples = nfft * 6; // 5 Welch averages at 50 % overlap
    let rpms = rpm_grid(rpm_step);
    let mut freq = Vec::new();
    let mut power = Vec::new();
    for (i, &rpm) in rpms.iter().enumerate() {
        let wave = synthesize_pressure(kind, rpm, fs, n_samples, 0xC0FFEE_u64 ^ (i as u64));
        let (f, p) = welch_autopower(&wave, fs, nfft);
        if freq.is_empty() {
            freq = f;
        }
        power.extend_from_slice(&p);
    }
    SweepRaw {
        rpm: rpms,
        freq_hz: freq,
        power,
        fs,
        nfft,
    }
}

/// Analyze an arbitrary pressure (or force-equivalent) time history.
pub fn analyze_waveform(samples: &[f64], fs: f64, nfft: usize) -> (Vec<f64>, Vec<f64>) {
    welch_autopower(samples, fs, nfft)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rpm_grid_covers_500_to_6000() {
        let g = rpm_grid(50.0);
        assert_eq!(g.first().copied(), Some(500.0));
        assert_eq!(g.last().copied(), Some(6000.0));
        assert!(g.iter().all(|&r| r >= RPM_MIN && r <= RPM_MAX));
        assert!(g.windows(2).all(|w| w[1] > w[0]));
    }

    #[test]
    fn demo_ids_roundtrip() {
        assert_eq!(DemoKind::parse("single"), Some(DemoKind::SingleCylinder));
        assert_eq!(DemoKind::parse("inline4"), Some(DemoKind::Inline4));
        assert_eq!(DemoKind::parse("slap"), Some(DemoKind::SlapFocus));
    }
}
