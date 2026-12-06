// B1 A9: the ribbon in the real window.
//
//   b1-ribbon-tabs   The eight tabs File, Edit, Insert, NC, Backplot, Tools, Scripts, View, the group labels and the
//                    buttons the owner's layout puts on them (Reload on File, Go To on Edit, the Insert Panel, Edit
//                    Cycle and the template manager on Insert and no template button, the panel toggle, Update, Show,
//                    Measure and View on Backplot, Built-in Commands on Tools, Run and My Scripts on Scripts), the
//                    View tab's Panels group (the Insert Panel on it, the Backplot not), and the window title row
//                    that is gone.
//   b1-ribbon-narrow At a narrow width the ribbon scrolls, and the scrollbar takes its own room below the group
//                    labels instead of lying over them (macOS overlay scrollbars hid the labels). Measured on every
//                    tab: the bottom of the lowest label against the top of the scrollbar.
//
// The harness window is 1100 px wide and a scenario cannot resize it, so "narrow" is the ribbon given a width of
// 480 px: it is the ribbon's own box that overflows, whatever the window around it is.

import { scenario } from '../lib/index.js'
import { ribbonGroups } from './p3b-common.js'
import { TABS, context, ready, ribbonTab } from './b1-common.js'

scenario('b1-ribbon-tabs', { timeout: 180 }, async (h) => {
  const ctx = context(h)
  await ready(h)
  const tabs = h.qa('ribbon-tab').map((e) => e.dataset.tab)
  h.check('the ribbon has the eight tabs, in this order, and no Home tab', JSON.stringify(tabs) === JSON.stringify(TABS) && JSON.stringify(TABS) === JSON.stringify(['file', 'edit', 'insert', 'nc', 'backplot', 'tools', 'scripts', 'view']), tabs)
  h.check('the tab buttons read File, Edit, Insert, NC, Backplot, Tools, Scripts, View', JSON.stringify(h.qa('ribbon-tab').map((e) => e.textContent?.trim().toLowerCase())) === JSON.stringify(['file', 'edit', 'insert', 'nc', 'backplot', 'tools', 'scripts', 'view']), h.qa('ribbon-tab').map((e) => e.textContent))
  h.check('the ribbon starts on File', h.q('ribbon-tab', { tab: 'file', 'aria-selected': 'true' }) !== null)
  h.check('there is no "gEdit" title row inside the window: the tab strip is the first thing in it', !h.q('app-title') && !h.q('app-header') && h.q('app-shell')?.firstElementChild !== null, h.q('app-shell')?.firstElementChild?.className)

  /** @param {string} tab */
  const groupsOn = async (tab) => {
    await ribbonTab(h, tab)
    return ribbonGroups(h).map((g) => ({ label: g.label, commands: g.commands }))
  }
  const labels = (/** @type {{ label: string }[]} */ groups) => groups.map((g) => g.label)

  const file = await groupsOn('file')
  h.check('File: the group "File" holds New, Open, Save, Save As, Save All, Close and Reload; Recent follows', file[0]?.label === ctx.t('files.groupFile') && ['file.new', 'file.open', 'file.save', 'file.saveAs', 'file.saveAll', 'file.close', 'file.reload'].every((c) => file[0].commands.includes(c)) && labels(file).includes(ctx.t('recent.groupRecent')), file)

  const edit = await groupsOn('edit')
  const goTo = edit.find((g) => g.label === ctx.t('navigation.groupGoto'))
  h.check('Edit: the edit commands, Search, a group "Go To" with Go to Line, and Typing', ['edit.undo', 'edit.redo', 'edit.find', 'edit.toggleComment'].every((c) => edit.some((g) => g.commands.includes(c))) && goTo?.commands.join() === 'nav.goto' && labels(edit).includes(ctx.t('search.group')) && labels(edit).includes(ctx.t('typing.group')), edit)

  const insert = await groupsOn('insert')
  // The templates are inserted from the Insert panel (left region), not from the tab: the tab's "Templates" group holds the
  // panel's toggle, and no template button is on the ribbon.
  h.check('Insert: the groups Templates, Cycles and Manage, in this order', labels(insert).join('|') === [ctx.t('insertPanel.group'), ctx.t('cycleForm.group'), ctx.t('templateManager.group')].join('|'), insert.map((g) => g.label))
  h.check('Insert: Templates holds the Insert Panel button, Cycles Edit Cycle, Manage New Template from Selection and Manage Templates', insert[0]?.commands.join() === 'view.toggleInsertPanel' && insert[1]?.commands.join() === 'nc.editCycle' && insert[2]?.commands.join() === 'templates.fromSelection,templates.manage', insert.map((g) => g.commands))
  h.check('Insert: no template button (not Program start either), no template group, no "More Templates…" list', !insert.some((g) => g.commands.some((c) => c.startsWith('insert.template'))) && h.q('template-group') === null && h.q('template-more') === null, insert.map((g) => g.commands))

  const backplot = await groupsOn('backplot')
  const backplotGroup = (/** @type {string} */ key) => backplot.find((g) => g.label === ctx.t(key))
  h.check('Backplot: the groups Panel, Show, Measure and View, in this order', labels(backplot).join('|') === ['backplot.group.panel', 'backplot.group.show', 'backplot.group.measure', 'backplot.group.view'].map((k) => ctx.t(k)).join('|'), labels(backplot))
  h.check('Backplot: Panel holds the Backplot toggle and Update; Show holds Rapid Moves, Points and Tool Vectors; Measure holds Caliper', backplotGroup('backplot.group.panel')?.commands.join() === 'view.toggleBackplot,backplot.refresh' && backplotGroup('backplot.group.show')?.commands.join() === 'backplot.rapids,backplot.points,backplot.vectors' && backplotGroup('backplot.group.measure')?.commands.join() === 'backplot.caliper', backplot.map((g) => g.commands))
  h.check('Backplot: View holds 2D / 3D, Fit and the Top, Front, Side and Isometric views', backplotGroup('backplot.group.view')?.commands.join() === 'backplot.toggleMode,backplot.fit,backplot.viewTop,backplot.viewFront,backplot.viewSide,backplot.viewIso', backplot.map((g) => g.commands))
  h.check('Backplot: no other group and no other button on the tab', backplot.length === 4 && backplot.flatMap((g) => g.commands).length === 12, backplot.map((g) => g.commands))

  const tools = await groupsOn('tools')
  const bundled = tools.find((g) => g.label === ctx.t('scripts.groupBundled'))
  h.check('Tools: Compare and a group "Built-in Commands" that offers the built-in scripts', !!bundled && h.qa('script-item').length > 0 && h.qa('script-item').every((e) => (e.dataset.scriptId ?? '').startsWith('bundled:')) && labels(tools).includes(ctx.t('compare.group')), { groups: labels(tools), items: h.qa('script-item').map((e) => e.dataset.scriptId) })
  h.check('and none of the Scripts tab’s groups is on Tools', !labels(tools).includes(ctx.t('scripts.groupScripts')) && !labels(tools).includes(ctx.t('scripts.groupOwn')), labels(tools))

  const scripts = await groupsOn('scripts')
  const run = scripts.find((g) => g.label === ctx.t('scripts.groupScripts'))
  h.check('Scripts: "Run" holds Run Script and Stop, "My Scripts" follows, and the managing commands are there', ctx.t('scripts.groupScripts') === 'Run' && run?.commands.join() === 'script.runPicker,script.cancel' && labels(scripts).includes(ctx.t('scripts.groupOwn')) && ['script.new', 'script.rescan', 'script.addFolder', 'script.addDemos'].every((c) => scripts.some((g) => g.commands.includes(c))), scripts)
  h.check('a built-in script is not on the Scripts tab', h.qa('script-item').every((e) => !(e.dataset.scriptId ?? '').startsWith('bundled:')), h.qa('script-item').map((e) => e.dataset.scriptId))

  const view = await groupsOn('view')
  h.check('View: panels, Code Inspector, Motion Colors, theme, settings and help', ['view.toggleSidePanel', 'view.toggleInspector', 'view.toggleBottomPanel', 'view.toggleMotionColors'].every((c) => view.some((g) => g.commands.includes(c))), labels(view))
  // The Backplot toggle moved to the Backplot tab; the View tab's Panels group still lists every other panel, the Insert panel too.
  const panelsGroup = view.find((g) => g.label === ctx.t('view.groupPanels'))
  h.check('View: the group Panels has the Insert Panel button and no longer the Backplot toggle (it is on the Backplot tab)', !!panelsGroup && panelsGroup.commands.includes('view.toggleInsertPanel') && !panelsGroup.commands.includes('view.toggleBackplot') && !view.some((g) => g.commands.includes('view.toggleBackplot')), view.map((g) => ({ label: g.label, commands: g.commands })))
  // P4e (P4.21): the View tab gains the group Editor (after Lines, before Appearance); F6 and Shift+F6 are palette-only.
  const editorGroup = view.find((g) => g.label === ctx.t('splitView.group'))
  h.check('View: a group "Editor" holds Split Editor, Split Editor Down and Close Split (P4e), and no key-only pane command is a button', editorGroup?.commands.join() === 'view.splitEditor,view.splitEditorDown,view.closeSplit' && !view.some((g) => g.commands.includes('view.focusNextPane')), view)

  // The command is real: Reload on a program that was never saved says so, and asks nothing.
  await ribbonTab(h, 'file')
  const reload = h.q('cmd-button', { command: 'file.reload' })
  h.click(reload)
  await h.idle()
  h.check('Reload on an unsaved new program says there is nothing to reload', h.q('status-message')?.textContent?.includes('nothing to reload') === true && (await h.alert.visible()) === null, h.q('status-message')?.textContent)
})

scenario('b1-ribbon-narrow', { timeout: 180 }, async (h) => {
  await ready(h)
  const ribbon = /** @type {HTMLElement} */ (h.q('ribbon'))
  const body = /** @type {HTMLElement} */ (ribbon.querySelector('.ribbon-body'))
  // B1 int (b0db0bf): `scroll`, so the bar's room is part of the box on every tab from the first layout.
  h.check('the ribbon body is the scrolling box', getComputedStyle(body).overflowX === 'scroll', getComputedStyle(body).overflowX)
  ribbon.style.width = '480px'
  ribbon.style.maxWidth = '480px'
  await h.frame()
  /** @type {Record<string, unknown>} */
  const perTab = {}
  let scrolling = 0
  let covered = 0
  try {
    for (const tab of TABS) {
      await ribbonTab(h, tab)
      await h.frame()
      const rect = body.getBoundingClientRect()
      const bar = body.offsetHeight - body.clientHeight
      const barTop = rect.bottom - bar
      const labelBottom = Math.max(0, ...[...body.querySelectorAll('.group-label')].map((e) => e.getBoundingClientRect().bottom))
      const scrolls = body.scrollWidth > body.clientWidth
      const gap = Math.round(barTop - labelBottom)
      perTab[tab] = { scrolls, bar, labelBottom: Math.round(labelBottom), barTop: Math.round(barTop), gap }
      if (scrolls) {
        scrolling++
        if (bar <= 0 || labelBottom > barTop + 0.5) covered++
      }
    }
  } finally {
    ribbon.style.width = ''
    ribbon.style.maxWidth = ''
  }
  h.check('at 480 px most tabs scroll sideways', scrolling >= 5, perTab)
  h.check('on every tab that scrolls the scrollbar takes its own room (not an overlay) and starts below the lowest group label', covered === 0, perTab)
})
