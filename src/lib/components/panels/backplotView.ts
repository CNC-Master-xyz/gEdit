// The Backplot panel's interaction, without Svelte and without a DOM: the camera, the pointer
// gestures, the link to the editor both ways, the caliper and the draw call. The panel
// (`BackplotPanel.svelte`) turns DOM events into the calls below and paints with `render`; a
// unit test drives the same calls with numbers and a fake `reveal`.
//
// Gestures (CSS pixels of the canvas):
//   - the wheel zooms about the cursor;
//   - a left drag rotates in 3D and pans in 2D; a middle or right drag, and a Shift+left drag,
//     pan in both;
//   - a left press and release that moved less than `CLICK_SLOP_PX` is a click: in caliper mode
//     it sets point A, then point B, and a third click starts over (the points snap: `snap`);
//     otherwise the segment under it (`pickSegment`) moves the editor to the block whose
//     coordinates BEGIN that line (`lineForSegment`, the owner's decision);
//   - while the caliper is on, the snapped point under the cursor is drawn (`hoverAt`, the
//     panel calls it at most once a frame).
// While a drag runs on a large model (more than `DECIMATE_ABOVE_VERTICES` vertices) every
// `DECIMATE`-th segment is drawn; the release draws everything again.
//
// The other half of the link: the editor's cursor line (`setCursorLine`) is turned into the
// highlight (`highlightForLine`) that `draw` paints.
//
// The helpers at the end (`notDrawnGroups`, `readoutRows`, the scans of the data and the texts
// of the reason and note ids) are what the panel's HTML shows; they are pure.

import {
  FLAG_CONTOUR,
  FLAG_ROTARY,
  VEC_ANGLES,
  boundsCentre,
  createCamera,
  defaultViewMode,
  draw,
  fit,
  formatLength,
  hasToolVectors,
  highlightForLine,
  lineForSegment,
  measure,
  pan,
  pickSegment,
  rotate,
  snap,
  standardView,
  zoomAt,
  type BackplotData,
  type BackplotModel,
  type BackplotStyle,
  type Camera,
  type DrawStats,
  type LineHighlight,
  type MachineType,
  type Measurement,
  type NotDrawn,
  type RenderContext,
  type SnapResult,
  type StandardView,
  type Vec3,
} from '$lib/core/backplot';
import { t } from '$lib/i18n';

/** A press and release closer than this (pixels) is a click, not a drag. */
export const CLICK_SLOP_PX = 4;
/** How near (pixels) a click must be to a line to pick it. */
export const PICK_TOLERANCE_PX = 6;
/** How near (pixels) the caliper snaps to a point or a line. */
export const SNAP_TOLERANCE_PX = 10;
/** Above this many vertices a drag draws a decimated model. */
export const DECIMATE_ABOVE_VERTICES = 200_000;
/** Every n-th segment while dragging a large model. */
export const DECIMATE = 8;
/** Free pixels around the path after Fit. */
export const FIT_MARGIN_PX = 16;

export interface ViewOptions {
  rapids: boolean;
  points: boolean;
  vectors: boolean;
}

export interface BackplotViewDeps {
  /** Moves the editor's cursor to `line` of the plotted document and reveals it. */
  reveal(line: number): void;
  /** Something the panel's HTML shows changed (the caliper's points). */
  changed(): void;
  /** Asks for a redraw on the next frame. */
  invalidate(): void;
}

type DragKind = 'rotate' | 'pan';

interface Drag {
  kind: DragKind;
  /** A plain left press: a click when it does not move. */
  clickable: boolean;
  startX: number;
  startY: number;
  lastX: number;
  lastY: number;
  moved: boolean;
}

export class BackplotView {
  model: BackplotModel | null = null;
  camera: Camera = createCamera('3d');
  width = 0;
  height = 0;
  options: ViewOptions = { rapids: true, points: false, vectors: false };
  caliperOn = false;
  caliperA: SnapResult | null = null;
  caliperB: SnapResult | null = null;
  /** The snapped point under the cursor while the caliper is on. */
  hover: SnapResult | null = null;
  highlight: LineHighlight | null = null;
  /** True while a drag that moved is under way. */
  dragging = false;

  private cursorLine: number | null = null;
  private drag: Drag | null = null;
  /** A fit asked for while the canvas had no size yet. */
  private fitPending = false;
  /** True while the camera is the one the last Fit made: a resize then fits again. A pan, zoom or rotation ends it. */
  private fitted = false;

  constructor(private readonly deps: BackplotViewDeps) {}

  /**
   * Shows `model`. `refit` (a new document, view mode or channel) starts from the view's
   * standard camera, fitted, and drops the caliper's points; otherwise (the same program after
   * an edit) the camera and the points stay.
   */
  setModel(model: BackplotModel | null, refit: boolean): void {
    this.model = model;
    if (model !== null && (refit || this.camera.mode !== model.mode)) {
      this.camera = createCamera(model.mode);
      this.clearCaliper();
      this.fit();
    }
    if (model === null) this.clearCaliper();
    this.hover = null;
    this.highlight = model !== null && this.cursorLine !== null ? highlightForLine(model.data, this.cursorLine) : null;
    this.deps.changed();
    this.deps.invalidate();
  }

  /** The canvas's size in CSS pixels. */
  resize(width: number, height: number): void {
    if (width === this.width && height === this.height) return;
    const first = this.width <= 0 || this.height <= 0;
    this.width = width;
    this.height = height;
    if ((first || this.fitPending || this.fitted) && width > 0 && height > 0) this.fit();
    this.deps.invalidate();
  }

  /** Scales and centres the path in the canvas. */
  fit(): void {
    const bounds = this.model?.bounds ?? null;
    if (bounds === null) return;
    if (this.width <= 0 || this.height <= 0) {
      this.fitPending = true;
      return;
    }
    this.fitPending = false;
    this.fitted = true;
    this.camera = fit(this.camera, bounds, this.width, this.height, FIT_MARGIN_PX);
    this.deps.invalidate();
  }

  /** Turns to a standard view (3D only) and fits. */
  standardView(view: StandardView): void {
    if (this.model === null || this.camera.mode === '2d') return;
    const bounds = this.model.bounds;
    this.camera = standardView(this.camera, view, bounds === null ? undefined : boundsCentre(bounds));
    this.fit();
    this.deps.invalidate();
  }

  setOptions(patch: Partial<ViewOptions>): void {
    this.options = { ...this.options, ...patch };
    this.hover = null;
    this.deps.invalidate();
  }

  /** The editor's cursor line in the plotted document (null: the cursor is elsewhere). */
  setCursorLine(line: number | null): void {
    this.cursorLine = line;
    this.highlight = this.model !== null && line !== null ? highlightForLine(this.model.data, line) : null;
    this.deps.invalidate();
  }

  setCaliper(on: boolean): void {
    this.caliperOn = on;
    this.clearCaliper();
    this.deps.changed();
    this.deps.invalidate();
  }

  private clearCaliper(): void {
    this.caliperA = null;
    this.caliperB = null;
    this.hover = null;
  }

  /** A button went down at (x, y): 0 left, 1 middle, 2 right. */
  pointerDown(x: number, y: number, button: number, shift: boolean): void {
    const plainLeft = button === 0 && !shift;
    const kind: DragKind | null = plainLeft ? (this.camera.mode === '3d' ? 'rotate' : 'pan') : button <= 2 ? 'pan' : null;
    if (kind === null) return;
    this.drag = { kind, clickable: plainLeft, startX: x, startY: y, lastX: x, lastY: y, moved: false };
  }

  /** The pointer moved; answers whether a drag consumed the move. */
  pointerMove(x: number, y: number): boolean {
    const drag = this.drag;
    if (drag === null) return false;
    if (!drag.moved) {
      if (Math.hypot(x - drag.startX, y - drag.startY) < CLICK_SLOP_PX) return true;
      drag.moved = true;
      this.dragging = true;
      this.hover = null;
    }
    const dx = x - drag.lastX;
    const dy = y - drag.lastY;
    drag.lastX = x;
    drag.lastY = y;
    if (drag.kind === 'rotate') {
      const bounds = this.model?.bounds ?? null;
      this.fitted = false;
      this.camera = rotate(this.camera, dx, dy, bounds === null ? undefined : boundsCentre(bounds));
    } else {
      this.fitted = false;
      this.camera = pan(this.camera, dx, dy);
    }
    this.deps.invalidate();
    return true;
  }

  /** The button came up at (x, y): a click when the press did not move. */
  pointerUp(x: number, y: number): void {
    const drag = this.drag;
    this.drag = null;
    if (drag === null) return;
    if (drag.moved) {
      this.dragging = false;
      this.deps.invalidate();
      return;
    }
    if (drag.clickable) this.click(x, y);
  }

  /** The press was cancelled (the system took the pointer): no click, a full redraw. */
  cancelDrag(): void {
    const drag = this.drag;
    this.drag = null;
    if (drag?.moved) {
      this.dragging = false;
      this.deps.invalidate();
    }
  }

  /** The pointer left the canvas. */
  pointerLeave(): void {
    if (this.hover !== null) {
      this.hover = null;
      this.deps.invalidate();
    }
  }

  /** A click at (x, y): the caliper's next point, or the editor to the line picked. */
  click(x: number, y: number): void {
    const model = this.model;
    if (model === null) return;
    const pickOptions = { includeRapids: this.options.rapids };
    if (this.caliperOn) {
      const point = snap(model, this.camera, x, y, SNAP_TOLERANCE_PX, pickOptions);
      if (point === null) return;
      if (this.caliperA === null || this.caliperB !== null) {
        this.caliperA = point;
        this.caliperB = null;
      } else {
        this.caliperB = point;
      }
      this.deps.changed();
      this.deps.invalidate();
      return;
    }
    const seg = pickSegment(model, this.camera, x, y, PICK_TOLERANCE_PX, pickOptions);
    if (seg !== null) this.deps.reveal(lineForSegment(model.data, seg));
  }

  /** The caliper's snap marker under the cursor. */
  hoverAt(x: number, y: number): void {
    if (!this.caliperOn || this.model === null || this.drag !== null) return;
    const next = snap(this.model, this.camera, x, y, SNAP_TOLERANCE_PX, { includeRapids: this.options.rapids });
    const before = this.hover;
    if (before === next || (before !== null && next !== null && sameVec(before.model, next.model))) return;
    this.hover = next;
    this.deps.invalidate();
  }

  /** The wheel at (x, y); `deltaY` in pixels (negative zooms in). */
  wheel(x: number, y: number, deltaY: number): void {
    if (this.model === null || !Number.isFinite(deltaY) || deltaY === 0) return;
    const factor = Math.exp(-Math.max(-500, Math.min(500, deltaY)) * 0.0015);
    this.fitted = false;
    this.camera = zoomAt(this.camera, x, y, factor);
    this.deps.invalidate();
  }

  /** The caliper's reading, once both points are set. */
  measurement(): Measurement | null {
    const model = this.model;
    if (model === null || this.caliperA === null || this.caliperB === null) return null;
    return measure(this.caliperA.point, this.caliperB.point, { machineType: model.machineType, mode: model.mode, units: model.data.units });
  }

  /** What the caliper draws: the two points, or the first point and the one under the cursor. */
  private caliperShape(): { a: Vec3 | null; b: Vec3 | null } | null {
    if (!this.caliperOn) return null;
    if (this.caliperA === null) return this.hover === null ? null : { a: this.hover.model, b: null };
    if (this.caliperB !== null) return { a: this.caliperA.model, b: this.caliperB.model };
    return { a: this.caliperA.model, b: this.hover?.model ?? null };
  }

  /** Paints the picture; the context's transform is the device-pixel ratio already. Answers what the path cost. */
  render(ctx: RenderContext, style: BackplotStyle): DrawStats | null {
    if (this.width <= 0 || this.height <= 0) return null;
    if (this.model === null) {
      ctx.clearRect(0, 0, this.width, this.height);
      return null;
    }
    const highlight = this.highlight;
    return draw(ctx, this.model, this.camera, style, {
      width: this.width,
      height: this.height,
      showRapids: this.options.rapids,
      showPoints: this.options.points,
      showVectors: this.options.vectors,
      highlight: highlight === null ? null : { points: highlight.points, starting: highlight.starting, making: highlight.making },
      caliper: this.caliperShape(),
      decimate: this.dragging && this.model.vertexCount > DECIMATE_ABOVE_VERTICES ? DECIMATE : undefined,
    });
  }
}

function sameVec(a: Vec3, b: Vec3): boolean {
  return a[0] === b[0] && a[1] === b[1] && a[2] === b[2];
}

// --- What the HTML shows --------------------------------------------------------------------

/** The view a program opens in: 2D for a lathe, 3D for a mill. */
export function defaultMode(data: BackplotData): '2d' | '3d' {
  return defaultViewMode(data);
}

/** True when some programmed point has a tool vector. */
export function hasVectors(data: BackplotData): boolean {
  return hasToolVectors(data);
}

/** True when some tool vector is computed from rotary angles (an assumption). */
export function hasComputedVectors(data: BackplotData): boolean {
  return data.pt.vecSource.some((source) => source === VEC_ANGLES);
}

/** True when some segment carries `flag`. */
export function hasFlag(data: BackplotData, flag: number): boolean {
  return data.seg.flags.some((flags) => (flags & flag) !== 0);
}

/** True when some move was made with rotary axes turned (drawn as programmed). */
export function hasRotaryMoves(data: BackplotData): boolean {
  return hasFlag(data, FLAG_ROTARY);
}

/** True when some segment is a block of a multi-pass cycle's contour (drawn as programmed, its passes not). */
export function hasContourMoves(data: BackplotData): boolean {
  return hasFlag(data, FLAG_CONTOUR);
}

export interface NotDrawnGroup {
  reason: string;
  count: number;
  rows: NotDrawn[];
}

/** The "not drawn" entries grouped by reason, in the order each reason first appears. */
export function notDrawnGroups(list: readonly NotDrawn[]): NotDrawnGroup[] {
  const groups = new Map<string, NotDrawnGroup>();
  for (const entry of list) {
    let group = groups.get(entry.reason);
    if (group === undefined) {
      group = { reason: entry.reason, count: 0, rows: [] };
      groups.set(entry.reason, group);
    }
    group.count++;
    group.rows.push(entry);
  }
  return [...groups.values()];
}

export type ReadoutKey = 'distance' | 'dx' | 'dxDiameter' | 'dy' | 'dz' | 'angle';

export interface ReadoutRow {
  key: ReadoutKey;
  value: string;
}

/** The caliper's read-out: the distance, then ΔX (and as a diameter on a lathe), ΔY, ΔZ, the angle in 2D; the unknown left out. */
export function readoutRows(m: Measurement): ReadoutRow[] {
  const rows: ReadoutRow[] = [{ key: 'distance', value: formatLength(m.distance, m.units) }];
  if (m.dx !== null) rows.push({ key: 'dx', value: formatLength(m.dx, m.units) });
  if (m.dxDiameter !== null) rows.push({ key: 'dxDiameter', value: formatLength(m.dxDiameter, m.units) });
  if (m.dy !== null) rows.push({ key: 'dy', value: formatLength(m.dy, m.units) });
  if (m.dz !== null) rows.push({ key: 'dz', value: formatLength(m.dz, m.units) });
  if (m.angleDeg !== null) rows.push({ key: 'angle', value: `${formatLength(m.angleDeg, null)}°` });
  return rows;
}

/** The label of a read-out row. */
export function readoutLabel(key: ReadoutKey, machineType: MachineType): string {
  switch (key) {
    case 'distance':
      return t('backplot.measure.distance');
    case 'dx':
      return machineType === 'lathe' ? t('backplot.measure.dxRadius') : t('backplot.measure.dx');
    case 'dxDiameter':
      return t('backplot.measure.dxDiameter');
    case 'dy':
      return t('backplot.measure.dy');
    case 'dz':
      return t('backplot.measure.dz');
    case 'angle':
      return t('backplot.measure.angle');
  }
}

/** The text of a "not drawn" reason id; an id this version does not know is shown as it is. */
export function reasonLabel(reason: string): string {
  switch (reason) {
    case 'expression':
      return t('backplot.reason.expression');
    case 'called-program':
      return t('backplot.reason.calledProgram');
    case 'frame':
      return t('backplot.reason.frame');
    case 'multi-pass':
      return t('backplot.reason.multiPass');
    case 'cycle':
      return t('backplot.reason.cycle');
    case 'cycle-position':
      return t('backplot.reason.cyclePosition');
    case 'arc':
      return t('backplot.reason.arc');
    case 'polar':
      return t('backplot.reason.polar');
    case 'machine-dependent':
      return t('backplot.reason.machineDependent');
    case 'distance-unknown':
      return t('backplot.reason.distanceUnknown');
    case 'diameter-unknown':
      return t('backplot.reason.diameterUnknown');
    case 'incremental-start':
      return t('backplot.reason.incrementalStart');
    case 'repeat':
      return t('backplot.reason.repeat');
    case 'unknown-code':
      return t('backplot.reason.unknownCode');
    case 'data':
      return t('backplot.reason.data');
    case 'data-entry-open':
      return t('backplot.reason.dataEntryOpen');
    case 'start-unknown':
      return t('backplot.reason.startUnknown');
    case 'machine-position':
      return t('backplot.reason.machinePosition');
    case 'measured-position':
      return t('backplot.reason.measuredPosition');
    case 'motion-unknown':
      return t('backplot.reason.motionUnknown');
    case 'axis-unknown':
      return t('backplot.reason.axisUnknown');
    case 'corner':
      return t('backplot.reason.corner');
    case 'vector':
      return t('backplot.reason.vector');
    default:
      return reason;
  }
}

/** The text of a note id of `data.notes`; an id this version does not know is shown as it is. */
export function noteText(note: string): string {
  switch (note) {
    case 'offsets-overlaid':
      return t('backplot.note.offsetsOverlaid');
    case 'vector-from-angles':
      return t('backplot.note.vectorFromAngles');
    case 'units-switched':
      return t('backplot.note.unitsSwitched');
    case 'tool-axis-unknown':
      return t('backplot.note.toolAxisUnknown');
    case 'pass-runout':
      return t('backplot.note.passRunout');
    default:
      return note;
  }
}

/** The view's moves that cannot be drawn, one text per missing axis: "12 moves need Y, which is not known: not shown in 3D". */
export function notDrawableTexts(model: BackplotModel): string[] {
  const view = model.mode === '2d' ? '2D' : '3D';
  const out: string[] = [];
  const counts: [string, number][] = [
    ['X', model.notDrawable.missingX],
    ['Y', model.notDrawable.missingY],
    ['Z', model.notDrawable.missingZ],
  ];
  for (const [axis, count] of counts) {
    if (count > 0) out.push(t('backplot.missingAxis', { count, axis, view }));
  }
  if (model.arcs.asChord > 0) out.push(t('backplot.arcsAsChord', { count: model.arcs.asChord }));
  if (model.arcs.radiusMismatch > 0) out.push(t('backplot.radiusMismatch', { count: model.arcs.radiusMismatch }));
  if (model.arcs.reduced) out.push(t('backplot.arcsReduced'));
  return out;
}

/** Where a click goes: the editor, or an open comparison that covers it. */
export interface GoToBlockDeps {
  /** The document an open comparison shows, or `null` with none open. */
  comparedDoc(): string | null;
  /** Puts the cursor of the comparison on a line of its document; says in the status bar when there is no such line. */
  goToComparedLine(line: number): boolean;
  reveal(docId: string, line: number): void;
}

/**
 * Goes to a block of the plotted program. A comparison takes the place of the editors, and
 * `editor.reveal` then does nothing: the block is shown in the comparison when that shows the program.
 */
export function goToBlock(deps: GoToBlockDeps, docId: string | null, line: number): void {
  if (docId === null) return;
  if (deps.comparedDoc() === docId) deps.goToComparedLine(line);
  else deps.reveal(docId, line);
}

/** An element Svelte has bound: `bind:this` gives `undefined` before the first one and `null` after it went away. */
type Bound<T> = T | null | undefined;

/** Tells the size of the box, now and when it changes, until the returned function runs. No box, nothing to watch. */
export function followSize(box: Bound<HTMLElement>, resize: (width: number, height: number) => void): (() => void) | undefined {
  if (box == null || typeof ResizeObserver === 'undefined') return undefined;
  const observer = new ResizeObserver(() => {
    const rect = box.getBoundingClientRect();
    resize(Math.floor(rect.width), Math.floor(rect.height));
  });
  observer.observe(box);
  return () => observer.disconnect();
}

/** A wheel listener that may cancel the page's scroll, until the returned function runs. */
export function followWheel(canvas: Bound<HTMLCanvasElement>, wheel: (event: WheelEvent) => void): (() => void) | undefined {
  if (canvas == null) return undefined;
  canvas.addEventListener('wheel', wheel, { passive: false });
  return () => canvas.removeEventListener('wheel', wheel);
}

/** The canvas's drawing context, or `null` where there is no canvas to draw on. */
export function contextOf(canvas: Bound<HTMLCanvasElement>): CanvasRenderingContext2D | null {
  return canvas == null ? null : canvas.getContext('2d');
}
