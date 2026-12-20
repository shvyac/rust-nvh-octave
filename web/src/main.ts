import init, { NvhSession } from "../pkg/nvh_wasm.js";
import { paintColorbar, type ColormapName } from "./colormap";
import { pointerCss } from "./hidpi";
import type { Dataset, Meta, RpmSlice } from "./types";
import {
  colormapHitRpm,
  drawColormap,
  drawOctave,
  drawSumChart,
  octaveHitIndex,
  sumHitRpm,
  type OctaveLayout,
} from "./views";

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

const statusEl = $("status");
const loadingEl = $("loading");
const demoSelect = $<HTMLSelectElement>("demo-select");
const fileInput = $<HTMLInputElement>("file-input");
const playBtn = $<HTMLButtonElement>("btn-play");
const speedSelect = $<HTMLSelectElement>("speed-select");
const rpmReadout = $("rpm-readout");
const cmapSelect = $<HTMLSelectElement>("cmap-select");
const freqSelect = $<HTMLSelectElement>("freq-select");
const ordersToggle = $<HTMLInputElement>("tog-orders");
const scaleMode = $<HTMLSelectElement>("scale-mode");
const dbMinInput = $<HTMLInputElement>("db-min");
const dbMaxInput = $<HTMLInputElement>("db-max");
const octMode = $("oct-mode");
const weightMode = $("weight-mode");
const togA = $<HTMLInputElement>("tog-oa");
const togL = $<HTMLInputElement>("tog-ol");
const orderCuts = $<HTMLSelectElement>("order-cuts");
const scrubber = $<HTMLInputElement>("scrubber");
const mapCanvas = $<HTMLCanvasElement>("colormap");
const octCanvas = $<HTMLCanvasElement>("octave");
const sumCanvas = $<HTMLCanvasElement>("sumchart");
const cbCanvas = $<HTMLCanvasElement>("colorbar-canvas");

let session: NvhSession | null = null;
let data: Dataset | null = null;
let rpm = 3500;
let playing = false;
let playDir = 1;
let lastTs = 0;
let third = true;
let aWeight = false;
let selectedThird = defaultThirdMask();
let selectedOct = defaultOctMask();
let octLayout: OctaveLayout | null = null;
let dragMap = false;
let dragSum = false;
let dragOct = false;
let octAnchor: number | null = null;
let overallA: Float32Array | null = null;
let overallL: Float32Array | null = null;
let orderCache = new Map<number, Float32Array>();

function defaultThirdMask(): boolean[] {
  const m = Array(30).fill(false);
  m[10] = true; // 250 Hz
  m[11] = true; // 315 Hz
  return m;
}
function defaultOctMask(): boolean[] {
  const m = Array(10).fill(false);
  m[3] = true; // 250 Hz 1/1
  return m;
}

function setStatus(text: string): void {
  statusEl.textContent = text;
}
function showLoading(on: boolean, text?: string): void {
  loadingEl.classList.toggle("hidden", !on);
  if (text) loadingEl.textContent = text;
}

function currentMask(): boolean[] {
  return third ? selectedThird : selectedOct;
}

function maskBytes(): Uint8Array {
  return Uint8Array.from(currentMask().map((v) => (v ? 1 : 0)));
}

function readDataset(sess: NvhSession): Dataset {
  const meta = JSON.parse(sess.meta_json()) as Meta;
  return {
    meta,
    rpms: sess.rpms(),
    freqs: sess.freqs(),
    db: sess.colormap_db(),
    nRpm: sess.rpm_count(),
    nFreq: sess.freq_count(),
    thirdCenters: sess.third_centers(),
    octaveCenters: sess.octave_centers(),
    thirdLabels: JSON.parse(sess.third_labels()) as string[],
    octaveLabels: JSON.parse(sess.octave_labels()) as string[],
    dbMin: sess.db_min(),
    dbMax: sess.db_max(),
  };
}

function refreshDerived(): void {
  if (!session) return;
  overallA = session.overall_vs_rpm(true);
  overallL = session.overall_vs_rpm(false);
  orderCache = new Map();
  for (const opt of Array.from(orderCuts.options)) {
    if (opt.selected) {
      const ord = Number(opt.value);
      orderCache.set(ord, session.order_cut(ord));
    }
  }
}

function scaleRange(): { dbMin: number; dbMax: number } {
  if (!data) return { dbMin: -10, dbMax: 90 };
  if (scaleMode.value === "manual") {
    return { dbMin: Number(dbMinInput.value), dbMax: Number(dbMaxInput.value) };
  }
  const pad = 2;
  const dbMin = Math.floor(data.dbMin - pad);
  const dbMax = Math.ceil(data.dbMax + pad);
  dbMinInput.value = String(dbMin);
  dbMaxInput.value = String(dbMax);
  return { dbMin, dbMax };
}

function sliceNow(): RpmSlice | null {
  if (!session) return null;
  return JSON.parse(session.slice_json(rpm)) as RpmSlice;
}

function render(): void {
  if (!data || !session) return;
  const { dbMin, dbMax } = scaleRange();
  $("cb-max").textContent = dbMax.toFixed(2);
  $("cb-min").textContent = dbMin.toFixed(2);
  $("cb-mid").textContent = ((dbMin + dbMax) / 2).toFixed(2);
  $("cb-title").textContent = `dB (${data.meta.unit})`;
  $("map-caption").textContent = `${data.meta.title} · ${data.meta.rpm_min.toFixed(0)}–${data.meta.rpm_max.toFixed(0)} rpm`;
  paintColorbar(cbCanvas, cmapSelect.value as ColormapName);

  drawColormap(mapCanvas, data, {
    rpm,
    fMax: Number(freqSelect.value),
    cmap: cmapSelect.value as ColormapName,
    dbMin,
    dbMax,
    showOrders: ordersToggle.checked,
  });

  const slice = sliceNow();
  if (slice) {
    $("oct-title").textContent = third ? "1/3-Octave Band Spectrum" : "1/1-Octave Band Spectrum";
    $("oct-caption").textContent = `cursor ${rpm.toFixed(0)} rpm · spectrum ${slice.rpm.toFixed(0)} rpm · A ${slice.overall_a_db.toFixed(2)} dBA · L ${slice.overall_l_db.toFixed(2)} dB`;
    octLayout = drawOctave(
      octCanvas,
      slice,
      third ? data.thirdLabels : data.octaveLabels,
      third,
      aWeight,
      currentMask(),
    );
  }

  const bandSum = session.band_sum_vs_rpm(maskBytes(), third, aWeight);
  let peakDb = -Infinity;
  let peakRpm = data.rpms[0];
  for (let i = 0; i < bandSum.length; i++) {
    if (bandSum[i] > peakDb) {
      peakDb = bandSum[i];
      peakRpm = data.rpms[i];
    }
  }
  const colors = ["#ff8a4c", "#7ee0a8", "#6cb6ff", "#d2a8ff", "#ff6b9d", "#f0b429"];
  const orders = Array.from(orderCache.entries()).map(([order, y], i) => ({
    order,
    y,
    color: colors[i % colors.length],
  }));
  drawSumChart(sumCanvas, {
    rpm: data.rpms,
    bandSum,
    overallA: togA.checked ? overallA ?? undefined : undefined,
    overallL: togL.checked ? overallL ?? undefined : undefined,
    orders,
    cursorRpm: rpm,
    peakRpm,
    peakDb,
  });

  rpmReadout.textContent = `${rpm.toFixed(2)} rpm`;
  scrubber.min = String(data.rpms[0] ?? 500);
  scrubber.max = String(data.rpms[data.nRpm - 1] ?? 6000);
  scrubber.value = String(rpm);
}

function setRpm(next: number): void {
  if (!data) {
    rpm = next;
    return;
  }
  const lo = data.rpms[0];
  const hi = data.rpms[data.nRpm - 1];
  rpm = Math.min(hi, Math.max(lo, next));
  render();
}

async function afterPaint(): Promise<void> {
  await new Promise((r) => requestAnimationFrame(() => r(null)));
}

async function loadDemo(id: string): Promise<void> {
  if (!session) return;
  showLoading(true, "Synthesizing 500–6000 rpm AutoPower sweep…");
  setStatus("Computing FFT / IEC octave spectra…");
  await afterPaint();
  try {
    session.load_demo(id);
    data = readDataset(session);
    selectedThird = defaultThirdMask();
    selectedOct = defaultOctMask();
    rpm = Math.min(Math.max(rpm, data.rpms[0]), data.rpms[data.nRpm - 1]);
    refreshDerived();
    render();
    setStatus(`${data.meta.title} · ${data.nRpm} RPM lines · ${data.nFreq} bins`);
  } catch (err) {
    setStatus(`Demo failed: ${String(err)}`);
  } finally {
    showLoading(false);
  }
}

async function loadFile(file: File): Promise<void> {
  if (!session) return;
  showLoading(true, `Importing ${file.name}…`);
  await afterPaint();
  try {
    const text = await file.text();
    session.load_text(file.name, text);
    data = readDataset(session);
    rpm = data.rpms[Math.floor(data.nRpm / 2)] ?? data.rpms[0];
    refreshDerived();
    render();
    setStatus(`Imported ${file.name} · ${data.meta.title}`);
  } catch (err) {
    setStatus(`Import failed: ${String(err)}`);
  } finally {
    showLoading(false);
  }
}

function download(name: string, text: string, mime: string): void {
  const blob = new Blob([text], { type: mime });
  const a = document.createElement("a");
  a.href = URL.createObjectURL(blob);
  a.download = name;
  a.click();
  URL.revokeObjectURL(a.href);
}

function exportPng(): void {
  const canvases = [mapCanvas, octCanvas, sumCanvas];
  const widths = canvases.map((c) => c.width);
  const heights = canvases.map((c) => c.height);
  const w = Math.max(widths[0], widths[1] + widths[2]);
  const h = heights[0] + Math.max(heights[1], heights[2]);
  const out = document.createElement("canvas");
  out.width = w;
  out.height = h;
  const ctx = out.getContext("2d");
  if (!ctx) return;
  ctx.fillStyle = "#0c1016";
  ctx.fillRect(0, 0, w, h);
  ctx.drawImage(mapCanvas, 0, 0);
  ctx.drawImage(octCanvas, 0, heights[0]);
  ctx.drawImage(sumCanvas, widths[1], heights[0]);
  out.toBlob((blob) => {
    if (!blob) return;
    const a = document.createElement("a");
    a.href = URL.createObjectURL(blob);
    a.download = "nvh-octave.png";
    a.click();
    URL.revokeObjectURL(a.href);
  });
}

function tick(ts: number): void {
  if (playing && data) {
    if (!lastTs) lastTs = ts;
    const dt = Math.min(0.05, (ts - lastTs) / 1000);
    lastTs = ts;
    const speed = Number(speedSelect.value);
    // 500 → 6000 in 8 s at 1×, using a float accumulator via continuous rpm.
    const rpmPerSec = ((6000 - 500) / 8) * speed;
    let next = rpm + playDir * rpmPerSec * dt;
    const lo = data.rpms[0];
    const hi = data.rpms[data.nRpm - 1];
    if (next >= hi) {
      next = hi;
      playDir = -1;
    } else if (next <= lo) {
      next = lo;
      playDir = 1;
    }
    rpm = next;
    render();
  } else {
    lastTs = ts;
  }
  requestAnimationFrame(tick);
}

function bind(): void {
  $("btn-demo").addEventListener("click", () => void loadDemo(demoSelect.value));
  demoSelect.addEventListener("change", () => void loadDemo(demoSelect.value));
  fileInput.addEventListener("change", () => {
    const f = fileInput.files?.[0];
    if (f) void loadFile(f);
    fileInput.value = "";
  });
  $("btn-export-oct").addEventListener("click", () => {
    if (!session) return;
    download(`third-octave-${rpm.toFixed(0)}rpm.csv`, session.export_third_csv(rpm), "text/csv");
  });
  $("btn-export-sum").addEventListener("click", () => {
    if (!session) return;
    download("band-sum-vs-rpm.csv", session.export_band_sum_csv(maskBytes(), third), "text/csv");
  });
  $("btn-png").addEventListener("click", exportPng);
  playBtn.addEventListener("click", () => {
    playing = !playing;
    playBtn.textContent = playing ? "Pause" : "Play";
    lastTs = 0;
  });
  scrubber.addEventListener("input", () => setRpm(Number(scrubber.value)));
  for (const el of [cmapSelect, freqSelect, ordersToggle, scaleMode, dbMinInput, dbMaxInput, togA, togL]) {
    el.addEventListener("change", () => render());
    el.addEventListener("input", () => render());
  }
  orderCuts.addEventListener("change", () => {
    refreshDerived();
    render();
  });
  octMode.querySelectorAll("button").forEach((btn) => {
    btn.addEventListener("click", () => {
      octMode.querySelectorAll("button").forEach((b) => b.classList.remove("active"));
      btn.classList.add("active");
      third = (btn as HTMLButtonElement).dataset.oct === "third";
      render();
    });
  });
  weightMode.querySelectorAll("button").forEach((btn) => {
    btn.addEventListener("click", () => {
      weightMode.querySelectorAll("button").forEach((b) => b.classList.remove("active"));
      btn.classList.add("active");
      aWeight = (btn as HTMLButtonElement).dataset.w === "A";
      render();
    });
  });

  mapCanvas.addEventListener("pointerdown", (ev) => {
    dragMap = true;
    mapCanvas.setPointerCapture(ev.pointerId);
    if (!data) return;
    setRpm(colormapHitRpm(mapCanvas, data, pointerCss(mapCanvas, ev).y));
  });
  mapCanvas.addEventListener("pointermove", (ev) => {
    if (!dragMap || !data) return;
    setRpm(colormapHitRpm(mapCanvas, data, pointerCss(mapCanvas, ev).y));
  });
  mapCanvas.addEventListener("pointerup", () => {
    dragMap = false;
  });

  sumCanvas.addEventListener("pointerdown", (ev) => {
    dragSum = true;
    sumCanvas.setPointerCapture(ev.pointerId);
    if (!data) return;
    setRpm(sumHitRpm(sumCanvas, data.rpms[0], data.rpms[data.nRpm - 1], pointerCss(sumCanvas, ev).x));
  });
  sumCanvas.addEventListener("pointermove", (ev) => {
    if (!dragSum || !data) return;
    setRpm(sumHitRpm(sumCanvas, data.rpms[0], data.rpms[data.nRpm - 1], pointerCss(sumCanvas, ev).x));
  });
  sumCanvas.addEventListener("pointerup", () => {
    dragSum = false;
  });

  octCanvas.addEventListener("pointerdown", (ev) => {
    if (!octLayout) return;
    const idx = octaveHitIndex(octLayout, pointerCss(octCanvas, ev).x);
    if (idx == null) return;
    dragOct = true;
    octAnchor = idx;
    octCanvas.setPointerCapture(ev.pointerId);
    const mask = currentMask();
    if (ev.shiftKey || ev.metaKey || ev.ctrlKey) {
      mask[idx] = !mask[idx];
    } else {
      mask.fill(false);
      mask[idx] = true;
    }
    render();
  });
  octCanvas.addEventListener("pointermove", (ev) => {
    if (!dragOct || octAnchor == null || !octLayout) return;
    const idx = octaveHitIndex(octLayout, pointerCss(octCanvas, ev).x);
    if (idx == null) return;
    const mask = currentMask();
    mask.fill(false);
    const a = Math.min(octAnchor, idx);
    const b = Math.max(octAnchor, idx);
    for (let i = a; i <= b; i++) mask[i] = true;
    render();
  });
  octCanvas.addEventListener("pointerup", () => {
    dragOct = false;
    octAnchor = null;
  });

  window.addEventListener("resize", () => render());
  const ro = new ResizeObserver(() => render());
  ro.observe(mapCanvas.parentElement!);
  ro.observe(octCanvas.parentElement!);
  ro.observe(sumCanvas.parentElement!);
}

async function boot(): Promise<void> {
  bind();
  showLoading(true, "Loading Rust/WASM NVH core…");
  await init();
  session = new NvhSession();
  await loadDemo("single");
  requestAnimationFrame(tick);
}

void boot();
