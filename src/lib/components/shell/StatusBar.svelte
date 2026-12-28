<!--
  The status bar (plan §5 WP1.5, §7.9). Owner: WP1.5.

  One item belongs to the shell itself and is rendered here: the single status message
  (`data-item="message"`), because `status.current` is shell state and no contribution
  provides it. Everything else - the file name (WP1.6's `contrib/files.ts`), profile,
  encoding, EOL and the cursor (WP1.2) - is a registered status item, sorted by the
  registry (left first, then `order`, then registration).

  I2: the file name used to be hard-coded here as well as registered by `contrib/files.ts`,
  which put two `data-item="file"` elements in the DOM. §7.9 allows one element per
  `data-item`, so the registered one won and this renders only the message.

  The message sits after the registered left items so that a transient message never
  shifts a stable item.
-->
<script lang="ts">
  import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
  import { status } from '$lib/app/status';
  import { statusItems } from '$lib/app/registry/statusItems';
  import { t } from '$lib/i18n';

  const items = statusItems.items;
  const message = status.current;

  const left = $derived($items.filter((item) => item.side === 'left'));
  const right = $derived($items.filter((item) => item.side === 'right'));
</script>

<div class="status-bar" data-testid="status-bar" aria-label={t('shell.statusBar')}>
  <div class="side">
    {#each left as item (item.id)}
      {@const Item = item.component}
      <Item />
    {/each}
    <!-- The wrapper is transparent to the layout, so the inner span is the flex item. -->
    <span class="message-slot" data-testid="status-item" data-item="message">
      {#if $message}
        <span
          class="message"
          class:error={$message.error}
          class:warning={$message.warning}
          role={$message.error ? 'alert' : 'status'}
          title={$message.detail ?? $message.text}
          data-testid="status-message"
          data-error={$message.error ? '1' : '0'}
          data-warning={$message.warning ? '1' : '0'}>{#if $message.warning}<span class="message-icon" role="img" aria-label={t('shell.warning')}
              ><TriangleAlert size={12} /></span
            >{/if}{$message.text}</span
        >
        {#if $message.action}
          {@const action = $message.action}
          <button
            type="button"
            class="message-action"
            data-testid="status-message-action"
            onclick={() => {
              // Read the action before the message is cleared: `action` follows the message, and once the
              // message is gone reading it throws, so the button would clear the bar and do nothing.
              const run = action.run;
              status.clear();
              run();
            }}>{action.label}</button
          >
        {/if}
      {/if}
    </span>
  </div>
  <div class="side right">
    {#each right as item (item.id)}
      {@const Item = item.component}
      <Item />
    {/each}
  </div>
</div>

<style>
  .status-bar {
    display: flex;
    flex: 0 0 auto;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    box-sizing: border-box;
    height: 24px;
    padding: 0 12px;
    color: var(--status-text);
    font-size: 11px;
    background-color: var(--status-bg);
    /* The one orange on the bar: a line along its top edge (the bar itself is slate). */
    border-top: 2px solid var(--accent);
  }

  .side {
    display: flex;
    flex: 1 1 auto;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }
  .side.right {
    flex: 0 0 auto;
    gap: 16px;
  }

  .message-slot {
    display: contents;
  }

  .message {
    flex: 0 1 auto;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    opacity: 0.9;
  }
  .message-action {
    flex: 0 0 auto;
    padding: 0 6px;
    border: 1px solid currentcolor;
    border-radius: 2px;
    background: transparent;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }
  .message-action:hover {
    background-color: var(--status-hover);
  }
  /* A warning: a frame and a sign, so that it is told apart from a plain message and from
     the filled red of an error without its colour. */
  .message.warning {
    padding: 0 6px;
    border: 1px solid var(--warning);
    border-radius: 2px;
    opacity: 1;
  }
  .message-icon {
    display: inline-block;
    margin-right: 4px;
    color: var(--warning);
    vertical-align: -2px;
  }
  .message.error {
    padding: 0 6px;
    background-color: var(--danger-solid);
    color: var(--text-on-danger);
    border-radius: 2px;
    opacity: 1;
  }
</style>
