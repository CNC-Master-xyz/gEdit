<!--
  Picks a row of the materials table: a button that shows the material and its value, and under it
  a filter by name and group, the list, and Edit Materials…. Owner: Materials.
  Test ids: `material-picker` (`data-value`), `material-filter`, `material-option`
  (`data-material`), `material-edit`.

  Keyboard: the filter is a combobox. Up and Down move through the list, Enter takes the row, Esc
  closes; Tab goes on to Edit Materials….
-->
<script module lang="ts">
  /** The option Up or Down goes to; the list is a ring. -1 with an empty list. */
  export function stepOption(active: number, delta: 1 | -1, count: number): number {
    if (count === 0) return -1;
    if (active < 0) return delta === 1 ? 0 : count - 1;
    return (active + delta + count) % count;
  }

  /**
   * The line under the list. That the table could not be read is said only when there is no row to
   * pick: a file of a newer gEdit is not written to, and its rows are read and listed.
   */
  export function pickerNote(
    table: { rows: readonly unknown[]; loaded: boolean; blocked: unknown },
    shown: number,
  ): 'unreadable' | 'empty' | 'noMatch' | null {
    if (table.rows.length === 0 && table.blocked !== null) return 'unreadable';
    if (!table.loaded) return null;
    if (table.rows.length === 0) return 'empty';
    return shown === 0 ? 'noMatch' : null;
  }
</script>

<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { materials } from '$lib/stores/materials';
  import { filterMaterials } from '$lib/core/calculator/materials';
  import { commands } from '$lib/app/registry/commands';
  import { CALCULATOR_TEST_IDS as ids, type MaterialRow } from '$lib/core/calculator/types';
  import { t } from '$lib/i18n';

  interface Props {
    /** The id of the row picked, or null. */
    value: string | null;
    /** Called for a row the user picks, never on mount. */
    onPick: (row: MaterialRow) => void;
    disabled?: boolean;
    /** The id of the button, so that a `<label for>` can name it. */
    id?: string;
  }

  let { value, onPick, disabled = false, id }: Props = $props();

  const table = materials.state;
  const last = materials.last;
  const uid = $props.id();

  let open = $state(false);
  let query = $state('');
  let active = $state(-1);
  let root = $state<HTMLElement | null>(null);
  let button = $state<HTMLButtonElement | null>(null);
  let input = $state<HTMLInputElement | null>(null);
  let list = $state<HTMLElement | null>(null);

  const picked = $derived(value === null ? undefined : $table.rows.find((row) => row.id === value));
  const shown = $derived(filterMaterials($table.rows, query));
  const note = $derived(pickerNote($table, shown.length));

  const optionId = (index: number): string => `${uid}-option-${index}`;
  const withUnit = (row: MaterialRow): string => `${row.kc} N/mm²`;

  onMount(() => void materials.load());

  async function scrollToActive(): Promise<void> {
    await tick();
    if (active >= 0) list?.querySelector(`#${CSS.escape(optionId(active))}`)?.scrollIntoView({ block: 'nearest' });
  }

  async function show(): Promise<void> {
    if (disabled) return;
    query = '';
    open = true;
    void materials.load();
    // Where the value is, else where the user picked last time, else the first row.
    const start = value ?? $last?.id;
    const at = shown.findIndex((row) => row.id === start);
    active = at >= 0 ? at : shown.length > 0 ? 0 : -1;
    await tick();
    input?.focus();
    void scrollToActive();
  }

  function close(refocus: boolean): void {
    open = false;
    if (refocus) button?.focus();
  }

  function choose(row: MaterialRow): void {
    materials.pick(row.id);
    close(true);
    onPick(row);
  }

  function edit(): void {
    close(true);
    void commands.run('materials.manage');
  }

  function filtered(): void {
    active = shown.length > 0 ? 0 : -1;
    void scrollToActive();
  }

  // Attached by hand: the keys must not reach the dialog or the panel around the picker.
  $effect(() => {
    const el = root;
    if (!el) return;
    const onKeyDown = (e: KeyboardEvent): void => {
      if (e.isComposing) return;
      if (!open) {
        if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
          e.preventDefault();
          e.stopPropagation();
          void show();
        }
        return;
      }
      if (e.key === 'Escape') {
        e.preventDefault();
        e.stopPropagation();
        close(true);
        return;
      }
      if (e.target !== input) return;
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        e.preventDefault();
        e.stopPropagation();
        active = stepOption(active, e.key === 'ArrowDown' ? 1 : -1, shown.length);
        void scrollToActive();
      } else if (e.key === 'Enter') {
        e.preventDefault();
        e.stopPropagation();
        const row = shown[active];
        if (row) choose(row);
      }
    };
    const onFocusOut = (e: FocusEvent): void => {
      if (open && !(e.relatedTarget instanceof Node && el.contains(e.relatedTarget))) close(false);
    };
    // The focus stays in the filter while the mouse works the popup: WebKit does not focus a
    // clicked button, so the popup would close before Edit Materials… got its click. The list
    // itself is left alone, or its scroll bar could not be dragged.
    const onMouseDown = (e: MouseEvent): void => {
      if (open && e.target !== input && e.target !== list) e.preventDefault();
    };
    el.addEventListener('keydown', onKeyDown);
    el.addEventListener('focusout', onFocusOut);
    el.addEventListener('mousedown', onMouseDown);
    return () => {
      el.removeEventListener('keydown', onKeyDown);
      el.removeEventListener('focusout', onFocusOut);
      el.removeEventListener('mousedown', onMouseDown);
    };
  });
</script>

<div class="material" bind:this={root}>
  <button
    bind:this={button}
    type="button"
    {id}
    class="trigger"
    data-testid={ids.materialPicker}
    data-value={value ?? ''}
    aria-label={t('materials.picker.button', {
      name: picked ? `${picked.name}, ${withUnit(picked)}` : t('materials.picker.none'),
    })}
    aria-haspopup="listbox"
    aria-expanded={open}
    {disabled}
    onclick={() => (open ? close(true) : void show())}
  >
    <span class="name">{picked?.name ?? t('materials.picker.none')}</span>
    {#if picked}
      {#if picked.verify}<span class="badge">{t('materials.verify')}</span>{/if}
      <span class="value">{withUnit(picked)}</span>
    {/if}
  </button>

  {#if open}
    <div class="popup">
      <input
        bind:this={input}
        type="text"
        role="combobox"
        autocomplete="off"
        spellcheck="false"
        data-testid={ids.materialFilter}
        aria-label={t('materials.picker.filter')}
        aria-expanded="true"
        aria-autocomplete="list"
        aria-controls="{uid}-list"
        aria-activedescendant={active >= 0 && active < shown.length ? optionId(active) : undefined}
        placeholder={t('materials.picker.filter')}
        bind:value={query}
        oninput={filtered}
      />
      <!-- Focusable, so that a press on its scroll bar does not count as leaving the popup. -->
      <div class="list" role="listbox" tabindex="-1" id="{uid}-list" aria-label={t('materials.picker.list')} bind:this={list}>
        {#each shown as row, i (row.id)}
          <!-- The keys are the combobox's: the option never has the focus itself. -->
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <div
            id={optionId(i)}
            class="option"
            class:active={i === active}
            role="option"
            tabindex="-1"
            aria-selected={i === active}
            data-testid={ids.materialOption}
            data-material={row.id}
            onclick={() => choose(row)}
          >
            <span class="name">{row.name}</span>
            {#if row.verify}<span class="badge">{t('materials.verify')}</span>{/if}
            <span class="group">{row.group ?? ''}</span>
            <span class="value">{withUnit(row)}</span>
          </div>
        {/each}
      </div>
      {#if note === 'unreadable'}
        <p class="empty">{t('materials.picker.unreadable')}</p>
      {:else if note === 'empty'}
        <p class="empty">{t('materials.picker.empty')}</p>
      {:else if note === 'noMatch'}
        <p class="empty">{t('materials.picker.noMatch')}</p>
      {/if}
      <p class="sr-only" role="status">{t('materials.picker.found', { count: shown.length })}</p>
      <button type="button" class="edit" data-testid={ids.materialEdit} onclick={edit}>{t('materials.edit')}</button>
    </div>
  {/if}
</div>

<style>
  .material {
    position: relative;
    min-width: 0;
    font-size: 12px;
  }

  .trigger,
  input,
  .edit {
    box-sizing: border-box;
    width: 100%;
    padding: 3px 6px;
    border: 1px solid var(--border-color);
    border-radius: 3px;
    background: var(--bg-app);
    color: var(--text-main);
    font: inherit;
  }

  .trigger {
    display: flex;
    gap: 6px;
    align-items: center;
    text-align: left;
    cursor: pointer;
  }

  .trigger:disabled {
    color: var(--text-disabled);
    cursor: default;
  }

  .popup {
    position: absolute;
    z-index: 30;
    top: 100%;
    right: 0;
    left: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 14rem;
    padding: 4px;
    border: 1px solid var(--border-color);
    border-radius: 3px;
    background: var(--bg-panel);
    box-shadow: var(--shadow-modal);
  }

  .list {
    max-height: 14rem;
    overflow-y: auto;
  }

  .option {
    display: flex;
    gap: 6px;
    align-items: center;
    padding: 3px 6px;
    border-radius: 3px;
    color: var(--text-main);
    cursor: pointer;
  }

  .option:hover {
    background: var(--surface-hover);
  }

  .option.active {
    background: var(--accent-soft);
    box-shadow: inset 2px 0 0 var(--accent);
    color: var(--text-active);
  }

  .name {
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .group,
  .badge {
    color: var(--text-muted);
    font-size: 11px;
  }

  .badge {
    padding: 0 5px;
    border: 1px solid var(--border-color);
    border-radius: 8px;
  }

  .value {
    flex: 0 0 auto;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .empty {
    margin: 0;
    padding: 3px 6px;
    color: var(--text-muted);
  }

  .edit {
    background: var(--bg-ribbon);
    cursor: pointer;
  }

  .edit:hover {
    background: var(--surface-hover);
  }

  .sr-only {
    position: absolute;
    overflow: hidden;
    clip-path: inset(50%);
    width: 1px;
    height: 1px;
    margin: 0;
    white-space: nowrap;
  }
</style>
