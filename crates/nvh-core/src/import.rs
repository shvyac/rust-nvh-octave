//! Import JSON / CSV from `mbd-rust`, `rust-piston-post`, or a precomputed waterfall.

use serde::Deserialize;
use serde_json::Value;

use crate::analysis::SweepSpectra;
use crate::fft::next_pow2;
use crate::synth::analyze_waveform;
use crate::synth::SweepRaw;
use crate::P_REF_PA;

#[derive(Debug)]
pub struct ImportError(pub String);

impl std::fmt::Display for ImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for ImportError {}

fn err(msg: impl Into<String>) -> ImportError {
    ImportError(msg.into())
}

/// Load a demo id, JSON document, or CSV table.
pub fn load_any(name: &str, text: &str) -> Result<SweepSpectra, ImportError> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(err("empty file"));
    }
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        load_json(trimmed)
    } else {
        load_csv(name, trimmed)
    }
}

fn load_json(text: &str) -> Result<SweepSpectra, ImportError> {
    let v: Value = serde_json::from_str(text).map_err(|e| err(format!("JSON parse: {e}")))?;
    if v.get("autopower_db").is_some() || v.get("autopower").is_some() || v.get("matrix_db").is_some()
    {
        return waterfall_from_json(&v);
    }
    if v.get("history").is_some() || v.get("samples").is_some() || v.get("series").is_some() {
        return waveform_from_json(&v);
    }
    if v.get("sweeps").is_some() {
        return multi_rpm_waveforms(&v);
    }
    Err(err(
        "unrecognized JSON: expected a waterfall matrix, a time/crank history, or sweeps[]",
    ))
}

fn waterfall_from_json(v: &Value) -> Result<SweepSpectra, ImportError> {
    let rpm = json_f64_vec(v.get("rpm").ok_or_else(|| err("missing rpm"))?)?;
    let freq = json_f64_vec(
        v.get("freq_hz")
            .or_else(|| v.get("frequency_hz"))
            .ok_or_else(|| err("missing freq_hz"))?,
    )?;
    let unit = v
        .get("unit")
        .and_then(|x| x.as_str())
        .unwrap_or("Pa")
        .to_string();
    let ref_rms = v.get("ref_rms").and_then(|x| x.as_f64()).unwrap_or(P_REF_PA);
    let title = v
        .get("title")
        .and_then(|x| x.as_str())
        .unwrap_or("Imported RPM-frequency matrix")
        .to_string();

    let mut power = Vec::with_capacity(rpm.len() * freq.len());
    if let Some(db) = v.get("autopower_db").or_else(|| v.get("matrix_db")) {
        let rows = db.as_array().ok_or_else(|| err("autopower_db must be a matrix"))?;
        if rows.len() != rpm.len() {
            return Err(err("autopower_db row count must match rpm"));
        }
        for row in rows {
            let vals = json_f64_vec(row)?;
            if vals.len() != freq.len() {
                return Err(err("autopower_db column count must match freq_hz"));
            }
            for dbv in vals {
                power.push(db_to_ms(dbv, ref_rms));
            }
        }
    } else if let Some(lin) = v.get("autopower") {
        let rows = lin.as_array().ok_or_else(|| err("autopower must be a matrix"))?;
        for row in rows {
            let vals = json_f64_vec(row)?;
            power.extend(vals);
        }
    } else {
        return Err(err("missing autopower_db / autopower"));
    }

    let raw = SweepRaw {
        rpm,
        freq_hz: freq,
        power,
        fs: v.get("fs_hz").and_then(|x| x.as_f64()).unwrap_or(0.0),
        nfft: v.get("nfft").and_then(|x| x.as_u64()).unwrap_or(0) as usize,
    };
    Ok(SweepSpectra::from_raw(raw, &title, "import-json", &unit, ref_rms))
}

fn waveform_from_json(v: &Value) -> Result<SweepSpectra, ImportError> {
    let fs = infer_fs(v)?;
    let rpm = v
        .get("rpm")
        .and_then(|x| x.as_f64())
        .or_else(|| {
            v.get("history")
                .and_then(|h| h.get("rpm"))
                .and_then(|x| x.as_f64())
        })
        .unwrap_or(3000.0);
    let (samples, unit, channel) = extract_channel(v)?;
    spectra_from_waveforms(&[(rpm, samples)], fs, &unit, &channel)
}

fn multi_rpm_waveforms(v: &Value) -> Result<SweepSpectra, ImportError> {
    let fs = infer_fs(v)?;
    let sweeps = v
        .get("sweeps")
        .and_then(|x| x.as_array())
        .ok_or_else(|| err("sweeps must be an array"))?;
    let mut waves = Vec::new();
    let mut unit = "Pa".to_string();
    let mut channel = "pressure".to_string();
    for item in sweeps {
        let rpm = item
            .get("rpm")
            .and_then(|x| x.as_f64())
            .ok_or_else(|| err("each sweep needs rpm"))?;
        let (samples, u, c) = extract_channel(item)?;
        unit = u;
        channel = c;
        waves.push((rpm, samples));
    }
    spectra_from_waveforms(&waves, fs, &unit, &channel)
}

fn extract_channel(v: &Value) -> Result<(Vec<f64>, String, String), ImportError> {
    if let Some(s) = v.get("samples") {
        return Ok((json_f64_vec(s)?, unit_of(v, "Pa"), "samples".into()));
    }
    let hist = v.get("history").unwrap_or(v);
    const KEYS: &[(&str, &str, &str)] = &[
        ("acoustic_pressure_pa", "Pa", "acoustic pressure"),
        ("pressure_pa", "Pa", "pressure"),
        ("side_force_n", "N", "cylinder side force"),
        ("bearing_force_n", "N", "bearing force"),
        ("gas_pressure_mpa", "MPa", "gas pressure"),
        ("crown_um", "µm", "crown deformation"),
        ("skirt_um", "µm", "skirt deformation"),
        ("peak_crown_um", "µm", "crown deformation"),
        ("peak_skirt_um", "µm", "skirt deformation"),
    ];
    for (key, unit, label) in KEYS {
        if let Some(arr) = hist.get(*key) {
            return Ok((json_f64_vec(arr)?, (*unit).to_string(), (*label).to_string()));
        }
    }
    if let Some(series) = v.get("series").and_then(|x| x.as_object()) {
        for (k, val) in series {
            if val.is_array() {
                return Ok((json_f64_vec(val)?, unit_of(v, "1"), k.clone()));
            }
        }
    }
    Err(err(
        "no usable channel: expected samples, acoustic_pressure_pa, side_force_n, bearing_force_n, gas_pressure_mpa, or deformation",
    ))
}

fn unit_of(v: &Value, default: &str) -> String {
    v.get("unit")
        .and_then(|x| x.as_str())
        .unwrap_or(default)
        .to_string()
}

fn infer_fs(v: &Value) -> Result<f64, ImportError> {
    if let Some(fs) = v.get("fs_hz").and_then(|x| x.as_f64()) {
        return Ok(fs);
    }
    let hist = v.get("history").unwrap_or(v);
    if let Some(t) = hist.get("time_s").or_else(|| hist.get("t_s")) {
        let ts = json_f64_vec(t)?;
        if ts.len() >= 2 {
            let dt = (ts[ts.len() - 1] - ts[0]) / (ts.len() - 1) as f64;
            if dt > 0.0 {
                return Ok(1.0 / dt);
            }
        }
    }
    if let Some(ca) = hist.get("crank_angle_deg") {
        let ang = json_f64_vec(ca)?;
        let rpm = v.get("rpm").and_then(|x| x.as_f64()).unwrap_or(3000.0);
        if ang.len() >= 2 {
            let ddeg = (ang[ang.len() - 1] - ang[0]).abs() / (ang.len() - 1) as f64;
            if ddeg > 0.0 {
                // deg/sample * rpm/60 rev/s * 360 deg/rev
                let fs = (rpm / 60.0) * 360.0 / ddeg;
                return Ok(fs);
            }
        }
    }
    Ok(18_000.0)
}

fn spectra_from_waveforms(
    waves: &[(f64, Vec<f64>)],
    fs: f64,
    unit: &str,
    channel: &str,
) -> Result<SweepSpectra, ImportError> {
    if waves.is_empty() {
        return Err(err("no waveforms"));
    }
    let mut waves = waves.to_vec();
    waves.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let nfft = next_pow2(waves.iter().map(|w| w.1.len().min(4096)).max().unwrap_or(1024).min(4096));
    let mut rpm = Vec::new();
    let mut freq = Vec::new();
    let mut power = Vec::new();
    for (r, samples) in &waves {
        if samples.len() < 16 {
            return Err(err("waveform too short for FFT"));
        }
        let scaled = scale_channel(samples, unit);
        let (f, p) = analyze_waveform(&scaled, fs, nfft);
        if freq.is_empty() {
            freq = f;
        }
        rpm.push(*r);
        power.extend(p);
    }
    let ref_rms = match unit {
        "Pa" => P_REF_PA,
        _ => 1.0,
    };
    let title = format!("Imported {channel} ({unit})");
    let raw = SweepRaw {
        rpm,
        freq_hz: freq,
        power,
        fs,
        nfft,
    };
    Ok(SweepSpectra::from_raw(
        raw,
        &title,
        "import-waveform",
        unit,
        ref_rms,
    ))
}

fn scale_channel(samples: &[f64], unit: &str) -> Vec<f64> {
    // Convert suite engineering units into a pressure-equivalent so AutoPower dB
    // remains readable. Force/deformation channels are referenced to 1 unit RMS.
    match unit {
        "MPa" => samples.iter().map(|x| x * 1.0e6).collect(), // Pa
        _ => samples.to_vec(),
    }
}

fn load_csv(name: &str, text: &str) -> Result<SweepSpectra, ImportError> {
    let mut lines = text.lines().filter(|l| {
        let t = l.trim();
        !t.is_empty() && !t.starts_with('#')
    });
    let header = lines.next().ok_or_else(|| err("CSV has no header"))?;
    let delim = if header.contains(';') && !header.contains(',') {
        ';'
    } else {
        ','
    };
    let cols: Vec<String> = split_csv(header, delim)
        .into_iter()
        .map(|s| s.trim().trim_matches('"').to_ascii_lowercase())
        .collect();

    if cols.iter().any(|c| c == "freq_hz" || c == "frequency_hz")
        && cols.iter().any(|c| c == "rpm")
        && cols.len() <= 4
    {
        return csv_long_waterfall(&cols, lines, delim);
    }
    if cols.first().map(|c| c.as_str()) == Some("rpm") && cols.len() > 4 {
        return csv_matrix_waterfall(&cols, lines, delim);
    }
    csv_waveform(name, &cols, lines, delim)
}

fn csv_long_waterfall<'a, I>(
    cols: &[String],
    lines: I,
    delim: char,
) -> Result<SweepSpectra, ImportError>
where
    I: Iterator<Item = &'a str>,
{
    let i_rpm = cols.iter().position(|c| c == "rpm").unwrap();
    let i_f = cols
        .iter()
        .position(|c| c == "freq_hz" || c == "frequency_hz")
        .unwrap();
    let i_db = cols
        .iter()
        .position(|c| c.contains("db") || c == "level" || c == "autopower_db")
        .unwrap_or(cols.len() - 1);
    let mut triples = Vec::new();
    for line in lines {
        let c = split_csv(line, delim);
        if c.len() <= i_db.max(i_rpm).max(i_f) {
            continue;
        }
        let rpm: f64 = c[i_rpm].trim().parse().map_err(|_| err("bad rpm"))?;
        let f: f64 = c[i_f].trim().parse().map_err(|_| err("bad freq"))?;
        let db: f64 = c[i_db].trim().parse().map_err(|_| err("bad level"))?;
        triples.push((rpm, f, db));
    }
    triples.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap().then(a.1.partial_cmp(&b.1).unwrap()));
    let mut rpm = Vec::new();
    let mut freq = Vec::new();
    for (r, f, _) in &triples {
        if rpm.last().copied() != Some(*r) {
            rpm.push(*r);
        }
        if rpm.len() == 1 {
            freq.push(*f);
        }
    }
    let n_f = freq.len();
    if n_f == 0 || rpm.is_empty() {
        return Err(err("empty waterfall CSV"));
    }
    let mut power = vec![0.0; rpm.len() * n_f];
    for (r, f, db) in triples {
        let ir = rpm.iter().position(|x| (*x - r).abs() < 1e-9).unwrap();
        let jf = freq
            .iter()
            .position(|x| (*x - f).abs() < 1e-6)
            .ok_or_else(|| err("inconsistent frequency grid"))?;
        power[ir * n_f + jf] = db_to_ms(db, P_REF_PA);
    }
    let raw = SweepRaw {
        rpm,
        freq_hz: freq,
        power,
        fs: 0.0,
        nfft: 0,
    };
    Ok(SweepSpectra::from_raw(
        raw,
        "Imported CSV waterfall",
        "import-csv",
        "Pa",
        P_REF_PA,
    ))
}

fn csv_matrix_waterfall<'a, I>(
    cols: &[String],
    lines: I,
    delim: char,
) -> Result<SweepSpectra, ImportError>
where
    I: Iterator<Item = &'a str>,
{
    let mut freq = Vec::new();
    for c in cols.iter().skip(1) {
        let f: f64 = c
            .trim_end_matches("hz")
            .trim()
            .parse()
            .map_err(|_| err(format!("matrix header is not a frequency: {c}")))?;
        freq.push(f);
    }
    let mut rpm = Vec::new();
    let mut power = Vec::new();
    for line in lines {
        let c = split_csv(line, delim);
        if c.len() < freq.len() + 1 {
            continue;
        }
        let r: f64 = c[0].trim().parse().map_err(|_| err("bad rpm"))?;
        rpm.push(r);
        for v in c.iter().skip(1).take(freq.len()) {
            let db: f64 = v.trim().parse().map_err(|_| err("bad matrix value"))?;
            power.push(db_to_ms(db, P_REF_PA));
        }
    }
    let raw = SweepRaw {
        rpm,
        freq_hz: freq,
        power,
        fs: 0.0,
        nfft: 0,
    };
    Ok(SweepSpectra::from_raw(
        raw,
        "Imported CSV matrix",
        "import-csv",
        "Pa",
        P_REF_PA,
    ))
}

fn csv_waveform<'a, I>(
    _name: &str,
    cols: &[String],
    lines: I,
    delim: char,
) -> Result<SweepSpectra, ImportError>
where
    I: Iterator<Item = &'a str>,
{
    let i_time = cols.iter().position(|c| c.contains("time") || c == "t_s" || c == "t");
    let i_ca = cols
        .iter()
        .position(|c| c.contains("crank") || c.contains("angle"));
    let i_rpm = cols.iter().position(|c| c == "rpm");
    let channel_keys = [
        "acoustic_pressure_pa",
        "pressure_pa",
        "pressure",
        "side_force_n",
        "side_force",
        "bearing_force_n",
        "bearing_force",
        "gas_pressure_mpa",
        "crown_um",
        "skirt_um",
        "value",
        "y",
    ];
    let i_y = channel_keys
        .iter()
        .find_map(|k| cols.iter().position(|c| c == k || c.contains(k)))
        .or_else(|| {
            // last numeric-looking column
            if cols.len() >= 2 {
                Some(cols.len() - 1)
            } else {
                None
            }
        })
        .ok_or_else(|| err("CSV waveform needs a value column"))?;

    let mut t = Vec::new();
    let mut ca = Vec::new();
    let mut y = Vec::new();
    let mut rpm_col = Vec::new();
    for line in lines {
        let c = split_csv(line, delim);
        if c.len() <= i_y {
            continue;
        }
        if let Ok(v) = c[i_y].trim().parse::<f64>() {
            y.push(v);
        } else {
            continue;
        }
        if let Some(i) = i_time {
            if let Some(Ok(v)) = c.get(i).map(|s| s.trim().parse::<f64>()) {
                t.push(v);
            }
        }
        if let Some(i) = i_ca {
            if let Ok(v) = c[i].trim().parse::<f64>() {
                ca.push(v);
            }
        }
        if let Some(i) = i_rpm {
            if let Ok(v) = c[i].trim().parse::<f64>() {
                rpm_col.push(v);
            }
        }
    }
    if y.len() < 16 {
        return Err(err("CSV waveform too short"));
    }
    let rpm = rpm_col
        .iter()
        .copied()
        .find(|r| *r > 0.0)
        .unwrap_or(3000.0);
    let fs = if t.len() == y.len() && t.len() >= 2 {
        let dt = (t[t.len() - 1] - t[0]) / (t.len() - 1) as f64;
        if dt > 0.0 {
            1.0 / dt
        } else {
            18_000.0
        }
    } else if ca.len() == y.len() && ca.len() >= 2 {
        let ddeg = (ca[ca.len() - 1] - ca[0]).abs() / (ca.len() - 1) as f64;
        (rpm / 60.0) * 360.0 / ddeg.max(1e-9)
    } else {
        18_000.0
    };
    let unit = if cols[i_y].contains("mpa") {
        "MPa"
    } else if cols[i_y].contains("force") || cols[i_y].ends_with("_n") {
        "N"
    } else if cols[i_y].contains("um") {
        "µm"
    } else {
        "Pa"
    };
    spectra_from_waveforms(&[(rpm, y)], fs, unit, &cols[i_y])
}

fn split_csv(line: &str, delim: char) -> Vec<String> {
    line.split(delim).map(|s| s.to_string()).collect()
}

fn json_f64_vec(v: &Value) -> Result<Vec<f64>, ImportError> {
    let arr = v.as_array().ok_or_else(|| err("expected numeric array"))?;
    let mut out = Vec::with_capacity(arr.len());
    for x in arr {
        if let Some(n) = x.as_f64() {
            out.push(n);
        } else if let Some(n) = x.as_i64() {
            out.push(n as f64);
        } else {
            return Err(err("non-numeric array entry"));
        }
    }
    Ok(out)
}

fn db_to_ms(db: f64, ref_rms: f64) -> f64 {
    ref_rms * ref_rms * 10f64.powf(db / 10.0)
}

#[derive(Deserialize)]
#[allow(dead_code)]
struct _KeepDeserializeInScope {
    rpm: Option<f64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_long_csv_waterfall() {
        let csv = "rpm,freq_hz,level_db\n500,0,40\n500,100,50\n1000,0,42\n1000,100,55\n";
        let spec = load_any("w.csv", csv).unwrap();
        assert_eq!(spec.rpm, vec![500.0, 1000.0]);
        assert_eq!(spec.freq_hz, vec![0.0, 100.0]);
        let db = spec.colormap_db();
        assert!((db[1] - 50.0).abs() < 0.05);
    }

    #[test]
    fn import_piston_post_history_json() {
        let mut ca = Vec::new();
        let mut side = Vec::new();
        for i in 0..720 {
            let a = i as f64;
            ca.push(a);
            side.push((a * std::f64::consts::PI / 180.0).sin() * 400.0);
        }
        let json = serde_json::json!({
            "rpm": 3000.0,
            "history": {
                "crank_angle_deg": ca,
                "side_force_n": side,
                "bearing_force_n": side,
                "gas_pressure_mpa": side.iter().map(|x| x / 400.0).collect::<Vec<_>>()
            }
        });
        let spec = load_any("solid_piston_results.json", &json.to_string()).unwrap();
        assert_eq!(spec.n_rpm(), 1);
        assert!((spec.rpm[0] - 3000.0).abs() < 1e-9);
        let slice = spec.slice_at_rpm(3000.0);
        assert_eq!(slice.third_l_db.len(), 30);
    }
}
