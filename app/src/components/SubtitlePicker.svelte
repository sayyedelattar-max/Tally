<script lang="ts">
  import Icon from './Icon.svelte';
  import SubsSetup from './SubsSetup.svelte';
  import { t } from '../lib/store.svelte';
  import { api, type SubHit } from '../lib/backend';
  import { subsOf, addSub, removeSub, type SavedSub } from '../lib/subs';

  let { title, year, kind, season, episode, vodKey, onclose }: { title: string; year: string; kind: 'movie' | 'episode'; season?: number; episode?: number; vodKey: string; onclose: () => void } = $props();

  let langs = $state<'ar,en' | 'ar' | 'en'>('ar,en');
  let hits = $state<SubHit[] | null>(null);
  let busy = $state(false);
  let error = $state('');
  const load = () => subsOf(vodKey);
  let saved = $state<SavedSub[]>(load());
  let getting = $state(0);
  let hasKey = $state(true);

  const check = () => api.subsKeyStatus().then((v) => (hasKey = v.opensubtitles || v.subdl)).catch(() => {});
  check();

  async function search() {
    busy = true;
    error = '';
    try {
      const r = await api.subsSearch({ title, year: /^\d{4}$/.test(year) ? +year : null, kind, season: season ?? null, episode: episode ?? null, languages: langs });
      hits = r.hits;
      if (r.errors.length) error = r.errors.join(' · ');
    } catch (e) {
      error = String(e);
      hits = null;
    }
    busy = false;
  }
  async function take(h: SubHit) {
    getting = h.fileId;
    error = '';
    try {
      const path = await api.subsDownload(h);
      addSub(vodKey, { fileId: h.fileId, lang: h.language, release: h.release, path });
      saved = subsOf(vodKey);
    } catch (e) {
      error = String(e);
    }
    getting = 0;
  }
  function drop(id: number) {
    removeSub(vodKey, id);
    saved = subsOf(vodKey);
  }
  const lang = (c: string) => (c === 'ar' ? t('sub.ar') : c === 'en' ? t('sub.en') : c.toUpperCase());
  const has = (id: number) => saved.some((s) => s.fileId === id);
</script>

<section class="sp" aria-label={t('sub.title')}>
  <header>
    <b>{t('sub.title')}</b>
    <button class="cx" onclick={onclose} aria-label={t('common.close')}><Icon name="x" size={16} /></button>
  </header>

  {#if saved.length}
    <ul class="saved">
      {#each saved as s (s.fileId)}
        <li><span class="lg">{lang(s.lang)}</span><span class="rel">{s.release}</span><button class="lnk" onclick={() => drop(s.fileId)}>{t('sub.remove')}</button></li>
      {/each}
    </ul>
    <p class="hint">{t('sub.willUse')}</p>
  {/if}

  {#if !hasKey}
    <p class="hint">{t('sub.needKey')}</p>
    <SubsSetup compact onchange={check} />
  {:else}
    <div class="row">
      <div class="seg" role="group" aria-label={t('sub.lang')}>
        <button class:on={langs === 'ar,en'} onclick={() => (langs = 'ar,en')}>{t('sub.both')}</button>
        <button class:on={langs === 'ar'} onclick={() => (langs = 'ar')}>{t('sub.ar')}</button>
        <button class:on={langs === 'en'} onclick={() => (langs = 'en')}>{t('sub.en')}</button>
      </div>
      <button class="btn" onclick={search} disabled={busy}>{busy ? t('sub.searching') : t('sub.search')}</button>
    </div>
    {#if error}<p class="err" role="alert">{error}</p>{/if}
    {#if hits}
      {#if !hits.length}<p class="hint">{t('sub.none')}</p>{/if}
      <ul class="hits">
        {#each hits.slice(0, 25) as h (h.fileId)}
          <li>
            <span class="lg">{lang(h.language)}</span>
            <span class="rel">{h.release}{#if h.hearingImpaired} · CC{/if}</span>
            <span class="dl mono">{h.downloads}</span>
            {#if has(h.fileId)}<span class="ok"><Icon name="check" size={16} /></span>
            {:else}<button class="btn sm" onclick={() => take(h)} disabled={getting !== 0}>{getting === h.fileId ? '…' : t('sub.add')}</button>{/if}
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
</section>

<style>
  .sp { display: flex; flex-direction: column; gap: 12px; padding: 16px; border-radius: 18px; background: var(--surface-2); }
  header { display: flex; align-items: center; justify-content: space-between; }
  .cx { width: 28px; height: 28px; display: grid; place-items: center; border-radius: 50%; color: var(--muted); }
  .row { display: flex; gap: 10px; align-items: center; flex-wrap: wrap; }
  .seg { display: inline-flex; padding: 3px; border-radius: 999px; background: var(--surface); }
  .seg button { padding: 6px 14px; border-radius: 999px; color: var(--muted); font-weight: 600; }
  .seg button.on { background: var(--text); color: var(--bg); }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  li { display: flex; align-items: center; gap: 12px; min-height: 44px; border-top: 1px solid var(--line); }
  li:first-child { border-top: 0; }
  .lg { flex: none; min-width: 58px; font-size: 12px; font-weight: 700; color: var(--muted); }
  .rel { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; direction: ltr; text-align: start; }
  .dl { flex: none; font-size: 12px; color: var(--muted); }
  .ok { color: var(--accent, #34c759); display: grid; }
  .hits { max-height: 260px; overflow-y: auto; }
  .hint { margin: 0; font-size: 13px; color: var(--muted); }
  .err { margin: 0; color: var(--live); overflow-wrap: anywhere; font-size: 13px; }
  .lnk { color: var(--muted); font-size: 13px; text-decoration: underline; }
</style>
