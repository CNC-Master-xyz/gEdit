<!--
  The Backplot panel of the right region: the toolpath of the active program as lines.
  Registered by `contrib/backplot.ts`; the data is `app/backplot.ts`'s, the drawing and the
  picking are `core/backplot`, the gestures and the caliper `./backplotView.ts`.

  - 2D (turning: pan and zoom) or 3D (milling: rotate, pan, zoom), first by the program's
    machine type, then as the 2D/3D button sets it for the document (for the session).
  - The toggles, the caliper, Fit and the standard views are the service's state and requests
    (`app/backplot.ts`): the buttons here and the Backplot ribbon tab drive the same ones, and
    the panel follows them.
  - A click on a line puts the editor's cursor on the block whose coordinates begin that line;
    the editor's cursor line is highlighted in the plot while the plotted program is active.
  - The caliper measures between two snapped points (read-out in the plot's corner).
  - Honest about what is missing: the moves the view cannot draw, the notes of the data, and
    the "Not drawn" list (grouped by reason, a row reveals its line).

  Test ids: `backplot-panel` (root; `data-mode`, `data-status`), `backplot-canvas`,
  `backplot-mode`, `backplot-fit`, `backplot-view-top|front|side|iso`, `backplot-rapids`,
  `backplot-points`, `backplot-vectors`, `backplot-caliper`, `backplot-refresh` (`data-stale`),
  `backplot-channel`, `backplot-status` (`data-status`), `backplot-measure`,
  `backplot-notdrawn` (`data-count`), `backplot-notdrawn-row` (`data-line`, `data-reason`).
-->
<script module lang="ts">
  /** Rows shown per reason in the "Not drawn" list; the rest is a count. */
  const ROW_LIMIT = 200;
</script>

<script lang="ts">
  import { untrack } from 'svelte';
  import { get } from 'svelte/store';
  import ArrowUpRight from '@lucide/svelte/icons/arrow-up-right';
  import CircleDot from '@lucide/svelte/icons/circle-dot';
  import Maximize from '@lucide/svelte/icons/maximize';
  import MoveUpRight from '@lucide/svelte/icons/move-up-right';
  import RefreshCw from '@lucide/svelte/icons/refresh-cw';
  import Ruler from '@lucide/svelte/icons/ruler';
  import { backplot } from '$lib/app/backplot';
  import { effectiveTheme } from '$lib/app/theme';
  import { buildModel, resolveStyle, VEC_WRITTEN, type BackplotStyle, type ViewMode } from '$lib/core/backplot';
  import { MOTION_COLORS } from '$lib/core/nc/motion';
  import { editor } from '$lib/monaco/editorService';
  import { docs } from '$lib/stores/documents';
  import { t } from '$lib/i18n';
  import {
    BackplotView,
    defaultMode,
    hasComputedVectors,
    hasContourMoves,
    hasRotaryMoves,
    hasVectors,
    notDrawableTexts,
    notDrawnGroups,
    noteText,
    readoutLabel,
    readoutRows,
    reasonLabel,
    type ViewOptions,
  } from './backplotView';

  const st = backplot.state;
  const controls = backplot.controls;
  const prefs = backplot.prefs;
  const requested = backplot.viewRequest;
  const theme = effectiveTheme;

  let host = $state<HTMLDivElement>();
  let canvas = $state<HTMLCanvasElement>();
  /** Bumped when the view's caliper changed: the read-out reads it. */
  let viewTick = $state(0);
  let now = $state(Date.now());

  let frame = 0;
  let style: BackplotStyle | null = null;

  const view = new BackplotView({
    reveal: (line) => {
      const id = untrack(() => $st.docId);
      if (id !== null) editor.reveal(id, line);
    },
    changed: () => {
      viewTick++;
    },
    invalidate,
  });
  view.options = { rapids: get(controls).rapids, points: get(controls).points, vectors: get(controls).vectors };

  const options = $derived<ViewOptions>({ rapids: $controls.rapids, points: $controls.points, vectors: $controls.vectors });
  const caliperOn = $derived($controls.caliper);

  const data = $derived($st.data);
  const docId = $derived($st.docId);
  const status = $derived($st.status);

  const mode = $derived.by<ViewMode>(() => {
    void $prefs;
    return docId !== null && data !== null ? (backplot.modeOf(docId) ?? defaultMode(data)) : '3d';
  });

  const channel = $derived.by<number | null>(() => {
    void $prefs;
    if (docId === null || data === null) return null;
    const id = docId;
    const line = untrack(() => (docs.getActiveId() === id ? (editor.cursor()?.line ?? null) : null));
    return backplot.channelOf(id, data, line);
  });

  const model = $derived(data === null ? null : buildModel(data, { mode, channel }));

  /** The scans of the data, once per data set. */
  const scan = $derived.by(() => {
    if (data === null) return { vectors: false, computed: false, written: false, rotary: false, contour: false };
    return {
      vectors: hasVectors(data),
      computed: hasComputedVectors(data),
      written: data.pt.vecSource.some((source) => source === VEC_WRITTEN),
      rotary: hasRotaryMoves(data),
      contour: hasContourMoves(data),
    };
  });

  const notes = $derived.by(() => {
    if (data === null || model === null) return [] as { id: string; text: string }[];
    const out = notDrawableTexts(model).map((text, i) => ({ id: `view-${i}`, text }));
    if (scan.rotary) out.push({ id: 'rotary', text: t('backplot.rotaryMoves') });
    if (scan.contour) out.push({ id: 'contour', text: t('backplot.contourMoves') });
    for (const note of data.notes) out.push({ id: `note-${note}`, text: noteText(note) });
    if (options.vectors && scan.computed) out.push({ id: 'computed-vectors', text: t('backplot.computedVectors') });
    if (options.vectors && scan.written) out.push({ id: 'written-vectors', text: t('backplot.writtenVectors') });
    return out;
  });

  const groups = $derived(data === null ? [] : notDrawnGroups(data.notDrawn));

  const reading = $derived.by(() => {
    void viewTick;
    if (!caliperOn || model === null) return null;
    const m = view.measurement();
    return m === null ? null : { rows: readoutRows(m), machineType: model.machineType, unknownUnit: m.units === null };
  });

  /** The caliper has its first point and waits for the second. */
  const awaitingSecond = $derived.by(() => {
    void viewTick;
    return caliperOn && view.caliperA !== null && view.caliperB === null;
  });

  const elapsed = $derived(
    status === 'computing' && $st.computingSince !== null ? Math.max(0, Math.floor((now - $st.computingSince) / 1000)) : 0,
  );

  const statusText = $derived.by(() => {
    switch (status) {
      case 'computing':
        return elapsed >= 1 ? t('backplot.status.computingFor', { seconds: elapsed }) : t('backplot.status.computing');
      case 'refused':
        return t('backplot.status.refused', { reason: $st.error ?? '' });
      case 'stale':
        return t('backplot.status.stale');
      case 'ready':
        return model === null || model.drawCount === 0
          ? t('backplot.status.empty')
          : t('backplot.status.drawn', { count: model.drawCount });
      default:
        return t('backplot.status.idle');
    }
  });

  // The model on show: a new document, view mode or channel fits afresh; the same program
  // after an edit keeps the camera.
  let shownKey = '';
  $effect(() => {
    const next = model;
    const key = `${docId ?? ''}|${mode}|${channel ?? 'all'}`;
    untrack(() => {
      const refit = key !== shownKey;
      shownKey = key;
      if (refit) {
        const id = docId;
        view.setCursorLine(id !== null && docs.getActiveId() === id ? (editor.cursor()?.line ?? null) : null);
      }
      view.setModel(next, refit);
    });
  });

  // The toggles and the caliper as the service has them (the buttons here, the ribbon tab).
  $effect(() => {
    view.setOptions(options);
  });
  $effect(() => {
    const on = caliperOn;
    untrack(() => {
      if (view.caliperOn !== on) view.setCaliper(on);
    });
  });

  // Fit and the standard views asked for by the ribbon tab: each request runs once, and one made
  // before this panel was built is not replayed.
  let handledRequest = untrack(() => get(requested)?.seq ?? 0);
  $effect(() => {
    const request = $requested;
    if (request === null || request.seq === handledRequest) return;
    handledRequest = request.seq;
    untrack(() => (request.view === 'fit' ? view.fit() : view.standardView(request.view)));
  });

  // The editor's cursor line in the plotted program → the highlight.
  $effect(() =>
    editor.onDidChangeCursor((info) => {
      const id = untrack(() => $st.docId);
      view.setCursorLine(id !== null && docs.getActiveId() === id ? info.line : null);
    }),
  );

  // The colours are CSS variables of the theme: read again after a theme change.
  $effect(() => {
    void $theme;
    style = null;
    invalidate();
  });

  // The elapsed seconds while computing.
  $effect(() => {
    if (status !== 'computing') return;
    now = Date.now();
    const handle = setInterval(() => (now = Date.now()), 500);
    return () => clearInterval(handle);
  });

  // The canvas follows the size of its box.
  $effect(() => {
    const box = host;
    if (box === undefined || typeof ResizeObserver === 'undefined') return;
    const observer = new ResizeObserver(() => {
      const rect = box.getBoundingClientRect();
      view.resize(Math.floor(rect.width), Math.floor(rect.height));
    });
    observer.observe(box);
    return () => observer.disconnect();
  });

  // The wheel needs a listener that may cancel the page's scroll.
  $effect(() => {
    const el = canvas;
    if (el === undefined) return;
    const onWheel = (event: WheelEvent): void => {
      event.preventDefault();
      const [x, y] = local(event);
      const scale = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? 400 : 1;
      view.wheel(x, y, event.deltaY * scale);
    };
    el.addEventListener('wheel', onWheel, { passive: false });
    // A canvas that comes back (after an empty state) has lost its picture.
    invalidate();
    return () => el.removeEventListener('wheel', onWheel);
  });

  $effect(() => () => {
    if (frame !== 0 && typeof cancelAnimationFrame === 'function') cancelAnimationFrame(frame);
    if (hoverFrame !== 0 && typeof cancelAnimationFrame === 'function') cancelAnimationFrame(hoverFrame);
    frame = 0;
    hoverFrame = 0;
  });

  function invalidate(): void {
    if (frame !== 0 || typeof requestAnimationFrame !== 'function') return;
    frame = requestAnimationFrame(() => {
      frame = 0;
      paint();
    });
  }

  function readStyle(el: Element): BackplotStyle {
    const computed = getComputedStyle(el);
    const v = (name: string): string => computed.getPropertyValue(name).trim();
    const motion = MOTION_COLORS[get(effectiveTheme)];
    return resolveStyle({
      rapid: v('--gedit-motion-rapid') || motion.rapid,
      feed: v('--gedit-motion-linear') || motion.linear,
      arc: v('--gedit-motion-arc') || motion.arc,
      point: v('--text-main'),
      vectorToolAxis: v('--text-muted'),
      vectorWritten: v('--nc-tool'),
      vectorComputed: v('--warning'),
      highlightStart: v('--accent'),
      highlightMake: v('--warning'),
      highlightPoint: v('--accent'),
      caliper: v('--text-main'),
      centreLine: v('--text-muted'),
      axisFont: `11px ${v('--font-ui') || 'sans-serif'}`,
    });
  }

  function paint(): void {
    const el = canvas;
    if (el === undefined || view.width <= 0 || view.height <= 0) return;
    const ctx = el.getContext('2d');
    if (ctx === null) return;
    const dpr = typeof window !== 'undefined' && window.devicePixelRatio > 0 ? window.devicePixelRatio : 1;
    const w = Math.max(1, Math.round(view.width * dpr));
    const h = Math.max(1, Math.round(view.height * dpr));
    if (el.width !== w) el.width = w;
    if (el.height !== h) el.height = h;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    style ??= readStyle(el);
    view.render(ctx, style);
  }

  function local(event: MouseEvent): [number, number] {
    const rect = (canvas as HTMLCanvasElement).getBoundingClientRect();
    return [event.clientX - rect.left, event.clientY - rect.top];
  }

  // The caliper's snap marker, at most once a frame.
  let hoverFrame = 0;
  let hoverPoint: [number, number] | null = null;
  function queueHover(x: number, y: number): void {
    if (!caliperOn || typeof requestAnimationFrame !== 'function') return;
    hoverPoint = [x, y];
    if (hoverFrame !== 0) return;
    hoverFrame = requestAnimationFrame(() => {
      hoverFrame = 0;
      if (hoverPoint !== null) view.hoverAt(hoverPoint[0], hoverPoint[1]);
    });
  }

  function onPointerDown(event: PointerEvent): void {
    if (event.button === 1) event.preventDefault();
    const [x, y] = local(event);
    canvas?.setPointerCapture?.(event.pointerId);
    view.pointerDown(x, y, event.button, event.shiftKey);
  }

  function onPointerMove(event: PointerEvent): void {
    const [x, y] = local(event);
    if (!view.pointerMove(x, y)) queueHover(x, y);
  }

  function onPointerUp(event: PointerEvent): void {
    const [x, y] = local(event);
    if (canvas?.hasPointerCapture?.(event.pointerId)) canvas.releasePointerCapture(event.pointerId);
    view.pointerUp(x, y);
  }

  function setOption(patch: Partial<ViewOptions>): void {
    backplot.setControls(patch);
  }

  function setChannel(value: string): void {
    if (docId === null) return;
    const index = Number(value);
    backplot.setChannel(docId, index < 0 ? null : index);
  }

  function goTo(line: number): void {
    if (docId !== null) editor.reveal(docId, line);
  }
</script>

<div class="backplot" data-testid="backplot-panel" data-mode={mode} data-status={$st.empty ?? status}>
  {#if $st.empty !== null}
    <p class="hint" data-testid="backplot-status" data-status="empty">
      {$st.empty === 'not-nc' ? t('backplot.notNc') : t('backplot.noDocument')}
    </p>
  {:else}
    <div class="toolbar" role="toolbar" aria-label={t('backplot.toolbar.label')}>
      <button
        type="button"
        class="tool text"
        data-testid="backplot-mode"
        data-mode={mode}
        aria-pressed={mode === '3d'}
        title={mode === '2d' ? t('backplot.toolbar.to3d') : t('backplot.toolbar.to2d')}
        aria-label={mode === '2d' ? t('backplot.toolbar.to3d') : t('backplot.toolbar.to2d')}
        disabled={data === null}
        onclick={() => backplot.toggleMode()}
      >{mode === '2d' ? t('backplot.toolbar.mode2d') : t('backplot.toolbar.mode3d')}</button>
      <button
        type="button"
        class="tool"
        data-testid="backplot-fit"
        title={t('backplot.toolbar.fit')}
        aria-label={t('backplot.toolbar.fit')}
        disabled={model === null}
        onclick={() => backplot.requestView('fit')}
      ><Maximize size={14} /></button>
      {#if mode === '3d'}
        <span class="sep" aria-hidden="true"></span>
        <button type="button" class="tool text" data-testid="backplot-view-top" title={t('backplot.toolbar.topTitle')} aria-label={t('backplot.toolbar.topTitle')} disabled={model === null} onclick={() => backplot.requestView('top')}>{t('backplot.toolbar.top')}</button>
        <button type="button" class="tool text" data-testid="backplot-view-front" title={t('backplot.toolbar.frontTitle')} aria-label={t('backplot.toolbar.frontTitle')} disabled={model === null} onclick={() => backplot.requestView('front')}>{t('backplot.toolbar.front')}</button>
        <button type="button" class="tool text" data-testid="backplot-view-side" title={t('backplot.toolbar.sideTitle')} aria-label={t('backplot.toolbar.sideTitle')} disabled={model === null} onclick={() => backplot.requestView('side')}>{t('backplot.toolbar.side')}</button>
        <button type="button" class="tool text" data-testid="backplot-view-iso" title={t('backplot.toolbar.isoTitle')} aria-label={t('backplot.toolbar.isoTitle')} disabled={model === null} onclick={() => backplot.requestView('iso')}>{t('backplot.toolbar.iso')}</button>
      {/if}
      <span class="sep" aria-hidden="true"></span>
      <button
        type="button"
        class="tool"
        data-testid="backplot-rapids"
        aria-pressed={options.rapids}
        title={t('backplot.toolbar.rapids')}
        aria-label={t('backplot.toolbar.rapids')}
        onclick={() => setOption({ rapids: !options.rapids })}
      ><MoveUpRight size={14} /></button>
      <button
        type="button"
        class="tool"
        data-testid="backplot-points"
        aria-pressed={options.points}
        title={t('backplot.toolbar.points')}
        aria-label={t('backplot.toolbar.points')}
        onclick={() => setOption({ points: !options.points })}
      ><CircleDot size={14} /></button>
      <button
        type="button"
        class="tool"
        data-testid="backplot-vectors"
        aria-pressed={options.vectors && scan.vectors}
        title={scan.vectors ? t('backplot.toolbar.vectors') : t('backplot.toolbar.vectorsNone')}
        aria-label={scan.vectors ? t('backplot.toolbar.vectors') : t('backplot.toolbar.vectorsNone')}
        disabled={!scan.vectors}
        onclick={() => setOption({ vectors: !options.vectors })}
      ><ArrowUpRight size={14} /></button>
      <button
        type="button"
        class="tool"
        data-testid="backplot-caliper"
        aria-pressed={caliperOn}
        title={t('backplot.toolbar.caliper')}
        aria-label={t('backplot.toolbar.caliper')}
        disabled={model === null}
        onclick={() => backplot.setControls({ caliper: !caliperOn })}
      ><Ruler size={14} /></button>
      {#if data !== null && data.channels.length > 0}
        <span class="sep" aria-hidden="true"></span>
        <select
          class="channel"
          data-testid="backplot-channel"
          title={t('backplot.toolbar.channel')}
          aria-label={t('backplot.toolbar.channel')}
          value={channel === null ? '-1' : String(channel)}
          onchange={(event) => setChannel((event.currentTarget as HTMLSelectElement).value)}
        >
          {#each data.channels as name, index (index)}
            <option value={String(index)}>{name}</option>
          {/each}
          <option value="-1">{t('backplot.toolbar.channelAll')}</option>
        </select>
      {/if}
      <span class="grow"></span>
      <button
        type="button"
        class="tool"
        class:stale={status === 'stale'}
        data-testid="backplot-refresh"
        data-stale={status === 'stale' ? '1' : '0'}
        title={status === 'stale' ? t('backplot.toolbar.refreshStale') : t('backplot.toolbar.refresh')}
        aria-label={status === 'stale' ? t('backplot.toolbar.refreshStale') : t('backplot.toolbar.refresh')}
        disabled={status === 'computing'}
        onclick={() => backplot.refresh()}
      ><RefreshCw size={14} /></button>
    </div>

    <div class="plot" bind:this={host}>
      <canvas
        bind:this={canvas}
        class:caliper={caliperOn}
        data-testid="backplot-canvas"
        aria-label={t('backplot.canvas')}
        onpointerdown={onPointerDown}
        onpointermove={onPointerMove}
        onpointerup={onPointerUp}
        onpointercancel={() => view.cancelDrag()}
        onpointerleave={() => view.pointerLeave()}
        ondblclick={() => view.fit()}
        oncontextmenu={(event) => event.preventDefault()}
      ></canvas>
      {#if caliperOn}
        <div class="measure" data-testid="backplot-measure" data-complete={reading !== null ? '1' : '0'}>
          {#if reading === null}
            <span class="hint-line">{awaitingSecond ? t('backplot.measure.hintSecond') : t('backplot.measure.hintFirst')}</span>
          {:else}
            <dl>
              {#each reading.rows as row (row.key)}
                <dt>{readoutLabel(row.key, reading.machineType)}</dt>
                <dd data-key={row.key}>{row.value}</dd>
              {/each}
            </dl>
            {#if reading.unknownUnit}
              <span class="hint-line">{t('backplot.measure.unitUnknown')}</span>
            {/if}
          {/if}
        </div>
      {/if}
    </div>

    <div class="footer">
      <p class="status" class:error={status === 'refused'} data-testid="backplot-status" data-status={status}>{statusText}</p>
      {#if notes.length > 0}
        <ul class="notes">
          {#each notes as note (note.id)}
            <li data-note={note.id}>{note.text}</li>
          {/each}
        </ul>
      {/if}
      {#if data !== null && data.notDrawn.length > 0}
        <details class="notdrawn" data-testid="backplot-notdrawn" data-count={data.notDrawn.length}>
          <summary>{t('backplot.notDrawn.title', { count: data.notDrawn.length })}</summary>
          {#each groups as group (group.reason)}
            <details class="reason" data-reason={group.reason} data-count={group.count}>
              <summary><span class="label">{reasonLabel(group.reason)}</span><span class="count">{group.count}</span></summary>
              <ul class="rows">
                {#each group.rows.slice(0, ROW_LIMIT) as row, i (i)}
                  <li>
                    <button
                      type="button"
                      class="row"
                      data-testid="backplot-notdrawn-row"
                      data-line={row.line}
                      data-reason={row.reason}
                      title={t('backplot.notDrawn.rowTitle', { line: row.line })}
                      onclick={() => goTo(row.line)}
                    >
                      <span class="line">{t('backplot.notDrawn.line', { line: row.line })}</span>
                      <span class="detail">{row.detail}</span>
                    </button>
                  </li>
                {/each}
              </ul>
              {#if group.count > ROW_LIMIT}
                <p class="more">{t('backplot.notDrawn.more', { count: group.count - ROW_LIMIT })}</p>
              {/if}
            </details>
          {/each}
        </details>
      {/if}
    </div>
  {/if}
</div>

<style>
  .backplot {
    display: flex;
    flex-direction: column;
    width: 100%;
    height: 100%;
    min-height: 0;
    color: var(--text-main);
    font-size: 12px;
  }

  .hint {
    margin: 10px;
    color: var(--text-muted);
    font-style: italic;
  }

  .toolbar {
    display: flex;
    flex: 0 0 auto;
    flex-wrap: wrap;
    align-items: center;
    gap: 2px;
    padding: 4px 6px;
    border-bottom: 1px solid var(--border-color);
  }

  .tool {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 24px;
    height: 24px;
    padding: 0 4px;
    color: var(--text-main);
    font: inherit;
    font-size: 11px;
    background: transparent;
    border: 1px solid transparent;
    border-radius: 3px;
    cursor: pointer;
  }
  .tool.text {
    padding: 0 6px;
  }
  .tool:hover:not(:disabled) {
    background-color: var(--surface-hover);
    border-color: var(--surface-hover-border);
  }
  .tool[aria-pressed='true'] {
    color: var(--accent-text);
    background-color: var(--accent-soft);
    border-color: var(--accent);
  }
  .tool.stale {
    color: var(--warning);
    border-color: var(--warning);
  }
  .tool:disabled {
    color: var(--text-disabled);
    cursor: default;
  }
  .tool:focus-visible,
  .channel:focus-visible,
  .row:focus-visible,
  summary:focus-visible {
    outline: 1px solid var(--accent-text);
    outline-offset: -1px;
  }

  .sep {
    width: 1px;
    height: 16px;
    margin: 0 4px;
    background: var(--border-color);
  }

  .grow {
    flex: 1 1 auto;
  }

  .channel {
    height: 24px;
    max-width: 140px;
    color: var(--text-main);
    font: inherit;
    font-size: 11px;
    background: var(--bg-panel);
    border: 1px solid var(--border-color);
    border-radius: 3px;
  }

  .plot {
    position: relative;
    flex: 1 1 auto;
    min-height: 80px;
    overflow: hidden;
    background: var(--bg-app);
  }

  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    cursor: grab;
    touch-action: none;
  }
  canvas:active {
    cursor: grabbing;
  }
  canvas.caliper {
    cursor: crosshair;
  }

  .measure {
    position: absolute;
    top: 6px;
    right: 6px;
    max-width: 60%;
    padding: 6px 8px;
    font-size: 12px;
    background: var(--bg-panel);
    border: 1px solid var(--border-color);
    border-radius: 3px;
    opacity: 0.95;
    pointer-events: none;
  }
  .measure dl {
    display: grid;
    grid-template-columns: auto auto;
    gap: 2px 10px;
    margin: 0;
  }
  .measure dt {
    color: var(--text-muted);
  }
  .measure dd {
    margin: 0;
    font-family: var(--font-mono);
    text-align: right;
  }
  .hint-line {
    display: block;
    color: var(--text-muted);
    font-style: italic;
  }

  .footer {
    flex: 0 1 auto;
    max-height: 40%;
    padding: 4px 8px 6px;
    overflow: auto;
    border-top: 1px solid var(--border-color);
  }

  .status {
    margin: 2px 0;
    color: var(--text-muted);
  }
  .status.error {
    color: var(--danger-text);
  }

  .notes {
    margin: 4px 0;
    padding-left: 16px;
    color: var(--text-muted);
  }

  summary {
    padding: 2px 0;
    cursor: pointer;
    user-select: none;
  }
  .notdrawn > summary {
    font-weight: 600;
  }
  .reason {
    margin-left: 12px;
  }
  .reason summary {
    display: flex;
    gap: 6px;
  }
  .count {
    color: var(--text-muted);
  }

  .rows {
    display: flex;
    flex-direction: column;
    gap: 1px;
    margin: 0 0 4px 12px;
    padding: 0;
    list-style: none;
  }
  .row {
    display: flex;
    gap: 8px;
    width: 100%;
    padding: 2px 6px;
    color: inherit;
    font: inherit;
    text-align: left;
    background: transparent;
    border: 0;
    border-radius: 2px;
    cursor: pointer;
  }
  .row:hover {
    background-color: var(--surface-hover);
  }
  .line {
    flex: 0 0 auto;
    color: var(--text-muted);
    font-family: var(--font-mono);
  }
  .detail {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .more {
    margin: 0 0 4px 18px;
    color: var(--text-muted);
    font-style: italic;
  }
</style>
