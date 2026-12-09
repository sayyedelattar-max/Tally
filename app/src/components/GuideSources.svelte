<script lang="ts">
  import { t, toast } from '../lib/store.svelte';
  import { api, inApp } from '../lib/backend';
  import Icon from './Icon.svelte';

  let list = $state<{ index: number; site: string }[]>([]);
  let link = $state('');
  let busy = $state(false);
  let err = $state('');
  let result = $state('');

  const load = () => inApp ? api.guideSourcesList().then((l) => (list = l)).catch(() => {}) : Promise.resolve();
  load();

  async function add() {
    err = '';
    try { await api.guideSourcesAdd(link); link = ''; await load(); } catch (e) { err = String(e); }
  }
  async function drop(i: number) { try { await api.guideSourcesRemove(i); await load(); } catch (e) { err = String(e); } }
  async function sync() {
    busy = true; err = ''; result = '';
    try {
      const r = await api.guideExtraSync();
      result = t('gs.result').replace('{p}', String(r.programmes)).replace('{m}', String(r.matched));
    } catch (e) { err = String(e); }
    busy = false;
  }
</script>

<div class="gs">
  <p class="muted lead">{t('gs.lead')}</p>
  {#each list as s (s.index)}
    <div class="src"><span class="ltr">{s.site}</span><button class="x" onclick={() => drop(s.index)} aria-label={t('common.remove')}><Icon name="x" size={14} /></button></div>
  {/each}
  <form class="add" onsubmit={(e) => { e.preventDefault(); add(); }}>
    <input class="in ltr" bind:value={link} placeholder="https://…/guide.xml" aria-label={t('gs.add')} />
    <button class="btn" disabled={!link.trim()}>{t('gs.add')}</button>
  </form>
  {#if list.length}<div><button class="btn" disabled={busy} onclick={sync}>{busy ? '…' : t('gs.sync')}</button></div>{/if}
  {#if result}<p class="ok" role="status">{result}</p>{/if}
  {#if err}<p class="err" role="alert">{err}</p>{/if}
  <p class="muted note">{t('gs.note')}</p>
  <p class="resp">{t('gs.resp')}</p>
</div>

<style>
  .gs { display: flex; flex-direction: column; gap: 10px; min-width: 0; }
  .lead, .note { margin: 0; font-size: 12.5px; }
  .src { display: flex; justify-content: space-between; align-items: center; gap: 8px; padding: 8px 14px; border-radius: 12px; background: var(--surface-2); font-size: 13px; }
  .x { display: grid; place-items: center; color: var(--muted); }
  .add { display: flex; gap: 8px; }
  .in { padding: 9px 14px; border: 0; border-radius: 12px; background: var(--surface-2); color: var(--text); font: inherit; font-size: 13px; min-width: 0; flex: 1; }
  .resp { margin: 0; padding: 8px 12px; border-radius: 10px; background: var(--surface-3); font-size: 12px; line-height: 1.5; }
  .ok { margin: 0; font-size: 13px; }
  .err { margin: 0; color: var(--live); font-size: 13px; overflow-wrap: anywhere; }
</style>
