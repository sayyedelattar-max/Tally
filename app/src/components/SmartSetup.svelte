<script lang="ts">
  import Icon from './Icon.svelte';
  import { ui, t } from '../lib/store.svelte';
  import { api, inApp } from '../lib/backend';
  import { TEAMS, teamById } from '../lib/smart';
  import { normalize } from '../lib/norm';

  let q = $state('');
  let custom = $state('');
  let cov = $state<{ withGuide: number; total: number } | null>(null);
  if (inApp) api.epgCoverage().then((c) => (cov = c)).catch(() => {});

  const chosen = $derived(ui.settings.smartTeams.map((id) => teamById(id, ui.settings.smartCustom)).filter((x) => !!x));
  const matches = $derived.by(() => {
    const n = normalize(q.trim());
    return TEAMS.filter((tm) => !ui.settings.smartTeams.includes(tm.id) && (!n || tm.aliases.some((a) => normalize(a).includes(n)))).slice(0, 8);
  });
  const pct = $derived(cov && cov.total ? Math.round((cov.withGuide / cov.total) * 100) : 0);

  function add(id: string) { ui.settings.smartTeams = [...ui.settings.smartTeams, id]; q = ''; }
  function drop(id: string) { ui.settings.smartTeams = ui.settings.smartTeams.filter((x) => x !== id); }
  function addCustom() {
    const name = custom.trim();
    if (!name) return;
    const id = 'c-' + normalize(name).replace(/ /g, '-');
    if (!ui.settings.smartCustom.some((c) => c.id === id)) ui.settings.smartCustom = [...ui.settings.smartCustom, { id, name, aliases: [name] }];
    if (!ui.settings.smartTeams.includes(id)) add(id);
    custom = '';
  }
</script>

<div class="sm">
  {#if cov}
    <p class="cov" class:low={pct < 40}>{t('smart.coverage').replace('{pct}', String(pct))}</p>
  {/if}
  <div class="chips" aria-label={t('smart.teams')}>
    {#each chosen as tm (tm!.id)}
      <span class="chip">{tm!.name}<button onclick={() => drop(tm!.id)} aria-label={t('common.remove')}><Icon name="x" size={14} /></button></span>
    {/each}
    {#if !chosen.length}<span class="muted">{t('smart.none')}</span>{/if}
  </div>
  <input class="in" bind:value={q} placeholder={t('smart.search')} aria-label={t('smart.search')} />
  {#if matches.length}
    <div class="chips">{#each matches as tm (tm.id)}<button class="chip add" onclick={() => add(tm.id)}>+ {tm.name}</button>{/each}</div>
  {/if}
  <form class="own" onsubmit={(e) => { e.preventDefault(); addCustom(); }}>
    <input class="in" bind:value={custom} placeholder={t('smart.custom')} aria-label={t('smart.custom')} />
    <button class="btn" disabled={!custom.trim()}>{t('smart.add')}</button>
  </form>
  <p class="muted note">{t('smart.local')}</p>
</div>

<style>
  .sm { display: flex; flex-direction: column; gap: 10px; min-width: 0; }
  .cov { margin: 0; font-size: 13px; color: var(--muted); }
  .cov.low { color: var(--live); }
  .chips { display: flex; flex-wrap: wrap; gap: 8px; }
  .chip { display: inline-flex; align-items: center; gap: 6px; padding: 6px 12px; border-radius: 999px; background: var(--surface-2); font-size: 13px; font-weight: 600; }
  .chip button { display: grid; place-items: center; color: var(--muted); }
  .chip.add { color: var(--accent); }
  .in { padding: 9px 14px; border: 0; border-radius: 12px; background: var(--surface-2); color: var(--text); font: inherit; font-size: 14px; min-width: 0; flex: 1; }
  .own { display: flex; gap: 8px; }
  .note { margin: 0; font-size: 12px; }
</style>
