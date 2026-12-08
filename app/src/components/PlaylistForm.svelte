<script lang="ts">
  import SecretInput from './SecretInput.svelte';
  import Icon from './Icon.svelte';
  import { t, toast, loadRegistry } from '../lib/store.svelte';
  import { api, type PlaylistInfo } from '../lib/backend';

  let { editing = null, ondone, oncancel }: { editing?: PlaylistInfo | null; ondone: () => void; oncancel: () => void } = $props();

  // The form is re-created per playlist (callers use {#key}), so the initial value is what we want.
  // svelte-ignore state_referenced_locally
  let name = $state(editing?.name ?? '');
  // svelte-ignore state_referenced_locally
  let host = $state(editing?.host ?? '');
  // svelte-ignore state_referenced_locally
  let user = $state(editing?.user ?? '');
  let pass = $state('');
  // how the list is given: a provider login, one pasted address, or a file / pasted text
  // svelte-ignore state_referenced_locally
  let mode = $state<'xtream' | 'link' | 'file'>(editing?.kind === 'm3u' ? (editing.host === 'local list' ? 'file' : 'link') : 'xtream');
  let link = $state('');
  let text = $state('');
  let fileName = $state('');
  let epg = $state('');
  let over = $state(false);
  async function pick(f: File | undefined) {
    if (!f) return;
    if (f.size > 40_000_000) { error = t('pl.tooBig'); return; }
    text = await f.text();
    fileName = f.name;
    if (!name.trim()) name = f.name.replace(/\.[^.]+$/, '');
    error = '';
  }
  let busy = $state(false);
  let error = $state('');

  async function save(e: Event) {
    e.preventDefault();
    busy = true;
    error = '';
    try {
      const r =
        mode === 'xtream'
          ? await api.save({ id: editing?.id ?? null, name: name.trim(), host: host.trim(), user: user.trim(), pass: pass || null })
          : await api.saveM3u({ id: editing?.id ?? null, name: name.trim(), link: mode === 'link' ? link.trim() || null : null, text: mode === 'file' ? text || null : null, epg: epg === '' && !editing ? null : epg.trim() });
      pass = '';
      link = '';
      text = '';
      await loadRegistry();
      toast(`${mode === 'file' && r.kind === 'xtream' ? t('pl.recognized') : t('pl.saved')} · ${r.channels} ${t('real.channels')}`);
      ondone();
    } catch (err) {
      error = String(err);
    } finally {
      busy = false;
    }
  }
</script>

<form class="add" onsubmit={save}>
  <h2 class="display">{editing ? t('pl.editTitle') : t('pl.add')}</h2>
  <label class="f"><span>{t('pl.name')}</span><input class="inp" bind:value={name} placeholder="Home subscription" /></label>
  {#if !editing || editing.kind !== 'm3u'}
    {#if !editing}
      <div class="modes" role="tablist" aria-label={t('pl.type')}>
        {#each [['xtream', 'pl.mXtream'], ['link', 'pl.mLink'], ['file', 'pl.mFile']] as [m, k]}
          <button type="button" role="tab" aria-selected={mode === m} class:on={mode === m} onclick={() => (mode = m as typeof mode)}>{t(k)}</button>
        {/each}
      </div>
    {/if}
  {/if}
  {#if mode === 'xtream'}
    <label class="f"><span>{t('pl.server')}</span><input class="inp ltr-in" dir="ltr" bind:value={host} placeholder="http://provider.example" required /></label>
    <div class="two">
      <label class="f"><span>{t('pl.user')}</span><input class="inp ltr-in" dir="ltr" bind:value={user} autocomplete="off" required /></label>
      <label class="f"><span>{t('pl.pass')}</span><SecretInput cls="inp ltr-in" bind:value={pass} placeholder={editing ? t('pl.keepPass') : ''} required={!editing} /></label>
    </div>
  {:else if mode === 'link'}
    <label class="f"><span>{t('pl.link')}</span><input class="inp ltr-in" dir="ltr" bind:value={link} autocomplete="off" placeholder={editing ? t('pl.keepLink') : 'https://… .m3u / .m3u8 / get.php?username=…'} required={!editing} /></label>
    <p class="muted note">{t('pl.linkHint')}</p>
  {:else}
    <div class="drop" class:over role="presentation" ondragover={(e) => { e.preventDefault(); over = true; }} ondragleave={() => (over = false)} ondrop={(e) => { e.preventDefault(); over = false; pick(e.dataTransfer?.files?.[0]); }}>
      <Icon name="list" size={22} />
      <span>{fileName || (text ? t('pl.pasted') : t('pl.drop'))}</span>
      <label class="btn">{t('pl.chooseFile')}<input type="file" accept=".m3u,.m3u8,.txt,text/plain,audio/x-mpegurl,application/vnd.apple.mpegurl" hidden onchange={(e) => pick(e.currentTarget.files?.[0])} /></label>
    </div>
    <label class="f"><span>{t('pl.orPaste')}</span><textarea class="inp ta ltr-in" dir="ltr" rows="4" bind:value={text} oninput={() => (fileName = '')} placeholder="#EXTM3U&#10;#EXTINF:-1,Channel&#10;http://…"></textarea></label>
    <p class="muted note">{t('pl.fileHint')}</p>
  {/if}
  {#if mode !== 'xtream'}
    <label class="f"><span>{t('pl.epg')}</span><input class="inp ltr-in" dir="ltr" bind:value={epg} autocomplete="off" placeholder="https://… .xml / .xml.gz ({t('pl.optional')})" /></label>
  {/if}
  <p class="muted note"><Icon name="lock" size={14} /> {t('pl.secure')}</p>
  {#if error}<p class="err" role="alert">{error}</p>{/if}
  <div class="acts">
    <button class="btn primary" type="submit" disabled={busy}>{busy ? t('pl.connecting') : editing ? t('pl.saveChanges') : t('pl.save')}</button>
    {#if busy}<span class="slowhint">{t('pl.slow')}</span>{/if}
    <button class="btn" type="button" onclick={oncancel} disabled={busy}>{t('common.cancel')}</button>
  </div>
</form>

<style>
  .slowhint { align-self: center; color: var(--muted, #8a8f98); font-size: 13px; }
  .add { display: flex; flex-direction: column; gap: 16px; align-items: flex-start; max-width: 620px; padding: 22px; margin-bottom: 26px; border: 1px solid var(--line-2); border-radius: 14px; background: var(--surface); }
  h2 { font-size: 26px; font-weight: 600; }
  .f { display: flex; flex-direction: column; gap: 6px; width: 100%; font-size: 13px; color: var(--muted); }
  .two { display: grid; grid-template-columns: 1fr 1fr; gap: 14px; width: 100%; }
  .inp { min-height: 46px; padding: 0 14px; border: 1px solid var(--line-2); border-radius: var(--radius); background: var(--bg); color: var(--text); font-size: 15px; min-width: 0; }
  .inp:focus-visible { outline: none; border-color: var(--accent); }
  .modes { display: flex; gap: 4px; padding: 4px; border-radius: 12px; background: var(--bg); border: 1px solid var(--line-2); flex-wrap: wrap; }
  .modes button { padding: 8px 14px; border-radius: 9px; font-size: 14px; color: var(--muted); }
  .modes button.on { background: var(--surface-2, var(--surface)); color: var(--text); font-weight: 600; }
  .drop { width: 100%; display: flex; align-items: center; gap: 12px; padding: 16px; border: 1.5px dashed var(--line-2); border-radius: 12px; color: var(--muted); font-size: 14px; }
  .drop.over { border-color: var(--accent); background: var(--bg); }
  .drop span { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ta { padding: 10px 14px; resize: vertical; font-family: ui-monospace, Consolas, monospace; font-size: 13px; }
  .note { display: flex; align-items: center; gap: 8px; font-size: 13px; margin: 0; }
  .err { margin: 0; color: var(--live); font-size: 14px; overflow-wrap: anywhere; }
  .acts { display: flex; gap: 8px; flex-wrap: wrap; }
  @media (max-width: 560px) { .two { grid-template-columns: 1fr; } }
</style>
