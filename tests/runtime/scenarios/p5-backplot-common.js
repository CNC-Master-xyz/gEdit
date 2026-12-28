// What the Backplot scenarios (`p5-backplot`, `p5-backplot-lathe`, `p5-backplot-states`; Phase 5, item 5g-05) share.
// This file registers no scenario.
//
// What a unit test cannot show is that the panel draws in the real web view. So the checks read the canvas's own
// pixels, at places worked out here from the program and from the two rules of the view:
//
//   1. **Where a model point is.** The plot is orthographic. Fit puts the box of what is drawn in the middle of the
//      canvas with 16 px free on every side, one scale for both directions (`fitted`). A lathe's 2D view shows Z to
//      the right and X (as a radius) up; a mill's standard views are Top (X right, Y up), Front (X right, Z up), Side
//      (Y right, Z up) and Iso (from the front right above). The boxes and the expected positions come from the
//      program text, never from what the app shows.
//   2. **What is painted.** The canvas has no background of its own, so a pixel with no ink is empty.
//
// Clicks are real clicks (`h.nativeClick` at a place on the canvas). The harness posts no mouse drag and no wheel, so
// those two are DOM events with the fields a mouse would give them (`drag`, `wheel`); what they reach is the panel's
// own handlers.

import { context, message, newDoc, ready, ribbonTab } from './m4-common.js'
import { guard } from './m10-common.js'
import { colourOfVariable } from './p4e-common.js'

export { colourOfVariable, context, guard, message, newDoc, ready, ribbonTab }

/** @typedef {import('../lib/api.js').Harness} Harness */
/** @typedef {[number, number]} Point screen position in CSS pixels of the canvas */

// ---------------------------------------------------------------- the programs

const lines = (/** @type {string[]} */ ...list) => `${list.join('\n')}\n`

/**
 * A milling program: a contour with one arc at Z0, a plunge, a lift and a rapid back over it. In millimetres.
 * Line 3 positions the tool (its start is not known, so that move is not drawn); the other moves are:
 *   line 4  plunge   (20,20,20) to (20,20,0)
 *   line 5  feed     (20,20) to (60,20)
 *   line 6  feed     (60,20) to (60,60)
 *   line 7  arc      (60,60) to (40,80) about (40,60), radius 20
 *   line 8  feed     (40,80) to (0,80)
 *   line 9  feed     (0,80) to (0,40)
 *   line 10 rapid    (0,40,0) to (0,40,20)
 *   line 11 rapid    (0,40,20) to (30,60,20)
 */
export const MILL = lines(
  '(SYNTHETIC TEST PROGRAM FOR THE BACKPLOT, NOT FOR A MACHINE)',
  'G21 G17 G90 G54',
  'G00 X20. Y20. Z20.',
  'G01 Z0. F100.',
  'G01 X60. F200.',
  'G01 Y60.',
  'G03 X40. Y80. I-20. J0.',
  'G01 X0.',
  'G01 Y40.',
  'G00 Z20.',
  'G00 X30. Y60.',
  'M30',
)

/** The box of what `MILL` draws: X, Y, Z from the lowest to the highest. */
export const MILL_BOX = { x: [0, 60], y: [20, 80], z: [0, 20] }

/** How many moves of `MILL` are drawn (lines 4 to 11). */
export const MILL_MOVES = 8

/**
 * A turning program: X is written as a diameter, so it is drawn at half the value.
 *   line 3 positions at diameter 20, Z5 (not drawn: the start is not known)
 *   line 4  feed  radius 10, Z5 to Z-50
 *   line 5  feed  (r10, Z-50) to (r20, Z-70), a taper
 *   line 6  feed  radius 20, Z-70 to Z-90
 *   line 7  rapid (r20, Z-90) to (r30, Z-90)
 *   line 8  rapid radius 30, Z-90 to Z5
 */
export const LATHE = lines(
  '(SYNTHETIC TEST PROGRAM FOR THE BACKPLOT, NOT FOR A MACHINE)',
  'G21 G40 G99',
  'G00 X20. Z5.',
  'G01 Z-50. F0.2',
  'G01 X40. Z-70.',
  'G01 Z-90.',
  'G00 X60.',
  'G00 Z5.',
  'M30',
)

/** The box of what `LATHE` draws, in the view's two directions: Z across, X (radius) up. */
export const LATHE_BOX = { z: [-90, 5], r: [10, 30] }

/** How many moves of `LATHE` are drawn (lines 4 to 8). */
export const LATHE_MOVES = 5

// ---------------------------------------------------------------- where a point is

/** Yaw and pitch of the standard views, in radians. */
export const VIEWS = {
  top: { yaw: 0, pitch: Math.PI / 2 },
  front: { yaw: 0, pitch: 0 },
  side: { yaw: -Math.PI / 2, pitch: 0 },
  iso: { yaw: -Math.PI / 4, pitch: Math.atan(1 / Math.SQRT2) },
}

/** Free pixels around the path after Fit. */
const MARGIN = 16

/** The canvas of the panel. @param {Harness} h */
export function canvas(h) {
  const el = /** @type {HTMLCanvasElement | null} */ (h.q('backplot-canvas'))
  if (!el) throw new Error('there is no backplot canvas')
  return el
}

/** The canvas's size as the panel takes it: whole CSS pixels. @param {Harness} h */
export function size(h) {
  const r = canvas(h).getBoundingClientRect()
  return { width: Math.floor(r.width), height: Math.floor(r.height) }
}

/**
 * The fitted view of a box of points, for a view given by where its right and up directions go.
 * @param {Harness} h
 * @param {number[][]} corners model points (x, y, z) that span what is drawn
 * @param {{ yaw: number, pitch: number }} view
 */
function fittedCorners(h, corners, view) {
  const { width, height } = size(h)
  const cy = Math.cos(view.yaw)
  const sy = Math.sin(view.yaw)
  const cp = Math.cos(view.pitch)
  const sp = Math.sin(view.pitch)
  const right = [cy, -sy, 0]
  const up = [sp * sy, sp * cy, cp]
  const dot = (/** @type {number[]} */ a, /** @type {number[]} */ b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
  const us = corners.map((c) => dot(right, c))
  const vs = corners.map((c) => dot(up, c))
  const [u0, u1, v0, v1] = [Math.min(...us), Math.max(...us), Math.min(...vs), Math.max(...vs)]
  const availW = Math.max(1, width - 2 * MARGIN)
  const availH = Math.max(1, height - 2 * MARGIN)
  const ex = u1 - u0 > 1e-9 ? availW / (u1 - u0) : Infinity
  const ey = v1 - v0 > 1e-9 ? availH / (v1 - v0) : Infinity
  const scale = Math.min(ex, ey)
  const at = (/** @type {number[]} */ point) => /** @type {Point} */ ([
    width / 2 + scale * (dot(right, point) - (u0 + u1) / 2),
    height / 2 - scale * (dot(up, point) - (v0 + v1) / 2),
  ])
  return { scale, width, height, at }
}

/**
 * A mill's standard view, fitted: `at([x, y, z])` is the screen place of a machine point.
 * @param {Harness} h
 * @param {keyof typeof VIEWS} name
 * @param {{ x: number[], y: number[], z: number[] }} [box]
 */
export function millView(h, name, box = MILL_BOX) {
  const corners = []
  for (const x of box.x) for (const y of box.y) for (const z of box.z) corners.push([x, y, z])
  return fittedCorners(h, corners, VIEWS[name])
}

/**
 * A lathe's 2D view, fitted: `at(z, radius)` is the screen place.
 * @param {Harness} h
 * @param {{ z: number[], r: number[] }} [box]
 */
export function latheView(h, box = LATHE_BOX) {
  const corners = []
  for (const z of box.z) for (const r of box.r) corners.push([z, r, 0])
  const fit = fittedCorners(h, corners, VIEWS.top)
  return { scale: fit.scale, width: fit.width, height: fit.height, at: (/** @type {number} */ z, /** @type {number} */ r) => fit.at([z, r, 0]) }
}

/** A screen place after zooming by `factor` about `centre`. @param {Point} p @param {Point} centre @param {number} factor */
export const zoomed = (p, centre, factor) => /** @type {Point} */ ([centre[0] + factor * (p[0] - centre[0]), centre[1] + factor * (p[1] - centre[1])])

/** A screen place moved by (dx, dy). @param {Point} p @param {number} dx @param {number} dy */
export const moved = (p, dx, dy) => /** @type {Point} */ ([p[0] + dx, p[1] + dy])

// ---------------------------------------------------------------- the pixels

/**
 * The painted pixels of a square of `2 × radius` CSS pixels about `p`: how many have ink, and the colour of the most
 * opaque one nearest to `p`.
 * @param {Harness} h
 * @param {Point} p
 * @param {number} [radius]
 */
export function inkAt(h, p, radius = 2) {
  const el = canvas(h)
  const k = el.width / el.getBoundingClientRect().width
  const x0 = Math.max(0, Math.floor((p[0] - radius) * k))
  const y0 = Math.max(0, Math.floor((p[1] - radius) * k))
  const side = Math.max(1, Math.ceil(2 * radius * k))
  const data = /** @type {CanvasRenderingContext2D} */ (el.getContext('2d')).getImageData(x0, y0, side, side).data
  let count = 0
  /** @type {number[] | null} */
  let colour = null
  let best = [0, Infinity]
  for (let row = 0; row < side; row++) {
    for (let col = 0; col < side; col++) {
      const i = 4 * (row * side + col)
      const alpha = data[i + 3]
      if (alpha <= 40) continue
      count++
      const distance = Math.hypot(x0 + col + 0.5 - p[0] * k, y0 + row + 0.5 - p[1] * k)
      if (alpha > best[0] || (alpha === best[0] && distance < best[1])) {
        best = [alpha, distance]
        colour = [data[i], data[i + 1], data[i + 2]]
      }
    }
  }
  return { count, colour }
}

/** Whether there is ink within `radius` CSS pixels of `p`. @param {Harness} h @param {Point} p @param {number} [radius] */
export const painted = (h, p, radius = 2) => inkAt(h, p, radius).count > 0

/** Whether the one pixel at `p` has ink. @param {Harness} h @param {Point} p */
export const pixelPainted = (h, p) => inkAt(h, p, 0).count > 0

/**
 * How many of the samples along the middle part of the straight line a → b have ink (for a dashed line, which has
 * gaps). The samples are a pixel apart.
 * @param {Harness} h
 * @param {Point} a
 * @param {Point} b
 * @param {number} [from]
 * @param {number} [to]
 */
export function inkAlong(h, a, b, from = 0.35, to = 0.65) {
  const length = Math.hypot(b[0] - a[0], b[1] - a[1])
  const steps = Math.max(2, Math.round(length * (to - from)))
  let count = 0
  for (let i = 0; i <= steps; i++) {
    const t = from + ((to - from) * i) / steps
    if (painted(h, [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t], 1)) count++
  }
  return count
}

/** How many pixels of the whole canvas have ink. @param {Harness} h */
export function inkTotal(h) {
  const el = canvas(h)
  const data = /** @type {CanvasRenderingContext2D} */ (el.getContext('2d')).getImageData(0, 0, el.width, el.height).data
  let count = 0
  for (let i = 3; i < data.length; i += 4) if (data[i] > 40) count++
  return count
}

/** `rgb(r, g, b)` of a CSS variable as three numbers. @param {string} name */
export const colourNumbers = (name) => (colourOfVariable(name).match(/\d+(\.\d+)?/g) ?? []).slice(0, 3).map(Number)

/** Whether two colours are the same but for the rounding of the canvas. @param {number[] | null} a @param {number[]} b */
export const sameColour = (a, b) => a !== null && a.length === 3 && b.length === 3 && a.every((v, i) => Math.abs(v - b[i]) <= 10)

/** Waits until `fn` holds, sampled after rendered frames; answers its last value. @param {Harness} h @param {() => unknown} fn */
export const painting = (h, fn) => h.waitFor(fn, { timeout: 8000 })

// ---------------------------------------------------------------- the mouse

/**
 * A real click at a place of the canvas.
 * @param {Harness} h
 * @param {Point} p
 * @param {number} [clickCount]
 */
export async function clickAt(h, p, clickCount = 1) {
  const el = canvas(h)
  const r = el.getBoundingClientRect()
  await h.nativeClick(el, { dx: p[0] - r.width / 2, dy: p[1] - r.height / 2, clickCount })
  await h.idle()
}

/**
 * A drag from a place of the canvas by (dx, dy), as DOM pointer events: 0 is the left button, 2 the right one.
 * @param {Harness} h
 * @param {Point} from
 * @param {number} dx
 * @param {number} dy
 * @param {0 | 2} [button]
 */
export async function drag(h, from, dx, dy, button = 0) {
  const el = canvas(h)
  const r = el.getBoundingClientRect()
  const fire = (/** @type {string} */ type, /** @type {number} */ t) =>
    el.dispatchEvent(
      new PointerEvent(type, {
        bubbles: true,
        cancelable: true,
        pointerId: 1,
        pointerType: 'mouse',
        isPrimary: true,
        button: type === 'pointermove' ? -1 : button,
        buttons: type === 'pointerup' ? 0 : button === 2 ? 2 : 1,
        clientX: r.left + from[0] + dx * t,
        clientY: r.top + from[1] + dy * t,
      }),
    )
  fire('pointerdown', 0)
  fire('pointermove', 0.5)
  fire('pointermove', 1)
  fire('pointerup', 1)
  await h.idle()
}

/**
 * The wheel over a place of the canvas, as a DOM event; `deltaY` below zero zooms in.
 * @param {Harness} h
 * @param {Point} p
 * @param {number} deltaY
 */
export async function wheel(h, p, deltaY) {
  const el = canvas(h)
  const r = el.getBoundingClientRect()
  el.dispatchEvent(new WheelEvent('wheel', { bubbles: true, cancelable: true, deltaY, deltaMode: 0, clientX: r.left + p[0], clientY: r.top + p[1] }))
  await h.idle()
}

/** The zoom factor of one wheel event of `deltaY` pixels. @param {number} deltaY */
export const wheelFactor = (deltaY) => Math.exp(-deltaY * 0.0015)

// ---------------------------------------------------------------- the panel

/** The panel's root, or null. @param {Harness} h */
export const panel = (h) => h.q('backplot-panel')

/** 2d or 3d. @param {Harness} h */
export const viewMode = (h) => panel(h)?.dataset.mode ?? ''

/** `ready`, `computing`, `stale`, `refused`, `not-nc`, `no-document`. @param {Harness} h */
export const plotStatus = (h) => panel(h)?.dataset.status ?? ''

/** The line under the plot that says what was drawn. @param {Harness} h */
export const statusText = (h) => h.q('backplot-status')?.textContent?.trim() ?? ''

/**
 * Waits until the plot is ready and says it drew `moves` moves.
 * @param {Harness} h
 * @param {number} moves
 * @param {number} [timeout]
 */
export async function waitDrawn(h, moves, timeout = 20000) {
  const want = context(h).t('backplot.status.drawn', { count: moves })
  const ok = await h.waitFor(() => plotStatus(h) === 'ready' && statusText(h) === want, { timeout })
  await h.idle()
  await h.frame()
  return !!ok
}

/** A button of the panel's toolbar. @param {Harness} h @param {string} name `mode`, `fit`, `view-top`, … */
export const toolButton = (h, name) => /** @type {HTMLButtonElement | null} */ (h.q(`backplot-${name}`))

/** A real click on a button of the panel's toolbar. @param {Harness} h @param {string} name */
export async function clickTool(h, name) {
  await h.nativeClick(toolButton(h, name))
  await h.idle()
  await h.frame()
}

/** Whether a toggle of the toolbar is on. @param {Harness} h @param {string} name */
export const pressed = (h, name) => toolButton(h, name)?.getAttribute('aria-pressed') === 'true'

/**
 * A real click on a command button of a ribbon tab.
 * @param {Harness} h
 * @param {string} command
 * @param {string} [tab]
 */
export async function clickRibbonButton(h, command, tab = 'backplot') {
  await ribbonTab(h, tab)
  await h.nativeClick(h.q('cmd-button', { command }))
  await h.idle()
  await h.frame()
}

/** Whether a ribbon button is there and can be pressed; open its tab first. @param {Harness} h @param {string} command */
export const ribbonOn = (h, command) => /** @type {HTMLButtonElement | null} */ (h.q('cmd-button', { command }))?.disabled === false

/** The editor's cursor line. @param {Harness} h */
export const cursorLine = (h) => h.app.cursor()?.line ?? 0

/** Waits for the cursor to be on `line`. @param {Harness} h @param {number} line */
export const waitLine = async (h, line) => !!(await h.waitFor(() => cursorLine(h) === line, { timeout: 8000 }))

/** Puts the editor's cursor on a line of a document and gives the editor the keyboard. @param {Harness} h @param {string} id @param {number} line */
export async function goToLine(h, id, line) {
  context(h).editor.reveal(id, line)
  h.focusEditor()
  await waitLine(h, line)
  await h.idle()
}

/** The caliper's read-out as `{ key: value }`, and whether it is complete. @param {Harness} h */
export function readout(h) {
  const box = h.q('backplot-measure')
  return {
    shown: !!box,
    complete: box?.dataset.complete === '1',
    text: box?.textContent?.trim() ?? '',
    values: Object.fromEntries([...(box?.querySelectorAll('dd') ?? [])].map((dd) => [dd.getAttribute('data-key') ?? '', dd.textContent?.trim() ?? ''])),
  }
}
