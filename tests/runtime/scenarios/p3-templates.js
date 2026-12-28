// Templates in the window (Phase 3 plan H3b `p3-templates`; X9t, the templates half of X9, and the Insert panel of P3.5):
// the Insert panel (left region) shows the active program's templates in groups, a template is inserted through its
// form with the program's own block numbers as one undo step, completion offers the templates on an empty line, and a
// star puts a template first. The blocks of Phase 1 are gone, and so are the template buttons of the Insert tab: it
// holds the panel's toggle, Edit Cycle and the template manager.
//
//   A. The ribbon. The eight tabs (B1 A9: no Home tab; the Backplot tab after NC); no template button, template list
//      or "Program" group on any tab; no `insert.block:*` command, no "Blocks" group and no "More Blocks…" list is left
//      on any tab; the Insert tab reads Templates (the Insert Panel button), Cycles, Manage. The Insert panel has Program
//      start, no Edit Cycle row and no "cycles" group.
//      On a Fanuc lathe program the panel's groups are the lathe code set's groups, in each the `toolbar` templates
//      first, then the rest, every one marked "review pending"; a mill program shows the mill set and none of the
//      lathe's. (Expected: `src/lib/data/codes/*.json`, read through `{repo}`.)
//   B. Program start from the Insert panel on an empty new program and on one that is numbered below the cursor: the
//      golden `templates/fanuc/program-start` (numbered) and the same text without its block numbers (a program with
//      no number anywhere is not numbered by a template). The form has the fields of the data, with their defaults.
//   C. Tool start on a numbered lathe program (X9t): the form (fields, defaults, the "review pending" note, a live
//      preview that is the golden text), a refused value (the preview says so, OK is disabled), a changed value in the
//      text with the next block numbers, one Undo per insertion, Cancel writes nothing. G-code system B: the same
//      button gives `G92 S` (golden `templates/fanuc-lathe-b/tool-start`), system A gives `G50 S`.
//   D. A formula: the mill's rigid tapping (not a toolbar template: below the group's toolbar templates in the panel);
//      its feed is read-only and follows pitch times speed in the preview and in the text.
//   E. Completion: on an empty last line `tool` lists "Tool start" with its group; Tab accepts it, the form opens, the
//      typed word is gone and the template takes the blank line.
//   F. Stars: a starred template is a row of the panel's first group, "Favorites", and is not repeated in its own group;
//      the star is in state.json; the quick pick lists starred templates first; removing the star puts it back.
//   G. Klartext: the cycle 200 template after block 4 gets blocks 5 and 6 and the blocks behind it move up, in one edit.
//   H. A locked program refuses an insertion in plain words and writes nothing.
//   I. The cost of the form's live preview on a 300,000-line program (plan known gap 8): a keystroke in a field of the
//      template form (live renders the template with the environment read from the document) and in a cycle form (the
//      live re-reads the block) reaches the preview within the typing budget; opening the form and the Insert on that
//      program within the freeze threshold.
//   I2. The same open and Insert on a 300,000-line program with a block number on every line (the whole-program scan
//      for the numbers a template must not collide with, plan known gap 23).
//
// Expected wording is `ctx.t(...)`; block numbers and texts come from the goldens, labels and groups from the data.

import { scenario } from '../lib/index.js'
import { guard, machineMaker, splitLines } from './m10-common.js'
import { largeProgram } from './m3-common.js'
import { message, newDoc, ready, ribbonTab } from './m4-common.js'
import { undo } from './m5-common.js'
import { context, drawn, percentile, untilDom } from './p3-common.js'
import { suggestShowing } from './m3-common.js'
import { clicks, codeFile, formDialog, formNow, formState, golden, insertItem, linesOf, pickRows, pickCancelled, pressCancel, pressOk, REPO_FILE, ribbonGroups, runFromInsertPanel, shiftNumbers, showInsertPanel, suggestItems, templateBlocks, typeInField, waitForm } from './p3b-common.js'
import { revealLine } from './m3-common.js'
import { TABS } from './b1-common.js'

/** @typedef {import('../lib/api.js').Harness} Harness */

/** The wall-clock budgets of section I; the reasons are in the comments of that section. */
const LIVE_P95_BUDGET_MS = 17
const LIVE_COST_BUDGET_MS = 17
/**
 * Open and Insert of a template at 300,000 lines: from the click to the form's first live text, and from the click on
 * OK to the text in the program. 200 ms is where a click starts to feel like a freeze (the coordinator's flag for P3b
 * known gap 23: the service reads the whole program for free block numbers). They failed on purpose on the
 * development Mac until P3b fix H (305-425 ms measured on the unnumbered program, plan §7 #287): the budget is the
 * visibility threshold, not the measured value. Section I runs on a program without block numbers (nothing to
 * compare, no scan), section I2 on the same program with a block number on every line (the scan, 300,000 of them).
 */
const OPEN_BUDGET_MS = 200
const INSERT_BUDGET_MS = 200

/** A numbered Fanuc lathe program whose last block before the cursor is N100 (the goldens' `prevBlockNumber`). */
const LATHE_PROGRAM = ['%', 'O1000 (SHOP)', 'N10 G21 G40 G99', 'N20 G28 U0. W0.', 'N100 G0 X100. Z100.', 'M30', '%']
/** The same for a mill. */
const MILL_PROGRAM = ['%', 'O1000 (SHOP)', 'N10 G21 G17 G40 G49 G80 G90 G94', 'N100 G0 X0. Y0.', 'M30', '%']
/** A Klartext program: the last block before the cursor is block 4 (the golden of `heidenhain` `drill`). */
const KLARTEXT_PROGRAM = ['0 BEGIN PGM T1 MM', '1 BLK FORM 0.1 Z X-50 Y-50 Z-20', '2 BLK FORM 0.2 X+50 Y+50 Z+0', '3 TOOL CALL 1 Z S3000', '4 L Z+100 R0 FMAX M3', '5 L X+0 Y+0 R0 FMAX', '6 END PGM T1 MM']

/** The program with `lines` stood after line `after`. @param {string[]} program @param {number} after @param {string[]} lines */
const inserted = (program, after, lines) => [...program.slice(0, after), ...lines, ...program.slice(after)]

/** What a form control reads for a parameter's default. @param {any} p */
function shownDefault(p) {
  if (p.type === 'choice') return p.choices.find((/** @type {any} */ c) => c.value === p.default)?.label ?? ''
  return p.default === undefined ? '' : String(p.default)
}

/**
 * The fields of a template form against the data: one per parameter, in order, the formula read-only, every control at
 * the default. Numbers are compared as numbers (the form may show `34` for the default "34").
 * @param {ReturnType<typeof formState>} state
 * @param {any} def the template of the data file
 */
function formMatches(state, def) {
  if (!state) return { ok: false, why: 'no form' }
  const params = def.params.filter((/** @type {any} */ p) => p.hidden !== true)
  const ids = [...state.fields.keys()]
  if (JSON.stringify(ids) !== JSON.stringify(params.map((/** @type {any} */ p) => p.id))) return { ok: false, why: `fields ${ids.join()} against ${params.map((/** @type {any} */ p) => p.id).join()}` }
  for (const p of params) {
    const f = state.fields.get(p.id)
    const want = shownDefault(p)
    const same = p.type === 'number' || p.type === 'integer' ? Number(f?.value) === Number(want) : p.type === 'formula' ? true : f?.value === want
    if (!same) return { ok: false, why: `${p.id}: ${JSON.stringify(f?.value)} against ${JSON.stringify(want)}` }
    if ((p.type === 'formula') !== (f?.readOnly === true)) return { ok: false, why: `${p.id} read-only is ${f?.readOnly}` }
  }
  return { ok: true, why: '' }
}

/**
 * The Insert panel of the active program against its code set's data: the groups, and in each group the toolbar
 * templates first, then the rest (what used to be "buttons, then the More list").
 * @param {Harness} h
 * @param {string} what
 * @param {any[]} data the templates the program must be offered
 * @param {string[]} absent template ids that must not be offered
 */
async function checkInsertPanel(h, what, data, absent) {
  const ctx = context(h)
  await showInsertPanel(h)
  // The panel follows the active program a frame after a switch: wait for the rows of this code set.
  const wanted = data.map((t) => t.id).sort().join()
  const offeredIds = () => templateBlocks(h).flatMap((b) => b.items.map((i) => i.id)).sort().join()
  await h.waitFor(() => offeredIds() === wanted, { timeout: 8000 })
  await h.idle()
  const blocks = templateBlocks(h)
  const groups = [...new Set(data.map((t) => t.group))]
  h.check(`${what}: one group per group of the code set, no other (${groups.join(', ')})`, [...blocks.map((b) => b.key)].sort().join('|') === [...groups].sort().join('|'), blocks.map((b) => b.key))
  h.check(`${what}: each group's caption is its name`, blocks.every((b) => b.caption === b.key), blocks.map((b) => b.caption))
  /** @type {string[]} */
  const wrong = []
  for (const group of groups) {
    const block = blocks.find((b) => b.key === group)
    const members = data.filter((t) => t.group === group)
    const first = members.filter((t) => t.toolbar === true)
    const rest = members.filter((t) => t.toolbar !== true)
    if (!block) {
      wrong.push(`${group}: no group`)
      continue
    }
    const ids = block.items.map((i) => i.id)
    if (ids.slice(0, first.length).sort().join() !== first.map((t) => t.id).sort().join()) wrong.push(`${group}: the first rows ${ids.slice(0, first.length)} against the toolbar templates ${first.map((t) => t.id)}`)
    if (ids.slice(first.length).sort().join() !== rest.map((t) => t.id).sort().join()) wrong.push(`${group}: the rows after them ${ids.slice(first.length)} against ${rest.map((t) => t.id)}`)
    for (const item of block.items) {
      const t = members.find((x) => x.id === item.id)
      if (!t) continue
      const title = [t.description, ctx.t('templates.reviewPendingShort')].filter(Boolean).join(' · ')
      if (item.label !== t.label || item.title !== title || item.review !== 'pending') wrong.push(`${item.id}: label ${item.label}, title ${item.title}, review ${item.review}`)
    }
  }
  h.check(`${what}: in each group the toolbar templates come first, every row has its label, description and "${ctx.t('templates.reviewPendingShort')}"`, wrong.length === 0, wrong)
  const offered = new Set(blocks.flatMap((b) => b.items.map((x) => x.id)))
  h.check(`${what}: the other machine type's templates are not offered (${absent.join(', ')})`, absent.every((id) => !offered.has(id)), [...offered])
  h.check(`${what}: every row is enabled, and every row runs a template command`, blocks.flatMap((b) => b.items).every((i) => !i.disabled && i.command === `insert.template:${i.id}`))
}

scenario('p3-templates', { timeout: 900, files: REPO_FILE }, async (h) => {
  const ctx = context(h)
  await ready(h)
  const fanuc = (await codeFile(h, 'fanuc')).templates
  const lathe = (await codeFile(h, 'fanuc-lathe')).templates
  const latheB = (await codeFile(h, 'fanuc-lathe-b')).templates
  const byId = (/** @type {any[]} */ list, /** @type {string} */ id) => list.find((t) => t.id === id)
  const maker = machineMaker(h)

  // ============================================================ A. the ribbon
  await guard(h, 'A. the ribbon', async () => {
    const first = ctx.docs.getActiveId() ?? ''
    h.check('the first program is a Fanuc mill program', ctx.docs.get(first)?.profileId === 'fanuc-gcode', ctx.docs.get(first)?.profileId)
    // B1 A9 (owner decision): the Home tab is gone. The Backplot tab joined after NC, so the ribbon has the eight tabs
    // File, Edit, Insert, NC, Backplot, Tools, Scripts, View. The Insert tab has no template button: the templates are
    // inserted from the Insert panel (and the palette).
    const tabIds = h.qa('ribbon-tab').map((e) => e.dataset.tab)
    h.check('the ribbon has the eight tabs File, Edit, Insert, NC, Backplot, Tools, Scripts and View, and no Home tab', JSON.stringify(tabIds) === JSON.stringify(TABS), tabIds)
    /** @type {string[]} */
    const onRibbon = []
    for (const tab of tabIds) {
      await ribbonTab(h, /** @type {string} */ (tab))
      for (const b of h.qa('cmd-button')) if ((b.dataset.command ?? '').startsWith('insert.template:')) onRibbon.push(`${tab}: button ${b.dataset.command}`)
      if (h.q('template-group') || h.q('template-more')) onRibbon.push(`${tab}: a template block or list`)
      if (ribbonGroups(h).some((g) => g.label === 'Program')) onRibbon.push(`${tab}: a group called Program`)
    }
    h.check('no tab has a template button (Program start included), a template group or a "More Templates…" list, and none has a group "Program"', onRibbon.length === 0, onRibbon)
    const ids = ctx.commands.list().map((c) => c.id)
    h.check('no Phase 1 block is left: not one insert.block:* command is registered, and the template commands still are (insert.template:program-start, templates.insert)', ids.every((id) => !id.startsWith('insert.block:')) && ids.includes('insert.template:program-start') && ids.includes('templates.insert'), ids.filter((id) => id.startsWith('insert.')))
    /** @type {string[]} */
    const leftovers = []
    for (const tab of tabIds) {
      await ribbonTab(h, /** @type {string} */ (tab))
      for (const b of h.qa('cmd-button')) if ((b.dataset.command ?? '').startsWith('insert.block:')) leftovers.push(`${tab}: ${b.dataset.command}`)
      for (const g of ribbonGroups(h)) if (['Blocks', 'More Blocks…'].includes(g.label)) leftovers.push(`${tab}: group ${g.label}`)
      for (const o of document.querySelectorAll('.ribbon-body option')) if (/More Blocks/.test(o.textContent ?? '')) leftovers.push(`${tab}: ${o.textContent}`)
      for (const b of h.qa('cmd-button')) if (['Program Header', 'Drilling Cycle', 'Example Block'].includes(b.querySelector('.btn-label')?.textContent?.trim() ?? '')) leftovers.push(`${tab}: ${b.textContent}`)
    }
    h.check('no tab has a button, a group or a list of the old blocks ("Blocks", "More Blocks…", "Program Header")', leftovers.length === 0, leftovers)
    await ribbonTab(h, 'insert')
    const insert = ribbonGroups(h)
    h.check('Insert tab: the groups are Templates, Cycles, Manage, in that order', insert.map((g) => g.label).join('|') === [ctx.t('insertPanel.group'), ctx.t('cycleForm.group'), ctx.t('templateManager.group')].join('|'), insert.map((g) => g.label))
    h.check('Templates holds the Insert Panel button and nothing else; Cycles holds Edit Cycle; Manage holds New Template from Selection, then Manage Templates', insert[0]?.commands.join() === 'view.toggleInsertPanel' && insert[1]?.commands.join() === 'nc.editCycle' && insert[2]?.commands.join() === 'templates.fromSelection,templates.manage', insert.map((g) => g.commands))
    h.check('the buttons read their command titles', h.q('cmd-button', { command: 'view.toggleInsertPanel' })?.textContent?.includes(ctx.t('insertPanel.toggle')) === true && h.q('cmd-button', { command: 'nc.editCycle' })?.textContent?.includes(ctx.t('cycleForm.edit')) === true && h.q('cmd-button', { command: 'templates.manage' })?.textContent?.includes(ctx.t('templateManager.manage')) === true)
    // The panel: the Insert Panel button shows it in the left region, in place of the Program Map.
    h.check('before the button is pressed the left region shows the Program Map, not the Insert panel', !!h.q('panel', { region: 'left', panel: 'programMap' }) && h.q('insert-panel') === null, h.qa('panel').map((e) => `${e.dataset.region}/${e.dataset.panel}`))
    await showInsertPanel(h)
    h.check('the Insert Panel button shows the Insert panel in the left region', !!h.q('panel', { region: 'left', panel: 'insertPanel' }) && h.q('panel', { region: 'left' })?.contains(h.q('insert-panel')) === true, h.qa('panel').map((e) => `${e.dataset.region}/${e.dataset.panel}`))
    const program = await insertItem(h, 'program-start')
    h.check('Program start is a row of the panel, enabled, reading the template\'s own label', !!program && !(/** @type {HTMLButtonElement} */ (program).disabled) && program.querySelector('.text')?.textContent?.trim() === byId(fanuc, 'program-start').label, program?.textContent)
    const rowsNow = templateBlocks(h).flatMap((b) => b.items)
    h.check('the panel holds the templates only: no Edit Cycle row, no "cycles" group, every row is insert.template:<id>', rowsNow.length > 0 && rowsNow.every((i) => i.command.startsWith('insert.template:')) && !templateBlocks(h).some((b) => b.key.toLowerCase() === 'cycles'), templateBlocks(h).map((b) => b.key))
    await checkInsertPanel(h, 'mill program', fanuc, ['tool-start', 'rough-finish', 'threading', 'grooving', 'face-drill'])
    h.check('the command palette titles of the templates are their labels, as data (no key leaks)', ctx.commands.list().find((c) => c.id === 'insert.template:peck-drill')?.title === byId(fanuc, 'peck-drill').label && ctx.commands.list().find((c) => c.id === 'insert.template:peck-drill')?.category === 'templates.category', ctx.commands.list().find((c) => c.id === 'insert.template:peck-drill')?.title)

    const doc = await newDoc(h, LATHE_PROGRAM.join('\n'), 'fanuc-lathe')
    h.check('a Fanuc lathe program', ctx.docs.get(doc)?.profileId === 'fanuc-lathe')
    await checkInsertPanel(h, 'lathe program', lathe, ['peck-drill', 'drill', 'tapping', 'tool-change', 'boring', 'chip-break-drill', 'drill-dwell'])
    h.check('the lathe\'s Program start is the lathe\'s (one row, the lathe text)', templateBlocks(h).find((b) => b.key === 'Program')?.items.filter((b) => b.id === 'program-start').length === 1 && ctx.templates.list(doc).find((t) => t.id === 'program-start')?.machineType === 'lathe')
  })

  // ============================================================ B. Program start from the Insert panel
  await guard(h, 'B. Program start', async () => {
    const g = await golden(h, 'templates/fanuc/program-start')
    const def = byId(fanuc, 'program-start')
    // 1. An empty new program: no block number anywhere, so the template writes none.
    const empty = await newDoc(h, '', 'fanuc-gcode')
    await revealLine(h, empty, 1, 1)
    const button = await insertItem(h, 'program-start')
    if (!button) throw new Error('no Program start row in the Insert panel')
    button.scrollIntoView({ block: 'center' })
    await h.frame()
    await h.window.ensureFront()
    await h.nativeClick(button)
    h.check('Program start opens the form of the template', (await waitForm(h)) !== null)
    let state = formNow(h)
    const match = formMatches(state, def)
    h.check(`the form has the template's parameters in order, each at its default (${def.params.map((/** @type {any} */ p) => p.id).join(', ')})`, match.ok, match.why)
    h.check('the title is the template\'s label, the button says Insert, the note says review pending', state?.title === def.label && state.okLabel === ctx.t('templates.insertOk') && state.note === ctx.t('templates.reviewPending'), { title: state?.title, ok: state?.okLabel, note: state?.note })
    const bare = g.expected.replace(/^N\d+ /gm, '')
    h.check('the live text is the golden without its block numbers (the program has none)', state?.preview === bare && !state.okDisabled, { preview: state?.preview, want: bare })
    await pressOk(h)
    h.check('OK replaces the blank first line: the program is exactly the golden\'s lines, unnumbered', JSON.stringify(linesOf(h, empty)) === JSON.stringify(bare.split('\n')), linesOf(h, empty))
    await undo(h)
    h.check('one Undo gives the empty program back', linesOf(h, empty).join('\n') === '', linesOf(h, empty))

    // 2. A program that is numbered below the cursor: the template numbers its blocks from the start (golden).
    const numbered = await newDoc(h, '\nN10 G0 X0. Y0.\nM30', 'fanuc-gcode')
    await revealLine(h, numbered, 1, 1)
    h.click(await insertItem(h, 'program-start'))
    await waitForm(h)
    state = formNow(h)
    h.check('in a program that has block numbers the live text is the golden with N10 and N20', state?.preview === g.expected, { preview: state?.preview, want: g.expected })
    // A changed program number: the digits are padded and the text follows.
    await typeInField(h, 'prog', '77')
    h.check('program number 77 is written O0077 (the data says four digits)', formState(h)?.preview.split('\n')[1] === 'O0077 (NEW PROGRAM)', formState(h)?.preview)
    await pressOk(h)
    const after = linesOf(h, numbered)
    h.check('the blank line is replaced and the old blocks follow unchanged', JSON.stringify(after.slice(4)) === JSON.stringify(['N10 G0 X0. Y0.', 'M30']) && after.length === 6 && after[1] === 'O0077 (NEW PROGRAM)', after)
  })

  // ============================================================ C. Tool start on a numbered lathe program
  await guard(h, 'C. Tool start', async () => {
    const g = await golden(h, 'templates/fanuc-lathe/tool-start')
    const gB = await golden(h, 'templates/fanuc-lathe-b/tool-start')
    const def = byId(lathe, 'tool-start')
    const id = await newDoc(h, LATHE_PROGRAM.join('\n'), 'fanuc-lathe')
    await ctx.modal.whenReady(id)
    await revealLine(h, id, 5, 1)
    const how = await runFromInsertPanel(h, 'tool-start')
    const latheToolbar = lathe.filter((/** @type {any} */ t) => t.group === def.group && t.toolbar === true).length
    h.check('Tool start is a toolbar template: it is among the first rows of its group in the Insert panel', def.toolbar === true && how.group === def.group && how.index >= 0 && how.index < latheToolbar, { how, group: def.group, toolbar: latheToolbar })
    h.check('its form opens', (await waitForm(h)) !== null)
    let state = formNow(h)
    const match = formMatches(state, def)
    h.check(`the form has the parameters of the data in order, at their defaults (${def.params.length} fields)`, match.ok, match.why)
    h.check('each field is labelled as in the data', def.params.every((/** @type {any} */ p) => state?.fields.get(p.id)?.element.querySelector('label')?.textContent?.trim() === p.label))
    h.check('the title is "Tool start", OK says Insert, and the note is the review-pending text', state?.title === def.label && state.okLabel === ctx.t('templates.insertOk') && state.note === ctx.t('templates.reviewPending'), { title: state?.title, ok: state?.okLabel, note: state?.note })
    h.check('the live text is the golden (N110 G50 S2500 ... N140), continuing from N100', state?.preview === g.expected && !state.okDisabled, { preview: state?.preview, want: g.expected })
    // A refused value: the text is not shown, the field says why, OK is off.
    await typeInField(h, 'vc', '')
    state = formNow(h)
    h.check('an empty required value is refused: the field carries the message key, the preview says the values are refused, OK is disabled', state?.fields.get('vc')?.error === 'templates.value.required' && state.previewError !== '' && state.okDisabled, { field: state?.fields.get('vc')?.error, preview: state?.preview, error: state?.previewError, disabled: state?.okDisabled })
    await typeInField(h, 'smax', '12.5')
    state = formNow(h)
    h.check('a fraction in a whole-number field is refused and never corrected', state?.fields.get('smax')?.error === 'templates.value.notAnInteger' && state.fields.get('smax')?.value === '12.5' && state.okDisabled, { error: state?.fields.get('smax')?.error, value: state?.fields.get('smax')?.value })
    await typeInField(h, 'smax', '3000')
    await typeInField(h, 'vc', '180')
    state = formNow(h)
    const second = g.expected.replace('G50 S2500', 'G50 S3000').replace('G96 S220', 'G96 S180')
    h.check('with 3000 and 180 the live text has those values and nothing else changed', state?.preview === second && !state.okDisabled, { preview: state?.preview, want: second })
    await pressCancel(h)
    h.check('Cancel writes nothing', JSON.stringify(linesOf(h, id)) === JSON.stringify(LATHE_PROGRAM) && !ctx.docs.get(id)?.dirty, linesOf(h, id))

    // The insertion itself: golden defaults, then the changed values after it, block numbers carried on.
    await runFromInsertPanel(h, 'tool-start')
    await waitForm(h)
    await pressOk(h)
    const want1 = inserted(LATHE_PROGRAM, 5, g.expected.split('\n'))
    h.check('OK inserts the golden after the cursor block N100 (N110-N140); the rest of the program is as it was', JSON.stringify(linesOf(h, id)) === JSON.stringify(want1), linesOf(h, id))
    h.check('the cursor stands at the end of the last inserted line', h.app.cursor().line === 9, h.app.cursor())
    await runFromInsertPanel(h, 'tool-start')
    await waitForm(h)
    await typeInField(h, 'smax', '3000')
    await typeInField(h, 'vc', '180')
    await pressOk(h)
    const second2 = shiftNumbers(second, 40).split('\n')
    const want2 = inserted(want1, 9, second2)
    h.check('a second insertion continues the numbering from the block it follows (N150-N180) with the changed values', JSON.stringify(linesOf(h, id)) === JSON.stringify(want2), linesOf(h, id).slice(8))
    await undo(h)
    h.check('one Undo takes back the second insertion whole', JSON.stringify(linesOf(h, id)) === JSON.stringify(want1), linesOf(h, id).slice(8))
    await undo(h)
    h.check('the next Undo takes back the first, and the program is the one we started with', JSON.stringify(linesOf(h, id)) === JSON.stringify(LATHE_PROGRAM), linesOf(h, id))

    // G-code system B: the same button, the other text.
    await maker.add('Lathe system B', 'fanuc-lathe', 'calculator', { variants: { gcodeSystem: 'B' } })
    await maker.use('Lathe system B')
    await ctx.modal.whenReady(id)
    await revealLine(h, id, 5, 1)
    await runFromInsertPanel(h, 'tool-start')
    await waitForm(h)
    state = formNow(h)
    h.check('under a system B machine the form is the lathe-b one and its text is the golden with G92 S', state?.preview === gB.expected && state.preview.includes('G92 S2500') && !state.preview.includes('G50'), state?.preview)
    h.check('and its fields are the same as the data of the override', formMatches(state, byId(latheB, 'tool-start')).ok, formMatches(state, byId(latheB, 'tool-start')).why)
    await pressOk(h)
    h.check('inserted: N110 G92 S2500 ... N140', JSON.stringify(linesOf(h, id)) === JSON.stringify(inserted(LATHE_PROGRAM, 5, gB.expected.split('\n'))), linesOf(h, id))
    await undo(h)
    await maker.none()
    await ctx.modal.whenReady(id)
    await revealLine(h, id, 5, 1)
    await runFromInsertPanel(h, 'tool-start')
    await waitForm(h)
    h.check('with no machine (system A) the text is the golden with G50 S again', formState(h)?.preview === g.expected, formState(h)?.preview)
    await pressCancel(h)
  })

  // ============================================================ D. a formula
  await guard(h, 'D. a formula', async () => {
    const g = await golden(h, 'templates/fanuc/tapping')
    const id = await newDoc(h, MILL_PROGRAM.join('\n'), 'fanuc-gcode')
    await revealLine(h, id, 4, 1)
    const how = await runFromInsertPanel(h, 'tapping')
    const tapping = byId(fanuc, 'tapping')
    const millToolbar = fanuc.filter((/** @type {any} */ t) => t.group === tapping.group && t.toolbar === true).length
    h.check('Rigid tapping is not a toolbar template: its row comes after the toolbar templates of its group in the Insert panel', tapping.toolbar !== true && how.group === tapping.group && how.index >= millToolbar, { how, group: tapping.group, toolbar: millToolbar })
    await waitForm(h)
    let state = formNow(h)
    const f = state?.fields.get('f')
    h.check('its feed is a calculated field: read-only, and it shows pitch x speed (1 x 1000)', f?.readOnly === true && Number(f.value) === 1000, { f: f && { value: f.value, readOnly: f.readOnly }, errors: state && [...state.fields].filter(([, x]) => x.error !== '').map(([k, x]) => `${k}: ${x.error}`), values: state?.values, previewError: state?.previewError })
    h.check('the live text is the golden of tapping (F1000.)', state?.preview === g.expected, { preview: state?.preview, want: g.expected })
    await typeInField(h, 'pitch', '1.5')
    await typeInField(h, 's', '800')
    state = formNow(h)
    h.check('pitch 1.5 and 800 rpm: the feed field shows 1200, still read-only', Number(state?.fields.get('f')?.value) === 1200 && state?.fields.get('f')?.readOnly === true, state?.fields.get('f'))
    const want = g.expected.replace('M29 S1000', 'M29 S800').replace('F1000.', 'F1200.')
    h.check('the live text follows: S800 and F1200.', state?.preview === want, { preview: state?.preview, want })
    await typeInField(h, 'pitch', '')
    state = formNow(h)
    h.check('without a pitch the form is refused and the feed is empty (no stale value)', state?.okDisabled === true && state.fields.get('pitch')?.error !== '' && state.fields.get('f')?.value === '', { pitch: state?.fields.get('pitch')?.error, f: state?.fields.get('f')?.value })
    await typeInField(h, 'pitch', '1.5')
    await pressOk(h)
    h.check('OK writes the computed feed after the cursor block (N110-N130)', JSON.stringify(linesOf(h, id)) === JSON.stringify(inserted(MILL_PROGRAM, 4, want.split('\n'))), linesOf(h, id))
  })

  // ============================================================ E. completion
  await guard(h, 'E. completion', async () => {
    const g = await golden(h, 'templates/fanuc-lathe/tool-start')
    const program = [...LATHE_PROGRAM.slice(0, 5), '']
    const id = await newDoc(h, program.join('\n'), 'fanuc-lathe')
    await ctx.modal.whenReady(id)
    await revealLine(h, id, 6, 1)
    h.check('the cursor is on the empty last line', h.app.cursor().line === 6, h.app.cursor())
    h.focusEditor()
    await h.idle()
    await h.nativeType('tool')
    const shown = await h.waitFor(() => suggestItems().some((i) => i.label === 'Tool start'), { timeout: 8000 })
    const items = suggestItems()
    h.check('typing "tool" on an empty line offers the templates whose name starts with it: Tool start and Tool end', !!shown && items.some((i) => i.label === 'Tool start') && items.some((i) => i.label === 'Tool end'), items.map((i) => i.text))
    const start = items.find((i) => i.label === 'Tool start')
    h.check('the item names its group: "Template: Tool change"', !!start && start.text.includes(ctx.t('templates.completionDetail', { group: byId(lathe, 'tool-start').group })), start?.text)
    // The list is the widget's own and goes away when the editor loses the keyboard for a moment (another app in
    // front); the keys that follow are only meaningful with it up, so it is asked for again, and counted.
    let reopened = 0
    const listUp = async () => {
      for (let i = 0; i < 3 && !(suggestShowing() && suggestItems().some((x) => x.label === 'Tool start')); i++) {
        reopened++
        await h.window.ensureFront()
        h.focusEditor()
        ctx.editor.triggerAction('editor.action.triggerSuggest')
        await h.waitFor(() => suggestShowing() && suggestItems().some((x) => x.label === 'Tool start'), { timeout: 3000 })
      }
      await h.idle({ quiet: 60 })
    }
    for (let i = 0; i < 6 && suggestItems().find((x) => x.focused)?.label !== 'Tool start'; i++) {
      await listUp()
      await h.nativeKeys([{ key: 'ArrowDown' }])
      await h.idle({ quiet: 60 })
    }
    await listUp()
    h.check('Tool start is the selected row', suggestItems().find((x) => x.focused)?.label === 'Tool start', { rows: suggestItems().map((x) => `${x.focused ? '*' : ''}${x.label}`), reopened })
    await h.nativeKeys([{ key: 'Tab' }])
    const opened = await waitForm(h)
    h.check('Tab accepts it: the Tool start form opens', opened !== null && formState(h)?.title === 'Tool start', formState(h)?.title)
    h.check('and the typed word is gone from the program', linesOf(h, id)[5] === '', linesOf(h, id)[5])
    h.check('the live text is the golden, numbered on from N100', formState(h)?.preview === g.expected, formState(h)?.preview)
    await pressOk(h)
    h.check('OK puts the template where the typed word was: it takes the blank line, nothing else moves', JSON.stringify(linesOf(h, id)) === JSON.stringify([...program.slice(0, 5), ...g.expected.split('\n')]), linesOf(h, id))
  })

  // ============================================================ F. stars
  await guard(h, 'F. stars', async () => {
    const id = await newDoc(h, LATHE_PROGRAM.join('\n'), 'fanuc-lathe')
    await revealLine(h, id, 5, 1)
    const dialect = ctx.templates.dialectOf(id) ?? ''
    h.check('the program\'s code set is fanuc-lathe', dialect === 'fanuc-lathe', dialect)
    ctx.templates.setFavorite(dialect, 'threading', true)
    ctx.templates.setFavorite(dialect, 'grooving', true)
    await showInsertPanel(h)
    await h.waitFor(() => templateBlocks(h)[0]?.key === 'favorites', { timeout: 5000 })
    let blocks = templateBlocks(h)
    h.check('the first group of the Insert panel is Favorites and holds both starred templates, in the order they were starred', blocks[0]?.key === 'favorites' && blocks[0].caption === ctx.t('templates.favorites') && blocks[0].items.map((b) => b.id).join() === 'threading,grooving', blocks[0] && { key: blocks[0].key, caption: blocks[0].caption, ids: blocks[0].items.map((b) => b.id) })
    h.check('their labels are the data\'s (Grooving, which is not a toolbar template, is listed in Favorites like the other)', blocks[0]?.items.map((b) => b.label).join('|') === [byId(lathe, 'threading').label, byId(lathe, 'grooving').label].join('|'), blocks[0]?.items.map((b) => b.label))
    // What is left of each group is read from the database: its templates without the two starred ones.
    const groupsOfData = [...new Set(lathe.map((/** @type {any} */ t) => /** @type {string} */ (t.group)))]
    const unstarred = groupsOfData.map((group) => ({ group, ids: lathe.filter((/** @type {any} */ t) => t.group === group && t.id !== 'threading' && t.id !== 'grooving').map((/** @type {any} */ t) => t.id).sort().join() }))
    const shown = (/** @type {string} */ group) => (blocks.find((b) => b.key === group)?.items.map((i) => i.id) ?? []).sort().join()
    h.check('a starred template is not repeated in its own group: Threading and Turning list their other templates, Roughing and finishing among them, without Threading and Grooving', unstarred.every(({ group, ids }) => shown(group) === ids) && !shown('Threading').split(',').includes('threading') && shown('Turning').split(',').includes('rough-finish') && !shown('Turning').split(',').includes('grooving'), blocks.map((b) => `${b.key}: ${b.items.map((x) => x.id)}`))
    // A group of which every template is starred is not shown at all: the rest of Threading is starred for a moment.
    const alsoThreading = lathe.filter((/** @type {any} */ t) => t.group === 'Threading' && t.id !== 'threading').map((/** @type {any} */ t) => /** @type {string} */ (t.id))
    for (const template of alsoThreading) ctx.templates.setFavorite(dialect, template, true)
    await h.waitFor(() => !templateBlocks(h).some((b) => b.key === 'Threading'), { timeout: 5000 })
    h.check('a group whose templates are all starred is gone: Threading, with every one of them in Favorites', !templateBlocks(h).some((b) => b.key === 'Threading') && ['threading', ...alsoThreading].every((template) => templateBlocks(h)[0]?.items.some((i) => i.id === template)), templateBlocks(h).map((b) => `${b.key}: ${b.items.map((x) => x.id)}`))
    for (const template of alsoThreading) ctx.templates.setFavorite(dialect, template, false)
    await h.waitFor(() => templateBlocks(h).some((b) => b.key === 'Threading'), { timeout: 5000 })
    const file = await h.waitFor(async () => {
      const state = /** @type {any} */ (await h.config.read('state.json'))
      const kept = state?.ui?.lastParams?.['templates:favorites']?.[dialect]
      return Array.isArray(kept) && kept.length === 2 ? kept : null
    }, { timeout: 8000 })
    h.check('the stars are kept in state.json, per code set', JSON.stringify(file) === JSON.stringify(['threading', 'grooving']), file)

    const running = ctx.commands.run('templates.insert')
    await h.waitFor(() => h.q('quick-pick'), { timeout: 8000 })
    await h.idle()
    const rows = pickRows(h)
    h.check('Insert Template… in the palette lists the starred templates first, marked as favourites, then the groups', rows.length === ctx.templates.list(id).length && rows[0]?.label === byId(lathe, 'threading').label && rows[1]?.label === byId(lathe, 'grooving').label && rows[0].description.startsWith(ctx.t('templates.favorites')) && !rows[2].description.startsWith(ctx.t('templates.favorites')), rows.map((r) => `${r.label} (${r.description})`))
    h.check('and notes "not yet reviewed" under each', rows.every((r) => r.detail.includes(ctx.t('templates.reviewPendingShort'))), rows.map((r) => r.detail))
    await pickCancelled(h)
    await running

    // The starred row works like any other.
    h.click(templateBlocks(h)[0].items[0].element)
    await waitForm(h)
    h.check('the starred Threading row opens the Threading form', formState(h)?.title === byId(lathe, 'threading').label, formState(h)?.title)
    await pressCancel(h)

    ctx.templates.setFavorite(dialect, 'threading', false)
    ctx.templates.setFavorite(dialect, 'grooving', false)
    await h.waitFor(() => templateBlocks(h)[0]?.key !== 'favorites', { timeout: 5000 })
    blocks = templateBlocks(h)
    h.check('removing the stars puts the templates back into their groups and drops the Favorites group', blocks.every((b) => b.key !== 'favorites') && blocks.some((b) => b.key === 'Threading') && !!blocks.find((b) => b.key === 'Turning')?.items.some((o) => o.id === 'grooving'), blocks.map((b) => b.key))
  })

  // ============================================================ G. Klartext
  await guard(h, 'G. Klartext', async () => {
    const g = await golden(h, 'templates/heidenhain/drill')
    const id = await newDoc(h, KLARTEXT_PROGRAM.join('\n'), 'heidenhain-klartext')
    await ctx.modal.whenReady(id)
    await revealLine(h, id, 5, 1)
    await runFromInsertPanel(h, 'drill')
    await waitForm(h)
    h.check('the cycle 200 form\'s text is the golden: blocks 5 and 6 after block 4', formState(h)?.preview === g.expected, { preview: formState(h)?.preview, want: g.expected })
    await pressOk(h)
    const block = g.expected.split('\n')
    const behind = ['7 L X+0 Y+0 R0 FMAX', '8 END PGM T1 MM']
    const want = [...KLARTEXT_PROGRAM.slice(0, 5), ...block, ...behind]
    h.check('inserted after block 4, and the two blocks behind it move up to 7 and 8 in the same edit', JSON.stringify(linesOf(h, id)) === JSON.stringify(want), linesOf(h, id).slice(4))
    await undo(h)
    h.check('one Undo takes back the template and the renumbering together', JSON.stringify(linesOf(h, id)) === JSON.stringify(KLARTEXT_PROGRAM), linesOf(h, id))
  })

  // ============================================================ H. a locked program
  await guard(h, 'H. locked', async () => {
    const id = await newDoc(h, LATHE_PROGRAM.join('\n'), 'fanuc-lathe')
    await revealLine(h, id, 5, 1)
    await ctx.commands.run('file.toggleReadOnly')
    await h.waitFor(() => ctx.docs.get(id)?.readOnly === true, { timeout: 5000 })
    await runFromInsertPanel(h, 'tool-start')
    const want = ctx.t('readOnly.refusedUser', { name: ctx.docs.get(id)?.title ?? '', action: ctx.t('readOnly.insertTemplate', { template: byId(lathe, 'tool-start').label }) })
    const said = await h.waitFor(() => message(h) === want, { timeout: 5000 })
    h.check('Tool start on a locked program says why in plain words', !!said, { status: message(h), want })
    await h.idle()
    h.check('no form opens and the program is untouched', formDialog(h) === null && JSON.stringify(linesOf(h, id)) === JSON.stringify(LATHE_PROGRAM))
    await ctx.commands.run('file.toggleReadOnly')
    await h.waitFor(() => ctx.docs.get(id)?.readOnly === false, { timeout: 5000 })
  })

  // ============================================================ H2. each Siemens profile has its own Program start
  // v1.2.0 Wave Y T156: the turning profile reads `sinumerik`, the milling profile `sinumerik-mill`, so neither form
  // asks which machining the program is for (the shared start had a Machining choice with no default; T147's rule for
  // such a field is held by `FormDialog.test.ts`).
  for (const [profileId, codes] of [['sinumerik', 'sinumerik'], ['sinumerik-mill', 'sinumerik-mill']]) {
    await guard(h, `H2. ${profileId} Program start`, async () => {
      const g = await golden(h, `templates/${codes}/program-start`)
      const own = (await codeFile(h, codes)).templates
      const start = byId(own, 'program-start')
      const program = ['', 'N10 G0 X0 Z0', 'M30']
      const id = await newDoc(h, program.join('\n'), profileId)
      await revealLine(h, id, 1, 1)
      h.click(await insertItem(h, 'program-start'))
      await waitForm(h)
      const state = formNow(h)
      h.check(`${profileId}: the Program start has no Machining choice, opens on the golden and OK is on`, !start.params.some((/** @type {any} */ p) => p.id === 'setup') && state.preview === g.expected && !state.okDisabled, { preview: state.preview, want: g.expected, ok: state.okDisabled })
      await pressOk(h)
      h.check(`${profileId}: OK replaces the blank first line and leaves the numbered blocks below`, JSON.stringify(linesOf(h, id)) === JSON.stringify([...g.expected.split('\n'), ...program.slice(1)]), linesOf(h, id))
    })
  }

  // ============================================================ I. the cost of live at 300,000 lines
  // The plan's known gap 8: the template form's `live` renders the template with the environment read from the
  // document on every change (the block number above the cursor, up to 2,000 lines up and 200 down), and the cycle
  // form's `live` re-reads the block and the modal state before it. Both are measured on the 10 MB program of
  // `m1-perf-open` with a G83 block in the middle, as the time from a real key press in a field to the frame that
  // shows the new live text.
  //
  // The budgets. Typing: the text of the live preview is part of what the user sees while typing, so a key must show
  // in it within a frame (`LIVE_P95_BUDGET_MS`, 17 ms, the allowance of m12-perf and p3-perf for what a feature may add
  // to typing; the Phase 1 rule of 50 ms is for the editor itself and is held by m3-perf and p3-perf). Measured here:
  // 1-5 ms, because the scan reads at most 2,200 lines and tokenizes a block number in each. The size is held to the
  // same frame on top of the same form in a small program (`LIVE_COST_BUDGET_MS`): more would mean the live text has
  // started to depend on the program's size. Opening: from the click to the form's first live text within
  // `OPEN_BUDGET_MS` (200 ms, the threshold of a visible freeze), the dialog mount included; the Insert (click on OK to
  // the text in the program) likewise within `INSERT_BUDGET_MS`. Section I2 holds the same two to the same budgets on a program that is numbered.
  await guard(h, 'I. 300,000 lines', async () => {
    const lines = splitLines(largeProgram())
    const MID = Math.floor(lines.length / 2)
    lines[MID - 1] = 'G98 G83 X20. Y60. Z-18. R3. Q4. F240.'
    const path = `${h.cfg.run}/p3-templates-300k.nc`
    await h.disk.write(path, lines.join('\r\n') + '\r\n')
    await h.dialogs.queue('open', path)
    const opened = await ctx.files.open()
    const id = opened[0] ?? ''
    const shown = await untilDom(() => h.q('editor-host')?.dataset.docId === id && drawn(h, '%'), 60000)
    h.check(`the ${lines.length}-line program is open and drawn as a Fanuc mill program`, shown !== null && ctx.docs.get(id)?.profileId === 'fanuc-gcode', ctx.docs.get(id)?.profileId)
    await h.waitFor(() => ctx.editor.getLineCount(id) >= lines.length, { timeout: 120000, interval: 50 })
    await ctx.outline.whenReady(id)
    await ctx.modal.whenReady(id)
    await h.idle({ timeout: 60000 })
    const AT = lines.length - 30

    /**
     * Types `count` keys into a field of the open form with real key presses and measures each one from the keydown
     * to the frame that shows a new live text.
     * @param {string} field
     * @param {number} count
     * @param {(i: number) => string} key
     * @param {boolean} [replace] select the field's text first
     */
    const typeInto = async (field, count, key, replace = false) => {
      const control = /** @type {HTMLInputElement} */ (h.q('form-field', { field })?.querySelector('input'))
      control.focus()
      if (replace) control.select()
      else control.setSelectionRange(control.value.length, control.value.length)
      /** @type {number[]} */
      const samples = []
      let previous = formState(h)?.preview ?? ''
      let downAt = 0
      const stamp = () => (downAt = performance.now())
      window.addEventListener('keydown', stamp, true)
      try {
        for (let i = 0; i < count; i++) {
          const before = previous
          const changed = untilDom(() => (formState(h)?.preview ?? '') !== before, 4000)
          await h.nativeKeys([{ key: key(i) }])
          const when = await changed
          if (when === null) break
          samples.push(when - downAt)
          previous = formState(h)?.preview ?? ''
        }
      } finally {
        window.removeEventListener('keydown', stamp, true)
      }
      return { count: samples.length, p95: Math.round(percentile(samples, 95)), worst: Math.round(Math.max(...samples)), samples: samples.map(Math.round) }
    }
    /** Clicks a button that opens a form and returns the time to its first live text. @param {HTMLElement} button */
    const openForm = async (button) => {
      const started = performance.now()
      h.click(button)
      const at = await untilDom(() => {
        const s = formState(h)
        return !!s && (s.preview !== '' || s.previewError !== '')
      }, 5000)
      await h.idle()
      return at === null ? -1 : at - started
    }
    const letter = (/** @type {number} */ i) => String.fromCharCode(97 + (i % 8))
    const digit = (/** @type {number} */ i) => String((i % 8) + 1)

    // 1. The template form (Tool change of the mill, text field "Tool description" appended to).
    await revealLine(h, id, AT, 1)
    const tc = await insertItem(h, 'tool-change')
    if (!tc) throw new Error('no Tool change row in the Insert panel')
    const formMs = await openForm(tc)
    h.check(`the template form opens at line ${AT} of ${lines.length} and shows its text (G43 ... H01), no block number in a program that has none`, (formState(h)?.preview ?? '').includes('G43 Z25. H01') && !/^N\d/m.test(formState(h)?.preview ?? ''), formState(h)?.preview)
    h.checkTime(`opening the template form at line ${AT}: click to its first live text`, formMs, OPEN_BUDGET_MS, { formMs }, { also: formMs > 0 })
    const typed = await typeInto('name', 24, letter)
    h.check('every keystroke of the 24 reached the preview', typed.count === 24, typed)
    h.checkTime(`typing in the template form at ${lines.length} lines: keydown to the new live text, p95`, typed.p95, LIVE_P95_BUDGET_MS, typed, { also: typed.count === 24 })

    // Insert: from the real click on OK to the text in the program and the form gone.
    const countBefore = ctx.editor.getLineCount(id)
    await h.window.ensureFront()
    const okButton = h.q('modal-ok')
    if (!okButton) throw new Error('no OK button')
    const clickedAt = performance.now()
    const landed = untilDom(() => formDialog(h) === null && ctx.editor.getLineCount(id) > countBefore, 8000)
    await h.nativeClick(okButton)
    const doneAt = await landed
    const insertMs = doneAt === null ? -1 : doneAt - clickedAt
    h.check(`OK inserted the three lines of Tool change after line ${AT} of ${lines.length}`, doneAt !== null && ctx.editor.getLineCount(id) === countBefore + 3, { before: countBefore, after: ctx.editor.getLineCount(id) })
    h.checkTime(`inserting a template at line ${AT}: click on OK to the text in the program (the real click's own delivery included)`, insertMs, INSERT_BUDGET_MS, { insertMs }, { also: insertMs > 0 })
    await undo(h)
    h.check('and one Undo takes it back', ctx.editor.getLineCount(id) === countBefore, ctx.editor.getLineCount(id))

    // The same form in a small program: what the size costs.
    const small = await newDoc(h, MILL_PROGRAM.join('\n'), 'fanuc-gcode')
    await revealLine(h, small, 4, 1)
    await runFromInsertPanel(h, 'tool-change')
    await waitForm(h)
    const base = await typeInto('name', 24, letter)
    await pressCancel(h)
    h.log(`template form: p95 ${typed.p95} ms (worst ${typed.worst}) at ${lines.length} lines, ${base.p95} ms (worst ${base.worst}) in a small program`)
    h.checkTime(`and the size adds at most a frame to the template form's live text: p95 ${typed.p95} ms against ${base.p95} ms in a ${MILL_PROGRAM.length}-line program`, typed.p95 - base.p95, LIVE_COST_BUDGET_MS, { large: typed, small: base }, { also: base.count === 24 })

    // 2. The cycle form: Edit Cycle on the G83 in the middle; `live` re-reads the block and the state before it.
    ctx.editor.reveal(id, MID, 1)
    await h.idle()
    await ribbonTab(h, 'insert')
    const edit = h.q('cmd-button', { command: 'nc.editCycle' })
    if (!edit) throw new Error('no Edit Cycle button')
    const cycleMs = await openForm(edit)
    h.check(`Edit Cycle at line ${MID} of ${lines.length} reads the block: the form is the G83 form with the block's Q and F`, formState(h)?.title.startsWith('G83:') === true && formState(h)?.values.Q === '4.' && formState(h)?.values.F === '240.', formState(h)?.values)
    h.checkTime(`opening Edit Cycle at line ${MID}: click to the form with the block's live text (the state before the block comes from the modal index)`, cycleMs, OPEN_BUDGET_MS, { cycleMs }, { also: cycleMs > 0 })
    const cyc = await typeInto('F', 8, digit, true)
    h.check('every keystroke of the 8 reached the cycle form\'s live text', cyc.count === 8, cyc)
    await pressCancel(h)
    h.checkTime(`typing in the cycle form at ${lines.length} lines: keydown to the new live text, p95`, cyc.p95, LIVE_P95_BUDGET_MS, cyc, { also: cyc.count === 8 })
    h.log(`cycle form: open ${Math.round(cycleMs)} ms, p95 ${cyc.p95} ms (worst ${cyc.worst}); template form: open ${Math.round(formMs)} ms`)
  })

  // ============================================================ I2. the same program with a block number on every line
  // The scan of the program's block numbers (P3b fix H, plan §7 #287): the tool change writes {{N}}, so in a numbered
  // program the form needs the numbers the program uses and the Insert checks them again. The program is the one of
  // section I with `N1`, `N2`, ... in front of every block after the first two lines (restarting at N1 after N99000).
  await guard(h, 'I2. 300,000 numbered lines', async () => {
    const lines = splitLines(largeProgram()).map((line, i) => (i < 2 || line === '%' || line === '' ? line : `N${((i - 2) % 99000) + 1} ${line}`))
    const path = `${h.cfg.run}/p3-templates-300k-numbered.nc`
    await h.disk.write(path, lines.join('\r\n') + '\r\n')
    await h.dialogs.queue('open', path)
    const opened = await ctx.files.open()
    const id = opened[0] ?? ''
    const shown = await untilDom(() => h.q('editor-host')?.dataset.docId === id && drawn(h, '%'), 60000)
    h.check(`the numbered ${lines.length}-line program is open and drawn as a Fanuc mill program`, shown !== null && ctx.docs.get(id)?.profileId === 'fanuc-gcode', ctx.docs.get(id)?.profileId)
    await h.waitFor(() => ctx.editor.getLineCount(id) >= lines.length, { timeout: 120000, interval: 50 })
    await ctx.outline.whenReady(id)
    await ctx.modal.whenReady(id)
    await h.idle({ timeout: 60000 })
    const AT = lines.length - 30
    const prev = Number(/^N(\d+)/.exec(lines[AT - 1])?.[1])
    await revealLine(h, id, AT, 1)
    const tc = await insertItem(h, 'tool-change')
    if (!tc) throw new Error('no Tool change row in the Insert panel')
    const started = performance.now()
    h.click(tc)
    const at = await untilDom(() => {
      const state = formState(h)
      return !!state && (state.preview !== '' || state.previewError !== '')
    }, 5000)
    await h.idle()
    const formMs = at === null ? -1 : at - started
    h.check(`the template form opens at line ${AT} of the numbered program and its text continues the numbers: N${prev + 10}`, (formState(h)?.preview ?? '').startsWith(`N${prev + 10} `) && (formState(h)?.preview ?? '').includes('G43 Z25. H01'), formState(h)?.preview)
    h.checkTime(`opening the template form at line ${AT} of the numbered program: click to its first live text`, formMs, OPEN_BUDGET_MS, { formMs }, { also: formMs > 0 })
    const countBefore = ctx.editor.getLineCount(id)
    await h.window.ensureFront()
    const okButton = h.q('modal-ok')
    if (!okButton) throw new Error('no OK button')
    const clickedAt = performance.now()
    const landed = untilDom(() => formDialog(h) === null && ctx.editor.getLineCount(id) > countBefore, 8000)
    await h.nativeClick(okButton)
    const doneAt = await landed
    const insertMs = doneAt === null ? -1 : doneAt - clickedAt
    h.check(`OK inserted the three lines of Tool change after line ${AT} of the numbered program`, doneAt !== null && ctx.editor.getLineCount(id) === countBefore + 3 && ctx.editor.getLines(id, AT + 1, AT + 1)[0]?.startsWith(`N${prev + 10} `) === true, { before: countBefore, after: ctx.editor.getLineCount(id), line: ctx.editor.getLines(id, AT + 1, AT + 1)[0] })
    h.checkTime(`inserting a template at line ${AT} of the numbered program: click on OK to the text in the program (the real click's own delivery included)`, insertMs, INSERT_BUDGET_MS, { insertMs }, { also: insertMs > 0 })
    await undo(h)
    h.check('and one Undo takes it back', ctx.editor.getLineCount(id) === countBefore, ctx.editor.getLineCount(id))
    h.log(`numbered program: template form open ${Math.round(formMs)} ms, Insert ${Math.round(insertMs)} ms at ${lines.length} lines`)
  })

  h.check('every OK and Cancel of a dialog was a real mouse click', clicks.dom === 0 && clicks.real > 0, clicks)
})
