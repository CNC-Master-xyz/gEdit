<!--
  The open card (`calculatorCards.session`): the fields with their units, the mark that makes a
  field the result, the outputs beside them, and at each value its error, its limit flag and the
  buttons for the tape and the program. Owner: Card form.
  Test ids: `calculator-card-form` (`data-card`, `data-result`), `calculator-card-field`
  (`data-field`), `calculator-card-result-mark` (`data-field`), `calculator-card-output`
  (`data-field`), `calculator-card-error` (`data-field`, `data-reason`), `calculator-card-flag`
  (`data-field`, `data-limit`), `calculator-card-at-tool` (`data-field`), `calculator-card-keep` and
  `calculator-card-insert` (`data-field`), `calculator-card-use-state`.
-->
<script lang="ts">
  import { calculatorCards, type CardFormService } from '$lib/app/calculatorCards';
  import { calculatorLink } from '$lib/app/calculatorLink';
  import { issueMsg } from '$lib/core/calculator/issues';
  import { CALCULATOR_TEST_IDS as ids, type CalculatorLinkService } from '$lib/core/calculator/types';
  import { t } from '$lib/i18n';
  import MaterialPicker from './MaterialPicker.svelte';
  import { buildCardView, flagText, insertFromCard, unitsName, type ValueView } from './cardView';

  interface Props {
    /** The tests pass their own. */
    service?: CardFormService;
    link?: Pick<CalculatorLinkService, 'insert' | 'useState'>;
  }

  let { service = calculatorCards, link = calculatorLink }: Props = $props();

  const session = $derived(service.session);
  const context = $derived(service.context);
  const view = $derived(buildCardView($session, $context));

  const idOf = (card: string, field: string): string => `calculator-card-${card}-${field}`;

  function describedBy(id: string, value: ValueView, extra: string[] = []): string | undefined {
    const parts = [...extra];
    if (value.unit) parts.push(`${id}-unit`);
    if (value.atTool) parts.push(`${id}-at-tool`);
    if (value.error) parts.push(`${id}-error`);
    if (value.flag) parts.push(`${id}-flag`);
    return parts.length ? parts.join(' ') : undefined;
  }
</script>

{#snippet unitAndTool(id: string, value: ValueView)}
  {#if value.unit}<span class="unit" id="{id}-unit">{value.unit}</span>{/if}
  {#if value.atTool}
    <span class="at-tool" id="{id}-at-tool" data-testid={ids.cardAtTool} data-field={value.id}
      >{t('calculatorCards.form.atTool')}</span
    >
  {/if}
{/snippet}

{#snippet actions(value: ValueView, asWord: boolean)}
  <div class="actions">
    <button
      type="button"
      data-testid={ids.cardKeep}
      data-field={value.id}
      aria-label={t('calculatorCards.form.keepLabel', { label: value.label })}
      disabled={!value.hasValue}
      onclick={() => service.keep(value.id)}>{t('calculatorCards.form.keep')}</button
    >
    <button
      type="button"
      data-testid={ids.cardInsert}
      data-field={value.id}
      aria-label={asWord
        ? t('calculatorCards.form.insertWordLabel', { label: value.label })
        : t('calculatorCards.form.insertLabel', { label: value.label })}
      disabled={!value.hasValue}
      onclick={() => insertFromCard(service, link, value.id)}
      >{asWord ? t('calculatorCards.form.insertWord') : t('calculatorCards.form.insert')}</button
    >
  </div>
{/snippet}

{#snippet messages(id: string, value: ValueView)}
  {#if value.error}
    {@const message = issueMsg(value.error)}
    <p class="error" id="{id}-error" data-testid={ids.cardError} data-field={value.id} data-reason={value.error.reason}>
      {t(message.key, message.params)}
    </p>
  {/if}
  {#if value.flag}
    <p class="flag" id="{id}-flag" data-testid={ids.cardFlag} data-field={value.id} data-limit={value.flag.limit}>
      {flagText(value.flag.limit, value.flag.max, value.unit)}
    </p>
  {/if}
{/snippet}

<div class="card-form" data-testid={ids.cardForm} data-card={view?.card.id ?? ''} data-result={$session.result ?? ''}>
  {#if !view}
    <p class="muted">{t('calculatorCards.form.none')}</p>
  {:else}
    {@const card = view.card}
    <div class="head">
      <h2>{card.title}</h2>
      {#if view.takesState}
        <button type="button" data-testid={ids.cardUseState} onclick={() => link.useState()}
          >{t('calculatorCards.form.useState')}</button
        >
      {/if}
    </div>
    {#if card.note}<p class="muted">{card.note}</p>{/if}
    {#if view.noFormula}
      <p class="notice" role="status">{t('calculatorCards.form.noFormula', { units: unitsName($session.units) })}</p>
    {/if}
    {#if card.estimate}<p class="notice">{t('calculatorCards.form.estimate')}</p>{/if}

    <div class="columns">
      <div class="fields">
        {#each view.fields as item (`${card.id}.${item.id}`)}
          {@const id = idOf(card.id, item.id)}
          <div class="field" data-testid={ids.cardField} data-field={item.id}>
            <label for={item.field.kind === 'material' ? `${id}-picker` : id}>{item.label}</label>
            {#if item.field.kind === 'material'}
              <MaterialPicker
                id="{id}-picker"
                value={$session.materials[item.id] ?? null}
                onPick={(row) => service.setMaterial(item.id, row)}
              />
            {/if}
            <div class="line">
              <input
                {id}
                type="text"
                class:result={item.isResult}
                inputmode={item.field.kind === 'integer' ? 'numeric' : 'decimal'}
                autocomplete="off"
                spellcheck="false"
                aria-label={item.field.kind === 'material'
                  ? t('calculatorCards.form.materialValue', { label: item.label })
                  : undefined}
                readonly={item.isResult}
                placeholder={item.isResult ? t('calculatorCards.form.noResult') : undefined}
                value={item.text}
                aria-invalid={item.error ? 'true' : undefined}
                aria-describedby={describedBy(id, item, [
                  ...(item.isResult ? [`${id}-calculated`] : []),
                  ...(item.field.help ? [`${id}-help`] : []),
                ])}
                oninput={(event) => service.setValue(item.id, event.currentTarget.value)}
              />
              {@render unitAndTool(id, item)}
              {#if item.solvable}
                <button
                  type="button"
                  class="mark"
                  data-testid={ids.cardResultMark}
                  data-field={item.id}
                  aria-pressed={item.isResult}
                  aria-label={t('calculatorCards.form.calculate', { label: item.label })}
                  title={t('calculatorCards.form.calculate', { label: item.label })}
                  onclick={() => service.setResult(item.id)}>=</button
                >
              {/if}
              {#if item.isResult}
                <span class="calculated" id="{id}-calculated">{t('calculatorCards.form.calculated')}</span>
              {/if}
            </div>
            {#if item.field.help}<p class="muted" id="{id}-help">{item.field.help}</p>{/if}
            {@render messages(id, item)}
            {#if item.isResult}{@render actions(item, item.field.word !== undefined)}{/if}
          </div>
        {/each}
      </div>

      {#if view.outputs.length > 0}
        <div class="outputs" role="group" aria-label={t('calculatorCards.form.results')}>
          {#each view.outputs as item (`${card.id}.${item.id}`)}
            {@const id = idOf(card.id, item.id)}
            <div class="field">
              <label for={id}>{item.label}</label>
              <div class="line">
                <output {id} data-testid={ids.cardOutput} data-field={item.id} aria-describedby={describedBy(id, item)}
                  >{item.text}</output
                >
                {#if !item.hasValue}<span class="muted">{t('calculatorCards.form.noResult')}</span>{/if}
                {@render unitAndTool(id, item)}
              </div>
              {@render messages(id, item)}
              {@render actions(item, item.output.word !== undefined)}
            </div>
          {/each}
        </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .card-form {
    color: var(--text-main);
    font-size: 13px;
  }

  .head {
    display: flex;
    gap: 12px;
    align-items: center;
    justify-content: space-between;
  }

  h2 {
    margin: 0 0 6px;
    font-size: 15px;
  }

  p {
    margin: 0 0 6px;
  }

  .muted,
  .unit,
  .calculated,
  .at-tool {
    color: var(--text-muted);
    font-size: 12px;
  }

  .notice {
    color: var(--warning);
    font-size: 12px;
  }

  .columns {
    display: flex;
    flex-wrap: wrap;
    gap: 0 28px;
    align-items: flex-start;
  }

  .fields,
  .outputs {
    flex: 1 1 260px;
    max-width: 380px;
    margin-top: 8px;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-bottom: 14px;
  }

  .line {
    display: flex;
    gap: 6px;
    align-items: center;
  }

  input,
  output {
    box-sizing: border-box;
    min-width: 0;
    width: 140px;
    padding: 5px 8px;
    border: 1px solid var(--border-color);
    border-radius: 3px;
    background: var(--bg-app);
    color: var(--text-main);
    font: inherit;
  }

  /* Calculated, not typed. */
  input.result,
  output {
    min-height: 1em;
    border-style: dashed;
    background: transparent;
    font-weight: 600;
  }

  input[aria-invalid='true'] {
    border-color: var(--danger);
  }

  button {
    padding: 4px 10px;
    border: 1px solid var(--border-color);
    border-radius: 3px;
    background: var(--bg-ribbon);
    color: var(--text-main);
    font: inherit;
    font-size: 12px;
    cursor: pointer;
  }

  button:hover:not(:disabled) {
    background: var(--surface-hover);
  }

  button:disabled {
    color: var(--text-muted);
    cursor: default;
  }

  .mark[aria-pressed='true'] {
    border-color: var(--accent-text);
    background: var(--accent-soft);
    color: var(--accent-text);
  }

  .actions {
    display: flex;
    gap: 6px;
  }

  .error {
    color: var(--danger-text);
    font-size: 12px;
    margin: 0;
  }

  .flag {
    color: var(--warning);
    font-size: 12px;
    margin: 0;
  }
</style>
