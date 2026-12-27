<!--
  The cards in their groups, with a filter by title and group. Owner: Card form. Enter in the
  filter opens the first card found, Escape empties the filter.
  Test ids: `calculator-card-filter`, `calculator-card-list` (`data-count`), `calculator-card-item`
  (`data-card`, `data-active`).
-->
<script lang="ts">
  import { calculatorCards, type CardFormService } from '$lib/app/calculatorCards';
  import { CALCULATOR_TEST_IDS as ids } from '$lib/core/calculator/types';
  import { t } from '$lib/i18n';
  import { groupCards } from './cardView';

  interface Props {
    /** The tests pass their own. */
    service?: CardFormService;
    /** What the filter starts with. */
    filter?: string;
  }

  let { service = calculatorCards, filter = '' }: Props = $props();

  const session = $derived(service.session);
  let typed = $state<string | null>(null);
  const text = $derived(typed ?? filter);
  const groups = $derived(groupCards(service.cards.cards, text));
  const count = $derived(groups.reduce((sum, group) => sum + group.cards.length, 0));

  function onKey(event: KeyboardEvent): void {
    if (event.key === 'Enter' && !event.isComposing) {
      const first = groups[0]?.cards[0];
      if (first) service.open(first.id);
      event.preventDefault();
    } else if (event.key === 'Escape' && text !== '') {
      typed = '';
      event.preventDefault();
      event.stopPropagation();
    }
  }
</script>

<div class="card-list">
  <input
    type="text"
    class="filter"
    data-testid={ids.cardFilter}
    aria-label={t('calculatorCards.list.filter')}
    placeholder={t('calculatorCards.list.filter')}
    autocomplete="off"
    spellcheck="false"
    value={text}
    oninput={(event) => (typed = event.currentTarget.value)}
    onkeydown={onKey}
  />
  <div data-testid={ids.cardList} data-count={count} role="group" aria-label={t('calculatorCards.list.label')}>
    {#each groups as group (group.group)}
      <h3 id="calculator-cards-{group.group}">{group.title}</h3>
      <ul aria-labelledby="calculator-cards-{group.group}">
        {#each group.cards as card (card.id)}
          {@const active = $session.card?.id === card.id}
          <li>
            <button
              type="button"
              data-testid={ids.cardItem}
              data-card={card.id}
              data-active={active ? '1' : '0'}
              aria-current={active ? 'true' : undefined}
              onclick={() => service.open(card.id)}>{card.title}</button
            >
          </li>
        {/each}
      </ul>
    {/each}
    {#if count === 0}
      <p role="status">
        {service.cards.cards.length === 0 ? t('calculatorCards.list.empty') : t('calculatorCards.list.noMatch')}
      </p>
    {/if}
  </div>
</div>

<style>
  .card-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .filter {
    box-sizing: border-box;
    width: 100%;
    padding: 5px 8px;
    border: 1px solid var(--border-color);
    border-radius: 3px;
    background: var(--bg-app);
    color: var(--text-main);
    font: inherit;
    font-size: 13px;
  }

  h3 {
    margin: 10px 0 2px;
    color: var(--text-muted);
    font-size: 12px;
    font-weight: 600;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li button {
    width: 100%;
    padding: 4px 8px;
    border: 0;
    border-radius: 3px;
    background: transparent;
    color: var(--text-main);
    font: inherit;
    font-size: 13px;
    text-align: left;
    cursor: pointer;
  }

  li button:hover {
    background: var(--surface-hover);
  }

  li button[data-active='1'] {
    background: var(--accent-soft);
  }

  p {
    margin: 8px 0;
    color: var(--text-muted);
    font-size: 12px;
  }
</style>
