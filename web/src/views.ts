import { mapColor, type ColormapName } from "./colormap";
import { fitCanvas } from "./hidpi";
import type { Dataset, RpmSlice } from "./types";

const ORDERS = [0.5, 1, 2, 3, 4, 6];
const ORDER_COLORS = ["#f0b429", "#ff8a4c", "#7ee0a8", "#6cb6ff", "#d2a8ff", "#ff6b9d"];

export interface MapViewState {
  rpm: number;
  fMax: number;
  cmap: ColormapName;
  dbMin: number;
  dbMax: number;
  showOrders: boolean;
}

export function drawColormap(canvas: HTMLCanvasElement, data: Dataset, st: MapViewState): void {
  const surf = fitCanvas(canvas);
  if (!surf) return;
  const { ctx, cssW: W, cssH: H } = surf;
  ctx.clearRect(0, 0, W, H);
  ctx.fillStyle = "#0a1018";
  ctx.fillRect(0, 0, W, H);

  const padL = 58;
  const padR = 10;
  const padT = 10;
  const padB = 32;
  const plotW = Math.max(1, W - padL - padR);
  const plotH = Math.max(1, H - padT - padB);

  const rpm0 = data.rpms[0] ?? 500;
  const rpm1 = data.rpms[data.nRpm - 1] ?? 6000;
  const fMax = Math.min(st.fMax, data.freqs[data.nFreq - 1] ?? st.fMax);

  let jMax = 0;
  while (jMax < data.nFreq - 1 && data.freqs[jMax] < fMax) jMax++;
  jMax = Math.max(1, jMax);

  const img = ctx.createImageData(Math.max(1, Math.round(plotW)), Math.max(1, Math.round(plotH)));
  const iw = img.width;
  const ih = img.height;
  const spanDb = Math.max(1e-6, st.dbMax - st.dbMin);
  for (let y = 0; y < ih; y++) {
    const rpm = rpm1 - (y / Math.max(1, ih - 1)) * (rpm1 - rpm0);
    const iRpm = nearestIndex(data.rpms, rpm);
    for (let x = 0; x < iw; x++) {
      const f = (x / Math.max(1, iw - 1)) * fMax;
      const j = nearestIndexRange(data.freqs, f, jMax);
      const db = data.db[iRpm * data.nFreq + j];
      const t = (db - st.dbMin) / spanDb;
      const [r, g, b] = mapColor(st.cmap, t);
      const p = (y * iw + x) * 4;
      img.data[p] = Math.round(r * 255);
      img.data[p + 1] = Math.round(g * 255);
      img.data[p + 2] = Math.round(b * 255);
      img.data[p + 3] = 255;
    }
  }
  ctx.putImageData(img, padL, padT);

  if (st.showOrders) {
    ctx.save();
    ctx.beginPath();
    ctx.rect(padL, padT, plotW, plotH);
    ctx.clip();
    ORDERS.forEach((ord, k) => {
      ctx.strokeStyle = ORDER_COLORS[k];
      ctx.lineWidth = 1.2;
      ctx.setLineDash([5, 4]);
      ctx.beginPath();
      let started = false;
      for (let i = 0; i < data.nRpm; i++) {
        const rpm = data.rpms[i];
        const f = (ord * rpm) / 60;
        if (f < 0 || f > fMax) continue;
        const x = padL + (f / fMax) * plotW;
        const y = padT + ((rpm1 - rpm) / Math.max(1e-6, rpm1 - rpm0)) * plotH;
        if (!started) {
          ctx.moveTo(x, y);
          started = true;
        } else ctx.lineTo(x, y);
      }
      ctx.stroke();
      const fLab = (ord * rpm1) / 60;
      if (fLab <= fMax) {
        const x = padL + (fLab / fMax) * plotW;
        ctx.setLineDash([]);
        ctx.fillStyle = ORDER_COLORS[k];
        ctx.font = "11px sans-serif";
        ctx.fillText(`${ord}×`, Math.min(W - 28, x + 3), padT + 12);
      }
    });
    ctx.restore();
  }

  const yCur = padT + ((rpm1 - st.rpm) / Math.max(1e-6, rpm1 - rpm0)) * plotH;
  ctx.strokeStyle = "#111";
  ctx.lineWidth = 3;
  ctx.beginPath();
  ctx.moveTo(padL, yCur);
  ctx.lineTo(padL + plotW, yCur);
  ctx.stroke();
  ctx.strokeStyle = "#f4f7fb";
  ctx.lineWidth = 1.4;
  ctx.beginPath();
  ctx.moveTo(padL, yCur);
  ctx.lineTo(padL + plotW, yCur);
  ctx.stroke();

  ctx.fillStyle = "#0c1016";
  ctx.strokeStyle = "#f4f7fb";
  const label = `${st.rpm.toFixed(2)} rpm`;
  ctx.font = "12px sans-serif";
  const tw = ctx.measureText(label).width + 10;
  const lx = padL + 8;
  const ly = Math.min(padT + plotH - 18, Math.max(padT + 2, yCur - 18));
  ctx.fillRect(lx, ly, tw, 16);
  ctx.strokeRect(lx, ly, tw, 16);
  ctx.fillStyle = "#f4f7fb";
  ctx.fillText(label, lx + 5, ly + 12);

  ctx.fillStyle = "#93a4b8";
  ctx.font = "11px sans-serif";
  ctx.fillText("Hz", padL + plotW - 16, H - 8);
  ctx.save();
  ctx.translate(14, padT + plotH / 2);
  ctx.rotate(-Math.PI / 2);
  ctx.fillText("Engine Tacho RPM", -48, 0);
  ctx.restore();

  const rpmTicks = niceTicks(rpm0, rpm1, 6);
  for (const r of rpmTicks) {
    const y = padT + ((rpm1 - r) / Math.max(1e-6, rpm1 - rpm0)) * plotH;
    ctx.fillStyle = "#93a4b8";
    ctx.fillText(r.toFixed(0), 8, y + 3);
    ctx.strokeStyle = "#2a3646";
    ctx.beginPath();
    ctx.moveTo(padL - 4, y);
    ctx.lineTo(padL, y);
    ctx.stroke();
  }
  const fTicks = niceTicks(0, fMax, 6);
  for (const f of fTicks) {
    const x = padL + (f / fMax) * plotW;
    ctx.fillStyle = "#93a4b8";
    ctx.fillText(formatHz(f), x - 10, H - 10);
  }
}

export function colormapHitRpm(
  canvas: HTMLCanvasElement,
  data: Dataset,
  cssY: number,
): number {
  const H = canvas.clientHeight;
  const padT = 10;
  const padB = 32;
  const plotH = Math.max(1, H - padT - padB);
  const t = Math.min(1, Math.max(0, (cssY - padT) / plotH));
  const rpm0 = data.rpms[0] ?? 500;
  const rpm1 = data.rpms[data.nRpm - 1] ?? 6000;
  return rpm1 - t * (rpm1 - rpm0);
}

export interface OctaveLayout {
  bars: Array<{ x: number; w: number; i: number }>;
  overallA: { x: number; w: number };
  overallL: { x: number; w: number };
  padL: number;
  padT: number;
  plotW: number;
  plotH: number;
  y0: number;
  y1: number;
}

export function drawOctave(
  canvas: HTMLCanvasElement,
  slice: RpmSlice,
  labels: string[],
  third: boolean,
  aWeight: boolean,
  selected: boolean[],
): OctaveLayout | null {
  const surf = fitCanvas(canvas);
  if (!surf) return null;
  const { ctx, cssW: W, cssH: H } = surf;
  ctx.clearRect(0, 0, W, H);
  ctx.fillStyle = "#10161e";
  ctx.fillRect(0, 0, W, H);

  const levels = third
    ? aWeight
      ? slice.third_a_db
      : slice.third_l_db
    : aWeight
      ? slice.octave_a_db
      : slice.octave_l_db;
  const padL = 52;
  const padR = 14;
  const padT = 38;
  const padB = 48;
  const plotW = Math.max(1, W - padL - padR);
  const plotH = Math.max(1, H - padT - padB);
  const n = levels.length;
  const gapOverall = 18;
  const nSlots = n + 2;
  const slot = plotW / (nSlots + 0.6);
  const barW = Math.max(3, slot * 0.72);

  let y0 = 0;
  let y1 = 90;
  const finite = [...levels, slice.overall_a_db, slice.overall_l_db].filter(
    (v) => Number.isFinite(v) && v > -80,
  );
  if (finite.length) {
    y0 = Math.min(0, Math.floor(Math.min(...finite) / 10) * 10);
    y1 = Math.ceil(Math.max(...finite, 10) / 10) * 10;
    if (y1 - y0 < 20) y1 = y0 + 20;
  }
  const yOf = (db: number) => padT + ((y1 - db) / (y1 - y0)) * plotH;

  ctx.strokeStyle = "#2a3646";
  ctx.fillStyle = "#93a4b8";
  ctx.font = "11px sans-serif";
  for (let db = y0; db <= y1 + 1e-6; db += 10) {
    const y = yOf(db);
    ctx.beginPath();
    ctx.moveTo(padL, y);
    ctx.lineTo(padL + plotW, y);
    ctx.stroke();
    ctx.fillText(db.toFixed(0), 8, y + 3);
  }

  const bars: OctaveLayout["bars"] = [];
  for (let i = 0; i < n; i++) {
    const x = padL + i * slot + (slot - barW) / 2;
    const db = levels[i];
    const y = yOf(Number.isFinite(db) ? db : y0);
    const h = padT + plotH - y;
    ctx.fillStyle = selected[i] ? "#f0b429" : "#3dcc6e";
    ctx.fillRect(x, y, barW, Math.max(0, h));
    bars.push({ x, w: barW, i });
    const showLabel = n <= 12 || i % 2 === 0 || i === n - 1 || selected[i];
    if (showLabel) {
      ctx.save();
      ctx.fillStyle = "#93a4b8";
      ctx.translate(x + barW / 2, H - 10);
      ctx.rotate(-Math.PI / 3);
      ctx.fillText(labels[i] ?? "", 0, 0);
      ctx.restore();
    }
  }

  const xA = padL + n * slot + gapOverall;
  const xL = xA + slot;
  drawOverall(ctx, xA, barW, slice.overall_a_db, yOf, padT, plotH, "A", "#3ec6c0");
  drawOverall(ctx, xL, barW, slice.overall_l_db, yOf, padT, plotH, "L", "#6cb6ff");

  const selIdx = selected.map((s, i) => (s ? i : -1)).filter((i) => i >= 0);
  if (selIdx.length) {
    const i0 = Math.min(...selIdx);
    const i1 = Math.max(...selIdx);
    const x0 = bars[i0].x;
    const x1 = bars[i1].x + bars[i1].w;
    const top = padT + 4;
    ctx.strokeStyle = "#f4f7fb";
    ctx.lineWidth = 1.4;
    ctx.beginPath();
    ctx.moveTo(x0, top + 10);
    ctx.lineTo(x0, top);
    ctx.lineTo(x1, top);
    ctx.lineTo(x1, top + 10);
    ctx.stroke();
    ctx.fillStyle = "#f4f7fb";
    ctx.font = "12px sans-serif";
    const text = "Sum of these octaves versus rpm";
    const tw = ctx.measureText(text).width;
    ctx.fillText(text, Math.max(padL, (x0 + x1) / 2 - tw / 2), top - 4);
  }

  ctx.fillStyle = "#93a4b8";
  ctx.font = "11px sans-serif";
  ctx.fillText(aWeight ? "dB(A)" : "dB", 8, padT - 8);

  return {
    bars,
    overallA: { x: xA, w: barW },
    overallL: { x: xL, w: barW },
    padL,
    padT,
    plotW,
    plotH,
    y0,
    y1,
  };
}

function drawOverall(
  ctx: CanvasRenderingContext2D,
  x: number,
  w: number,
  db: number,
  yOf: (db: number) => number,
  padT: number,
  plotH: number,
  label: string,
  color: string,
): void {
  const y = yOf(db);
  ctx.fillStyle = color;
  ctx.fillRect(x, y, w, Math.max(0, padT + plotH - y));
  ctx.fillStyle = "#e7eef7";
  ctx.font = "11px sans-serif";
    const text = db.toFixed(2);
    const tw = ctx.measureText(text).width;
    ctx.fillText(text, Math.min(x + w - tw, Math.max(0, x + w / 2 - tw / 2)), Math.max(12, y - 6));
    ctx.fillStyle = "#93a4b8";
    ctx.fillText(label, x + w / 2 - 4, padT + plotH + 16);
}

export function octaveHitIndex(layout: OctaveLayout, cssX: number): number | null {
  for (const b of layout.bars) {
    if (cssX >= b.x - 2 && cssX <= b.x + b.w + 2) return b.i;
  }
  return null;
}

export interface SumSeries {
  rpm: Float32Array;
  bandSum: Float32Array;
  overallA?: Float32Array;
  overallL?: Float32Array;
  orders: Array<{ order: number; y: Float32Array; color: string }>;
  cursorRpm: number;
  peakRpm: number;
  peakDb: number;
}

export function drawSumChart(canvas: HTMLCanvasElement, s: SumSeries): void {
  const surf = fitCanvas(canvas);
  if (!surf) return;
  const { ctx, cssW: W, cssH: H } = surf;
  ctx.clearRect(0, 0, W, H);
  ctx.fillStyle = "#10161e";
  ctx.fillRect(0, 0, W, H);
  const padL = 46;
  const padR = 12;
  const padT = 16;
  const padB = 32;
  const plotW = Math.max(1, W - padL - padR);
  const plotH = Math.max(1, H - padT - padB);
  const rpm0 = s.rpm[0] ?? 500;
  const rpm1 = s.rpm[s.rpm.length - 1] ?? 6000;

  const all: number[] = [];
  for (const v of s.bandSum) if (Number.isFinite(v)) all.push(v);
  if (s.overallA) for (const v of s.overallA) if (Number.isFinite(v)) all.push(v);
  if (s.overallL) for (const v of s.overallL) if (Number.isFinite(v)) all.push(v);
  for (const o of s.orders) for (const v of o.y) if (Number.isFinite(v)) all.push(v);
  let y0 = 40;
  let y1 = 90;
  if (all.length) {
    y0 = Math.floor(Math.min(...all) / 5) * 5 - 5;
    y1 = Math.ceil(Math.max(...all) / 5) * 5 + 5;
  }
  const xOf = (rpm: number) => padL + ((rpm - rpm0) / Math.max(1e-6, rpm1 - rpm0)) * plotW;
  const yOf = (db: number) => padT + ((y1 - db) / Math.max(1e-6, y1 - y0)) * plotH;

  ctx.strokeStyle = "#2a3646";
  ctx.fillStyle = "#93a4b8";
  ctx.font = "11px sans-serif";
  for (const db of niceTicks(y0, y1, 5)) {
    const y = yOf(db);
    ctx.beginPath();
    ctx.moveTo(padL, y);
    ctx.lineTo(padL + plotW, y);
    ctx.stroke();
    ctx.fillText(db.toFixed(0), 8, y + 3);
  }
  for (const r of niceTicks(rpm0, rpm1, 6)) {
    const x = xOf(r);
    ctx.fillText(r.toFixed(0), x - 12, H - 10);
  }

  const stroke = (ys: Float32Array, color: string, width: number) => {
    ctx.strokeStyle = color;
    ctx.lineWidth = width;
    ctx.beginPath();
    let started = false;
    for (let i = 0; i < s.rpm.length; i++) {
      const v = ys[i];
      if (!Number.isFinite(v)) continue;
      const x = xOf(s.rpm[i]);
      const y = yOf(v);
      if (!started) {
        ctx.moveTo(x, y);
        started = true;
      } else ctx.lineTo(x, y);
    }
    ctx.stroke();
  };

  if (s.overallL) stroke(s.overallL, "#6cb6ff", 1.4);
  if (s.overallA) stroke(s.overallA, "#3ec6c0", 1.4);
  for (const o of s.orders) stroke(o.y, o.color, 1.2);
  stroke(s.bandSum, "#f0b429", 2.2);

  const xC = xOf(s.cursorRpm);
  ctx.strokeStyle = "#f4f7fb";
  ctx.lineWidth = 1.2;
  ctx.beginPath();
  ctx.moveTo(xC, padT);
  ctx.lineTo(xC, padT + plotH);
  ctx.stroke();

  const legend: Array<[string, string]> = [["Band sum", "#f0b429"]];
  if (s.overallA) legend.push(["Overall A", "#3ec6c0"]);
  if (s.overallL) legend.push(["Overall L", "#6cb6ff"]);
  for (const o of s.orders) legend.push([`${o.order}×`, o.color]);
  ctx.font = "11px sans-serif";
  let legendW = 8;
  for (const [name] of legend) legendW += 16 + ctx.measureText(name).width + 12;
  ctx.fillStyle = "rgba(12,16,22,0.88)";
  ctx.fillRect(padL + 4, padT + 1, Math.min(plotW - 8, legendW), 16);
  let lx = padL + 8;
  for (const [name, color] of legend) {
    ctx.fillStyle = color;
    ctx.fillRect(lx, padT + 7, 12, 3);
    ctx.fillStyle = "#c5d0dc";
    ctx.fillText(name, lx + 16, padT + 12);
    lx += 16 + ctx.measureText(name).width + 12;
  }

  if (Number.isFinite(s.peakDb)) {
    const xp = xOf(s.peakRpm);
    const yp = yOf(s.peakDb);
    ctx.fillStyle = "#f0b429";
    ctx.beginPath();
    ctx.arc(xp, yp, 3.5, 0, Math.PI * 2);
    ctx.fill();
    ctx.font = "11px sans-serif";
    const peakText = `peak ${s.peakRpm.toFixed(0)} rpm · ${s.peakDb.toFixed(1)} dB`;
    const ptw = ctx.measureText(peakText).width;
    const px = padL + 8;
    const py = padT + 36;
    ctx.fillStyle = "rgba(12,16,22,0.88)";
    ctx.fillRect(px - 4, py - 11, ptw + 8, 16);
    ctx.fillStyle = "#e7eef7";
    ctx.fillText(peakText, px, py);
  }

  ctx.fillStyle = "#93a4b8";
  ctx.fillText("rpm", padL + plotW - 18, H - 8);
}

export function sumHitRpm(canvas: HTMLCanvasElement, dataRpm0: number, dataRpm1: number, cssX: number): number {
  const W = canvas.clientWidth;
  const padL = 46;
  const padR = 12;
  const plotW = Math.max(1, canvas.clientWidth - padL - padR);
  const t = Math.min(1, Math.max(0, (cssX - padL) / plotW));
  return dataRpm0 + t * (dataRpm1 - dataRpm0);
}

function nearestIndex(xs: Float32Array, x: number): number {
  let best = 0;
  let bestD = Math.abs(xs[0] - x);
  for (let i = 1; i < xs.length; i++) {
    const d = Math.abs(xs[i] - x);
    if (d < bestD) {
      bestD = d;
      best = i;
    }
  }
  return best;
}

function nearestIndexRange(xs: Float32Array, x: number, jMax: number): number {
  let best = 0;
  let bestD = Math.abs(xs[0] - x);
  const last = Math.min(jMax, xs.length - 1);
  for (let i = 1; i <= last; i++) {
    const d = Math.abs(xs[i] - x);
    if (d < bestD) {
      bestD = d;
      best = i;
    }
  }
  return best;
}

function niceTicks(a: number, b: number, n: number): number[] {
  const span = b - a;
  const raw = span / Math.max(1, n);
  const mag = 10 ** Math.floor(Math.log10(Math.max(raw, 1e-9)));
  const norm = raw / mag;
  const step = (norm >= 5 ? 5 : norm >= 2 ? 2 : 1) * mag;
  const start = Math.ceil(a / step) * step;
  const out: number[] = [];
  for (let v = start; v <= b + 1e-9; v += step) out.push(v);
  return out;
}

function formatHz(f: number): string {
  if (f >= 1000) return `${(f / 1000).toFixed(f >= 10000 ? 0 : 1)}k`;
  return f.toFixed(0);
}
