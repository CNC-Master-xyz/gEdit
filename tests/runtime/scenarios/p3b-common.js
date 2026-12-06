// Helpers the P3b scenarios share (Phase 3 plan H3b: `p3-templates`, `p3-cycleforms`, `p3-template-manager`).
// This file registers no scenario: `loadScenarios()` imports it like any other file under `scenarios/` and
// finds nothing new in it.
//
// What to know before reading a check that uses these:
//
//   1. **Expected text comes from the goldens, the data files or the program, never from what the app
//      shows.** `tests/fixtures/templates/<code set>/<id>.json` holds the text of a template for its default
//      values and a stated environment (`env.prevBlockNumber`), `tests/fixtures/cycleforms/<profile>/<case>.json`
//      holds the edit a cycle form makes; both were written before the UI existed and the unit tests hold the
//      engines to them. A scenario builds the program the golden states (its last numbered block is the golden's
//      `prevBlockNumber`), drives the real UI and compares the text that ended up in the document. The wording of
//      a message is `ctx.t(...)`; a template's own label, group and text are data and are read from
//      `src/lib/data/codes/*.json` through the `{repo}` placeholder (`REPO_FILE`), as `loadPalette` reads the
//      colours.
//   2. **The templates are read from the Insert panel** (left region, panel `insertPanel`; the test ids
//      `insert-panel`, `insert-panel-group` with `data-group`, `insert-panel-item` with `data-command="insert.template:<id>"`
//      and `data-review`); the Insert *tab* has no template button any more (it holds the panel's toggle, Edit
//      Cycle and the manager), and its groups are read with `ribbonGroups` from the ribbon's own `.group-label`.
//      The panel is opened with the tab's `view.toggleInsertPanel` button (`showInsertPanel`). In a group the
//      `toolbar` templates come first: that order is what "button or More list" used to be. The forms are the
//      app's one form dialog (`modal[data-modal=form]`, `form-field`, `template-preview`, `form-note` or `cycle-form`).
//   3. **The OK and Cancel of a dialog are pressed with a real mouse click.** A click can be lost when another
//      app took the keyboard a moment before; `press` tries the real click up to three times (window brought to
//      the front first) and only then falls back to a DOM click, counting which one it was (`clicks`), so a
//      scenario can demand `clicks.dom === 0` and fail loudly instead of being silently green (H3a's rule).

import { ribbonTab } from './m4-common.js'
import { context, plain } from './m3-common.js'

export { context, plain }

/** @typedef {import('../lib/api.js').Harness} Harness */

/** How the buttons of the dialogs were pressed in this run: `real` (native click) or `dom` (fallback). */
export const clicks = { real: 0, dom: 0 }

/** The code database files the scenarios read through `{repo}`; the placeholder needs `files: REPO_FILE` in the options. */
export const REPO_FILE = { 'repo-path.txt': '{repo}' }

/**
 * A code database file of the repository, parsed.
 * @param {Harness} h
 * @param {string} id file name without `.json`
 * @returns {Promise<any>}
 */
export async function codeFile(h, id) {
  const repo = (await h.disk.read(`${h.cfg.run}/repo-path.txt`)).trim()
  return JSON.parse(await h.disk.read(`${repo}/src/lib/data/codes/${id}.json`))
}

/**
 * A golden of `tests/fixtures/<rel>.json`, parsed.
 * @param {Harness} h
 * @param {string} rel
 * @returns {Promise<any>}
 */
export async function golden(h, rel) {
  return JSON.parse(await h.disk.read(await h.fixture(`${rel}.json`)))
}

/** All the lines of a document. @param {Harness} h @param {string} id */
export const linesOf = (h, id) => {
  const ctx = context(h)
  return ctx.editor.getLines(id, 1, ctx.editor.getLineCount(id))
}

// ---------------------------------------------------------------- the ribbon

/**
 * The groups of the active ribbon tab, in order: the caption under the group and the commands of its
 * buttons. (Not the Insert panel's groups: they are not on the ribbon; see `templateBlocks`.)
 * @param {Harness} h
 */
export function ribbonGroups(h) {
  return [...document.querySelectorAll('.ribbon-body .ribbon-group')].map((group) => ({
    label: plain(group.querySelector(':scope > .group-label')?.textContent).trim(),
    commands: [...group.querySelectorAll('[data-testid="cmd-button"]')].map((b) => /** @type {HTMLElement} */ (b).dataset.command ?? ''),
    element: group,
  }))
}

/**
 * The groups of the Insert panel (`insert-panel-group`), in order: the group's name (`data-group`: the name from the
 * data, or `favorites`), its caption (the `<summary>`), and its rows (`insert-panel-item`: command, template id,
 * label, tooltip, review mark, disabled). The rows of a group are in the panel's order: the `toolbar` templates
 * first. The panel must be on show (`showInsertPanel`); with none, the list is empty.
 * @param {Harness} h
 */
export function templateBlocks(h) {
  return h.qa('insert-panel-group').map((group) => ({
    key: group.dataset.group ?? '',
    caption: plain(group.querySelector(':scope > summary')?.textContent).trim(),
    element: group,
    items: [...group.querySelectorAll('[data-testid="insert-panel-item"]')].map((b) => {
      const el = /** @type {HTMLElement} */ (b)
      return { element: el, command: el.dataset.command ?? '', id: (el.dataset.command ?? '').replace(/^insert\.template:/, ''), label: plain(el.querySelector('.text')?.textContent).trim(), title: el.title, review: el.dataset.review ?? '', disabled: /** @type {HTMLButtonElement} */ (el).disabled }
    }),
  }))
}

/** Whether the Insert panel is the one on show in the left region. @param {Harness} h */
export const insertPanelShown = (h) => h.q('panel', { region: 'left', panel: 'insertPanel' }) !== null && h.q('insert-panel') !== null

/**
 * Shows the Insert panel: when it is not the panel on show, the Insert tab's "Insert Panel" button
 * (`view.toggleInsertPanel`) is clicked (it toggles, so it is never clicked while the panel is on show). The panel
 * replaces the Program Map in the left region until another panel is chosen.
 * @param {Harness} h
 */
export async function showInsertPanel(h) {
  if (!insertPanelShown(h)) {
    await ribbonTab(h, 'insert')
    const button = h.q('cmd-button', { command: 'view.toggleInsertPanel' })
    if (!button) throw new Error('the Insert tab has no Insert Panel button')
    h.click(button)
    if (!(await h.waitFor(() => insertPanelShown(h), { timeout: 8000 }))) throw new Error('the Insert panel did not open')
  }
  await h.idle()
}

/**
 * The panel's row of a template, after showing the panel and waiting for the row (the list follows the active
 * program, a frame after it changed).
 * @param {Harness} h
 * @param {string} id
 * @returns {Promise<HTMLElement | null>}
 */
export async function insertItem(h, id) {
  await showInsertPanel(h)
  const item = await h.waitFor(() => templateBlocks(h).flatMap((b) => b.items).find((i) => i.id === id)?.element ?? null, { timeout: 8000 })
  return item ?? null
}

/** Opens a ribbon tab and returns its button for a command (or null). @param {Harness} h @param {string} tab @param {string} command */
export async function ribbonButton(h, tab, command) {
  await ribbonTab(h, tab)
  return h.q('cmd-button', { command })
}

/**
 * Runs a template from the Insert panel: shows the panel and clicks the template's row. Resolves with where the row
 * stood: the group's name (`favorites` for the Favorites group) and the row's place in it, counted from 0 (the
 * `toolbar` templates come first, so a template of the data's `toolbar` set has a place below their number).
 * @param {Harness} h
 * @param {string} id
 * @returns {Promise<{ group: string, index: number }>}
 */
export async function runFromInsertPanel(h, id) {
  const element = await insertItem(h, id)
  if (!element) throw new Error(`the Insert panel offers no template ${id}: ${JSON.stringify(templateBlocks(h).map((b) => `${b.key}: ${b.items.map((i) => i.id)}`))}`)
  const block = templateBlocks(h).find((b) => b.items.some((i) => i.element === element))
  const where = { group: block?.key ?? '', index: block?.items.findIndex((i) => i.element === element) ?? -1 }
  h.click(element)
  return where
}

// ---------------------------------------------------------------- the form dialog

/** The form dialog, or null. @param {Harness} h */
export const formDialog = (h) => h.q('modal', { modal: 'form' })

/**
 * Waits for the form dialog.
 * @param {Harness} h
 * @param {number} [timeout]
 */
export async function waitForm(h, timeout = 8000) {
  const dialog = await h.waitFor(() => formDialog(h), { timeout })
  await h.idle()
  return dialog ?? null
}

/**
 * What the open form shows: title, OK label and state, the fields with their control values, the note and
 * the preview.
 * @param {Harness} h
 */
export function formState(h) {
  const dialog = formDialog(h)
  if (!dialog) return null
  /** @type {Map<string, { value: string, readOnly: boolean, error: string, kind: string, element: HTMLElement, options?: string[] }>} */
  const fields = new Map()
  for (const wrapper of h.qa('form-field')) {
    const id = wrapper.dataset.field ?? ''
    const control = /** @type {HTMLInputElement | HTMLSelectElement | null} */ (wrapper.querySelector('input, select, textarea'))
    let value = ''
    let kind = ''
    /** @type {string[] | undefined} */
    let options
    if (control instanceof HTMLSelectElement) {
      value = plain(control.selectedOptions[0]?.textContent).trim()
      kind = 'select'
      options = [...control.options].map((o) => plain(o.textContent).trim())
    } else if (control instanceof HTMLInputElement && control.type === 'checkbox') {
      value = String(control.checked)
      kind = 'checkbox'
    } else if (control) {
      value = control.value
      kind = 'text'
    }
    fields.set(id, { value, kind, options, readOnly: wrapper.dataset.readonly === 'true' || (control instanceof HTMLInputElement && control.readOnly), error: wrapper.dataset.error ?? '', element: wrapper })
  }
  const ok = /** @type {HTMLButtonElement | null} */ (dialog.querySelector('[data-testid="modal-ok"]'))
  const preview = h.q('template-preview')
  const note = h.q('form-note') ?? h.q('cycle-form')
  return {
    dialog,
    title: plain(dialog.querySelector('.modal-title')?.textContent).trim(),
    okLabel: plain(ok?.textContent).trim(),
    okDisabled: ok?.disabled === true,
    fields,
    values: Object.fromEntries([...fields].map(([id, f]) => [id, f.value])),
    note: plain(note?.textContent).trim(),
    noteElement: note,
    preview: preview ? plain(preview.textContent).trim() : '',
    previewError: preview?.dataset.error ?? '',
    hasPreview: preview !== null,
  }
}

/**
 * The open form, or a thrown error (inside a `guard` that is one failed check, "the section ran to its end"): for the
 * places where the scenario has just opened a form and a missing one is the failure.
 * @param {Harness} h
 */
export function formNow(h) {
  const state = formState(h)
  if (!state) throw new Error('no form dialog is open')
  return state
}

/**
 * Sets one control of the form, the way `m4-common`'s `setField` does, then waits for the live preview.
 * @param {Harness} h
 * @param {string} field
 * @param {string} value
 */
export async function typeInField(h, field, value) {
  const wrapper = h.q('form-field', { field })
  const control = /** @type {HTMLInputElement | HTMLSelectElement | null} */ (wrapper?.querySelector('input, select, textarea'))
  if (!control) throw new Error(`typeInField: no field ${field}`)
  if (control instanceof HTMLSelectElement) {
    const option = [...control.options].find((o) => plain(o.textContent).trim() === value)
    if (!option) throw new Error(`typeInField: no option ${value} in ${field}`)
    h.select(control, option.value)
  } else {
    control.focus()
    control.value = value
    control.dispatchEvent(new Event('input', { bubbles: true }))
    control.dispatchEvent(new Event('change', { bubbles: true }))
  }
  await h.frame()
  await h.idle({ quiet: 60 })
}

/**
 * Presses a button of a dialog with a real mouse click (see the header, item 3); resolves true when the
 * button's effect arrived (`done` became true).
 * @param {Harness} h
 * @param {() => HTMLElement | null} find the button (looked up again for every try)
 * @param {() => boolean} done what the press must have done
 * @param {number} [timeout]
 * @returns {Promise<boolean>}
 */
export async function press(h, find, done, timeout = 8000) {
  for (let attempt = 0; attempt < 3; attempt++) {
    const button = find()
    if (!button) break
    await h.window.ensureFront()
    await h.nativeClick(button)
    if (await h.waitFor(done, { timeout: attempt === 0 ? timeout : 2500 })) {
      clicks.real++
      return true
    }
    h.log(`press: the real click ${attempt + 1} had no effect`)
  }
  const button = find()
  if (button) {
    h.click(button)
    clicks.dom++
    return !!(await h.waitFor(done, { timeout }))
  }
  return !!done()
}

/** OK of the form, then waits until the dialog is gone. @param {Harness} h */
export async function pressOk(h) {
  const closed = await press(h, () => h.q('modal-ok'), () => !formDialog(h))
  await h.idle()
  return closed
}

/** Cancel of the form. @param {Harness} h */
export async function pressCancel(h) {
  const closed = await press(h, () => h.q('modal-cancel'), () => !formDialog(h))
  await h.idle()
  return closed
}

// ---------------------------------------------------------------- the suggest widget and the quick pick

/**
 * The rows of Monaco's suggest widget: label, detail text, whether the row has the focus.
 * @returns {{ label: string, detail: string, text: string, focused: boolean }[]}
 */
export function suggestItems() {
  return [...document.querySelectorAll('.suggest-widget .monaco-list-row')].map((row) => ({
    label: plain(row.querySelector('.label-name')?.textContent).trim(),
    detail: plain(row.querySelector('.details-label, .signature-label')?.textContent).trim(),
    text: plain(row.textContent).trim(),
    focused: row.classList.contains('focused'),
  }))
}

/** The rows of the quick pick (label and description). @param {Harness} h */
export function pickRows(h) {
  return h.qa('quick-pick-item').map((element) => ({ element, label: plain(element.querySelector('.label')?.textContent).trim(), description: plain(element.querySelector('.description')?.textContent).trim(), detail: plain(element.querySelector('.detail')?.textContent).trim() }))
}

/**
 * The quick pick, answered by a click on the row whose label is `label`.
 * @param {Harness} h
 * @param {string} label
 */
export async function pickByLabel(h, label) {
  if (!(await h.waitFor(() => h.q('quick-pick'), { timeout: 8000 }))) throw new Error('no quick pick opened')
  await h.idle()
  const row = pickRows(h).find((r) => r.label === label)
  if (!row) throw new Error(`pickByLabel: no ${JSON.stringify(label)} in ${JSON.stringify(pickRows(h).map((r) => r.label))}`)
  h.click(row.element)
  await h.waitFor(() => !h.q('quick-pick'), { timeout: 8000 })
  await h.idle()
}

/** Closes the quick pick with a real Esc. @param {Harness} h */
export async function pickCancelled(h) {
  await h.window.ensureFront()
  await h.nativeKeys([{ key: 'Escape' }])
  await h.waitFor(() => !h.q('quick-pick'), { timeout: 8000 })
  await h.idle()
}

/**
 * The text of the lines of a golden's expected template text with every block number moved by `delta`
 * (the golden is written for `prevBlockNumber` 100).
 * @param {string} expected
 * @param {number} delta
 */
export function shiftNumbers(expected, delta) {
  return expected.replace(/^N(\d+)/gm, (_all, n) => `N${Number(n) + delta}`)
}
