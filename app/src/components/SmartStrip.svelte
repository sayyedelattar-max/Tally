<script lang="ts">
  import { onMount } from 'svelte';
  import { ui, t } from '../lib/store.svelte';
  import { api, inApp } from '../lib/backend';
  import { teamById } from '../lib/smart';
  import Icon from './Icon.svelte';

  type Item = Awaited<ReturnType<typeof api.smartAiring>>[number];
  let items = $state<Item[]>([]);
  let now = $state(Date.now() / 1000);

  async function load() {
    now = Date.now() / 1000;
    const teams = ui.settings.smartTeams.map((id) => teamById(id, ui.settings.smartCustom)).filter((x) => !!x);
    if (!ui.settings.smart || !teams.length || !inApp) { items = []; return; }
    try { items = (await api.smartAiring(teams, 3)).filter((a) => a.fixture || a.start <= now); } catch { items = []; }
  }
  onMount(() => { load(); const h = setInterval(load, 60_000); return () => clearInterval(h); });
  $effect(() => { void ui.settings.smart; void ui.settings.smartTeams.length; load(); });

  const mins = (s: number) => Math.max(1, Math.round((s - now) / 60));
  const clock = (s: number) => new Date(s * 1000).toLocaleTimeString(ui.lang, { hour: '2-digit', minute: '2-digit' });
  const open = (a: Item) => { ui.rplay = { list: [a.channel], index: 0 }; };
</script>

{#if items.length}
  <section class="smart" aria-label={t('smart.title')}>
    <div class="row-head"><h2>{t('smart.title')}</h2></div>
    <div class="list">
      {#each items.slice(0, 3) as a (a.channel.id + ':' + a.start)}
        <button class="card" onclick={() => open(a)}>
          <span class="when" class:live={a.start <= now}>{a.start <= now ? t('smart.live') : t('smart.in').replace('{m}', String(mins(a.start))) + ' · ' + clock(a.start)}</span>
          <b>{a.title}</b>
          <span class="muted">{a.channel.name}</span>
          <span class="go"><Icon name="play" size={16} /> {t('smart.watch')}</span>
        </button>
      {/each}
    </div>
  </section>
{/if}

<style>
  .smart { margin-bottom: 8px; }
  .list { display: flex; gap: 14px; flex-wrap: wrap; }
  .card { display: flex; flex-direction: column; gap: 6px; align-items: flex-start; text-align: start; padding: 16px 18px; border-radius: 20px; background: var(--surface); min-width: 240px; max-width: 360px; flex: 1; }
  .card:hover, .card:focus-visible { background: var(--surface-2); }
  .when { font-size: 12px; font-weight: 700; letter-spacing: .04em; color: var(--muted); }
  .when.live { color: var(--live); }
  b { font-size: 16px; overflow-wrap: anywhere; }
  .go { margin-top: 4px; display: inline-flex; gap: 6px; align-items: center; font-size: 13px; font-weight: 600; color: var(--accent); }
</style>
