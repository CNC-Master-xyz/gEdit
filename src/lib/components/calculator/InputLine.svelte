<!--
  The input line of the calculator, in the panel and on the page (docs/planning/calculator.md,
  "The input line and the tape"). Enter calculates; a line without a result stays, says why under
  itself and adds nothing to the tape. The text is the calculator's, so both surfaces show the same
  line. Owner: Shell.
  Test ids: `calculator-input`, `calculator-input-error` (`data-reason`).
-->
<script module lang="ts">
  /** Enter calculates. While an input method is composing, Enter is the input method's. */
  export function enterOnKey(
    event: { key: string; isComposing: boolean; preventDefault(): void },
    service: { enter(): unknown },
  ): void {
    if (event.key !== 'Enter' || event.isComposing) return;
    event.preventDefault();
    service.enter();
  }
</script>

<script lang="ts">
  import { onMount } from 'svelte';
  import { calculator } from '$lib/app/calculator';
  import { issueMsg } from '$lib/core/calculator/issues';
  import { CALCULATOR_TEST_IDS as ids } from '$lib/core/calculator/types';
  import { t } from '$lib/i18n';

  interface Props {
    /** Takes the keyboard when it appears (the page; the panel leaves it in the editor). */
    takeFocus?: boolean;
    /** Says nothing to a screen reader: the same line is on show elsewhere and says it there. */
    quiet?: boolean;
  }

  let { takeFocus = false, quiet = false }: Props = $props();

  const input = calculator.input;
  const error = calculator.error;
  const uid = $props.id();
  const errorId = `${uid}-error`;

  let field = $state<HTMLInputElement | undefined>(undefined);
  const message = $derived($error === null ? null : issueMsg($error));

  onMount(() => {
    if (takeFocus) field?.focus();
  });
</script>

<div class="input-line">
  <input
    type="text"
    bind:this={field}
    data-testid={ids.input}
    aria-label={t('calculator.input.label')}
    aria-invalid={$error === null ? undefined : 'true'}
    aria-describedby={$error === null ? undefined : errorId}
    placeholder={t('calculator.input.placeholder')}
    autocomplete="off"
    autocapitalize="off"
    spellcheck="false"
    value={$input}
    oninput={(event) => calculator.setInput(event.currentTarget.value)}
    onkeydown={(event) => enterOnKey(event, calculator)}
  />
  {#if $error !== null && message !== null}
    <p class="error" id={errorId} data-testid={ids.inputError} data-reason={$error.reason} role={quiet ? undefined : 'alert'}>
      {t(message.key, message.params)}
    </p>
  {/if}
</div>

<style>
  .input-line {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }
  input {
    box-sizing: border-box;
    width: 100%;
    padding: 5px 8px;
    color: var(--text-main);
    font: inherit;
    font-family: var(--font-mono, ui-monospace, monospace);
    font-size: 13px;
    background-color: var(--bg-app);
    border: 1px solid var(--border-color);
    border-radius: 3px;
  }
  input:focus-visible {
    outline: 1px solid var(--accent-text);
    outline-offset: -1px;
  }
  input[aria-invalid='true'] {
    border-color: var(--danger-text);
  }
  .error {
    margin: 0;
    font-size: 12px;
    color: var(--danger-text);
    overflow-wrap: anywhere;
  }
</style>
