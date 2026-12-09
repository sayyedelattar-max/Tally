<script lang="ts">
  import SecretInput from './SecretInput.svelte';
  import Icon from './Icon.svelte';
  import { t } from '../lib/store.svelte';
  import { api } from '../lib/backend';

  type Id = 'opensubtitles' | 'subdl';
  let { compact = false, onchange }: { compact?: boolean; onchange?: () => void } = $props();

  const info: Record<Id, { name: string; site: string; key: string; steps: string[] }> = {
    opensubtitles: {
      name: 'OpenSubtitles',
      site: 'https://www.opensubtitles.com/',
      key: 'https://www.opensubtitles.com/consumers',
      steps: ['g.os1', 'g.os2', 'g.os3', 'g.os4', 'g.os5'],
    },
    subdl: {
      name: 'SubDL',
      site: 'https://subdl.com/panel/register',
      key: 'https://subdl.com/panel/api',
      steps: ['g.dl1', 'g.dl2', 'g.dl3', 'g.dl4'],
    },
  };

  let sel = $state<Id>('subdl');
  let has = $state<Record<Id, boolean>>({ opensubtitles: false, subdl: false });
  let val = $state('');
  let note = $state('');
  let open = $state(true);

  async function refresh() {
    try {
      has = (await api.subsKeyStatus()) ?? has;
      if (!has.subdl && has.opensubtitles) sel = 'opensubtitles';
      if (compact) open = !(has.opensubtitles || has.subdl);
    } catch {}
  }
  refresh();

  async function save() {
    try { await api.subsKeySet(sel, val); val = ''; note = t('set.subsSaved'); await refresh(); onchange?.(); } catch (e) { note = String(e); }
  }
  async function clear() {
    try { await api.subsKeySet(sel, ''); note = t('set.subsGone'); await refresh(); onchange?.(); } catch (e) { note = String(e); }
  }
  const p = $derived(info[sel]);
</script>

<div class="ss">
  <div class="seg" role="group" aria-label={t('g.provider')}>
    {#each ['subdl', 'opensubtitles'] as const as id}
      <button class:on={sel === id} onclick={() => { sel = id; note = ''; val = ''; }}>
        {info[id].name}{#if has[id]} <Icon name="check" size={14} />{/if}
      </button>
    {/each}
  </div>

  <button class="how" onclick={() => (open = !open)} aria-expanded={open}>{open ? t('g.hide') : t('g.how')}</button>

  {#if open}
    <p class="lead">{t(sel === 'subdl' ? 'g.dlIntro' : 'g.osIntro')}</p>
    <ol>
      {#each p.steps as k}<li>{t(k)}</li>{/each}
    </ol>
    <div class="links">
      <button class="btn" onclick={() => api.openHelpPage(p.site)}>{t('g.openSite')} {p.name}</button>
      <button class="btn" onclick={() => api.openHelpPage(p.key)}>{t('g.openKey')}</button>
    </div>
  {/if}

  <div class="keyrow">
    <SecretInput bind:value={val} placeholder={has[sel] ? '••••••••••••' : t('set.subsKeyPh')} label={`${p.name} API key`} />
    <button class="btn" disabled={!val.trim()} onclick={save}>{t('common.save')}</button>
    {#if has[sel]}<button class="btn" onclick={clear}>{t('sub.remove')}</button>{/if}
  </div>
  <p class="safe">{t('g.safe')}</p>
  {#if note}<p class="safe" role="status">{note}</p>{/if}
</div>

<style>
  .ss { display: flex; flex-direction: column; gap: 10px; }
  .seg { display: inline-flex; align-self: flex-start; padding: 3px; border-radius: 999px; background: var(--surface); }
  .seg button { padding: 6px 14px; border-radius: 999px; color: var(--muted); font-weight: 600; display: inline-flex; gap: 6px; align-items: center; }
  .seg button.on { background: var(--text); color: var(--bg); }
  .how { align-self: flex-start; color: var(--accent); font-size: 13px; font-weight: 600; text-decoration: underline; }
  .lead { margin: 0; font-size: 13px; color: var(--muted); }
  ol { margin: 0; padding-inline-start: 22px; display: flex; flex-direction: column; gap: 6px; font-size: 14px; line-height: 1.5; }
  .links { display: flex; gap: 8px; flex-wrap: wrap; }
  .keyrow { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  .keyrow :global(.se) { min-width: 180px; }
  .keyrow :global(input) { flex: 1; min-width: 0; }
  .safe { margin: 0; font-size: 12px; color: var(--muted); }
</style>
