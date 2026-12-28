<!--
  The Dark Mode switch of the status bar (`status-item` with `data-item="theme"` and
  `data-theme` = `light` | `dark`). Registered by `contrib/theme.ts`.

  It is always there, at the right end of the bar: one click switches between the light and the
  dark theme (the command `view.toggleDarkMode`, which writes `appearance.theme`). It shows the
  theme in force, so with "System" chosen it shows what the system says; the three-way choice
  stays with View ▸ Theme and the settings.

  The moon stands for dark, the sun for light; the tooltip says what a click does.
-->
<script lang="ts">
  import Moon from '@lucide/svelte/icons/moon';
  import Sun from '@lucide/svelte/icons/sun';
  import { commands } from '$lib/app/registry/commands';
  import { effectiveTheme } from '$lib/app/theme';
  import { t } from '$lib/i18n';

  const dark = $derived($effectiveTheme === 'dark');
</script>

<button
  class="item"
  type="button"
  role="switch"
  aria-checked={dark}
  aria-label={t('theme.toggleDark')}
  title={dark ? t('theme.switchToLight') : t('theme.switchToDark')}
  onclick={() => void commands.run('view.toggleDarkMode')}
  data-testid="status-item"
  data-item="theme"
  data-theme={$effectiveTheme}
>
  {#if dark}<Moon size={13} />{:else}<Sun size={13} />{/if}
</button>

<style>
  .item {
    display: flex;
    align-items: center;
    padding: 0 4px;
    height: 18px;
    color: inherit;
    font: inherit;
    background: transparent;
    border: 0;
    border-radius: 2px;
    cursor: pointer;
  }
  .item:hover {
    background-color: var(--status-hover);
  }
  .item:focus-visible {
    outline: 1px solid currentcolor;
    outline-offset: -1px;
  }
</style>
