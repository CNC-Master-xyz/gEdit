<!--
  One ribbon control (plan §7.9: `cmd-button` with `data-command`). Owner: WP1.5.

  Both the registry-driven groups and the custom groups (blocks, v1 scripts) use this, so
  every ribbon control looks and behaves the same. The icon is rendered without props and
  sized in CSS: `CommandDef.icon` is a plain Svelte `Component` (§7.1), so passing a
  `size` would not type-check.
-->
<script lang="ts">
  import type { Component } from 'svelte';

  interface Props {
    label: string;
    title?: string;
    /** Command id for `data-command`; omitted from the DOM when there is none. */
    command?: string;
    icon?: Component;
    disabled?: boolean;
    /** A toggle's state (`aria-pressed`); undefined for a button that is no toggle. */
    pressed?: boolean;
    testid?: string;
    /** Phase 3 (P3.5): `data-review`, a template's `pending` mark; omitted from the DOM when absent. */
    review?: string;
    /** `data-script-id`, for a button that starts a script; omitted from the DOM when absent. */
    script?: string;
    onclick: () => void;
  }

  let {
    label,
    title = '',
    command = undefined,
    icon = undefined,
    disabled = false,
    pressed = undefined,
    testid = 'cmd-button',
    review = undefined,
    script = undefined,
    onclick,
  }: Props = $props();
</script>

<button
  class="ribbon-btn"
  type="button"
  data-testid={testid}
  data-command={command}
  data-review={review}
  data-script-id={script}
  aria-pressed={pressed}
  title={title || label}
  {disabled}
  {onclick}
>
  {#if icon}
    {@const Icon = icon}
    <span class="btn-icon"><Icon /></span>
  {/if}
  <span class="btn-label">{label}</span>
</button>

<style>
  .ribbon-btn {
    display: flex;
    flex: 0 0 auto;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 4px;
    min-width: 56px;
    padding: 4px 8px;
    color: var(--text-main);
    font: inherit;
    font-size: 11px;
    background: transparent;
    border: 1px solid transparent;
    border-radius: 2px;
    cursor: pointer;
  }
  .ribbon-btn:hover:not(:disabled) {
    background-color: var(--surface-hover);
    border-color: var(--surface-hover-border);
  }
  .ribbon-btn:active:not(:disabled) {
    background-color: var(--surface-active);
  }
  /* A template the owner has not reviewed yet: a quiet dot, the tooltip says why. */
  .ribbon-btn[data-review='pending'] {
    position: relative;
  }
  .ribbon-btn[data-review='pending']::after {
    position: absolute;
    top: 3px;
    right: 4px;
    width: 5px;
    height: 5px;
    background: var(--text-muted);
    border-radius: 50%;
    content: '';
    opacity: 0.6;
  }
  .ribbon-btn:disabled {
    color: var(--text-disabled);
    cursor: default;
  }
  .btn-icon {
    display: flex;
    align-items: center;
    justify-content: center;
    height: 24px;
    /* The icons are neutral and turn orange under the pointer; orange is not worn all over. */
    color: var(--text-main);
  }
  .ribbon-btn:hover:not(:disabled) .btn-icon {
    color: var(--accent-text);
  }
  .ribbon-btn:disabled .btn-icon {
    color: var(--text-disabled);
  }
  /* Icon components bring their own 24px svg; keep every ribbon icon the same size. */
  .btn-icon :global(svg) {
    width: 22px;
    height: 22px;
  }
  /* A toggle that is on: framed and filled, so that it shows without colour too. After the
     hover rules, which it has to win over. */
  .ribbon-btn[aria-pressed='true'],
  .ribbon-btn[aria-pressed='true']:hover:not(:disabled) {
    background-color: var(--accent-soft);
    border-color: var(--accent);
  }
  .ribbon-btn[aria-pressed='true'] .btn-icon {
    color: var(--accent-text);
  }
  .ribbon-btn[aria-pressed='true']:disabled {
    background-color: var(--surface-active);
    border-color: var(--text-disabled);
  }
  .ribbon-btn[aria-pressed='true']:disabled .btn-icon {
    color: var(--text-disabled);
  }
  .btn-label {
    max-width: 96px;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
</style>
