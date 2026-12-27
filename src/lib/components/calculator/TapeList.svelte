<!--
  The tape (docs/planning/calculator.md, "The input line and the tape"): a row per value with its
  name, the value and where it came from, oldest first. A click on a value makes it the one Insert
  and Replace write. A row from a document that is still open is a link to its line; a word that
  was sent and not taken says why. Owner: Shell.
  Test ids: `calculator-tape` (`data-count`), `calculator-tape-row` (`data-id`, `data-type`,
  `data-name`, `data-value`, `data-reason`, `data-current`), `calculator-tape-link` (`data-line`).
-->
<script module lang="ts">
  import { roundDecimal } from '$lib/core/calculator/decimal';
  import type { ProgramValue, TapeRow, TapeSource, TapeValueRow } from '$lib/core/calculator/types';
  import { t } from '$lib/i18n';

  /**
   * The value as the row shows it. A card result with decimals of its own shows them, as it will
   * be written; everything else is shown as calculated.
   */
  export function shownValue(row: TapeValueRow): string {
    return row.source.kind === 'card' && row.decimals !== undefined ? roundDecimal(row.value, row.decimals) : row.value;
  }

  /** How a value of the program was read: "X50, in increments, 0.05 mm". */
  export function readingText(program: ProgramValue): string {
    const value = program.unit === null ? program.value : `${program.value} ${program.unit}`;
    const written = program.written;
    const parts = [
      program.reading === 'increments'
        ? t('calculator.tape.increments', { written, value })
        : program.reading === 'scaled'
          ? t('calculator.tape.scaled', { written, value, step: program.step ?? '' })
          : t('calculator.tape.asWritten', { written }),
    ];
    if (program.diameter) parts.push(t('calculator.tape.diameter'));
    if (program.incremental) parts.push(t('calculator.tape.incremental'));
    return parts.join(', ');
  }

  /**
   * Where a row came from. `line` is set while the row's line can be gone to: `lines` is
   * `CalculatorLinkService.lines`, which follows the line and loses it with its document.
   */
  export function sourceOf(source: TapeSource, lines: ReadonlyMap<string, number>): { text: string; line: number | null } {
    if (source.kind === 'typed') return { text: source.text, line: null };
    if (source.kind === 'card') {
      const same = source.title === source.label;
      return { text: same ? source.title : t('calculator.tape.card', { card: source.title, field: source.label }), line: null };
    }
    const now = source.linkId === null ? undefined : lines.get(source.linkId);
    return { text: t('calculator.tape.line', { title: source.title, line: now ?? source.line }), line: now ?? null };
  }

  /**
   * Brings the newest row, the last one, into view. A tape with a scroll box of its own scrolls
   * that box and nothing else: `scrollIntoView` also scrolls everything around it, which on the
   * page takes the input line and Insert out of view.
   */
  export function showNewest(
    list: { scrollTop: number; scrollHeight: number; lastElementChild: { scrollIntoView?(o: ScrollIntoViewOptions): void } | null },
    scrollBox: boolean,
  ): void {
    if (scrollBox) list.scrollTop = list.scrollHeight;
    else list.lastElementChild?.scrollIntoView?.({ block: 'nearest' });
  }

  /** The rows on show: the last `limit`, or all of them. */
  export function lastRows(rows: readonly TapeRow[], limit: number | undefined): readonly TapeRow[] {
    return limit === undefined ? rows : rows.slice(Math.max(rows.length - limit, 0));
  }
</script>

<script lang="ts">
  import { calculator } from '$lib/app/calculator';
  import { calculatorLink } from '$lib/app/calculatorLink';
  import { issueMsg } from '$lib/core/calculator/issues';
  import { CALCULATOR_TEST_IDS as ids } from '$lib/core/calculator/types';

  interface Props {
    /** Shows the last rows only (the panel); absent: all of them. */
    limit?: number;
    /** Gives the rows a scroll box of their own (the page, where the tape is all there). */
    scrollBox?: boolean;
    /** Does not announce new rows: the same tape is on show elsewhere and announces them there. */
    quiet?: boolean;
  }

  let { limit, scrollBox = false, quiet = false }: Props = $props();

  const tape = calculator.tape;
  const current = calculator.current;
  const lines = calculatorLink.lines;
  const rows = $derived(lastRows($tape, limit));

  let list = $state<HTMLElement | undefined>(undefined);
  const newest = $derived(rows.at(-1)?.id);

  // A new row is at the end: bring it into view where the tape is longer than its place.
  $effect(() => {
    if (newest !== undefined && list !== undefined) showNewest(list, scrollBox);
  });
</script>

<div class="tape" data-testid={ids.tape} data-count={rows.length} role="group" aria-label={t('calculator.tape.label')}>
  {#if rows.length === 0}
    <p class="empty">{t('calculator.tape.empty')}</p>
  {/if}
  <ul bind:this={list} class:scroll={scrollBox} aria-live={quiet ? 'off' : 'polite'} aria-relevant="additions">
    {#each rows as row (row.id)}
      {@const source = sourceOf(row.source, $lines)}
      {@const isCurrent = row.type === 'value' && $current?.id === row.id}
      <li
        class:current={isCurrent}
        data-testid={ids.tapeRow}
        data-id={row.id}
        data-type={row.type}
        data-name={row.type === 'value' ? row.name : undefined}
        data-value={row.type === 'value' ? row.value : undefined}
        data-reason={row.type === 'note' ? row.issue.reason : undefined}
        data-current={row.type === 'value' ? (isCurrent ? '1' : '0') : undefined}
      >
        {#if row.type === 'value'}
          <button
            type="button"
            class="pick"
            aria-pressed={isCurrent}
            title={t('calculator.tape.pick')}
            onclick={() => calculator.select(row.id)}
          >
            <span class="name">{row.name}</span>
            <span class="value">{shownValue(row)}</span>
            {#if row.unit !== null}<span class="unit">{row.unit}</span>{/if}
          </button>
        {:else}
          {@const why = issueMsg(row.issue)}
          <p class="note">{t(why.key, why.params)}</p>
        {/if}
        <div class="source">
          {#if source.line !== null}
            <button
              type="button"
              class="link"
              data-testid={ids.tapeLink}
              data-line={source.line}
              title={t('calculator.tape.goTo')}
              onclick={() => calculatorLink.goTo(row)}
            >{source.text}</button>
          {:else}
            <span>{source.text}</span>
          {/if}
          {#if row.type === 'value' && row.source.kind === 'document' && row.source.program}
            <span class="reading">{readingText(row.source.program)}</span>
          {/if}
        </div>
      </li>
    {/each}
  </ul>
</div>

<style>
  .tape {
    min-width: 0;
    font-size: 12px;
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  ul.scroll {
    max-height: 45vh;
    overflow-y: auto;
    overscroll-behavior: contain;
  }
  li {
    padding: 4px 0;
    border-bottom: 1px solid var(--border-color);
    border-left: 2px solid transparent;
  }
  li.current {
    border-left-color: var(--accent);
  }
  .empty {
    margin: 0;
    color: var(--text-muted);
  }
  .pick {
    display: flex;
    align-items: baseline;
    gap: 8px;
    width: 100%;
    padding: 1px 6px;
    color: var(--text-main);
    font: inherit;
    text-align: left;
    background: transparent;
    border: 0;
    border-radius: 2px;
    cursor: pointer;
  }
  .pick:hover {
    background-color: var(--surface-hover);
  }
  .name {
    flex: 0 0 auto;
    min-width: 3ch;
    color: var(--text-muted);
  }
  .value {
    flex: 1 1 auto;
    min-width: 0;
    font-family: var(--font-mono, ui-monospace, monospace);
    font-size: 13px;
    text-align: right;
    overflow-wrap: anywhere;
  }
  .unit {
    flex: 0 0 auto;
    color: var(--text-muted);
  }
  .note {
    margin: 0;
    padding: 1px 6px;
    overflow-wrap: anywhere;
  }
  .source {
    display: flex;
    flex-wrap: wrap;
    gap: 0 8px;
    padding: 0 6px;
    font-size: 11px;
    color: var(--text-muted);
    overflow-wrap: anywhere;
  }
  .link {
    padding: 0;
    color: var(--accent-text);
    font: inherit;
    text-align: left;
    text-decoration: underline;
    background: transparent;
    border: 0;
    cursor: pointer;
  }
  .pick:focus-visible,
  .link:focus-visible {
    outline: 1px solid var(--accent-text);
    outline-offset: -1px;
  }
</style>
