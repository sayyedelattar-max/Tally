<script lang="ts">
  import SecretInput from './SecretInput.svelte';
  import Icon from './Icon.svelte';
  import { t, toast, loadRegistry } from '../lib/store.svelte';
  import { api, type PlaylistInfo } from '../lib/backend';

  let { pl, onclose }: { pl: PlaylistInfo; onclose: () => void } = $props();

  type Links = Awaited<ReturnType<typeof api.links>>;
  const isM3u = $derived(pl.kind === 'm3u');
  let output = $state<'' | 'ts' | 'm3u8'>('');
  let plus = $state(true);
  let links = $state<Links | null>(null);
  let err = $state('');
  let busy = $state('');
  let saved = $state('');

  async function load() {
    err = '';
    try { links = await api.links(pl.id, output, plus); } catch (e) { err = String(e); links = null; }
  }
  load();

  async function copy(text: string) {
    try { await navigator.clipboard.writeText(text); toast(t('cv.copied')); } catch { toast(t('cv.copyFail')); }
  }
  async function act(name: string, fn: () => Promise<unknown>, after?: () => void) {
    busy = name; err = '';
    try { await fn(); after?.(); } catch (e) { err = String(e); }
    busy = '';
  }
  const saveFile = () => act('file', async () => { saved = await api.exportFile(pl.id, output, plus); });
  const toXtream = () => act('x', async () => { await api.toXtream(pl.id); await loadRegistry(); toast(t('cv.added')); onclose(); });
  const toM3u = () => act('m', async () => { await api.toM3u(pl.id, output, plus); await loadRegistry(); toast(t('cv.added')); onclose(); });
</script>

<section class="cv" aria-label={t('cv.title')}>
  <header>
    <h2 class="display">{t('cv.title')} · {pl.name}</h2>
    <button class="x" onclick={onclose} aria-label={t('common.close')}><Icon name="x" size={18} /></button>
  </header>
  <p class="muted lead">{isM3u ? t('cv.leadM3u') : t('cv.leadX')}</p>

  {#if !isM3u}
    <div class="opts">
      <div class="grp">
        <span>{t('cv.stream')}</span>
        <div class="seg" role="group" aria-label={t('cv.stream')}>
          <button class:on={output === ''} onclick={() => { output = ''; load(); }}>{t('cv.auto')}</button>
          <button class:on={output === 'ts'} onclick={() => { output = 'ts'; load(); }}>TS</button>
          <button class:on={output === 'm3u8'} onclick={() => { output = 'm3u8'; load(); }}>HLS (m3u8)</button>
        </div>
      </div>
      <div class="grp">
        <span>{t('cv.detail')}</span>
        <div class="seg" role="group" aria-label={t('cv.detail')}>
          <button class:on={plus} onclick={() => { plus = true; load(); }}>{t('cv.plus')}</button>
          <button class:on={!plus} onclick={() => { plus = false; load(); }}>{t('cv.basic')}</button>
        </div>
      </div>
    </div>
  {/if}

  {#if links}
    {#if links.m3u}
      <div class="cvf">
        <span class="lbl">{t('cv.m3uLink')}</span>
        <div class="cvl"><SecretInput value={links.m3u} readonly label={t('cv.m3uLink')} /><button class="btn" onclick={() => copy(links!.m3u!)}>{t('cv.copy')}</button></div>
      </div>
    {/if}
    {#if links.epg}
      <div class="cvf">
        <span class="lbl">{t('cv.epgLink')}</span>
        <div class="cvl"><SecretInput value={links.epg} readonly label={t('cv.epgLink')} /><button class="btn" onclick={() => copy(links!.epg!)}>{t('cv.copy')}</button></div>
      </div>
    {/if}
    {#if links.xtream}
      <div class="cvf">
        <span class="lbl">{t('cv.login')}</span>
        <div class="cvl"><span class="mono ltr val">{links.xtream.host}</span><button class="btn" onclick={() => copy(links!.xtream!.host)}>{t('cv.copy')}</button></div>
        <div class="cvl"><span class="mono ltr val">{links.xtream.user}</span><button class="btn" onclick={() => copy(links!.xtream!.user)}>{t('cv.copy')}</button></div>
        <div class="cvl"><SecretInput value={links.xtream.pass} readonly label={t('cv.pass')} /><button class="btn" onclick={() => copy(links!.xtream!.pass)}>{t('cv.copy')}</button></div>
      </div>
    {/if}
    {#if !links.m3u && !links.xtream}<p class="muted">{t('cv.noLink')}</p>{/if}
  {/if}

  <div class="acts">
    <button class="btn" disabled={!!busy} onclick={saveFile}><Icon name="plus" size={16} /> {busy === 'file' ? '…' : t('cv.saveFile')}</button>
    {#if isM3u && links?.xtream}<button class="btn primary" disabled={!!busy} onclick={toXtream}>{t('cv.toX')}</button>{/if}
    {#if !isM3u}<button class="btn" disabled={!!busy} onclick={toM3u}>{t('cv.toM3u')}</button>{/if}
  </div>
  {#if !isM3u}<p class="warn">{t('cv.hint')}</p>{/if}
  {#if saved}<p class="ok" role="status">{t('cv.savedTo')} <span class="mono ltr">{saved}</span></p>{/if}
  {#if err}<p class="err" role="alert">{err}</p>{/if}
  <p class="warn">{t('cv.warn')}</p>
</section>

<style>
  .cv { display: flex; flex-direction: column; gap: 14px; padding: 22px; border-radius: 22px; background: var(--surface); margin-bottom: 22px; min-width: 0; }
  header { display: flex; justify-content: space-between; align-items: center; gap: 12px; }
  h2 { font-size: 24px; font-weight: 600; overflow-wrap: anywhere; }
  .x { width: 32px; height: 32px; display: grid; place-items: center; border-radius: 50%; color: var(--muted); }
  .lead { margin: 0; max-width: 70ch; }
  .opts { display: flex; gap: 22px; flex-wrap: wrap; }
  .grp { display: flex; flex-direction: column; gap: 6px; font-size: 13px; color: var(--muted); }
  .seg { display: inline-flex; padding: 3px; border-radius: 999px; background: var(--surface-2); }
  .seg button { padding: 6px 14px; border-radius: 999px; color: var(--muted); font-weight: 600; }
  .seg button.on { background: var(--text); color: var(--bg); }
  .cvf { display: flex; flex-direction: column; gap: 6px; }
  .lbl { font-size: 13px; color: var(--muted); }
  .cvl { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  .cvl :global(.se) { flex: 1; min-width: 220px; }
  .cvl :global(input) { min-width: 0; border: 0; border-radius: 10px; padding: 9px 44px 9px 12px; background: var(--surface-2); color: var(--text); font: inherit; font-size: 13px; }
  .val { flex: 1; min-width: 180px; overflow-wrap: anywhere; padding: 8px 12px; border-radius: 10px; background: var(--surface-2); }
  .acts { display: flex; gap: 8px; flex-wrap: wrap; }
  .ok { margin: 0; font-size: 13px; overflow-wrap: anywhere; }
  .err { margin: 0; color: var(--live); overflow-wrap: anywhere; font-size: 13px; }
  .warn { margin: 0; font-size: 12px; color: var(--muted); }
</style>
