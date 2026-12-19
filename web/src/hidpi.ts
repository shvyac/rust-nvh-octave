export interface Surface {
  canvas: HTMLCanvasElement;
  ctx: CanvasRenderingContext2D;
  cssW: number;
  cssH: number;
  dpr: number;
}

export function fitCanvas(canvas: HTMLCanvasElement): Surface | null {
  const parent = canvas.parentElement;
  const cssW = Math.max(1, canvas.clientWidth || parent?.clientWidth || 1);
  const cssH = Math.max(1, canvas.clientHeight || parent?.clientHeight || 1);
  const dpr = Math.max(1, window.devicePixelRatio || 1);
  const pxW = Math.max(1, Math.round(cssW * dpr));
  const pxH = Math.max(1, Math.round(cssH * dpr));
  if (canvas.width !== pxW || canvas.height !== pxH) {
    canvas.width = pxW;
    canvas.height = pxH;
  }
  const ctx = canvas.getContext("2d");
  if (!ctx) return null;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  return { canvas, ctx, cssW, cssH, dpr };
}

export function pointerCss(canvas: HTMLCanvasElement, ev: PointerEvent): { x: number; y: number } {
  const r = canvas.getBoundingClientRect();
  return { x: ev.clientX - r.left, y: ev.clientY - r.top };
}
