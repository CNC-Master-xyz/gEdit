// The Backplot panel in the running app (Phase 5, item 5g-05): what a unit test cannot show, because its canvas records
// calls and draws nothing. The helpers, the programs and the rules the expected places come from are in
// `p5-backplot-common.js`. The states, the list of what is not drawn and channels are in `p5-backplot-states.js`.
//
// `p5-backplot`, a milling program (3D):
//   A. opening        the ribbon button opens the panel on the right; an empty document says there is nothing to draw
//   B. drawing        the canvas has real pixels at the screen's resolution; Top shows the contour, the true arc, the
//                     dashed rapid, and nothing where the program makes no move
//   C. the toggles    Rapid Moves and Points change the pixels; the ribbon tab drives the same switches and views
//   D. cursor → plot  real arrow keys in the editor move the highlight: the line that starts at the block, the move
//                     the block makes
//   E. plot → editor  a real click on a line selects the block where that line starts; an empty place does nothing
//   F. the caliper    two real clicks snap to programmed points and read the distance worked out from the program
//   G. the views      Front, Side and Iso draw the path where those projections put it; tool vectors
//   H. the camera     wheel zoom, drag pan and rotate, Fit and double click; a drag is not a click
//   I. mode and panel 2D/3D; hiding and showing the panel
//
// `p5-backplot-lathe`, a turning program (2D): X drawn as a radius, the centre line, the lathe's caliper, the mode kept
// per document, and an edit that is drawn again with the camera where it was.

import { scenario } from '../lib/index.js'
import {
  LATHE,
  LATHE_BOX,
  LATHE_MOVES,
  MILL,
  MILL_MOVES,
  canvas,
  clickAt,
  clickRibbonButton,
  clickTool,
  colourNumbers,
  context,
  cursorLine,
  drag,
  goToLine,
  guard,
  inkAlong,
  inkAt,
  inkTotal,
  latheView,
  millView,
  moved,
  newDoc,
  painted,
  painting,
  panel,
  pixelPainted,
  plotStatus,
  pressed,
  readout,
  ready,
  ribbonOn,
  ribbonTab,
  sameColour,
  statusText,
  toolButton,
  viewMode,
  waitDrawn,
  waitLine,
  wheel,
  wheelFactor,
  zoomed,
} from './p5-backplot-common.js'

const DEG45 = Math.SQRT1_2

/** Places of `MILL` in machine coordinates. */
const AT = {
  bottom: [40, 20, 0], // line 5
  right: [60, 40, 0], // line 6
  arc: [40 + 20 * DEG45, 60 + 20 * DEG45, 0], // line 7
  top: [20, 80, 0], // line 8
  left: [0, 60, 0], // line 9
  /** The middle of the arc's chord: ink here would mean the arc is drawn as a straight line. */
  chord: [50, 70, 0],
  empty: [30, 35, 0],
  rapidFrom: [0, 40, 20], // line 11
  rapidTo: [30, 60, 20],
}

/** A real key press with the editor focused. @param {import('../lib/api.js').Harness} h @param {string} key */
async function press(h, key) {
  await h.nativeKeys([{ key }])
  await h.idle()
}

scenario('p5-backplot', { timeout: 420 }, async (h) => {
  const ctx = context(h)
  await ready(h)
  /** @type {string} */
  let id = ''

  await guard(h, 'A. opening', async () => {
    await ribbonTab(h, 'backplot')
    h.check('at the start there is no Backplot panel, and the buttons that need a plot are off', panel(h) === null && !ribbonOn(h, 'backplot.fit') && !ribbonOn(h, 'backplot.rapids') && !ribbonOn(h, 'backplot.caliper'), {
      panel: !!panel(h),
      fit: ribbonOn(h, 'backplot.fit'),
    })
    await clickRibbonButton(h, 'view.toggleBackplot')
    await h.waitFor(() => plotStatus(h) === 'ready', { timeout: 20000 })
    await h.idle()
    h.check('the ribbon button opens the panel in the region on the right', h.q('panel', { region: 'right' })?.dataset.panel === 'backplot' && !!panel(h) && canvas(h).getBoundingClientRect().left > (h.q('editor-host')?.getBoundingClientRect().right ?? Infinity) - 1)
    h.check('the empty new document says there is nothing to draw', statusText(h) === ctx.t('backplot.status.empty'), statusText(h))
    await ribbonTab(h, 'backplot')
    h.check('with a plot the tab buttons are on', ribbonOn(h, 'backplot.fit') && ribbonOn(h, 'backplot.rapids') && ribbonOn(h, 'backplot.caliper'))
  })

  await guard(h, 'B. drawing', async () => {
    id = await newDoc(h, MILL, 'fanuc-gcode')
    h.check('the milling program is drawn: 8 moves, the first block has no start', await waitDrawn(h, MILL_MOVES), statusText(h))
    h.check('a milling program opens in 3D, with the four standard views', viewMode(h) === '3d' && ['view-top', 'view-front', 'view-side', 'view-iso'].every((name) => toolButton(h, name) !== null), viewMode(h))
    h.check('one move is listed as not drawn (line 3, its start is not known)', h.q('backplot-notdrawn')?.dataset.count === '1', h.q('backplot-notdrawn')?.dataset.count)
    const el = canvas(h)
    const r = el.getBoundingClientRect()
    await painting(h, () => inkTotal(h) > 200)
    h.check('the canvas has the screen resolution and real ink on it', el.width === Math.round(Math.floor(r.width) * window.devicePixelRatio) && el.height === Math.round(Math.floor(r.height) * window.devicePixelRatio) && inkTotal(h) > 200, {
      backing: [el.width, el.height],
      css: [r.width, r.height],
      dpr: window.devicePixelRatio,
      ink: inkTotal(h),
    })

    await clickTool(h, 'view-top')
    const v = millView(h, 'top')
    await painting(h, () => painted(h, v.at(AT.bottom)))
    h.check('Top: the four sides of the contour are drawn where the program puts them', [AT.bottom, AT.right, AT.top, AT.left].every((p) => painted(h, v.at(p))), [AT.bottom, AT.right, AT.top, AT.left].map((p) => painted(h, v.at(p))))
    h.check('Top: the arc is drawn as an arc, not as its chord', painted(h, v.at(AT.arc)) && !painted(h, v.at(AT.chord)), { arc: painted(h, v.at(AT.arc)), chord: painted(h, v.at(AT.chord)) })
    h.check('Top: there is nothing where the program makes no move', !painted(h, v.at(AT.empty)))
    h.check('Top: the rapid move is drawn', inkAlong(h, v.at(AT.rapidFrom), v.at(AT.rapidTo)) > 0, inkAlong(h, v.at(AT.rapidFrom), v.at(AT.rapidTo)))
  })

  await guard(h, 'C. the toggles and the ribbon', async () => {
    let v = millView(h, 'top')
    const rapid = () => inkAlong(h, v.at(AT.rapidFrom), v.at(AT.rapidTo))
    const feed = () => inkAlong(h, v.at([60, 20, 0]), v.at([60, 60, 0]), 0.35, 0.65)
    h.check('Rapid Moves is on at the start, the other two are off', pressed(h, 'rapids') && !pressed(h, 'points') && !pressed(h, 'vectors'))
    await clickTool(h, 'rapids')
    await painting(h, () => rapid() === 0)
    h.check('Rapid Moves off: the rapid is gone, the feed moves stay', !pressed(h, 'rapids') && rapid() === 0 && feed() > 0, { rapid: rapid(), feed: feed() })
    await clickTool(h, 'rapids')
    await painting(h, () => rapid() > 0)
    h.check('and back on', pressed(h, 'rapids') && rapid() > 0, rapid())

    // The corner at (0, 80): one line leaves to the right, one downwards, so the place above and left of it is empty.
    const corner = () => moved(v.at([0, 80, 0]), -1.5, -1.5)
    const before = pixelPainted(h, corner())
    await clickTool(h, 'points')
    await painting(h, () => pixelPainted(h, corner()))
    h.check('Points draws a square at a programmed point', !before && pressed(h, 'points') && pixelPainted(h, corner()), { before, after: pixelPainted(h, corner()) })
    await clickTool(h, 'points')
    await painting(h, () => !pixelPainted(h, corner()))
    h.check('and takes it away again', !pressed(h, 'points') && !pixelPainted(h, corner()))

    await clickRibbonButton(h, 'backplot.rapids')
    await painting(h, () => rapid() === 0)
    h.check("the ribbon tab's Rapid Moves switches the panel's toggle and the picture", !pressed(h, 'rapids') && rapid() === 0, rapid())
    await clickRibbonButton(h, 'backplot.rapids')
    await painting(h, () => rapid() > 0)
    h.check('and back', pressed(h, 'rapids') && rapid() > 0)

    await clickRibbonButton(h, 'backplot.viewFront')
    let f = millView(h, 'front')
    await painting(h, () => painted(h, f.at([20, 20, 10])))
    h.check("the ribbon tab's Front View turns the plot", painted(h, f.at([20, 20, 10])) && !painted(h, f.at([40, 20, 10])), {
      plunge: painted(h, f.at([20, 20, 10])),
      between: painted(h, f.at([40, 20, 10])),
    })
    await clickRibbonButton(h, 'backplot.viewTop')
    v = millView(h, 'top')
    await painting(h, () => painted(h, v.at(AT.bottom)))
    h.check('and Top View turns it back', painted(h, v.at(AT.bottom)) && painted(h, v.at(AT.right)))
  })

  await guard(h, 'D. from the editor to the plot', async () => {
    const v = millView(h, 'top')
    const colourAt = (/** @type {number[]} */ p) => inkAt(h, v.at(p), 1.5).colour
    await goToLine(h, id, 1)
    const accent = colourNumbers('--accent')
    const warning = colourNumbers('--warning')
    const plain = { bottom: colourAt(AT.bottom), right: colourAt(AT.right), arc: colourAt(AT.arc) }
    h.check('with the cursor on the first line nothing is highlighted', [plain.bottom, plain.right, plain.arc].every((c) => c !== null && !sameColour(c, accent) && !sameColour(c, warning)) && !sameColour(accent, warning), {
      plain,
      accent,
      warning,
    })

    await goToLine(h, id, 4)
    await press(h, 'ArrowDown')
    h.check('a real arrow key moves the cursor to line 5', await waitLine(h, 5), cursorLine(h))
    await painting(h, () => sameColour(colourAt(AT.right), accent))
    h.check('line 5: the line that starts at its point (to line 6) takes the accent colour', sameColour(colourAt(AT.right), accent), { right: colourAt(AT.right), accent })
    h.check('line 5: the move the block makes takes the warning colour', sameColour(colourAt(AT.bottom), warning), { bottom: colourAt(AT.bottom), warning })

    await press(h, 'ArrowDown')
    await painting(h, () => sameColour(colourAt(AT.right), warning))
    h.check('line 6: the highlight moves on with the cursor', sameColour(colourAt(AT.right), warning) && sameColour(colourAt(AT.arc), accent) && !sameColour(colourAt(AT.bottom), warning) && !sameColour(colourAt(AT.bottom), accent), {
      right: colourAt(AT.right),
      arc: colourAt(AT.arc),
      bottom: colourAt(AT.bottom),
    })
  })

  await guard(h, 'E. from the plot to the editor', async () => {
    const v = millView(h, 'top')
    await goToLine(h, id, 1)
    await clickAt(h, v.at(AT.right))
    h.check('a click on the line that line 6 programs selects line 5, where that line starts', await waitLine(h, 5), cursorLine(h))
    await clickAt(h, v.at(AT.top))
    h.check('a click on the line that line 8 programs selects line 7', await waitLine(h, 7), cursorLine(h))
    await clickAt(h, v.at(AT.arc))
    h.check('a click on the arc of line 7 selects line 6', await waitLine(h, 6), cursorLine(h))
    await clickAt(h, v.at(AT.empty))
    h.check('a click on an empty place leaves the cursor where it is', cursorLine(h) === 6, cursorLine(h))
  })

  await guard(h, 'F. the caliper', async () => {
    const v = millView(h, 'top')
    await goToLine(h, id, 1)
    const middle = () => painted(h, v.at([30, 50, 0]), 1)
    h.check('the caliper is off, with no read-out', !pressed(h, 'caliper') && !readout(h).shown)
    await clickTool(h, 'caliper')
    h.check('the caliper asks for the first point', pressed(h, 'caliper') && !readout(h).complete && readout(h).text === ctx.t('backplot.measure.hintFirst'), readout(h))
    const before = middle()
    await clickAt(h, v.at([60, 20, 0]))
    h.check('after the first click it asks for the second, and the cursor has not moved', !readout(h).complete && readout(h).text === ctx.t('backplot.measure.hintSecond') && cursorLine(h) === 1, { readout: readout(h), line: cursorLine(h) })
    await clickAt(h, v.at([0, 80, 0]))
    const values = readout(h).values
    h.check('the second click reads the distance from (60, 20, 0) to (0, 80, 0)', readout(h).complete && JSON.stringify(values) === JSON.stringify({ distance: '84.853 mm', dx: '-60 mm', dy: '60 mm', dz: '0 mm' }), values)
    await painting(h, () => middle())
    h.check('and draws the measured line', !before && middle(), { before, after: middle() })
    await clickAt(h, v.at([60, 60, 0]))
    h.check('a third click starts over', !readout(h).complete && readout(h).text === ctx.t('backplot.measure.hintSecond'), readout(h))
    await clickTool(h, 'caliper')
    await painting(h, () => !middle())
    h.check('the caliper off takes the read-out and the line away', !pressed(h, 'caliper') && !readout(h).shown && !middle())
  })

  await guard(h, 'G. the views and the tool vectors', async () => {
    await clickTool(h, 'view-front')
    const f = millView(h, 'front')
    await painting(h, () => painted(h, f.at([20, 20, 10])))
    h.check('Front: the plunge at X20 and the lift at X0 stand upright, with nothing at X40', painted(h, f.at([20, 20, 10])) && painted(h, f.at([0, 40, 10])) && !painted(h, f.at([40, 20, 10])))

    // Tool vectors point along +Z from each programmed point, 24 px long.
    const above = () => painted(h, moved(f.at([60, 40, 0]), 0, -14), 1)
    h.check('the program has tool vectors, so the button is on offer', toolButton(h, 'vectors')?.disabled === false && !above())
    await clickTool(h, 'vectors')
    await painting(h, () => above())
    h.check('Tool Vectors draws a short line along the tool at the programmed points', pressed(h, 'vectors') && above())
    await clickTool(h, 'vectors')
    await painting(h, () => !above())
    h.check('and takes it away again', !above())

    await clickTool(h, 'view-side')
    const s = millView(h, 'side')
    await painting(h, () => painted(h, s.at([20, 20, 10])))
    h.check('Side: the plunge at Y20 and the lift at Y40 stand upright, with nothing at Y70', painted(h, s.at([20, 20, 10])) && painted(h, s.at([0, 40, 10])) && !painted(h, s.at([0, 70, 10])))

    await clickTool(h, 'view-iso')
    const i = millView(h, 'iso')
    await painting(h, () => painted(h, i.at(AT.right)))
    h.check('Iso: the contour is drawn where the isometric projection puts it', [AT.bottom, AT.right, AT.top, AT.arc, [0, 40, 10]].every((p) => painted(h, i.at(p))), [AT.bottom, AT.right, AT.top, AT.arc].map((p) => painted(h, i.at(p))))
    await goToLine(h, id, 1)
    await clickAt(h, i.at(AT.top))
    h.check('and a click there still finds its block', await waitLine(h, 7), cursorLine(h))
  })

  await guard(h, 'H. the camera', async () => {
    await goToLine(h, id, 1)
    await clickTool(h, 'view-top')
    let t = millView(h, 'top')
    await painting(h, () => painted(h, t.at(AT.bottom)))
    const p = t.at(AT.bottom)
    const centre = /** @type {[number, number]} */ ([t.width / 2, t.height / 2])
    const z = zoomed(p, centre, wheelFactor(300))
    await wheel(h, centre, 300)
    await painting(h, () => painted(h, z) && !painted(h, p))
    h.check('the wheel zooms about the pointer', painted(h, z) && !painted(h, p), { at: painted(h, z), was: painted(h, p) })
    await clickTool(h, 'fit')
    await painting(h, () => painted(h, p) && !painted(h, z))
    h.check('Fit shows the whole path again', painted(h, p) && !painted(h, z))

    await wheel(h, centre, 300)
    await painting(h, () => painted(h, z))
    await clickAt(h, t.at(AT.empty), 2)
    await painting(h, () => painted(h, p) && !painted(h, z))
    h.check('a double click fits too', painted(h, p) && !painted(h, z), { at: painted(h, p), zoomedPlace: painted(h, z) })

    await drag(h, t.at(AT.empty), -40, -30, 2)
    await painting(h, () => painted(h, moved(p, -40, -30)))
    h.check('a right drag moves the picture with the pointer', painted(h, moved(p, -40, -30)) && !painted(h, p), { at: painted(h, moved(p, -40, -30)), was: painted(h, p) })
    await clickTool(h, 'fit')
    await painting(h, () => painted(h, p))

    // A left drag in 3D turns the plot: 0.01 rad a pixel about the middle of the path's box, which is in the middle of
    // the canvas. From Top, 15 px right and 30 px up turns by 0.15 rad and tips the view by 0.3 rad.
    await drag(h, t.at(AT.empty), 15, -30)
    const yaw = 0.15
    const pitch = Math.PI / 2 - 0.3
    const centreOfBox = [30, 50, 10]
    const turned = (/** @type {number[]} */ point) => {
      const d = point.map((v, i) => v - centreOfBox[i])
      const right = d[0] * Math.cos(yaw) - d[1] * Math.sin(yaw)
      const up = Math.sin(pitch) * (d[0] * Math.sin(yaw) + d[1] * Math.cos(yaw)) + Math.cos(pitch) * d[2]
      return /** @type {[number, number]} */ ([t.width / 2 + t.scale * right, t.height / 2 - t.scale * up])
    }
    await painting(h, () => painted(h, turned(AT.right)))
    h.check('a left drag turns the plot in 3D', [AT.bottom, AT.right, AT.top, AT.left].every((point) => painted(h, turned(point))) && !painted(h, t.at(AT.right)), {
      turned: [AT.bottom, AT.right, AT.top, AT.left].map((point) => painted(h, turned(point))),
      before: painted(h, t.at(AT.right)),
    })
    h.check('and a drag is not a click: the cursor has not moved', cursorLine(h) === 1, cursorLine(h))
    await clickTool(h, 'view-top')
    t = millView(h, 'top')
    await painting(h, () => painted(h, t.at(AT.bottom)))
    h.check('Top turns it back', painted(h, t.at(AT.bottom)) && painted(h, t.at(AT.left)))
  })

  await guard(h, 'I. 2D and 3D, hiding the panel', async () => {
    await clickTool(h, 'mode')
    h.check('the 2D/3D button switches a mill to 2D, where there are no standard views', viewMode(h) === '2d' && toolButton(h, 'view-top') === null, viewMode(h))
    await ribbonTab(h, 'backplot')
    h.check('the ribbon tab turns them off too', !ribbonOn(h, 'backplot.viewTop') && ribbonOn(h, 'backplot.toggleMode'))
    await clickRibbonButton(h, 'backplot.toggleMode')
    h.check('and switches back to 3D', viewMode(h) === '3d' && toolButton(h, 'view-top') !== null, viewMode(h))

    await clickTool(h, 'mode')
    await clickTool(h, 'caliper')
    h.check('the caliper is on in 2D before the panel is hidden', viewMode(h) === '2d' && readout(h).shown)
    await clickRibbonButton(h, 'view.toggleBackplot')
    h.check('the ribbon button closes the panel', panel(h) === null)
    await clickRibbonButton(h, 'view.toggleBackplot')
    h.check('opened again it draws the program again', await waitDrawn(h, MILL_MOVES), statusText(h))
    h.check('in the view chosen before, with the caliper off', viewMode(h) === '2d' && !pressed(h, 'caliper') && !readout(h).shown, { mode: viewMode(h), caliper: pressed(h, 'caliper') })
    await clickTool(h, 'mode')
    h.check('back in 3D', viewMode(h) === '3d', viewMode(h))
  })
})

scenario('p5-backplot-lathe', { timeout: 420 }, async (h) => {
  await ready(h)
  /** @type {string} */
  let id = ''

  await guard(h, 'A. opening with Update', async () => {
    id = await newDoc(h, LATHE, 'fanuc-lathe')
    h.check('the panel is closed', panel(h) === null)
    await clickRibbonButton(h, 'backplot.refresh')
    h.check('Update opens the panel and draws the program: 5 moves', await waitDrawn(h, LATHE_MOVES), statusText(h))
    h.check('a turning program opens in 2D, without the standard views', viewMode(h) === '2d' && toolButton(h, 'view-top') === null && toolButton(h, 'view-iso') === null, viewMode(h))
    h.check('one move is listed as not drawn (line 3, its start is not known)', h.q('backplot-notdrawn')?.dataset.count === '1', h.q('backplot-notdrawn')?.dataset.count)
    await ribbonTab(h, 'backplot')
    h.check('there are no tool vectors on a lathe, and no standard views in 2D', toolButton(h, 'vectors')?.disabled === true && !ribbonOn(h, 'backplot.vectors') && !ribbonOn(h, 'backplot.viewTop') && !ribbonOn(h, 'backplot.viewFront'), {
      panel: toolButton(h, 'vectors')?.disabled,
      ribbon: ribbonOn(h, 'backplot.vectors'),
    })
  })

  await guard(h, 'B. the radius, the rapids, the centre line', async () => {
    const v = latheView(h)
    await painting(h, () => painted(h, v.at(-20, 10)))
    h.check('the cut at diameter 20 is drawn at radius 10, not at 20', painted(h, v.at(-20, 10)) && !painted(h, v.at(-20, 20)), { radius10: painted(h, v.at(-20, 10)), radius20: painted(h, v.at(-20, 20)) })
    h.check('the taper and the cut at diameter 40 are drawn', painted(h, v.at(-60, 15)) && painted(h, v.at(-80, 20)))
    const rapid = () => inkAlong(h, v.at(-90, 30), v.at(5, 30))
    h.check('the rapid move at diameter 60 is drawn', rapid() > 0, rapid())
    await clickTool(h, 'rapids')
    await painting(h, () => rapid() === 0)
    h.check('Rapid Moves off takes it away', rapid() === 0 && painted(h, v.at(-20, 10)), rapid())
    await clickTool(h, 'rapids')
    await painting(h, () => rapid() > 0)
    const axis = v.at(0, 0)[1]
    const dashes = inkAlong(h, v.at(-80, 0), v.at(-10, 0), 0, 1)
    h.check('the centre line is drawn at X0', axis < v.height && dashes > 10, { y: axis, height: v.height, ink: dashes })
  })

  await guard(h, 'C. plot and editor', async () => {
    const v = latheView(h)
    const colourAt = (/** @type {number} */ z, /** @type {number} */ r) => inkAt(h, v.at(z, r), 1.5).colour
    await goToLine(h, id, 1)
    await clickAt(h, v.at(-60, 15))
    h.check('a click on the taper that line 5 programs selects line 4', await waitLine(h, 4), cursorLine(h))
    await clickAt(h, v.at(-20, 10))
    h.check('a click on the cut that line 4 programs selects line 3', await waitLine(h, 3), cursorLine(h))
    await goToLine(h, id, 3)
    await h.nativeKeys([{ key: 'ArrowDown' }])
    await waitLine(h, 4)
    const accent = colourNumbers('--accent')
    const warning = colourNumbers('--warning')
    await painting(h, () => sameColour(colourAt(-60, 15), accent))
    h.check('the cursor on line 4 highlights the taper that starts there and the cut it makes', sameColour(colourAt(-60, 15), accent) && sameColour(colourAt(-20, 10), warning), {
      taper: colourAt(-60, 15),
      cut: colourAt(-20, 10),
      accent,
      warning,
    })
  })

  await guard(h, 'D. the caliper', async () => {
    const v = latheView(h)
    await goToLine(h, id, 1)
    await clickTool(h, 'caliper')
    await clickAt(h, v.at(-50, 10))
    await clickAt(h, v.at(-90, 20))
    const values = readout(h).values
    h.check('from (radius 10, Z-50) to (radius 20, Z-90): distance, ΔX as radius and diameter, ΔZ and the angle', readout(h).complete && JSON.stringify(values) === JSON.stringify({ distance: '41.231 mm', dx: '10 mm', dxDiameter: '20 mm', dz: '-40 mm', angle: '165.964°' }), values)
    await clickTool(h, 'caliper')
  })

  await guard(h, 'E. pan', async () => {
    const v = latheView(h)
    const cut = v.at(-20, 10)
    const up = -Math.round(5 * v.scale)
    await drag(h, v.at(-30, 20), 0, up)
    await painting(h, () => painted(h, moved(cut, 0, up)))
    h.check('a left drag in 2D moves the picture', painted(h, moved(cut, 0, up)) && !painted(h, cut) && viewMode(h) === '2d', { at: painted(h, moved(cut, 0, up)), was: painted(h, cut) })
    await clickTool(h, 'fit')
    await painting(h, () => painted(h, cut))
    h.check('and Fit puts it back', painted(h, cut))
  })

  await guard(h, 'F. 2D and 3D are kept for each document', async () => {
    // A lathe program writes no Y, so in 3D no move can be placed; the panel says how many it leaves out and why.
    const noY = context(h).t('backplot.missingAxis', { count: LATHE_MOVES, axis: 'Y', view: '3D' })
    const notes = () => [...(panel(h)?.querySelectorAll('li[data-note]') ?? [])].map((li) => li.textContent?.trim())
    const nothing = () => h.waitFor(() => viewMode(h) === '3d' && statusText(h) === context(h).t('backplot.status.empty'), { timeout: 20000 })
    await clickTool(h, 'mode')
    await nothing()
    h.check('the lathe program switched to 3D has the standard views', viewMode(h) === '3d' && toolButton(h, 'view-top') !== null, viewMode(h))
    h.check('and says that its 5 moves need Y, which is not known', statusText(h) === context(h).t('backplot.status.empty') && notes().includes(noY), { status: statusText(h), notes: notes() })
    const mill = await newDoc(h, MILL, 'fanuc-gcode')
    await waitDrawn(h, MILL_MOVES)
    h.check('another document has its own view (3D for a mill)', viewMode(h) === '3d')
    await clickTool(h, 'mode')
    h.check('set to 2D', viewMode(h) === '2d')
    context(h).docs.activate(id)
    await nothing()
    h.check('back on the lathe program it is still 3D', viewMode(h) === '3d', viewMode(h))
    context(h).docs.activate(mill)
    await waitDrawn(h, MILL_MOVES)
    h.check('and the mill program still 2D', viewMode(h) === '2d', viewMode(h))
    context(h).docs.activate(id)
    await nothing()
    await clickTool(h, 'mode')
    h.check('the lathe program back in 2D draws its moves again', (await waitDrawn(h, LATHE_MOVES)) && viewMode(h) === '2d', { mode: viewMode(h), status: statusText(h) })
  })

  await guard(h, 'G. an edit is drawn again, the camera stays', async () => {
    await goToLine(h, id, 1)
    await clickTool(h, 'fit')
    const v = latheView(h)
    const centre = /** @type {[number, number]} */ ([v.width / 2, v.height / 2])
    const zv = (/** @type {number} */ z, /** @type {number} */ r) => zoomed(v.at(z, r), centre, wheelFactor(300))
    await wheel(h, centre, 300)
    await painting(h, () => painted(h, zv(-85, 20)))
    h.check('zoomed out, the cut at diameter 40 reaches to Z-90', painted(h, zv(-85, 20)) && painted(h, zv(-75, 20)))
    // Line 6 `G01 Z-90.` becomes `G01 Z-80.` with real key presses.
    await goToLine(h, id, 6)
    await h.nativeKeys([{ key: 'End' }, { key: 'Backspace' }, { key: 'Backspace' }, { key: 'Backspace' }])
    await h.nativeType('80.')
    await h.idle()
    h.check('line 6 is edited', h.app.text().split('\n')[5]?.trim() === 'G01 Z-80.', h.app.text().split('\n')[5])
    await painting(h, () => !painted(h, zv(-85, 20)))
    h.check('shortly after, the plot shows the new end at Z-80', !painted(h, zv(-85, 20)) && painted(h, zv(-75, 20)), { beyond: painted(h, zv(-85, 20)), before: painted(h, zv(-75, 20)) })
    h.check('and the camera is where it was: the unchanged cut has not moved', painted(h, zv(-20, 10)) && plotStatus(h) === 'ready' && statusText(h) === context(h).t('backplot.status.drawn', { count: LATHE_MOVES }), { cut: painted(h, zv(-20, 10)), status: statusText(h) })
    await clickTool(h, 'fit')
    const after = latheView(h, { z: [-80, 5], r: LATHE_BOX.r })
    await painting(h, () => painted(h, after.at(-75, 20)))
    h.check('Fit frames the edited path', painted(h, after.at(-75, 20)) && painted(h, after.at(-20, 10)))
  })
})
