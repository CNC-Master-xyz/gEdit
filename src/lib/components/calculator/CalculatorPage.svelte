<!--
  The calculator page: the cards on one side, the input line and the whole tape on the other
  (docs/planning/calculator.md, "The two surfaces"). The card list, the units switch and the card
  form are the parts of the card form; the page places them. Owner: Shell.

  The page is where the keyboard is while it is on show, and most of it is text fields, which the
  window's key handler leaves alone. The page passes the application's shortcuts on, so that
  Mod+W, F1 and Ctrl+Tab work from the input line too.
  Test ids: `calculator-page`, `calculator-clear`, `calculator-rounding` (`data-units`),
  `calculator-insert`, `calculator-replace`.
-->
<script module lang="ts">
  import { dispatchKey, isEditableTarget, type DispatchEvent, type DispatcherDeps } from '$lib/app/keys/dispatcher';

  /** The keys a text field keeps for itself with Ctrl or Cmd. */
  const EDITING_KEYS = new Set(['a', 'c', 'v', 'x', 'z', 'y']);

  /** Up to this width of the columns (both side panels open, a small window) the page is one column. */
  const ONE_COLUMN = 720;

  /**
   * The columns in the order they are seen, which is also their order in the document and with that
   * the order Tab goes through them: in one column the input line and the tape come first.
   * A width of 0 is one that is not measured yet.
   */
  export function columnOrder(width: number): readonly ('cards' | 'form' | 'tape')[] {
    return width > 0 && width <= ONE_COLUMN ? ['tape', 'cards', 'form'] : ['cards', 'form', 'tape'];
  }

  /**
   * Runs the global command of a shortcut pressed in a text field of the page, and answers its id.
   * A key without Ctrl or Cmd that is no function key is typing, and stays with the field. A key
   * pressed anywhere else is left to the window's handler.
   */
  export function pageShortcut(event: DispatchEvent & { key: string }, deps: DispatcherDeps): string | null {
    if (!isEditableTarget(event.target)) return null;
    const command = event.ctrlKey || event.metaKey;
    if (!command && !/^F\d{1,2}$/.test(event.key)) return null;
    if (command && !event.altKey && EDITING_KEYS.has(event.key.toLowerCase())) return null;
    return dispatchKey(
      {
        key: event.key,
        code: event.code,
        ctrlKey: event.ctrlKey,
        metaKey: event.metaKey,
        altKey: event.altKey,
        shiftKey: event.shiftKey,
        defaultPrevented: event.defaultPrevented,
        isComposing: event.isComposing,
        target: null,
        getModifierState: (key) => event.getModifierState?.(key) ?? false,
        preventDefault: () => event.preventDefault(),
        stopPropagation: () => event.stopPropagation(),
      },
      deps,
    );
  }
</script>

<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { get } from 'svelte/store';
  import CardForm from './CardForm.svelte';
  import CardList from './CardList.svelte';
  import InputLine from './InputLine.svelte';
  import TapeList from './TapeList.svelte';
  import UnitsSwitch from './UnitsSwitch.svelte';
  import { calculator } from '$lib/app/calculator';
  import { calculatorLink } from '$lib/app/calculatorLink';
  import { modals } from '$lib/app/modals';
  import { commands } from '$lib/app/registry/commands';
  import { CALCULATOR_TEST_IDS as ids, type CalcUnits } from '$lib/core/calculator/types';
  import { t } from '$lib/i18n';
  import { isMacPlatform } from '$lib/utils/platform';

  interface Props {
    /** The width of the columns until it is measured (for a test; the page is drawn without one). */
    width?: number;
  }

  let { width: startWidth = 0 }: Props = $props();
  let width = $state(untrack(() => startWidth));
  const order = $derived(columnOrder(width));
  const oneColumn = $derived(order[0] === 'tape');
  let columns = $state<HTMLElement | undefined>(undefined);

  // Putting the columns in another order moves them in the document, which takes the keyboard from
  // what has it (the input line, when a narrow page is opened): it gets it back.
  $effect.pre(() => {
    void oneColumn;
    const held = untrack(() => (columns?.contains(document.activeElement) ? (document.activeElement as HTMLElement) : null));
    if (held === null) return;
    void tick().then(() => {
      if (held.isConnected && document.activeElement !== held) held.focus();
    });
  });

  const tape = calculator.tape;
  const current = calculator.current;
  const rounding = calculator.rounding;

  const UNITS: readonly CalcUnits[] = ['mm', 'inch'];
  const DECIMALS = [0, 1, 2, 3, 4, 5, 6];

  function onKeyDown(event: KeyboardEvent): void {
    pageShortcut(event, {
      list: () => commands.list(),
      run: (id) => void commands.run(id),
      isEnabled: (id) => commands.isEnabled(id),
      isModalOpen: () => get(modals.isOpen),
      isMac: isMacPlatform(),
    });
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="calculator-page" data-testid={ids.page} role="region" aria-label={t('calculator.title')} onkeydown={onKeyDown}>
  <div class="columns" class:one={oneColumn} bind:this={columns} bind:clientWidth={width}>
    {#each order as column (column)}
      {#if column === 'cards'}
        <div class="column cards">
          <CardList />
        </div>
      {:else if column === 'form'}
        <div class="column form">
          <UnitsSwitch />
          <CardForm />
        </div>
      {:else}
        <div class="column tape">
          <InputLine takeFocus />
          <div class="actions">
            <button type="button" data-testid={ids.insert} disabled={$current === null} onclick={() => calculatorLink.insert()}>
              {t('calculator.action.insert')}
            </button>
            <button type="button" data-testid={ids.replace} disabled={$current === null} onclick={() => calculatorLink.replace()}>
              {t('calculator.action.replace')}
            </button>
            <button type="button" data-testid={ids.clear} disabled={$tape.length === 0} onclick={() => calculator.clear()}>
              {t('calculator.action.clear')}
            </button>
          </div>
          <fieldset class="rounding">
            <legend>{t('calculator.rounding.label')}</legend>
            {#each UNITS as units (units)}
              <label>
                {units === 'mm' ? t('calculator.rounding.mm') : t('calculator.rounding.inch')}
                <select
                  data-testid={ids.rounding}
                  data-units={units}
                  aria-label={`${t('calculator.rounding.title')} ${units === 'mm' ? t('calculator.rounding.mm') : t('calculator.rounding.inch')}`}
                  value={$rounding[units]}
                  onchange={(event) => calculator.setRounding(units, Number(event.currentTarget.value))}
                >
                  {#each DECIMALS as decimals (decimals)}
                    <option value={decimals}>{decimals}</option>
                  {/each}
                </select>
              </label>
            {/each}
          </fieldset>
          <TapeList scrollBox />
        </div>
      {/if}
    {/each}
  </div>
</div>

<style>
  .calculator-page {
    box-sizing: border-box;
    flex: 1 0 auto;
    min-height: 100%;
    padding: 12px;
  }
  .columns {
    display: grid;
    grid-template-columns: minmax(160px, 1fr) minmax(260px, 2fr) minmax(240px, 1.4fr);
    align-items: start;
    gap: 16px;
  }
  .column {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 0;
  }
  /* Beside the cards, the input line and the tape stay in view while a long
     card or the card list is scrolled. The tape scrolls in its own box, so
     this column is never taller than the page. */
  .columns:not(.one) .column.tape {
    position: sticky;
    top: 12px;
  }
  /* Narrow: one column, the input line and tape first (`columnOrder`). */
  .columns.one {
    grid-template-columns: minmax(0, 1fr);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  button,
  select {
    color: var(--text-main);
    font: inherit;
    font-size: 12px;
    border: 1px solid var(--border-color);
    border-radius: 3px;
  }
  button {
    padding: 4px 10px;
    background: transparent;
    cursor: pointer;
  }
  select {
    background-color: var(--bg-app);
  }
  button:hover:not(:disabled) {
    background-color: var(--surface-hover);
  }
  button:focus-visible,
  select:focus-visible {
    outline: 1px solid var(--accent-text);
    outline-offset: -1px;
  }
  button:disabled {
    color: var(--text-disabled);
    cursor: default;
  }
  .rounding {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 12px;
    margin: 0;
    padding: 0;
    font-size: 12px;
    color: var(--text-muted);
    border: 0;
  }
  .rounding legend {
    padding: 0;
    margin-bottom: 4px;
  }
  .rounding label {
    display: flex;
    align-items: center;
    gap: 4px;
  }
</style>
