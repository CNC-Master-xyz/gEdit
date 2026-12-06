// Drawing the backplot on a Canvas 2D context, from a render model and a camera. No DOM here: the context is the
// minimal interface `RenderContext` (a real CanvasRenderingContext2D satisfies it; the tests pass a recorder), and
// every colour comes in through `BackplotStyle` (the panel reads CSS variables; the defaults are only fallbacks).
//
// Coordinates are CSS pixels: the panel sets the device-pixel-ratio transform on the context before `draw`.
//
// What is drawn, in this order: the background; for a lathe in 2D the centre line (X = 0, dash-dot across the
// view); the path, one beginPath/stroke per style (rapids thin and dashed and optional, feeds solid, arcs solid;
// cycle moves go with their kind); the programmed points (small squares, one fill); the tool vectors (a fixed
// screen length along the projected vector, so a vector pointing at the viewer looks short; one stroke per vector
// source, the computed ones dashed); the highlight (the segments that start at the block and those it makes, each
// list one thicker stroke, then the point); the caliper (two markers and the line between, no text); and the axis
// triad in the lower left corner (X, Y, Z; in 2D, Z to the right and X up).
//
// Pieces entirely outside the view on one side are skipped (the pen lifts), so a zoomed-in view of a large program
// issues few path calls. `decimate: n` draws every n-th drawable segment (and point) only, for interaction.

import { projectionOf, rotationOf, type Camera } from './camera';
import { GROUP_ARC, GROUP_FEED, GROUP_RAPID, type BackplotModel } from './model';
import { VEC_COMPUTED, VEC_TOOL_AXIS, VEC_WRITTEN, type Vec3 } from './types';

/** The part of CanvasRenderingContext2D that `draw` uses. */
export interface RenderContext {
  lineWidth: number;
  strokeStyle: string | object;
  fillStyle: string | object;
  font: string;
  textAlign: string;
  textBaseline: string;
  lineJoin: string;
  lineCap: string;
  save(): void;
  restore(): void;
  beginPath(): void;
  moveTo(x: number, y: number): void;
  lineTo(x: number, y: number): void;
  rect(x: number, y: number, w: number, h: number): void;
  stroke(): void;
  fill(): void;
  clearRect(x: number, y: number, w: number, h: number): void;
  fillRect(x: number, y: number, w: number, h: number): void;
  setLineDash(segments: number[]): void;
  fillText(text: string, x: number, y: number): void;
}

export interface BackplotStyle {
  /** Null: clear to transparent. */
  background: string | null;
  rapid: string;
  feed: string;
  arc: string;
  rapidWidth: number;
  rapidDash: number[];
  pathWidth: number;
  point: string;
  pointSize: number;
  vectorToolAxis: string;
  vectorWritten: string;
  vectorComputed: string;
  /** Screen length of a tool vector seen side-on, pixels. */
  vectorLength: number;
  highlightStart: string;
  highlightMake: string;
  highlightPoint: string;
  highlightWidth: number;
  highlightPointSize: number;
  caliper: string;
  caliperWidth: number;
  axisX: string;
  axisY: string;
  axisZ: string;
  axisFont: string;
  triadSize: number;
  centreLine: string;
}

export const DEFAULT_STYLE: Readonly<BackplotStyle> = {
  background: null,
  rapid: '#d08770',
  feed: '#5e81ac',
  arc: '#88c0d0',
  rapidWidth: 1,
  rapidDash: [4, 4],
  pathWidth: 1.5,
  point: '#4c566a',
  pointSize: 4,
  vectorToolAxis: '#a3be8c',
  vectorWritten: '#b48ead',
  vectorComputed: '#ebcb8b',
  vectorLength: 24,
  highlightStart: '#e5a50a',
  highlightMake: '#bf616a',
  highlightPoint: '#e5a50a',
  highlightWidth: 3.5,
  highlightPointSize: 8,
  caliper: '#2e3440',
  caliperWidth: 1.5,
  axisX: '#d64545',
  axisY: '#3c9a3c',
  axisZ: '#3a6fd6',
  axisFont: '11px sans-serif',
  triadSize: 28,
  centreLine: '#808080',
};

/**
 * The defaults overridden by `partial`; an undefined, null (except `background`) or empty-string value keeps the
 * default, so the panel can pass `getComputedStyle(...).getPropertyValue('--x').trim()` for unset variables.
 */
export function resolveStyle(partial: Partial<BackplotStyle> = {}): BackplotStyle {
  const out: BackplotStyle = { ...DEFAULT_STYLE, rapidDash: [...DEFAULT_STYLE.rapidDash] };
  for (const key of Object.keys(partial) as (keyof BackplotStyle)[]) {
    const value = partial[key];
    if (value === undefined || value === '' || (value === null && key !== 'background')) continue;
    if (typeof value === 'number' && !Number.isFinite(value)) continue;
    (out as unknown as Record<string, unknown>)[key] = value;
  }
  return out;
}

export interface DrawOptions {
  /** The viewport in CSS pixels. */
  width: number;
  height: number;
  /** Default true. */
  showRapids?: boolean;
  /** Programmed points; default false. */
  showPoints?: boolean;
  /** Tool vectors at the programmed points; default false. */
  showVectors?: boolean;
  /** Indices as `highlightForLine` gives them: `points` into data.pt, the two lists into data.seg. */
  highlight?: { points?: readonly number[]; starting?: readonly number[]; making?: readonly number[] } | null;
  /** Caliper end points in model coordinates (`SnapResult.model`); either may be missing while placing. */
  caliper?: { a: Vec3 | null; b: Vec3 | null } | null;
  /** The axis triad; default true. */
  triad?: boolean;
  /** Draw every n-th drawable only (n >= 1); for interaction on large models. */
  decimate?: number;
}

export interface DrawStats {
  /** Drawable segments put in a path (after decimation and culling of whole segments). */
  segments: number;
  /** stroke() calls for the path itself. */
  pathStrokes: number;
}

const OUT_LEFT = 1;
const OUT_RIGHT = 2;
const OUT_TOP = 4;
const OUT_BOTTOM = 8;

/** Strokes drawables [from, to) with stride `step` as one path; returns how many put a piece in it. */
function strokeDrawables(
  ctx: RenderContext,
  model: BackplotModel,
  k: Float64Array,
  from: number,
  to: number,
  step: number,
  minX: number,
  minY: number,
  maxX: number,
  maxY: number,
): number {
  const v3 = model.vertices;
  const start = model.drawStart;
  let drawn = 0;
  ctx.beginPath();
  for (let d = from; d < to; d += step) {
    let v = start[d];
    const end = start[d + 1];
    let o = 3 * v;
    let x0 = k[9] + k[0] * v3[o] + k[1] * v3[o + 1] + k[2] * v3[o + 2];
    let y0 = k[10] + k[3] * v3[o] + k[4] * v3[o + 1] + k[5] * v3[o + 2];
    let c0 = (x0 < minX ? OUT_LEFT : x0 > maxX ? OUT_RIGHT : 0) | (y0 < minY ? OUT_TOP : y0 > maxY ? OUT_BOTTOM : 0);
    let pen = false;
    let any = false;
    for (v++; v < end; v++) {
      o = 3 * v;
      const x1 = k[9] + k[0] * v3[o] + k[1] * v3[o + 1] + k[2] * v3[o + 2];
      const y1 = k[10] + k[3] * v3[o] + k[4] * v3[o + 1] + k[5] * v3[o + 2];
      const c1 = (x1 < minX ? OUT_LEFT : x1 > maxX ? OUT_RIGHT : 0) | (y1 < minY ? OUT_TOP : y1 > maxY ? OUT_BOTTOM : 0);
      if (c0 & c1) pen = false;
      else {
        if (!pen) {
          ctx.moveTo(x0, y0);
          pen = true;
        }
        ctx.lineTo(x1, y1);
        any = true;
      }
      x0 = x1;
      y0 = y1;
      c0 = c1;
    }
    if (any) drawn++;
  }
  ctx.stroke();
  return drawn;
}

function strokeSegments(ctx: RenderContext, model: BackplotModel, k: Float64Array, segs: readonly number[]): void {
  const v3 = model.vertices;
  ctx.beginPath();
  for (const s of segs) {
    const d = s >= 0 && s < model.drawableOf.length ? model.drawableOf[s] : -1;
    if (d < 0) continue;
    for (let v = model.drawStart[d], end = model.drawStart[d + 1]; v < end; v++) {
      const o = 3 * v;
      const x = k[9] + k[0] * v3[o] + k[1] * v3[o + 1] + k[2] * v3[o + 2];
      const y = k[10] + k[3] * v3[o] + k[4] * v3[o + 1] + k[5] * v3[o + 2];
      if (v === model.drawStart[d]) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
  }
  ctx.stroke();
}

/** Draws the whole picture (see the module comment). Returns what the path cost, for tests and diagnostics. */
export function draw(
  ctx: RenderContext,
  model: BackplotModel,
  camera: Camera,
  style: BackplotStyle,
  options: DrawOptions,
): DrawStats {
  const { width, height } = options;
  const k = projectionOf(camera);
  const step = Math.max(1, Math.floor(options.decimate ?? 1));
  const stats: DrawStats = { segments: 0, pathStrokes: 0 };
  const pad = Math.max(style.pathWidth, style.rapidWidth, style.highlightWidth) + 2;

  ctx.save();
  ctx.setLineDash([]);
  ctx.lineJoin = 'round';
  ctx.lineCap = 'round';
  if (style.background) {
    ctx.fillStyle = style.background;
    ctx.fillRect(0, 0, width, height);
  } else {
    ctx.clearRect(0, 0, width, height);
  }

  // The lathe's centre line.
  if (model.machineType === 'lathe' && model.mode === '2d') {
    const y = k[10];
    if (y >= 0 && y <= height) {
      ctx.strokeStyle = style.centreLine;
      ctx.lineWidth = 1;
      ctx.setLineDash([16, 4, 2, 4]);
      ctx.beginPath();
      ctx.moveTo(0, y);
      ctx.lineTo(width, y);
      ctx.stroke();
      ctx.setLineDash([]);
    }
  }

  // The path: one stroke per style.
  const groups: [number, string, number, number[]][] = [
    [GROUP_FEED, style.feed, style.pathWidth, []],
    [GROUP_ARC, style.arc, style.pathWidth, []],
  ];
  if (options.showRapids !== false) groups.unshift([GROUP_RAPID, style.rapid, style.rapidWidth, style.rapidDash]);
  for (const [group, colour, lineWidth, dash] of groups) {
    const from = model.groupStart[group];
    const to = model.groupStart[group + 1];
    if (from >= to) continue;
    ctx.strokeStyle = colour;
    ctx.lineWidth = lineWidth;
    ctx.setLineDash(dash);
    stats.segments += strokeDrawables(ctx, model, k, from, to, step, -pad, -pad, width + pad, height + pad);
    stats.pathStrokes++;
  }
  ctx.setLineDash([]);

  const points = model.points;
  // Programmed points.
  if (options.showPoints && points.count > 0) {
    const size = style.pointSize;
    const half = size / 2;
    ctx.fillStyle = style.point;
    ctx.beginPath();
    for (let p = 0; p < points.count; p += step) {
      const o = 3 * p;
      const x = k[9] + k[0] * points.at[o] + k[1] * points.at[o + 1] + k[2] * points.at[o + 2];
      const y = k[10] + k[3] * points.at[o] + k[4] * points.at[o + 1] + k[5] * points.at[o + 2];
      if (x < -size || y < -size || x > width + size || y > height + size) continue;
      ctx.rect(x - half, y - half, size, size);
    }
    ctx.fill();
  }

  // Tool vectors, one stroke per source.
  if (options.showVectors && points.count > 0) {
    const unit = style.vectorLength / camera.scale;
    const sources: [number, string, number[]][] = [
      [VEC_TOOL_AXIS, style.vectorToolAxis, []],
      [VEC_WRITTEN, style.vectorWritten, []],
      [VEC_COMPUTED, style.vectorComputed, [3, 3]],
    ];
    ctx.lineWidth = 1.5;
    for (const [source, colour, dash] of sources) {
      let started = false;
      for (let p = 0; p < points.count; p += step) {
        if (points.vecSource[p] !== source) continue;
        const o = 3 * p;
        const vx = points.vec[o];
        if (Number.isNaN(vx)) continue;
        const vy = points.vec[o + 1];
        const vz = points.vec[o + 2];
        const x = k[9] + k[0] * points.at[o] + k[1] * points.at[o + 1] + k[2] * points.at[o + 2];
        const y = k[10] + k[3] * points.at[o] + k[4] * points.at[o + 1] + k[5] * points.at[o + 2];
        const dx = (k[0] * vx + k[1] * vy + k[2] * vz) * unit;
        const dy = (k[3] * vx + k[4] * vy + k[5] * vz) * unit;
        if (dx * dx + dy * dy < 0.25) continue;
        const reach = style.vectorLength + 2;
        if (x < -reach || y < -reach || x > width + reach || y > height + reach) continue;
        if (!started) {
          ctx.strokeStyle = colour;
          ctx.setLineDash(dash);
          ctx.beginPath();
          started = true;
        }
        ctx.moveTo(x, y);
        ctx.lineTo(x + dx, y + dy);
      }
      if (started) ctx.stroke();
    }
    ctx.setLineDash([]);
  }

  // The highlight.
  const highlight = options.highlight;
  if (highlight) {
    ctx.lineWidth = style.highlightWidth;
    if (highlight.starting?.length) {
      ctx.strokeStyle = style.highlightStart;
      strokeSegments(ctx, model, k, highlight.starting);
    }
    if (highlight.making?.length) {
      ctx.strokeStyle = style.highlightMake;
      strokeSegments(ctx, model, k, highlight.making);
    }
    if (highlight.points?.length) {
      const size = style.highlightPointSize;
      ctx.fillStyle = style.highlightPoint;
      ctx.beginPath();
      for (const j of highlight.points) {
        const p = j >= 0 && j < model.pointOf.length ? model.pointOf[j] : -1;
        if (p < 0) continue;
        const o = 3 * p;
        const x = k[9] + k[0] * points.at[o] + k[1] * points.at[o + 1] + k[2] * points.at[o + 2];
        const y = k[10] + k[3] * points.at[o] + k[4] * points.at[o + 1] + k[5] * points.at[o + 2];
        ctx.rect(x - size / 2, y - size / 2, size, size);
      }
      ctx.fill();
    }
  }

  // The caliper.
  const caliper = options.caliper;
  if (caliper && (caliper.a || caliper.b)) {
    ctx.strokeStyle = style.caliper;
    ctx.lineWidth = style.caliperWidth;
    ctx.beginPath();
    const ends: [number, number][] = [];
    for (const p of [caliper.a, caliper.b]) {
      if (!p) continue;
      const x = k[9] + k[0] * p[0] + k[1] * p[1] + k[2] * p[2];
      const y = k[10] + k[3] * p[0] + k[4] * p[1] + k[5] * p[2];
      ends.push([x, y]);
      ctx.moveTo(x - 6, y);
      ctx.lineTo(x + 6, y);
      ctx.moveTo(x, y - 6);
      ctx.lineTo(x, y + 6);
      ctx.rect(x - 4, y - 4, 8, 8);
    }
    if (ends.length === 2) {
      ctx.moveTo(ends[0][0], ends[0][1]);
      ctx.lineTo(ends[1][0], ends[1][1]);
    }
    ctx.stroke();
  }

  if (options.triad !== false) drawTriad(ctx, model, camera, style, height);
  ctx.restore();
  return stats;
}

/** The axis triad in the lower left corner. */
function drawTriad(ctx: RenderContext, model: BackplotModel, camera: Camera, style: BackplotStyle, height: number): void {
  const size = style.triadSize;
  const ox = 14 + size;
  const oy = height - 14 - size;
  // Per axis: label, colour, screen direction (unit length = size), towards-viewer component (for the order).
  const axes: [string, string, number, number, number][] = [];
  if (model.mode === '2d') {
    axes.push(['Z', style.axisZ, 1, 0, 0], ['X', style.axisX, 0, -1, 0]);
  } else {
    const r = rotationOf(camera);
    const names = ['X', 'Y', 'Z'];
    const colours = [style.axisX, style.axisY, style.axisZ];
    for (let i = 0; i < 3; i++) axes.push([names[i], colours[i], r[i], -r[3 + i], r[6 + i]]);
    axes.sort((a, b) => a[4] - b[4]); // farthest first
  }
  ctx.lineWidth = 2;
  ctx.font = style.axisFont;
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  for (const [label, colour, dx, dy] of axes) {
    ctx.strokeStyle = colour;
    ctx.fillStyle = colour;
    ctx.beginPath();
    ctx.moveTo(ox, oy);
    ctx.lineTo(ox + dx * size, oy + dy * size);
    ctx.stroke();
    const len = Math.hypot(dx, dy);
    // An axis pointing at the viewer has no direction on screen: its label sits beside the origin.
    const lx = len > 0.2 ? ox + dx * size + (dx / len) * 9 : ox + 9;
    const ly = len > 0.2 ? oy + dy * size + (dy / len) * 9 : oy - 9;
    ctx.fillText(label, lx, ly);
  }
}
