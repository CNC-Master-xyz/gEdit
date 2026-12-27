<!--
  The Materials page of the settings dialog: the table of specific cutting forces the calculator
  uses (`materials.json`, stores/materials.ts). It acts on its own like the Machines page: every
  change is written at once, and the dialog's Save has nothing to do with it. Test ids of the
  build plan: `materials-page`, `material-row` (`data-material`, `data-verify`).

  Owner: Materials.
-->
<script module lang="ts">
  import { get } from 'svelte/store';
  import { rowFromDraft, type MaterialDraft } from '$lib/core/calculator/materials';
  import type { MaterialProblem, MaterialRow } from '$lib/core/calculator/types';
  import type { MaterialsStore } from '$lib/stores/materials';
  import type { NativeDialogs, StatusService } from '$lib/app/types';

  /** What the dialog around the page asks before it leaves it. */
  export interface MaterialsModel {
    hasDraft: () => boolean;
  }

  export interface MaterialsPageDeps {
    materials: MaterialsStore;
    dialogs: Pick<NativeDialogs, 'confirm'>;
    status: Pick<StatusService, 'show'>;
    t: (key: string, params?: Record<string, string | number>) => string;
  }

  /** The form that is open: a new row (`id` null) or a row that is changed. */
  export interface MaterialForm {
    id: string | null;
    values: MaterialDraft;
  }

  /** `materials[3].kc` is row 4 of the file; a problem of no row is said as it is. */
  export function problemLine(problem: MaterialProblem, deps: Pick<MaterialsPageDeps, 't'>): string {
    const index = /^materials\[(\d+)\]/.exec(problem.path)?.[1];
    return index === undefined
      ? problem.message
      : deps.t('materials.problem.line', { row: Number(index) + 1, message: problem.message });
  }

  function say(deps: MaterialsPageDeps, key: string, err: unknown): void {
    deps.status.show(deps.t(key), { error: true, detail: err instanceof Error ? err.message : String(err) });
  }

  /** True when the form's row is in the file; the page keeps the form open otherwise. */
  export async function submitMaterial(form: MaterialForm, deps: MaterialsPageDeps): Promise<boolean> {
    // An emptied group or note has to be named, or the old one would stay.
    const row = { group: undefined, note: undefined, ...rowFromDraft(form.values) };
    try {
      if (form.id === null) await deps.materials.add(row);
      else await deps.materials.update(form.id, row);
    } catch (err) {
      say(deps, 'materials.page.saveFailed', err);
      return false;
    }
    deps.status.show(deps.t(form.id === null ? 'materials.page.added' : 'materials.page.saved', { name: row.name }));
    return true;
  }

  export async function copyMaterial(row: MaterialRow, deps: MaterialsPageDeps): Promise<void> {
    try {
      const id = await deps.materials.duplicate(row.id);
      deps.status.show(deps.t('materials.page.added', { name: deps.materials.get(id)?.name ?? row.name }));
    } catch (err) {
      say(deps, 'materials.page.saveFailed', err);
    }
  }

  export async function confirmMaterial(row: MaterialRow, deps: MaterialsPageDeps): Promise<void> {
    try {
      await deps.materials.confirm(row.id);
      deps.status.show(deps.t('materials.page.confirmed', { name: row.name }));
    } catch (err) {
      say(deps, 'materials.page.saveFailed', err);
    }
  }

  export async function removeMaterial(row: MaterialRow, deps: MaterialsPageDeps): Promise<boolean> {
    const confirmed = await deps.dialogs.confirm({
      title: deps.t('materials.page.removeTitle', { name: row.name }),
      message: deps.t('materials.page.removeMessage'),
      ok: deps.t('materials.page.remove'),
      kind: 'warning',
    });
    if (!confirmed) return false;
    try {
      await deps.materials.remove(row.id);
    } catch (err) {
      say(deps, 'materials.page.saveFailed', err);
      return false;
    }
    deps.status.show(deps.t('materials.page.removed', { name: row.name }));
    return true;
  }

  export async function openMaterialsFile(deps: MaterialsPageDeps): Promise<void> {
    try {
      await deps.materials.openFile();
    } catch (err) {
      say(deps, 'materials.page.openFailed', err);
    }
  }

  /** The one way out of a file that cannot be read: it is put aside, and the message names the copy. */
  export async function startAgain(deps: MaterialsPageDeps): Promise<boolean> {
    // A newer gEdit's file is used as it is; there is nothing to put aside.
    if (get(deps.materials.info).newer) return false;
    const confirmed = await deps.dialogs.confirm({
      title: deps.t('materials.page.startAgainTitle'),
      message: deps.t('materials.page.startAgainMessage'),
      ok: deps.t('materials.page.startAgain'),
      kind: 'warning',
    });
    if (!confirmed) return false;
    let backup: string | null;
    try {
      backup = await deps.materials.startAgain();
    } catch (err) {
      say(deps, 'materials.page.saveFailed', err);
      return false;
    }
    deps.status.show(
      backup === null
        ? deps.t('materials.page.startedAgainNoCopy')
        : deps.t('materials.page.startedAgain', { name: backup }),
    );
    return true;
  }
</script>

<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { draftErrors, draftOfRow, EMPTY_DRAFT } from '$lib/core/calculator/materials';
  import { MATERIAL_GROUPS } from '$lib/core/calculator/types';
  import { materials } from '$lib/stores/materials';
  import { dialogs } from '$lib/app/dialogs';
  import { status } from '$lib/app/status';
  import { offerDraft } from './draftHook';
  import { t } from '$lib/i18n';
  import type { MaterialGroup } from '$lib/core/calculator/types';

  interface Props {
    /** The dialog around the page asks it whether a material form is open. */
    model?: MaterialsModel;
  }

  let { model }: Props = $props();

  const deps: MaterialsPageDeps = { materials, dialogs, status, t };

  const table = materials.state;
  const info = materials.info;
  const uid = $props.id();

  let form = $state<MaterialForm | null>(null);
  let formElement = $state<HTMLElement | null>(null);
  let tried = $state(false);
  let busy = $state(false);

  // The page is unmounted with the tab; what the form held is gone then, so it is not asked about.
  $effect(() => {
    const takeBack = offerDraft(model, () => form !== null);
    return takeBack;
  });

  const errors = $derived(
    form === null ? {} : draftErrors(form.values, $table.rows.filter((row) => row.id !== form?.id)),
  );
  const unchecked = $derived($table.rows.some((row) => row.verify === true));
  const editedName = $derived($table.rows.find((row) => row.id === form?.id)?.name ?? '');

  // The file as it is now: it may have been edited, imported or removed since it was last read.
  onMount(() => void materials.reload());

  /** A literal key per group, so that the key check sees each. */
  function groupLabel(group: MaterialGroup): string {
    switch (group) {
      case 'P':
        return t('materials.group.P');
      case 'M':
        return t('materials.group.M');
      case 'K':
        return t('materials.group.K');
      case 'N':
        return t('materials.group.N');
      case 'S':
        return t('materials.group.S');
      case 'H':
        return t('materials.group.H');
    }
  }

  async function open(next: MaterialForm): Promise<void> {
    form = next;
    tried = false;
    await tick();
    formElement?.querySelector('input')?.focus();
  }

  function cancel(): void {
    form = null;
    tried = false;
  }

  async function run(action: () => Promise<unknown>): Promise<void> {
    if (busy) return;
    busy = true;
    try {
      await action();
    } finally {
      busy = false;
    }
  }

  async function save(): Promise<void> {
    const current = form;
    if (current === null) return;
    tried = true;
    if (Object.keys(errors).length > 0) return;
    await run(async () => {
      if (await submitMaterial(current, deps)) cancel();
    });
  }

  /**
   * Enter and Esc belong to the form while it is open: the dialog around the page would save the
   * settings and close with a half-typed material. Attached by hand, as the Machines page does it.
   */
  $effect(() => {
    const el = formElement;
    if (!el) return;
    const onKeyDown = (e: KeyboardEvent): void => {
      if (e.key === 'Escape') {
        e.preventDefault();
        e.stopPropagation();
        cancel();
        return;
      }
      if (e.key !== 'Enter' || e.isComposing) return;
      if (e.target instanceof HTMLElement && e.target.tagName === 'BUTTON') return;
      e.preventDefault();
      e.stopPropagation();
      void save();
    };
    el.addEventListener('keydown', onKeyDown);
    return () => el.removeEventListener('keydown', onKeyDown);
  });
</script>

<div class="materials" data-testid="materials-page">
  <p class="help">{t('materials.page.intro')}</p>

  {#if !$table.loaded}
    <p class="help">{t('materials.page.loading')}</p>
  {:else}
    {#if $table.blocked !== null}
      <p class="notice" data-testid="materials-notice">
        {$info.newer ? t('materials.newer') : t('materials.page.blocked')}
      </p>
      <p class="notice detail">{$table.blocked}</p>
      <div class="actions">
        <button type="button" class="action" data-action="open-file" onclick={() => void run(() => openMaterialsFile(deps))}
          >{t('materials.page.openFile')}</button
        >
        {#if !$info.newer}
          <button type="button" class="action" data-action="start-again" onclick={() => void run(() => startAgain(deps))}
            >{t('materials.page.startAgain')}</button
          >
        {/if}
      </div>
    {/if}

    {#if $table.problems.length > 0}
      <div class="notice" data-testid="materials-notice">
        <p>{t('materials.page.brokenRows')}</p>
        <ul>
          {#each $table.problems as problem, k (k)}
            <li data-testid="material-problem">{problemLine(problem, deps)}</li>
          {/each}
        </ul>
        <button type="button" class="action" data-action="open-file" onclick={() => void run(() => openMaterialsFile(deps))}
          >{t('materials.page.openFile')}</button
        >
      </div>
    {/if}

    {#if form !== null}
      <div class="form" bind:this={formElement} data-testid="material-form" data-kind={form.id === null ? 'add' : 'edit'}>
        <h3 class="form-title">
          {form.id === null ? t('materials.page.addTitle') : t('materials.page.editTitle', { name: editedName })}
        </h3>

        <label for="{uid}-name">{t('materials.page.name')}</label>
        <input
          id="{uid}-name"
          type="text"
          autocomplete="off"
          spellcheck="false"
          data-field="name"
          aria-invalid={tried && errors.name !== undefined}
          aria-describedby="{uid}-name-help"
          bind:value={form.values.name}
        />
        <p class="help" id="{uid}-name-help" class:error={tried && errors.name !== undefined}>
          {tried && errors.name ? t(errors.name.key, errors.name.params) : t('materials.page.nameHelp')}
        </p>

        <label for="{uid}-group">{t('materials.page.group')}</label>
        <select id="{uid}-group" data-field="group" aria-describedby="{uid}-group-help" bind:value={form.values.group}>
          <option value="">{t('materials.group.none')}</option>
          {#each MATERIAL_GROUPS as group (group)}
            <option value={group}>{groupLabel(group)}</option>
          {/each}
        </select>
        <p class="help" id="{uid}-group-help">{t('materials.page.groupHelp')}</p>

        <label for="{uid}-kc">{t('materials.page.kc')}</label>
        <input
          id="{uid}-kc"
          type="text"
          inputmode="decimal"
          autocomplete="off"
          data-field="kc"
          aria-invalid={tried && errors.kc !== undefined}
          aria-describedby="{uid}-kc-help"
          bind:value={form.values.kc}
        />
        <p class="help" id="{uid}-kc-help" class:error={tried && errors.kc !== undefined}>
          {tried && errors.kc ? t(errors.kc.key, errors.kc.params) : t('materials.page.kcHelp')}
        </p>

        <label for="{uid}-note">{t('materials.page.note')}</label>
        <input
          id="{uid}-note"
          type="text"
          autocomplete="off"
          data-field="note"
          aria-invalid={tried && errors.note !== undefined}
          aria-describedby="{uid}-note-help"
          bind:value={form.values.note}
        />
        <p class="help" id="{uid}-note-help" class:error={tried && errors.note !== undefined}>
          {tried && errors.note ? t(errors.note.key, errors.note.params) : t('materials.page.noteHelp')}
        </p>

        <div class="actions">
          <button type="button" class="action" data-action="save" disabled={busy} onclick={() => void save()}
            >{t('materials.page.save')}</button
          >
          <button type="button" class="action" data-action="cancel" onclick={cancel}>{t('materials.page.cancel')}</button>
        </div>
      </div>
    {:else if $table.blocked === null}
      <div class="actions">
        <button
          type="button"
          class="action"
          data-action="add"
          onclick={() => void open({ id: null, values: { ...EMPTY_DRAFT } })}>{t('materials.page.add')}</button
        >
        <button type="button" class="action" data-action="open-file" onclick={() => void run(() => openMaterialsFile(deps))}
          >{t('materials.page.openFile')}</button
        >
      </div>
    {/if}

    {#if $table.rows.length > 0}
      {#if unchecked}
        <p class="help">{t('materials.page.verifyHelp')}</p>
      {/if}
      <table>
        <thead>
          <tr>
            <th scope="col">{t('materials.page.name')}</th>
            <th scope="col">{t('materials.page.group')}</th>
            <th scope="col" class="number">{t('materials.page.kc')}</th>
            <th scope="col">{t('materials.page.note')}</th>
            <th scope="col">{t('materials.page.actions')}</th>
          </tr>
        </thead>
        <tbody>
          {#each $table.rows as row (row.id)}
            <tr data-testid="material-row" data-material={row.id} data-verify={row.verify === true ? 'true' : undefined}>
              <th scope="row">
                {row.name}
                {#if row.verify}<span class="badge">{t('materials.verify')}</span>{/if}
              </th>
              <td>{row.group ?? ''}</td>
              <td class="number">{row.kc}</td>
              <td class="note">{row.note ?? ''}</td>
              <td>
                {#if $table.blocked === null}
                  <div class="actions">
                    {#if row.verify}
                      <button
                        type="button"
                        class="action"
                        data-action="confirm"
                        aria-label={t('materials.page.actionFor', { action: t('materials.page.confirm'), name: row.name })}
                        onclick={() => void run(() => confirmMaterial(row, deps))}>{t('materials.page.confirm')}</button
                      >
                    {/if}
                    <button
                      type="button"
                      class="action"
                      data-action="edit"
                      disabled={form !== null}
                      aria-label={t('materials.page.actionFor', { action: t('materials.page.edit'), name: row.name })}
                      onclick={() => void open({ id: row.id, values: draftOfRow(row) })}>{t('materials.page.edit')}</button
                    >
                    <button
                      type="button"
                      class="action"
                      data-action="copy"
                      aria-label={t('materials.page.actionFor', { action: t('materials.page.copy'), name: row.name })}
                      onclick={() => void run(() => copyMaterial(row, deps))}>{t('materials.page.copy')}</button
                    >
                    <button
                      type="button"
                      class="action"
                      data-action="remove"
                      disabled={form !== null && form.id === row.id}
                      aria-label={t('materials.page.actionFor', { action: t('materials.page.remove'), name: row.name })}
                      onclick={() => void run(() => removeMaterial(row, deps))}>{t('materials.page.remove')}</button
                    >
                  </div>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
      {#if unchecked && $info.source !== null}
        <p class="help" data-testid="materials-source">{t('materials.page.source', { source: $info.source })}</p>
      {/if}
    {:else if $table.blocked === null}
      <p class="help">{t('materials.page.empty')}</p>
    {/if}
  {/if}
</div>

<style>
  .materials {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
  }

  .help {
    margin: 0;
    color: var(--text-muted);
    font-size: 12px;
  }

  .help.error {
    color: var(--danger-text);
  }

  .notice {
    margin: 0;
    padding: 6px 8px;
    border: 1px solid var(--border-color);
    border-radius: 3px;
    background: var(--bg-app);
    color: var(--danger-text);
    font-size: 12px;
  }

  .notice p,
  .notice ul {
    margin: 0 0 4px;
  }

  .detail {
    overflow-wrap: anywhere;
  }

  .form {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 8px;
    border: 1px solid var(--border-color);
    border-radius: 3px;
    font-size: 12px;
  }

  .form-title {
    margin: 0 0 4px;
    font-size: 13px;
    font-weight: 600;
  }

  input,
  select {
    max-width: 28rem;
    padding: 3px 6px;
    border: 1px solid var(--border-color);
    border-radius: 3px;
    background: var(--bg-app);
    color: var(--text-main);
    font: inherit;
  }

  input[aria-invalid='true'] {
    border-color: var(--danger-text);
  }

  table {
    width: 100%;
    border-collapse: collapse;
    color: var(--text-main);
    font-size: 12px;
  }

  th,
  td {
    padding: 4px 6px;
    border-bottom: 1px solid var(--border-color);
    text-align: left;
    vertical-align: top;
    font-weight: 400;
  }

  thead th {
    color: var(--text-muted);
    font-weight: 600;
  }

  .number {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }

  .note {
    color: var(--text-muted);
    overflow-wrap: anywhere;
  }

  .badge {
    padding: 0 5px;
    border: 1px solid var(--border-color);
    border-radius: 8px;
    color: var(--text-muted);
    font-size: 11px;
    white-space: nowrap;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    align-items: center;
  }

  /* A row's buttons stay on one line; the note beside them wraps instead. */
  td .actions {
    flex-wrap: nowrap;
  }

  .action {
    padding: 3px 8px;
    border: 1px solid var(--border-color);
    border-radius: 3px;
    background: var(--bg-ribbon);
    color: var(--text-main);
    font: inherit;
    font-size: 12px;
    white-space: nowrap;
    cursor: pointer;
  }

  .action:hover:not(:disabled) {
    background: var(--surface-hover);
  }

  .action:disabled {
    color: var(--text-disabled);
    cursor: default;
  }
</style>
