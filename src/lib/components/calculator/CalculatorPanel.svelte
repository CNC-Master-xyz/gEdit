<!--
  The calculator panel of the right region: the input line, the last rows of the tape, Insert,
  Replace and Open Calculator. No cards (docs/planning/calculator.md, "The two surfaces").
  Owner: Shell.
  Test ids: `calculator-panel`, `calculator-insert`, `calculator-replace`, `calculator-open-page`.
-->
<script lang="ts">
  import InputLine from './InputLine.svelte';
  import TapeList from './TapeList.svelte';
  import { calculator } from '$lib/app/calculator';
  import { calculatorLink } from '$lib/app/calculatorLink';
  import { commands } from '$lib/app/registry/commands';
  import { CALCULATOR_PAGE_ID, CALCULATOR_TEST_IDS as ids, PANEL_TAPE_ROWS } from '$lib/core/calculator/types';
  import { t } from '$lib/i18n';
  import { pages } from '$lib/stores/pages';

  const current = calculator.current;
  const page = pages.activeId;
  // With the page on show beside it, an error or a new row would be read out twice.
  const quiet = $derived($page === CALCULATOR_PAGE_ID);
</script>

<div class="calculator-panel" data-testid={ids.panel}>
  <InputLine {quiet} />
  <TapeList limit={PANEL_TAPE_ROWS} {quiet} />
  <div class="actions">
    <button type="button" data-testid={ids.insert} disabled={$current === null} onclick={() => calculatorLink.insert()}>
      {t('calculator.action.insert')}
    </button>
    <button type="button" data-testid={ids.replace} disabled={$current === null} onclick={() => calculatorLink.replace()}>
      {t('calculator.action.replace')}
    </button>
    <button type="button" data-testid={ids.openPage} onclick={() => void commands.run('calculator.open')}>
      {t('calculator.action.openPage')}
    </button>
  </div>
</div>

<style>
  .calculator-panel {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 8px;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  button {
    padding: 4px 10px;
    color: var(--text-main);
    font: inherit;
    font-size: 12px;
    background: transparent;
    border: 1px solid var(--border-color);
    border-radius: 3px;
    cursor: pointer;
  }
  button:hover:not(:disabled) {
    background-color: var(--surface-hover);
  }
  button:focus-visible {
    outline: 1px solid var(--accent-text);
    outline-offset: -1px;
  }
  button:disabled {
    color: var(--text-disabled);
    cursor: default;
  }
</style>
