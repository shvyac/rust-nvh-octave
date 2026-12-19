# rust-nvh-octave

Rust/WASM + TypeScript NVH post-processor for **500–6000 rpm** engine sweeps: RPM–frequency AutoPower colormap, IEC 61260 1/3- and 1/1-octave spectra with IEC 61672 **A** / **L** overalls, and interactive energetic band-sum versus RPM.

This repository is **Stage 5** of the shvyac Rust CAE/MBD suite:

1. [rust-piston-cad](https://github.com/shvyac/rust-piston-cad) — Stage 1 — 3D parametric CAD · [live](https://cae.shvtech.com/apps/piston-cad/)
2. [rust-piston-mesher](https://github.com/shvyac/rust-piston-mesher) — Stage 2 — 3D mesher · [live](https://cae.shvtech.com/apps/piston-mesher/)
3. [mbd-rust](https://github.com/shvyac/mbd-rust) — Stage 3 — Craig–Bampton MBD solver
4. [rust-piston-post](https://github.com/shvyac/rust-piston-post) — Stage 4 — 3D post-processor · [live](https://cae.shvtech.com/apps/piston-post/)
5. **rust-nvh-octave** (this repository) — Stage 5 — NVH octave post · [live](https://cae.shvtech.com/apps/nvh-octave/)

The built-in demos use the suite 86 mm flexible-piston engine: 86 × 86 mm bore/stroke, 145 mm conrod, 3.5 MPa peak pressure at 12° ATDC.

## Physics

Each demo synthesizes a stationary acoustic-equivalent pressure history at every RPM from 500 to 6000 (50 rpm steps):

- 4-stroke engine orders (`0.5×, 1×, 1.5×, 2×, …`) whose frequencies track `f = order × rpm / 60`
- Structural resonances that turn those diagonal ridges into vertical bands when an order crosses a mode (skirt / slap ≈ 250–315 Hz, crown / pin-boss ≈ 1.25 kHz, block modes)
- Broadband flow noise and piston-slap bursts at TDC/BDC skirt contact

Three cases ship in WASM:

1. `86 mm Fired Single-Cylinder (4-stroke, 500–6000 rpm)`
2. `86 mm Inline-4 Fired Engine (500–6000 rpm)` — strong 2nd, 4th and 6th firing orders plus intake/exhaust boom
3. `Piston Slap & Skirt Mode Focus (500–6000 rpm)` — mid-frequency 250–315 Hz and 800–1600 Hz crossings

The same FFT / AutoPower path also accepts imported waveforms.

## Signal processing

- Radix-2 FFT, periodic Hann window, Welch AutoPower with 50 % overlap
- One-sided mean-square bins scaled so that summing the spectrum recovers the windowed mean square (Parseval)
- Levels in dB re 20 µPa for pascal channels (`L = 10 log10(p²_ms / p_ref²)`). Force and deformation imports use a 1-unit reference.

### IEC 61260 octave bands

Base-10 mid-band frequencies `f_m = 1000 × 10^(x/10)`. Half-power edges sit at `f_m × 10^(±1/20)` for 1/3-octave and `f_m × 10^(±3/20)` for 1/1-octave.

- 1/3-octave: 30 bands, 25 Hz … 20 kHz
- 1/1-octave: 10 bands, 31.5 Hz … 16 kHz

Band mean-square is the sum of AutoPower bins whose centres fall inside the band. A-weighted bands first multiply each bin by the IEC 61672 power gain.

### IEC 61672 A-weighting

```
R_A(f) = 12194² f⁴ / [(f² + 20.6²) √((f² + 107.7²)(f² + 737.9²)) (f² + 12194²)]
A(f)   = 20 log10(R_A(f)) + 2.00
```

A(1000 Hz) = 0.0 dB. Overall **A** (dBA) and **L** (linear / Z) integrate 20 Hz–20 kHz.

Energetic sum of a selected band subset:

```
L_Σ = 10 log10( Σ 10^(L_i / 10) )
```

The UI defaults to the 250 Hz and 315 Hz 1/3-octave bands, matching the reference “Sum of these octaves versus rpm” bracket.

## Import formats

- `rust-piston-post` JSON (`history.crank_angle_deg`, `side_force_n`, `bearing_force_n`, `gas_pressure_mpa`, deformation)
- Time or crank-angle CSV with the same channels
- Precomputed waterfall JSON `{ rpm, freq_hz, autopower_db }`
- Long CSV `rpm,freq_hz,level_db` or a matrix CSV whose header is `rpm` plus frequency columns

A sample post-processor history is in `web/public/samples/piston_post_history.json`.

## Layout

- `crates/nvh-core` — synthesizer, FFT, IEC 61260 / 61672, import, unit tests
- `crates/nvh-wasm` — `wasm-bindgen` session API
- `web` — Vite + TypeScript Canvas UI (`base: './'` so the app works at `/` and at `/apps/nvh-octave/`)

## Develop

```bash
cargo test --workspace
wasm-pack build crates/nvh-wasm --target web --release --out-dir ../../web/pkg --out-name nvh_wasm
npm install
npm run build
npm run preview
```

`npm run wasm` rebuilds the WASM package. The UI talks to `NvhSession` for demo synthesis, import, colormap dB, octave slices, band sums, order cuts, and CSV export.

## License

MIT
