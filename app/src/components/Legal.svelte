<script lang="ts">
  import { t } from '../lib/store.svelte';
  // Plain-language privacy and terms, kept short and kept true: every line describes what the app really does.
  const parts = ['own', 'store', 'net', 'none', 'terms'] as const;
</script>

<div class="legal">
  {#each parts as p}
    <details>
      <summary>{t('legal.' + p + '.h')}</summary>
      <p>{t('legal.' + p + '.b')}</p>
    </details>
  {/each}
</div>

<style>
  .legal { display: flex; flex-direction: column; gap: 6px; min-width: 0; }
  details { background: var(--surface-2); border-radius: 12px; padding: 10px 14px; }
  summary { cursor: pointer; font-weight: 600; font-size: 13.5px; }
  p { margin: 8px 0 0; font-size: 12.5px; line-height: 1.6; color: var(--muted); }
</style>
