<script lang="ts">
  import { ui, t, saveSettings } from '../lib/store.svelte';
  import Legal from './Legal.svelte';
  import Logo from './Logo.svelte';
  let more = $state(false);
  const go = () => { ui.settings.welcomed = true; saveSettings(); };
</script>

<div class="scrim" data-overlay role="dialog" aria-modal="true" aria-labelledby="wl-h">
  <div class="card">
    <Logo variant="lockup" size={44} label />
    <h1 id="wl-h" class="display">{t('wl.title')}</h1>
    <p class="lead">{t('wl.lead')}</p>
    <ul>
      <li>{t('wl.p1')}</li>
      <li>{t('wl.p2')}</li>
      <li>{t('wl.p3')}</li>
    </ul>
    <p class="resp"><b>{t('wl.respH')}</b> {t('wl.resp')}</p>
    <button class="link" onclick={() => (more = !more)}>{more ? t('wl.hide') : t('wl.more')}</button>
    {#if more}<Legal />{/if}
    <button class="btn go" onclick={go}>{t('wl.go')}</button>
  </div>
</div>

<style>
  .scrim { position: fixed; inset: 0; z-index: 90; display: grid; place-items: center; padding: 16px; background: rgba(0, 0, 0, 0.7); }
  .card { width: min(560px, 100%); max-height: 92vh; overflow: auto; display: flex; flex-direction: column; gap: 12px; padding: 26px; border-radius: 20px; background: var(--surface); border: 1px solid var(--line-2); }
  h1 { margin: 0; font-size: 26px; }
  .lead { margin: 0; color: var(--muted); }
  ul { margin: 0; padding-inline-start: 20px; display: flex; flex-direction: column; gap: 6px; font-size: 14px; line-height: 1.55; }
  .resp { margin: 0; padding: 12px 14px; border-radius: 12px; background: var(--surface-2); font-size: 13px; line-height: 1.6; }
  .link { align-self: flex-start; color: var(--accent); font-size: 13px; text-decoration: underline; }
  .go { align-self: stretch; min-height: 46px; justify-content: center; }
</style>
