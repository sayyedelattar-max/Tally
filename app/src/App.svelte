<script lang="ts">
  import Rail from './components/Rail.svelte';
  import Player from './components/Player.svelte';
  import Search from './components/Search.svelte';
  import PlayerHost from './components/PlayerHost.svelte';
  import Home from './views/Home.svelte';
  import HomeReal from './views/HomeReal.svelte';
  import GuideReal from './views/GuideReal.svelte';
  import Live from './views/Live.svelte';
  import Browse from './views/Browse.svelte';
  import Replay from './views/Replay.svelte';
  import Playlists from './views/Playlists.svelte';
  import PlaylistsReal from './views/PlaylistsReal.svelte';
  import LiveReal from './views/LiveReal.svelte';
  import TitlesReal from './views/TitlesReal.svelte';
  import Logo from './components/Logo.svelte';
  import Watermark from './components/Watermark.svelte';
  import Splash from './components/Splash.svelte';
  import Welcome from './components/Welcome.svelte';
  import Settings from './views/Settings.svelte';
  import { onMount } from 'svelte';
  import { ui, t, toast, saveSettings, openSearch, loadRegistry } from './lib/store.svelte';
  import { inApp, api } from './lib/backend';
  import { move } from './lib/spatial';
  import { refreshNow, syncInfo } from './lib/refresh.svelte';
  import { checkUpdate } from './lib/update.svelte';

  $effect(() => { saveSettings(); });

  // The launch animation waits for the saved library to load, but never longer than 3.5 seconds.
  let booted = $state(false);

  onMount(() => {
    Promise.race([Promise.allSettled([loadRegistry(), Promise.resolve(syncInfo())]), new Promise((r) => setTimeout(r, 3500))]).then(() => (booted = true));
    // Providers change their lists now and then: re-download when the saved copy is older than the chosen time (Settings, default 6 hours),
    // at start and again every 30 minutes while the app stays open. Failures stay silent.
    const tick = () => { refreshNow(false); };
    const first = setTimeout(tick, 4000);
    const upd = setTimeout(async () => { if (ui.settings.autoUpdate && (await checkUpdate())) toast(t('upd.toast')); }, 12000);
    const iv = setInterval(tick, 30 * 60 * 1000);
    return () => { clearTimeout(first); clearTimeout(upd); clearInterval(iv); };
  });

  const sample = $derived(false);

  $effect(() => {
    const el = document.documentElement;
    el.lang = ui.lang;
    el.dir = ui.lang === 'ar' ? 'rtl' : 'ltr';
    el.dataset.accent = ui.accent;
    el.dataset.look = ui.settings.look === 'classic' ? 'classic' : 'cinema';
    el.dataset.scene = ui.settings.scene || 'cinema';
    el.dataset.glass = ui.settings.glass === 'off' ? 'off' : 'on';
    try { localStorage.setItem('elara.accent', ui.accent); } catch {}
    const mq = matchMedia('(prefers-color-scheme: light)');
    const apply = () => (el.dataset.theme = ui.settings.theme === 'auto' ? (mq.matches ? 'light' : 'dark') : ui.settings.theme === 'light' ? 'light' : 'dark');
    apply();
    mq.addEventListener('change', apply);
    return () => mq.removeEventListener('change', apply);
  });

  const typing = (e: Event) => {
    const el = e.target as HTMLElement | null;
    return !!el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.isContentEditable);
  };

  function onkey(e: KeyboardEvent) {
    if (e.defaultPrevented) return;
    const k = e.key;
    if ((e.ctrlKey || e.metaKey) && k.toLowerCase() === 'k') {
      e.preventDefault();
      if (!ui.searchOpen) openSearch();
      return;
    }
    if (k === '/' && !typing(e) && !ui.searchOpen && !ui.playing && !ui.rplay) {
      e.preventDefault();
      openSearch();
      return;
    }
    if (ui.playing || ui.rplay || typing(e) || e.altKey || e.ctrlKey || e.metaKey) return;
    const dirs: Record<string, 'left' | 'right' | 'up' | 'down'> = { ArrowLeft: 'left', ArrowRight: 'right', ArrowUp: 'up', ArrowDown: 'down' };
    if (dirs[k] && move(dirs[k])) e.preventDefault();
  }
</script>

<svelte:window onkeydown={onkey} />

{#if ui.settings.logoBg}<Watermark />{/if}
<div class="app">
  <div class="main-col">
    <Rail />
    <main id="main" class="main">
      {#if sample}<p class="sample mono" role="note">{t('real.sample')}</p>{/if}
      {#if ui.view === 'home'}{#if inApp}<HomeReal />{:else}<Home />{/if}
      {:else if ui.view === 'live'}{#if inApp}<LiveReal />{:else}<Live />{/if}
      {:else if ui.view === 'guide'}<GuideReal />
      {:else if ui.view === 'movies' || ui.view === 'series'}{#if inApp}{#key ui.view}<TitlesReal kind={ui.view === 'movies' ? 'movie' : 'series'} />{/key}{:else}<Browse kind={ui.view === 'movies' ? 'movie' : 'series'} />{/if}
      {:else if ui.view === 'replay'}
        {#if inApp}
          <!-- catch-up needs a provider that archives programmes; until then say so plainly -->
          <div class="nodata"><span class="nlogo"><Logo size={56} /></span><b>{t('replay.noData')}</b><span>{t('replay.noDataHint')}</span></div>
        {:else}<Replay />{/if}
      {:else if ui.view === 'playlists'}{#if inApp}<PlaylistsReal />{:else}<Playlists />{/if}
      {:else}<Settings />{/if}
    </main>
  </div>
</div>

{#if !ui.settings.welcomed}<Welcome />{/if}
<Splash ready={booted} />
{#if ui.searchOpen}<Search />{/if}
{#if ui.playing}<Player />{/if}
{#if ui.rplay}<PlayerHost />{/if}
{#if ui.toast}<div class="toast" role="status">{ui.toast}</div>{/if}

<style>
  .sample {
    margin: 4px 0 14px;
    padding: 10px 14px;
    border: 1px dashed var(--line-2);
    border-radius: 10px;
    color: var(--muted);
    font-size: 12px;
    line-height: 1.5;
  }
  .nodata { min-height: 50vh; display: grid; align-content: center; justify-items: center; gap: 8px; text-align: center; color: var(--muted); }
  .nlogo { opacity: 0.4; }
  .nodata b { font-size: 22px; color: var(--text); font-weight: 650; }
</style>
