<!--
  The Insert panel of the left region: what the Insert tab offers to insert, as a list grouped
  by topic. Registered by `contrib/insertPanel.ts`.

  The list is the active program's own: the templates of its effective database and machine type
  (`templates.list`), in the groups the database gives them (Program, Moves, Drilling, Tool
  change…), "Favorites" first when the database has starred templates, exactly the groups of the
  Insert tab (`templateGroups`); here every template of a group is a row, the `toolbar` ones
  first. The last group is "Cycles" with Edit Cycle…, the Insert tab's other way to put a block
  in. Labels, groups and descriptions are the database's data (AD-14): shown as text, never
  translated.

  A row runs the same command as the Insert tab's button (`insert.template:<id>`, `nc.editCycle`),
  so the form, the place the text goes and every refusal are the same. Managing the templates
  stays on the Insert tab.

  Test ids: the panel is `insert-panel`; a group is `insert-panel-group` (`data-group`: the
  group's name, `favorites`, or `cycles`); a row is `insert-panel-item` with `data-command` and,
  on a template the owner has not reviewed yet, `data-review="pending"`.
-->
<script module lang="ts">
  import { templateGroups } from '$lib/app/templateService';
  import type { TemplateDef } from '$lib/core/templates';

  /** One group of the panel: the name (data), or `''` for the favourites, and its templates. */
  export interface InsertGroup {
    key: string;
    favorites: boolean;
    items: TemplateDef[];
  }

  /**
   * The panel's groups for `list`: the Insert tab's groups (`templateGroups`: the starred
   * templates first, then one group per `group` text in order of first appearance), each with
   * all its templates in one list, the `toolbar` ones first.
   */
  export function insertGroups(list: readonly TemplateDef[], favorites: readonly string[]): InsertGroup[] {
    return templateGroups(list, favorites).map((group) => ({
      key: group.key,
      favorites: group.favorites,
      items: [...group.buttons, ...group.more],
    }));
  }
</script>

<script lang="ts">
  import { commands } from '$lib/app/registry/commands';
  import { templates } from '$lib/app/templateService';
  import { templateCommandId } from '$lib/core/templates';
  import { docs } from '$lib/stores/documents';
  import { t } from '$lib/i18n';

  /** The command of the Cycles group's row (`contrib/cycleForms.ts`). */
  const EDIT_CYCLE = 'nc.editCycle';

  const active = docs.active;
  const changed = templates.changed;
  const registry = commands.changed;

  // The document's id is a primitive, so typing (which re-emits the document's metadata) does
  // not rebuild the groups; a profile or machine switch arrives through `templates.changed`.
  const docId = $derived($active?.id ?? null);

  const groups = $derived.by(() => {
    void $changed;
    if (docId === null) return [];
    const dialect = templates.dialectOf(docId);
    return insertGroups(templates.list(docId), dialect === null ? [] : templates.favorites(dialect));
  });

  /** Whether a command is registered; read again when the registry changes. */
  const has = $derived.by(() => {
    void $registry;
    return (id: string): boolean => commands.has(id);
  });

  function titleOf(tpl: TemplateDef): string {
    const parts = [tpl.description, tpl.review === 'pending' ? t('templates.reviewPendingShort') : undefined];
    return parts.filter(Boolean).join(' · ') || tpl.label;
  }

  function run(command: string): void {
    void commands.run(command);
  }
</script>

<div class="insert-panel" data-testid="insert-panel">
  {#if docId === null}
    <p class="hint">{t('insertPanel.noDocument')}</p>
  {:else}
    {#if groups.length === 0}
      <p class="hint">{t('templates.none')}</p>
    {/if}
    {#each groups as group (group.favorites ? '*favorites' : group.key)}
      <details class="group" open data-testid="insert-panel-group" data-group={group.favorites ? 'favorites' : group.key}>
        <summary>{group.favorites ? t('templates.favorites') : group.key}</summary>
        <ul class="items">
          {#each group.items as tpl (tpl.id)}
            <li>
              <button
                type="button"
                class="item"
                data-testid="insert-panel-item"
                data-command={templateCommandId(tpl.id)}
                data-review={tpl.review}
                title={titleOf(tpl)}
                disabled={!has(templateCommandId(tpl.id))}
                onclick={() => run(templateCommandId(tpl.id))}
              >
                <span class="text">{tpl.label}</span>
              </button>
            </li>
          {/each}
        </ul>
      </details>
    {/each}
    {#if has(EDIT_CYCLE)}
      <details class="group" open data-testid="insert-panel-group" data-group="cycles">
        <summary>{t('cycleForm.group')}</summary>
        <ul class="items">
          <li>
            <button
              type="button"
              class="item"
              data-testid="insert-panel-item"
              data-command={EDIT_CYCLE}
              title={t('insertPanel.editCycleHint')}
              onclick={() => run(EDIT_CYCLE)}
            >
              <span class="text">{t('cycleForm.edit')}</span>
            </button>
          </li>
        </ul>
      </details>
    {/if}
  {/if}
</div>

<style>
  .insert-panel {
    padding: 6px 8px;
  }

  .hint {
    margin: 6px 2px;
    color: var(--text-muted);
    font-size: 12px;
    font-style: italic;
  }

  .group {
    margin-bottom: 4px;
  }

  summary {
    padding: 3px 2px;
    overflow: hidden;
    color: var(--text-muted);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.05em;
    text-overflow: ellipsis;
    text-transform: uppercase;
    white-space: nowrap;
    border-radius: 2px;
    cursor: pointer;
    user-select: none;
  }
  summary:hover {
    color: var(--text-main);
  }
  summary:focus-visible {
    outline: 1px solid var(--accent);
    outline-offset: -1px;
  }

  .items {
    display: flex;
    flex-direction: column;
    gap: 1px;
    margin: 0 0 0 13px;
    padding: 0;
    list-style: none;
    border-left: 1px solid var(--border-color);
  }

  .item {
    position: relative;
    display: flex;
    align-items: center;
    width: 100%;
    padding: 3px 14px 3px 6px;
    color: var(--text-main);
    font: inherit;
    font-size: 12px;
    text-align: left;
    background: transparent;
    border: 0;
    border-radius: 2px;
    cursor: pointer;
  }
  .item:hover:not(:disabled) {
    background-color: var(--surface-hover);
  }
  .item:active:not(:disabled) {
    background-color: var(--surface-active);
  }
  .item:disabled {
    color: var(--text-disabled);
    cursor: default;
  }
  /* A template the owner has not reviewed yet: the ribbon button's quiet dot; the tooltip says why. */
  .item[data-review='pending']::after {
    position: absolute;
    top: 50%;
    right: 5px;
    width: 5px;
    height: 5px;
    margin-top: -2px;
    background: var(--text-muted);
    border-radius: 50%;
    content: '';
    opacity: 0.6;
  }

  .text {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
</style>
