export type ColormapName = "jet" | "turbo" | "viridis" | "inferno";

function lerp(a: number, b: number, t: number): number {
  return a + (b - a) * t;
}

function sample(stops: Array<[number, number, number]>, t: number): [number, number, number] {
  const x = Math.min(1, Math.max(0, t)) * (stops.length - 1);
  const i = Math.min(stops.length - 2, Math.floor(x));
  const f = x - i;
  const a = stops[i];
  const b = stops[i + 1];
  return [lerp(a[0], b[0], f), lerp(a[1], b[1], f), lerp(a[2], b[2], f)];
}

const TURBO: Array<[number, number, number]> = [
  [0.190, 0.072, 0.232],
  [0.251, 0.252, 0.634],
  [0.180, 0.520, 0.880],
  [0.120, 0.740, 0.780],
  [0.220, 0.860, 0.420],
  [0.620, 0.900, 0.180],
  [0.940, 0.740, 0.140],
  [0.980, 0.420, 0.120],
  [0.780, 0.120, 0.140],
  [0.480, 0.016, 0.011],
];

const VIRIDIS: Array<[number, number, number]> = [
  [0.267, 0.005, 0.329],
  [0.283, 0.141, 0.458],
  [0.254, 0.265, 0.530],
  [0.207, 0.372, 0.553],
  [0.164, 0.471, 0.558],
  [0.128, 0.567, 0.551],
  [0.135, 0.659, 0.518],
  [0.267, 0.749, 0.441],
  [0.478, 0.821, 0.318],
  [0.741, 0.873, 0.150],
  [0.993, 0.906, 0.144],
];

const INFERNO: Array<[number, number, number]> = [
  [0.001, 0.000, 0.014],
  [0.087, 0.044, 0.225],
  [0.258, 0.039, 0.406],
  [0.416, 0.090, 0.433],
  [0.578, 0.148, 0.404],
  [0.735, 0.216, 0.330],
  [0.865, 0.317, 0.226],
  [0.954, 0.468, 0.100],
  [0.988, 0.645, 0.040],
  [0.988, 0.998, 0.645],
];

function jet(t: number): [number, number, number] {
  const x = Math.min(1, Math.max(0, t));
  const r = Math.min(1, Math.max(0, 1.5 - Math.abs(4 * x - 3)));
  const g = Math.min(1, Math.max(0, 1.5 - Math.abs(4 * x - 2)));
  const b = Math.min(1, Math.max(0, 1.5 - Math.abs(4 * x - 1)));
  return [r, g, b];
}

export function mapColor(name: ColormapName, t: number): [number, number, number] {
  if (name === "jet") return jet(t);
  if (name === "viridis") return sample(VIRIDIS, t);
  if (name === "inferno") return sample(INFERNO, t);
  return sample(TURBO, t);
}

export function rgbCss(name: ColormapName, t: number): string {
  const [r, g, b] = mapColor(name, t);
  return `rgb(${Math.round(r * 255)}, ${Math.round(g * 255)}, ${Math.round(b * 255)})`;
}

export function paintColorbar(canvas: HTMLCanvasElement, name: ColormapName): void {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  const h = canvas.height;
  const w = canvas.width;
  for (let y = 0; y < h; y++) {
    const t = 1 - y / Math.max(1, h - 1);
    ctx.fillStyle = rgbCss(name, t);
    ctx.fillRect(0, y, w, 1);
  }
}
