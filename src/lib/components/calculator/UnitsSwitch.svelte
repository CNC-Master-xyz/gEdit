<!--
  Units of the cards: those of the program at the cursor, mm or inch. Under the choices: the mark
  for an assumed unit, why it is mm without a program, and that the program is in the other units
  while the switch says otherwise. Owner: Card form.
  Test id: `calculator-units` (`data-units`, `data-choice`, `data-assumed`).
-->
<script lang="ts">
  import { calculatorCards, type CardFormService } from '$lib/app/calculatorCards';
  import { CALCULATOR_TEST_IDS as ids } from '$lib/core/calculator/types';
  import { t } from '$lib/i18n';
  import { assumedText, unitsName, unitsNote } from './cardView';

  interface Props {
    /** The tests pass their own. */
    service?: CardFormService;
  }

  let { service = calculatorCards }: Props = $props();

  const session = $derived(service.session);
  const context = $derived(service.context);
  const assumed = $derived(assumedText($session, $context));
  const note = $derived(unitsNote($session, $context));

  const choices = $derived([
    { value: 'auto' as const, label: t('calculatorCards.units.program', { units: unitsName($context.units?.value ?? 'mm') }) },
    { value: 'mm' as const, label: t('calculatorCards.units.mm') },
    { value: 'inch' as const, label: t('calculatorCards.units.inch') },
  ]);
</script>

<div
  class="units"
  data-testid={ids.units}
  data-units={$session.units}
  data-choice={$session.unitsChoice}
  data-assumed={assumed === null ? '0' : '1'}
  role="radiogroup"
  aria-label={t('calculatorCards.units.label')}
>
  <span class="name">{t('calculatorCards.units.label')}</span>
  {#each choices as choice (choice.value)}
    <label>
      <input
        type="radio"
        name="calculator-units"
        value={choice.value}
        checked={$session.unitsChoice === choice.value}
        onchange={() => service.setUnits(choice.value)}
      />
      {choice.label}
    </label>
  {/each}
  {#if assumed !== null}<span class="assumed" role="status">{assumed}</span>{/if}
  {#if note !== null}<span class="note" role="status">{note}</span>{/if}
</div>

<style>
  .units {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 12px;
    align-items: center;
    color: var(--text-main);
    font-size: 13px;
  }

  label {
    display: flex;
    gap: 4px;
    align-items: center;
    cursor: pointer;
  }

  input {
    margin: 0;
    accent-color: var(--accent);
  }

  .name,
  .note {
    color: var(--text-muted);
  }

  .assumed {
    color: var(--warning);
  }

  .note,
  .assumed {
    font-size: 12px;
  }
</style>
