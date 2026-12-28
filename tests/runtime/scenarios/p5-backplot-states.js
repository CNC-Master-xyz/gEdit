// The Backplot panel's other states in the running app (Phase 5, item 5g-05); the drawing itself is `p5-backplot.js`,
// the helpers `p5-backplot-common.js`.
//
//   A. not drawn   what cannot be placed is listed by reason with its line; a real click on a row goes to that line
//   B. refused     a program the backend does not read says why and draws nothing; the edit that removes the cause
//                  draws it
//   C. not NC      a JSON file has no plot, only the note; the program's plot comes back with its tab, and a program
//                  opened from the JSON tab is drawn. (The panel once threw here; the run's own check for console errors
//                  watches it.)
//   D. comparing   while a comparison stands in the editor's place and shows the plotted program, a real click on the
//                  plot and one on a Not drawn row put the comparison's cursor on the block
//   E. long        a program of more than 20,000 lines is drawn when shown, is marked out of date after an edit and is
//                  not recomputed by itself; Refresh computes it
//   F. channels    a program with two channel sections shows one at a time, the one of the cursor first

import { scenario } from '../lib/index.js'
import { openPath } from './m3-common.js'
import { closeCompare, diffEditor, monacoRegistry, openCompare, paneLine, paneText, setMode } from './m11-common.js'
import { LATHE as LATHE_PROFILE, channelMachines } from './m12-common.js'
import {
  LATHE as TURNING,
  LATHE_MOVES,
  MILL,
  MILL_MOVES,
  clickAt,
  clickRibbonButton,
  clickTool,
  context,
  cursorLine,
  goToLine,
  guard,
  inkTotal,
  latheView,
  millView,
  newDoc,
  painted,
  painting,
  panel,
  plotStatus,
  ready,
  statusText,
  toolButton,
  waitDrawn,
  waitLine,
} from './p5-backplot-common.js'

/**
 * A program with one block of each kind gEdit does not place: a variable (line 5), a move whose start the variable took
 * away (line 6), a move to the reference point (line 8), a subprogram call (line 9). Line 3 is the first positioning.
 */
const NOT_DRAWN = [
  '(SYNTHETIC TEST PROGRAM FOR THE BACKPLOT, NOT FOR A MACHINE)',
  'G21 G17 G90 G54',
  'G00 X0. Y0. Z10.',
  'G01 Z0. F100.',
  'G01 X#101',
  'G01 X10. Y0.',
  'G01 Y10.',
  'G28 Z0.',
  'M98 P1000',
  'M30',
  '',
].join('\n')

/** A Sinumerik program that switches to the ISO dialect in line 3, which the backend does not read. */
const REFUSED = ['; SYNTHETIC TEST PROGRAM FOR THE BACKPLOT, NOT FOR A MACHINE', 'N10 G0 X0 Y0 Z5', 'N20 G291', 'N30 G1 Z0 F100', 'N40 G1 X10', ''].join('\n')

/** How many cutting blocks the long program has: each is one drawn move, and the file has over 20,000 lines. */
const LONG_MOVES = 20005

const LONG = [
  '(SYNTHETIC LONG TEST PROGRAM FOR THE BACKPLOT, NOT FOR A MACHINE)',
  'G21 G17 G90 G54',
  'G00 X0. Y0. Z0.',
  ...Array.from({ length: LONG_MOVES }, (_, i) => (i % 2 === 0 ? 'G01 X10. F500.' : 'G01 X0.')),
  'M30',
  '',
].join('\n')

/** Two channel sections in one program. Channel 1 cuts at diameter 40 to Z-30, channel 2 at diameter 20 to Z-10. */
const TWIN = [
  '(SYNTHETIC TEST PROGRAM WITH TWO CHANNELS, NOT FOR A MACHINE)',
  'O2101 (CHANNEL 1)',
  'G21 G40 G99',
  'G00 X40. Z2.',
  'G01 Z-30. F0.2',
  'M99',
  'O2102 (CHANNEL 2)',
  'G21 G40 G99',
  'G00 X20. Z2.',
  'G01 Z-10. F0.2',
  'M30',
  '',
].join('\n')

/** The channel block of a machine whose two channels are sections `O21…` of one file. */
const CHANNELS = {
  layout: 'single-file',
  list: [
    { id: '1', name: 'Channel 1' },
    { id: '2', name: 'Channel 2' },
  ],
  sectionStart: '^O21\\d\\d(?![\\d.])',
  syncMarks: [],
}

/**
 * Opens the Not drawn list and its groups by reason with real clicks.
 * @param {import('../lib/api.js').Harness} h
 */
async function openNotDrawn(h) {
  const list = /** @type {HTMLDetailsElement} */ (h.q('backplot-notdrawn'))
  for (const details of [list, .../** @type {HTMLDetailsElement[]} */ ([...list.querySelectorAll(':scope > details')])]) {
    if (details.open) continue
    const summary = /** @type {HTMLElement} */ (details.querySelector(':scope > summary'))
    summary.scrollIntoView({ block: 'nearest' })
    await h.nativeClick(summary)
    await h.idle()
  }
}

/**
 * A real click on the Not drawn row of a line.
 * @param {import('../lib/api.js').Harness} h
 * @param {number} line
 */
async function clickRow(h, line) {
  const row = /** @type {HTMLElement | null} */ (h.q('backplot-notdrawn-row', { line }))
  row?.scrollIntoView({ block: 'nearest' })
  await h.idle()
  await h.nativeClick(row)
}

scenario('p5-backplot-states', { timeout: 600 }, async (h) => {
  const ctx = context(h)
  await ready(h)
  await clickRibbonButton(h, 'view.toggleBackplot')

  // ============================================================ A. not drawn
  await guard(h, 'A. the list of what is not drawn', async () => {
    const id = await newDoc(h, NOT_DRAWN, 'fanuc-gcode')
    await h.waitFor(() => h.q('backplot-notdrawn') !== null && plotStatus(h) === 'ready', { timeout: 20000 })
    await h.idle()
    const list = /** @type {HTMLDetailsElement} */ (h.q('backplot-notdrawn'))
    h.check('the panel has a Not drawn list, closed at first', !!list && !list.open, list?.dataset.count)
    await openNotDrawn(h)
    const rows = h.qa('backplot-notdrawn-row').map((row) => `${row.dataset.line}:${row.dataset.reason}`)
    for (const [line, reason, what] of /** @type {const} */ ([
      [3, 'start-unknown', 'the first positioning, whose start is not known'],
      [5, 'expression', 'the block with a variable'],
      [8, 'machine-position', 'the move to the reference point'],
      [9, 'called-program', 'the subprogram call'],
    ])) {
      h.check(`line ${line} is listed: ${what}`, rows.includes(`${line}:${reason}`), rows)
    }
    const groups = [...list.querySelectorAll(':scope > details')].map((group) => Number(group.getAttribute('data-count')))
    h.check('the number at the top is the number of rows, grouped by reason', rows.length === Number(list.dataset.count) && groups.reduce((a, b) => a + b, 0) === rows.length && groups.length >= 4, { count: list.dataset.count, groups, rows: rows.length })

    await goToLine(h, id, 1)
    for (const line of [8, 5]) {
      await clickRow(h, line)
      h.check(`a click on the row of line ${line} goes to that line`, await waitLine(h, line), cursorLine(h))
    }
  })

  // ============================================================ B. refused
  await guard(h, 'B. a refused program', async () => {
    const id = await newDoc(h, REFUSED, 'sinumerik-mill')
    await h.waitFor(() => plotStatus(h) === 'refused', { timeout: 20000 })
    await h.idle()
    await h.frame()
    const text = statusText(h)
    h.check('a program that switches to the ISO dialect is refused, and the panel says why', plotStatus(h) === 'refused' && text.includes('G291') && text.includes('line 3'), text)
    h.check('nothing is drawn, and Fit and the caliper are off', inkTotal(h) === 0 && toolButton(h, 'fit')?.disabled === true && toolButton(h, 'caliper')?.disabled === true && h.q('backplot-notdrawn') === null, {
      ink: inkTotal(h),
      fit: toolButton(h, 'fit')?.disabled,
    })
    await goToLine(h, id, 3)
    await h.nativeKeys([{ key: 'End' }, { key: 'Backspace' }])
    await h.nativeType('0')
    await h.idle()
    h.check('line 3 is now G290', h.app.text().split('\n')[2]?.trim() === 'N20 G290', h.app.text().split('\n')[2])
    await h.waitFor(() => plotStatus(h) === 'ready', { timeout: 20000 })
    await painting(h, () => inkTotal(h) > 0)
    h.check('after the edit the program is drawn', plotStatus(h) === 'ready' && inkTotal(h) > 0 && toolButton(h, 'fit')?.disabled === false, { status: plotStatus(h), text: statusText(h) })
  })

  // ============================================================ C. not an NC program
  await guard(h, 'C. a file that is not an NC program', async () => {
    const mill = await newDoc(h, MILL, 'fanuc-gcode')
    h.check('the milling program is drawn first', await waitDrawn(h, MILL_MOVES), statusText(h))
    const path = `${h.cfg.run}/notes.json`
    await h.disk.write(path, '{ "a": 1 }\n')
    const { id: json } = await openPath(h, path)
    await h.waitFor(() => plotStatus(h) === 'not-nc', { timeout: 10000 })
    await h.idle()
    h.check('a JSON file has no plot, only the note', plotStatus(h) === 'not-nc' && h.q('backplot-status')?.dataset.status === 'empty' && statusText(h) === ctx.t('backplot.notNc'), { status: plotStatus(h), text: statusText(h) })
    h.check('and no drawing and no buttons', h.q('backplot-canvas') === null && toolButton(h, 'fit') === null && toolButton(h, 'refresh') === null)
    ctx.docs.activate(mill)
    h.check('back on the program its plot is there again', await waitDrawn(h, MILL_MOVES), statusText(h))
    await painting(h, () => inkTotal(h) > 200)
    h.check('on a canvas that is painted again', inkTotal(h) > 200, inkTotal(h))

    ctx.docs.activate(json)
    await h.waitFor(() => plotStatus(h) === 'not-nc' && h.q('backplot-canvas') === null, { timeout: 10000 })
    await h.idle()
    await newDoc(h, TURNING, 'fanuc-lathe')
    h.check('a program opened from the JSON tab is drawn', await waitDrawn(h, LATHE_MOVES), { status: plotStatus(h), text: statusText(h) })
    await painting(h, () => inkTotal(h) > 200)
    h.check('and painted', inkTotal(h) > 200, inkTotal(h))
  })

  // ============================================================ D. while comparing
  await guard(h, 'D. clicks while a comparison is open', async () => {
    const other = await newDoc(h, MILL.replace('M30', 'M2'), 'fanuc-gcode')
    const id = await newDoc(h, MILL, 'fanuc-gcode')
    h.check('the plotted program is drawn before the comparison', await waitDrawn(h, MILL_MOVES), statusText(h))
    const reg = monacoRegistry(h)
    await openCompare(h, reg, id, { kind: 'document', docId: other })
    // Raw shows the programs as written, so a line of the pane is a line of the program.
    await setMode(h, 'raw')
    const shown = paneText(reg, 'modified')?.split(/\r?\n/).join('\n')
    h.check("the comparison stands in the editor's place, shows the plotted program, and the plot stays", !h.q('editor-host') && shown === MILL && plotStatus(h) === 'ready', { editor: !!h.q('editor-host'), shown: shown === MILL, status: plotStatus(h) })

    // Top fits the path to the panel as it is now.
    await clickTool(h, 'view-top')
    const v = millView(h, 'top')
    // The middle of the side that line 6 programs: it starts where line 5 ends, so a click on it goes to line 5.
    const side = v.at([60, 40, 0])
    await painting(h, () => painted(h, side))
    diffEditor(reg).getModifiedEditor().setPosition({ lineNumber: 1, column: 1 })
    h.check("the comparison's cursor is on line 1 before the click", paneLine(reg, 'modified') === 1, paneLine(reg, 'modified'))
    await clickAt(h, side)
    h.check('a click on the plot goes to line 5 in the comparison', !!(await h.waitFor(() => paneLine(reg, 'modified') === 5, { timeout: 8000 })), paneLine(reg, 'modified'))

    await openNotDrawn(h)
    await clickRow(h, 3)
    h.check('a click on the Not drawn row of line 3 goes to line 3 in the comparison', !!(await h.waitFor(() => paneLine(reg, 'modified') === 3, { timeout: 8000 })), paneLine(reg, 'modified'))
    h.check('the comparison is still open', !!h.q('compare-view') && !h.q('editor-host'))
    await closeCompare(h)
  })

  // ============================================================ E. a long program
  await guard(h, 'E. a program of over 20,000 lines', async () => {
    const id = await newDoc(h, LONG, 'fanuc-gcode')
    h.check('a long program is drawn when it is shown', await waitDrawn(h, LONG_MOVES, 180000), statusText(h))
    h.check('it is up to date', toolButton(h, 'refresh')?.dataset.stale === '0')
    // A new block behind the last cutting block (line 20008), with real key presses.
    await goToLine(h, id, LONG_MOVES + 3)
    await h.nativeKeys([{ key: 'End' }, { key: 'Enter' }])
    await h.nativeType('G01 Y5.')
    await h.waitFor(() => plotStatus(h) === 'stale', { timeout: 10000 })
    h.check('after an edit the plot is out of date, and Refresh shows it', plotStatus(h) === 'stale' && statusText(h) === ctx.t('backplot.status.stale') && toolButton(h, 'refresh')?.dataset.stale === '1', { status: plotStatus(h), text: statusText(h) })
    // Longer than the pause after which a short program is computed again.
    await h.sleep(2000)
    h.check('and it is not computed again by itself', plotStatus(h) === 'stale', plotStatus(h))
    await clickTool(h, 'refresh')
    h.check('Refresh computes it, with the new block', await waitDrawn(h, LONG_MOVES + 1, 180000), statusText(h))
    h.check('and it is up to date again', toolButton(h, 'refresh')?.dataset.stale === '0')
    ctx.docs.activate(ctx.docs.all()[0].id)
    await h.idle()
  })

  // ============================================================ F. channels
  await guard(h, 'F. channels', async () => {
    const machines = channelMachines(h)
    await machines.add('backplot twin', CHANNELS, { profile: LATHE_PROFILE })
    await newDoc(h, TWIN, LATHE_PROFILE)
    await machines.use('backplot twin')
    await h.waitFor(() => h.q('backplot-channel') !== null && plotStatus(h) === 'ready', { timeout: 20000 })
    await h.idle()
    const select = () => /** @type {HTMLSelectElement} */ (h.q('backplot-channel'))
    const names = [...select().options].map((o) => `${o.value}=${o.textContent?.trim()}`)
    h.check('the channel list names both channels and All', JSON.stringify(names) === JSON.stringify(['0=Channel 1', '1=Channel 2', `-1=${ctx.t('backplot.toolbar.channelAll')}`]), names)
    h.check('outside the channels the first one is shown: its one move', select().value === '0' && (await waitDrawn(h, 1)), { value: select().value, text: statusText(h) })
    const one = latheView(h, { z: [-30, 2], r: [20, 20] })
    await painting(h, () => painted(h, one.at(-15, 20)))
    h.check('channel 1 is drawn alone, at radius 20', painted(h, one.at(-15, 20)))

    h.select(select(), '1')
    await h.idle()
    const two = latheView(h, { z: [-10, 2], r: [10, 10] })
    await painting(h, () => painted(h, two.at(-5, 10)))
    h.check('channel 2 is drawn alone and fitted afresh', select().value === '1' && painted(h, two.at(-5, 10)) && statusText(h) === ctx.t('backplot.status.drawn', { count: 1 }), statusText(h))

    h.select(select(), '-1')
    h.check('All shows both moves', await waitDrawn(h, 2), statusText(h))
    const all = latheView(h, { z: [-30, 2], r: [10, 20] })
    await painting(h, () => painted(h, all.at(-15, 20)) && painted(h, all.at(-5, 10)))
    h.check('each at its own diameter', painted(h, all.at(-15, 20)) && painted(h, all.at(-5, 10)))

    // A second document: opened in the panel with the cursor in channel 2, it shows that channel first.
    await clickRibbonButton(h, 'view.toggleBackplot')
    const second = await newDoc(h, TWIN, LATHE_PROFILE)
    await machines.use('backplot twin')
    await goToLine(h, second, 10)
    await clickRibbonButton(h, 'view.toggleBackplot')
    await h.waitFor(() => h.q('backplot-channel') !== null && plotStatus(h) === 'ready', { timeout: 20000 })
    await h.idle()
    h.check("with the cursor in channel 2 the panel opens on channel 2", !!panel(h) && select().value === '1' && statusText(h) === ctx.t('backplot.status.drawn', { count: 1 }), { value: select()?.value, line: cursorLine(h) })
  })
})
