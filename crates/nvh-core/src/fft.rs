//! In-place radix-2 Cooley–Tukey FFT and Hann-window AutoPower estimation.

use std::f64::consts::PI;

/// Smallest power of two that is `>= n` and at least 2.
pub fn next_pow2(n: usize) -> usize {
    let mut p = 1usize;
    while p < n.max(2) {
        p <<= 1;
    }
    p
}

fn bit_reverse_permute(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
}

/// In-place forward FFT. `re` and `im` must have equal power-of-two length.
pub fn fft_inplace(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    assert_eq!(n, im.len());
    assert!(n.is_power_of_two() && n >= 2);
    bit_reverse_permute(re, im);

    let mut len = 2;
    while len <= n {
        let half = len / 2;
        let ang = -2.0 * PI / len as f64;
        let wlen_re = ang.cos();
        let wlen_im = ang.sin();
        let mut i = 0;
        while i < n {
            let mut w_re = 1.0;
            let mut w_im = 0.0;
            for j in 0..half {
                let ur = re[i + j];
                let ui = im[i + j];
                let vr = re[i + j + half] * w_re - im[i + j + half] * w_im;
                let vi = re[i + j + half] * w_im + im[i + j + half] * w_re;
                re[i + j] = ur + vr;
                im[i + j] = ui + vi;
                re[i + j + half] = ur - vr;
                im[i + j + half] = ui - vi;
                let next_re = w_re * wlen_re - w_im * wlen_im;
                w_im = w_re * wlen_im + w_im * wlen_re;
                w_re = next_re;
            }
            i += len;
        }
        len <<= 1;
    }
}

/// Periodic Hann window of length `n`.
pub fn hann(n: usize) -> Vec<f64> {
    if n <= 1 {
        return vec![1.0; n];
    }
    (0..n)
        .map(|i| 0.5 * (1.0 - (2.0 * PI * i as f64 / n as f64).cos()))
        .collect()
}

/// One-sided AutoPower spectrum (mean-square per bin) of a real block.
///
/// Returns `(freq_hz, autopower_ms)` with `nfft/2 + 1` bins. The Hann window is
/// applied and the spectrum is scaled so that summing bins recovers the windowed
/// mean-square (Parseval).
pub fn autopower_block(samples: &[f64], fs: f64, nfft: usize) -> (Vec<f64>, Vec<f64>) {
    assert!(nfft.is_power_of_two());
    let window = hann(nfft);
    let s2: f64 = window.iter().map(|w| w * w).sum();
    let mut re = vec![0.0; nfft];
    let mut im = vec![0.0; nfft];
    let n_copy = samples.len().min(nfft);
    for i in 0..n_copy {
        re[i] = samples[i] * window[i];
    }
    fft_inplace(&mut re, &mut im);

    let n_bins = nfft / 2 + 1;
    let mut freq = vec![0.0; n_bins];
    let mut power = vec![0.0; n_bins];
    let scale = 1.0 / (nfft as f64 * s2);
    for k in 0..n_bins {
        freq[k] = k as f64 * fs / nfft as f64;
        let mag2 = re[k] * re[k] + im[k] * im[k];
        let onesided = if k == 0 || k == nfft / 2 { 1.0 } else { 2.0 };
        power[k] = onesided * mag2 * scale;
    }
    (freq, power)
}

/// Welch AutoPower with 50 % overlap Hann blocks.
pub fn welch_autopower(samples: &[f64], fs: f64, nfft: usize) -> (Vec<f64>, Vec<f64>) {
    let nfft = nfft.max(2);
    if samples.len() < nfft {
        let mut padded = samples.to_vec();
        padded.resize(nfft, 0.0);
        return autopower_block(&padded, fs, nfft);
    }
    let hop = nfft / 2;
    let mut acc: Option<Vec<f64>> = None;
    let mut freq = Vec::new();
    let mut n_avg = 0usize;
    let mut start = 0usize;
    while start + nfft <= samples.len() {
        let (f, p) = autopower_block(&samples[start..start + nfft], fs, nfft);
        if acc.is_none() {
            freq = f;
            acc = Some(p);
        } else if let Some(a) = acc.as_mut() {
            for (dst, src) in a.iter_mut().zip(p.iter()) {
                *dst += *src;
            }
        }
        n_avg += 1;
        start += hop;
    }
    let mut power = acc.unwrap_or_else(|| vec![0.0; nfft / 2 + 1]);
    if n_avg > 0 {
        for v in &mut power {
            *v /= n_avg as f64;
        }
    }
    if freq.is_empty() {
        freq = (0..=nfft / 2)
            .map(|k| k as f64 * fs / nfft as f64)
            .collect();
    }
    (freq, power)
}

/// Time-domain mean square of a slice (no window).
pub fn mean_square(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    samples.iter().map(|x| x * x).sum::<f64>() / samples.len() as f64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weighting::a_weight_db;

    #[test]
    fn parseval_sine_recovers_mean_square() {
        let nfft = 4096;
        let fs = 48000.0;
        let f0 = 1000.0;
        let amp = 1.0;
        let samples: Vec<f64> = (0..nfft * 4)
            .map(|i| amp * (2.0 * PI * f0 * i as f64 / fs).sin())
            .collect();
        let (_f, p) = welch_autopower(&samples, fs, nfft);
        let sum: f64 = p.iter().sum();
        let expected = 0.5 * amp * amp;
        let rel = (sum - expected).abs() / expected;
        assert!(
            rel < 0.04,
            "Parseval/energetic sum {sum} vs {expected}, rel {rel}"
        );
    }

    #[test]
    fn fft_dc_and_nyquist() {
        let n = 8;
        let mut re = vec![1.0; n];
        let mut im = vec![0.0; n];
        fft_inplace(&mut re, &mut im);
        assert!((re[0] - 8.0).abs() < 1e-12);
        for k in 1..n {
            assert!(re[k].abs() < 1e-12);
            assert!(im[k].abs() < 1e-12);
        }
    }

    #[test]
    fn a_weight_placeholder_link() {
        // Keep weighting visible to this module's test harness via crate path.
        let _ = a_weight_db(1000.0);
    }
}
