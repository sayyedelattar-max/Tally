<script lang="ts">
    import mpegts from 'mpegts.js';
  import Icon from './Icon.svelte';
  import { ui, t } from '../lib/store.svelte';
  import { api, type Alt, type Chan } from '../lib/backend';
  import { qSet, autoGet, autoSet } from '../lib/quality';
  import { parseCues, cueAt, type Cue } from '../lib/captions';
  import { subsOf } from '../lib/subs';

  let video: HTMLVideoElement | undefined = $state();
  let root: HTMLElement | undefined = $state();
  let status = $state<'loading' | 'playing' | 'buffering' | 'error'>('loading');
  let errKind = $state<'codec' | 'other'>('other');
  let errDetail = $state('');
  let paused = $state(false);
  let muted = $state(false);
  let vol = $state((() => { try { const v = parseFloat(localStorage.getItem('elara.vol') ?? '1'); return isFinite(v) ? Math.min(1, Math.max(0, v)) : 1; } catch { return 1; } })());
  $effect(() => { if (video) video.volume = vol; });
  function setVol(v: number) {
    vol = Math.min(1, Math.max(0, v));
    if (video) video.muted = vol === 0 ? true : false;
    try { localStorage.setItem('elara.vol', String(vol)); } catch {}
  }
  // start the current channel again (a dropped connection, a stuck picture)
  function reload() { tsRetries = 0; start(cur); }
  let idle = $state(false);
  let full = $state(false);
  let idleTimer: ReturnType<typeof setTimeout>;
  let ts: ReturnType<typeof mpegts.createPlayer> | null = null;
  // How the picture meets the window: whole picture (black bars if the shapes differ), fill (crop edges), or stretch.
  const FITS = ['contain', 'cover', 'fill'] as const;
  let fit = $state<(typeof FITS)[number]>((() => { try { const v = localStorage.getItem('tally.fit'); return (FITS as readonly string[]).includes(v ?? '') ? (v as (typeof FITS)[number]) : 'contain'; } catch { return 'contain'; } })());
  function cycleFit() {
    fit = FITS[(FITS.indexOf(fit) + 1) % FITS.length];
    try { localStorage.setItem('tally.fit', fit); } catch {}
  }
  let tsRetries = 0;
  let report = $state('');
  let diagBusy = $state(false);
  let ticket = 0;
  let time = $state(0);
  let dur = $state(0);

  const rp = $derived(ui.rplay!);
  const cur = $derived(rp.list[rp.index]);
  const isVod = $derived(!!cur?.vod);

  // ---- quality: one channel, several qualities from the provider (like YouTube's gear menu)
  const alts = $derived(cur?.alts ?? []);
  const altIdx = $derived(alts.findIndex((a) => a.chan.id === cur?.id));
  const curAlt = $derived(alts[altIdx]);
  let auto = $state(true);
  let qOpen = $state(false);
  let sOpen = $state(false);

  // ---- subtitles (movies and episodes): downloaded files are read and drawn by the app itself, so two languages can show together
  type Track = { id: number; label: string; cues: Cue[] };
  let tracks = $state<Track[]>([]);
  let subsOn = $state<number[]>([]);
  let subDelay = $state(0);
  let showSample = $state(false);
  let sampleTimer: ReturnType<typeof setTimeout>;
  $effect(() => {
    const c = cur;
    tracks = [];
    subsOn = [];
    subDelay = 0;
    if (!c?.vod) return;
    let dead = false;
    (async () => {
      const got: Track[] = [];
      for (const sb of subsOf(`${c.vod!.kind}:${c.vod!.id}`)) {
        try { got.push({ id: sb.fileId, label: `${sb.lang.toUpperCase()} · ${sb.release}`, cues: parseCues(await api.subsRead(sb.path)) }); } catch {}
      }
      if (dead) return;
      tracks = got.filter((x) => x.cues.length);
      subsOn = tracks.slice(0, 2).map((x) => x.id);
    })();
    return () => { dead = true; };
  });
  const lines = $derived(subsOn.map((id) => { const k = tracks.find((x) => x.id === id); return k ? cueAt(k.cues, time - subDelay) : ''; }).filter(Boolean));
  function toggleTrack(id: number) { subsOn = subsOn.includes(id) ? subsOn.filter((x) => x !== id) : [...subsOn, id]; }
  function nudgePos(d: number) {
    ui.settings.subPos = Math.min(100, Math.max(40, Math.round(ui.settings.subPos + d)));
    showSample = true;
    clearTimeout(sampleTimer);
    sampleTimer = setTimeout(() => (showSample = false), 1800);
  }
  function dragCap(e: PointerEvent) {
    const r = root!.getBoundingClientRect();
    const move = (m: PointerEvent) => { ui.settings.subPos = Math.min(100, Math.max(40, Math.round(((m.clientY - r.top) / r.height) * 100) + 2)); };
    const up = () => { removeEventListener('pointermove', move); removeEventListener('pointerup', up); showSample = false; };
    showSample = true;
    addEventListener('pointermove', move);
    addEventListener('pointerup', up);
    e.preventDefault();
  }
  const openMenu = (m: 'q' | 's') => { qOpen = m === 'q' ? !qOpen : false; sOpen = m === 's' ? !sOpen : false; };
  let stalled: ReturnType<typeof setTimeout> | undefined;
  $effect(() => { auto = cur?.mkey ? autoGet(cur.mkey) : false; });

  function useAlt(a: Alt, manual: boolean) {
    if (!cur?.mkey) return;
    if (manual) { auto = false; autoSet(cur.mkey, false); qSet(cur.mkey, a.chan.id); }
    rp.list[rp.index] = { ...a.chan, name: cur.name, alts: cur.alts, mkey: cur.mkey };
    qOpen = false;
  }
  function chooseAuto() {
    if (!cur?.mkey) return;
    auto = true;
    autoSet(cur.mkey, true);
    qOpen = false;
  }
  /** Auto mode: when this quality struggles, go one step lower (and tell the viewer). */
  function stepDown(): boolean {
    if (!auto || altIdx < 0) return false;
    const lower = alts[altIdx + 1];
    if (!lower) return false;
    useAlt(lower, false);
    status = 'loading';
    return true;
  }

  function stop() {
    try { ts?.destroy(); } catch {}
    ts = null;
    if (video) {
      video.removeAttribute('src');
      video.load();
    }
  }

  function fail(detail: string) {
    if (!isVod && stepDown()) return;
    status = 'error';
    errDetail = detail;
    errKind = /codec|incompatible|bufferAppend|fragParsing/i.test(detail) ? 'codec' : 'other';
  }

  // Playback buffer presets (Settings → Playback): seconds to keep ahead, and playlist entries to stay behind the live edge.
  const BUFFER = { low: { ahead: 10, live: 3, stash: 384 }, balanced: { ahead: 30, live: 5, stash: 1536 }, stable: { ahead: 60, live: 8, stash: 4096 } };

  // Some providers answer a playlist address with a raw MPEG-TS stream; play that directly.
  function startTs(url: string, mine: number) {
    if (!video || !mpegts.isSupported()) return fail('manifest: not a playlist');
    const p = mpegts.createPlayer({ type: 'mpegts', isLive: true, url }, { enableWorker: true, enableStashBuffer: true, stashInitialSize: (BUFFER[ui.settings.buffer as keyof typeof BUFFER] ?? BUFFER.balanced).stash * 1024 / 1024, liveBufferLatencyChasing: false, lazyLoad: false });
    p.on(mpegts.Events.ERROR, (type: string, detail: string) => {
      if (mine !== ticket) return;
      // a hiccup on the way: start the same channel again a few times before giving up
      if (type === mpegts.ErrorTypes.NETWORK_ERROR && tsRetries++ < 3) {
        const c = cur;
        stop();
        setTimeout(() => { if (mine === ticket && c === cur) start(c, true); }, 700 * tsRetries);
        return;
      }
      fail(`${type}: ${detail}`);
    });
    ts = p;
    p.attachMediaElement(video);
    p.load();
    p.play()?.catch?.(() => {});
  }

  async function diagnose() {
    diagBusy = true;
    try { report = await api.diagnose(cur.id); } catch (e) { report = String(e); }
    diagBusy = false;
  }

  async function start(c: Chan, again = false) {
    if (!again) tsRetries = 0;
    report = '';
    time = 0;
    dur = 0;
    if (!again && !c.vod && c.id) api.recordWatch('live', String(c.id)).catch(() => {});
    const mine = ++ticket;
    stop();
    status = 'loading';
    errDetail = '';
    try {
      const { url } = c.vod ? await api.playTitle(c.vod) : await api.play(c.id);
      if (mine !== ticket || !video) return;
      if (c.vod) {
        // Movies and episodes are ordinary files: the browser's own player handles them (with seeking).
        video.src = url;
        await video.play().catch(() => {});
        return;
      }
      // Live: the app's own local relay follows the provider's playlist and delivers one steady stream.
      const pre = BUFFER[ui.settings.buffer as keyof typeof BUFFER] ?? BUFFER.balanced;
      startTs(`${url}?lead=${pre.live}`, mine);
    } catch (e) {
      if (mine === ticket) fail(String(e));
    }
  }

  $effect(() => {
    const c = cur;
    if (video) start(c);
    // a stream that never starts should say so
    const wait = setTimeout(() => {
      if (status === 'loading') fail(`timeout: no data from the provider within ${c.vod ? 45 : 25} s`);
    }, c.vod ? 45_000 : 25_000);
    return () => clearTimeout(wait);
  });
  $effect(() => () => {
    ticket++;
    stop();
  });

  function seek(d: number) {
    if (video && isFinite(video.duration)) video.currentTime = Math.max(0, Math.min(video.duration, video.currentTime + d));
  }
  const clock = (n: number) => {
    const s = Math.max(0, Math.floor(n || 0));
    const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60), x = s % 60;
    return (h ? h + ':' + String(m).padStart(2, '0') : String(m)) + ':' + String(x).padStart(2, '0');
  };

  function zap(d: number) {
    const n = rp.list.length;
    rp.index = (rp.index + d + n) % n;
  }
  const close = () => {
    if (document.fullscreenElement) document.exitFullscreen().catch(() => {});
    ui.rplay = null;
  };
  const toggle = () => (video?.paused ? video.play().catch(() => {}) : video?.pause());
  const mute = () => {
    if (video) video.muted = !video.muted;
  };
  function fullscreen() {
    if (document.fullscreenElement) document.exitFullscreen().catch(() => {});
    else root?.requestFullscreen().catch(() => {});
  }

  function wake() {
    idle = false;
    clearTimeout(idleTimer);
    idleTimer = setTimeout(() => (idle = true), 3000);
  }
  $effect(() => {
    wake();
    return () => clearTimeout(idleTimer);
  });

  function onkey(e: KeyboardEvent) {
    wake();
    if ((e.target as HTMLElement)?.tagName === 'INPUT') return;
    const k = e.key;
    if (k === 'Escape') {
      if (qOpen || sOpen) { qOpen = false; sOpen = false; }
      else if (!document.fullscreenElement) close();
    } else if (k === ' ' || k === 'k') toggle();
    else if (isVod && k === 'ArrowLeft') seek(-10);
    else if (isVod && k === 'ArrowRight') seek(10);
    else if ((k === 'ArrowUp' && !isVod) || k === 'PageUp') zap(-1);
    else if ((k === 'ArrowDown' && !isVod) || k === 'PageDown') zap(1);
    else if (k === 'm') mute();
    else if (k === 'r') reload();
    else if (k === '+' || k === '=' || (isVod && k === 'ArrowUp')) setVol(vol + 0.05);
    else if (k === '-' || (isVod && k === 'ArrowDown')) setVol(vol - 0.05);
    else if (k === 'f') fullscreen();
    else if (isVod && k === 'c') subsOn = subsOn.length ? [] : tracks.slice(0, 2).map((x) => x.id);
    else if (isVod && k === 'w') nudgePos(-2);
    else if (isVod && k === 's') nudgePos(2);
    else if (isVod && k === 'x') subDelay = Math.round((subDelay - 0.1) * 10) / 10;
    else if (isVod && k === 'X') subDelay = Math.round((subDelay + 0.1) * 10) / 10;
    else if (k === 'z') cycleFit();
    else return;
    e.preventDefault();
  }
</script>

<svelte:window onkeydown={onkey} ononline={() => { if (status === 'error' || status === 'buffering') reload(); }} />
<svelte:document onfullscreenchange={() => (full = !!document.fullscreenElement)} />

<div class="rp" class:idle bind:this={root} role="dialog" aria-label={cur.name} tabindex="-1" onmousemove={wake} onclick={() => { if (qOpen || sOpen) { qOpen = false; sOpen = false; } }} onkeydown={() => {}} ondblclick={fullscreen} data-overlay>
  <!-- svelte-ignore a11y_media_has_caption -->
  <video
    style:object-fit={fit}
    bind:this={video}
    playsinline
    onplaying={() => { status = 'playing'; paused = false; clearTimeout(stalled); }}
    onwaiting={() => { if (status === 'playing') { status = 'buffering'; clearTimeout(stalled); stalled = setTimeout(() => { if (status === 'buffering') stepDown(); }, 9000); } }}
    onpause={() => (paused = true)}
    onplay={() => (paused = false)}
    onvolumechange={() => (muted = !!video?.muted)}
    onclick={toggle}
    ontimeupdate={() => (time = video?.currentTime ?? 0)}
    ondurationchange={() => (dur = isFinite(video?.duration ?? NaN) ? video!.duration : 0)}
    onended={() => { if (isVod && rp.index < rp.list.length - 1) zap(1); }}
    onerror={() => { if (isVod) fail(video?.error?.code === 4 ? 'codec: this file uses a format the built-in player cannot decode' : `media: error ${video?.error?.code ?? ''}`); }}
  ></video>

  {#if lines.length || showSample}
    <div class="cap {ui.settings.subStyle} {ui.settings.subSize}" style:bottom="{100 - ui.settings.subPos}%" onpointerdown={dragCap} role="presentation" title={t('rp.dragCaption')}>
      {#each lines.length ? lines : [t('rp.sampleCaption')] as l}<p dir="auto">{l}</p>{/each}
    </div>
  {/if}

  {#snippet skip(d: number)}
    <svg viewBox="0 0 48 48" width="46" height="46" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <path d={d < 0 ? 'M24 10a15 15 0 1 1-14.4 10.8' : 'M24 10a15 15 0 1 0 14.4 10.8'} />
      <path d={d < 0 ? 'M25 3.5L18 10l7 6.5' : 'M23 3.5L30 10l-7 6.5'} />
      <text x="24" y="30" text-anchor="middle" font-size="13" font-weight="700" fill="currentColor" stroke="none">10</text>
    </svg>
  {/snippet}

  <div class="top">
    <button class="rb" onclick={close} aria-label={t('common.back')}><Icon name="back" size={22} /></button>
    <div class="who">
      {#if !isVod}<span class="mono">{cur.number ?? ''}</span>{/if}
      <b>{cur.name}</b>
      <span class="muted">{cur.group}</span>
    </div>
  </div>

  {#if status === 'loading' || status === 'buffering'}
    <div class="mid" role="status"><span class="spin"></span><span class="mono">{t('rp.buffering')}</span></div>
  {:else if status === 'error'}
    <div class="mid err" role="alert">
      <b>{t('rp.error')}</b>
      <p>{errKind === 'codec' ? t('rp.codec') : t('rp.other')}</p>
      <p class="mono muted">{errDetail}</p>
      {#if report}<pre class="mono muted rep">{report}</pre>{/if}
      <div class="ea">
        <button class="btn primary" onclick={() => start(cur)}>{t('rp.retry')}</button>
        {#if !isVod}<button class="btn" onclick={diagnose} disabled={diagBusy}>{t('rp.details')}</button>{/if}
        {#if rp.list.length > 1}<button class="btn" onclick={() => zap(1)}>{t('player.nextCh')}</button>{/if}
      </div>
    </div>
  {:else if isVod}
    <div class="centre" dir="ltr">
      <button class="cb" onclick={() => seek(-10)} aria-label={t('player.replay')}>{@render skip(-1)}</button>
      <button class="cb big" onclick={toggle} aria-label={paused ? t('player.play') : t('player.pause')}><svg viewBox="0 0 24 24" width="44" height="44" fill="currentColor" aria-hidden="true">{#if paused}<path d="M8 4.8v14.4a.8.8 0 0 0 1.2.7l12-7.2a.8.8 0 0 0 0-1.4l-12-7.2A.8.8 0 0 0 8 4.8z"/>{:else}<rect x="5.5" y="4" width="4.6" height="16" rx="1.4"/><rect x="13.9" y="4" width="4.6" height="16" rx="1.4"/>{/if}</svg></button>
      <button class="cb" onclick={() => seek(10)} aria-label={t('player.forward')}>{@render skip(1)}</button>
    </div>
  {/if}

  <div class="bottom">
    {#if isVod && dur > 0}
      <div class="seekrow" dir="ltr">
        <span class="tm">{clock(time)}</span>
        <input type="range" min="0" max={dur} step="1" value={time} style="--p:{dur ? Math.min(100, (time / dur) * 100) : 0}%" aria-label={t('player.seek')} oninput={(e) => { if (video) video.currentTime = +e.currentTarget.value; }} />
        <span class="tm">-{clock(Math.max(0, dur - time))}</span>
      </div>
    {/if}
    <div class="row">
      {#if !isVod}
        <button class="rb" onclick={() => zap(-1)} aria-label={t('player.prevCh')}><Icon name="prev" size={22} /></button>
        <button class="rb" onclick={toggle} aria-label={paused ? t('player.play') : t('player.pause')}><Icon name={paused ? 'play' : 'pause'} size={24} filled /></button>
        <button class="rb" onclick={() => zap(1)} aria-label={t('player.nextCh')}><Icon name="next" size={22} /></button>
        <button class="rb" onclick={reload} aria-label={t('rp.reload')} title={t('rp.reload')}><Icon name="refresh" size={21} /></button>
      {/if}
      <span class="sp"></span>
      <div class="vol">
        <button class="rb" onclick={mute} aria-label={muted ? t('player.unmute') : t('player.mute')} aria-pressed={muted}><Icon name={muted || vol === 0 ? 'volumeOff' : 'volume'} size={22} /></button>
        <input class="vs" type="range" min="0" max="1" step="0.05" value={muted ? 0 : vol} aria-label={t('rp.volume')} style="--p:{(muted ? 0 : vol) * 100}%" oninput={(e) => setVol(+e.currentTarget.value)} />
      </div>
      {#if isVod}
        <div class="qwrap">
          <button class="rb" class:on={subsOn.length > 0} aria-haspopup="menu" aria-expanded={sOpen} onclick={(e) => { e.stopPropagation(); openMenu('s'); }} title={t('player.subtitles')} aria-label={t('player.subtitles')}><Icon name="cc" size={23} /></button>
          {#if sOpen}
            <div class="qmenu" role="menu" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={() => {}}>
              <h4>{t('player.subtitles')}</h4>
              <button role="menuitemcheckbox" aria-checked={subsOn.length === 0} class:cur={subsOn.length === 0} onclick={() => (subsOn = [])}>{t('rp.subsOff')}{#if subsOn.length === 0}<Icon name="check" size={16} />{/if}</button>
              {#each tracks as k (k.id)}
                <button role="menuitemcheckbox" aria-checked={subsOn.includes(k.id)} class:cur={subsOn.includes(k.id)} onclick={() => toggleTrack(k.id)}><span class="lbl">{k.label}</span>{#if subsOn.includes(k.id)}<Icon name="check" size={16} />{/if}</button>
              {:else}
                <p class="hint">{t('rp.noSubs')}</p>
              {/each}
              {#if tracks.length}
                <hr />
                <div class="chips" role="group" aria-label={t('set.subs')}>
                  {#each ['small', 'medium', 'large'] as z}<button class:cur={ui.settings.subSize === z} onclick={() => (ui.settings.subSize = z)}>{t('set.size.' + z)}</button>{/each}
                </div>
                <div class="chips" role="group" aria-label={t('set.subStyle')}>
                  {#each ['box', 'outline'] as z}<button class:cur={ui.settings.subStyle === z} onclick={() => (ui.settings.subStyle = z)}>{t('set.subStyle.' + z)}</button>{/each}
                </div>
                <div class="chips" role="group" aria-label={t('rp.position')}>
                  <span>{t('rp.position')}</span>
                  <button onclick={() => nudgePos(-2)} aria-label="↑">▲</button><button onclick={() => nudgePos(2)} aria-label="↓">▼</button>
                </div>
                <div class="chips" role="group" aria-label={t('rp.timing')}>
                  <span>{t('rp.timing')} {subDelay > 0 ? '+' : ''}{subDelay.toFixed(1)}s</span>
                  <button onclick={() => (subDelay = Math.round((subDelay - 0.1) * 10) / 10)}>−</button><button onclick={() => (subDelay = Math.round((subDelay + 0.1) * 10) / 10)}>+</button>
                </div>
              {/if}
            </div>
          {/if}
        </div>
      {/if}
      {#if alts.length > 1}
        <div class="qwrap">
          <button class="rb fitb" aria-haspopup="menu" aria-expanded={qOpen} onclick={(e) => { e.stopPropagation(); openMenu('q'); }} title={t('mrg.pick')}>{auto ? t('q.auto') : curAlt?.label}</button>
          {#if qOpen}
            <div class="qmenu" role="menu" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={() => {}}>
              <button role="menuitemradio" aria-checked={auto} class:cur={auto} onclick={chooseAuto}>{t('q.auto')}<small>{t('q.autoHint')}</small></button>
              {#each alts as a (a.chan.id)}
                <button role="menuitemradio" aria-checked={!auto && a.chan.id === cur.id} class:cur={!auto && a.chan.id === cur.id} onclick={() => useAlt(a, true)}>{a.label}{#if a.hevc}<small>H.265</small>{/if}</button>
              {/each}
            </div>
          {/if}
        </div>
      {/if}
      <button class="rb fitb" onclick={cycleFit} title={t('rp.fit')}>{t('rp.fit.' + fit)}</button>
      <button class="rb" onclick={fullscreen} aria-label={t('player.fullscreen')} aria-pressed={full}><Icon name="expand" size={22} /></button>
    </div>
  </div>
</div>

<style>
  .rp { position: fixed; inset: 0; z-index: 60; background: #000; color: #fff; display: grid; font-family: 'SF Pro Text', 'Segoe UI', system-ui, sans-serif; }
  .rp.idle { cursor: none; }
  video { width: 100%; height: 100%; object-fit: contain; background: #000; }
  .top, .bottom { position: absolute; inset-inline: 0; display: flex; padding: 22px 32px; transition: opacity 0.3s; }
  .top { top: 0; align-items: center; gap: 12px; padding-block-end: 70px; background: linear-gradient(rgba(0, 0, 0, 0.6), transparent); }
  .bottom { bottom: 0; flex-direction: column; gap: 6px; padding-block-start: 80px; background: linear-gradient(transparent, rgba(0, 0, 0, 0.7)); }
  .rp.idle .top, .rp.idle .bottom, .rp.idle .centre { opacity: 0; pointer-events: none; }
  .who { display: flex; align-items: baseline; gap: 12px; min-width: 0; }
  .who b { font-size: 21px; font-weight: 650; letter-spacing: -0.01em; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .who .muted { font-size: 13px; color: rgba(255, 255, 255, 0.62); }
  .rb { min-width: 44px; height: 44px; display: grid; place-items: center; border-radius: 999px; color: #fff; opacity: 0.92; transition: background 0.15s, opacity 0.15s; }
  .rb:hover { background: rgba(255, 255, 255, 0.18); opacity: 1; }
  .rb.on { background: rgba(255, 255, 255, 0.22); color: var(--accent-on-dark); }
  .fitb { padding-inline: 14px; font-size: 13px; font-weight: 600; }
  .row { display: flex; align-items: center; gap: 4px; }
  .sp { flex: 1; }
  .centre { position: absolute; inset: 0; margin: auto; width: fit-content; height: fit-content; display: flex; align-items: center; gap: 56px; transition: opacity 0.3s; }
  .cb { width: 72px; height: 72px; display: grid; place-items: center; color: #fff; border-radius: 50%; opacity: 0.95; transition: transform 0.15s, background 0.15s; }
  .cb:hover { background: rgba(255, 255, 255, 0.14); transform: scale(1.06); }
  .cb.big { width: 88px; height: 88px; }
  .vol { display: flex; align-items: center; }
  .vs { -webkit-appearance: none; appearance: none; width: 0; opacity: 0; height: 18px; background: transparent; cursor: pointer; transition: width 0.18s, opacity 0.18s; }
  .vol:hover .vs, .vol:focus-within .vs { width: 90px; opacity: 1; margin-inline: 4px 10px; }
  .vs::-webkit-slider-runnable-track { height: 4px; border-radius: 999px; background: linear-gradient(to right, var(--accent-on-dark) var(--p, 0%), rgba(255, 255, 255, 0.28) var(--p, 0%)); }
  .vs::-webkit-slider-thumb { -webkit-appearance: none; width: 12px; height: 12px; margin-top: -4px; border-radius: 50%; background: #fff; }
  .seekrow { display: flex; align-items: center; gap: 14px; }
  .seekrow input { flex: 1; min-width: 0; -webkit-appearance: none; appearance: none; height: 20px; background: transparent; cursor: pointer; }
  .seekrow input::-webkit-slider-runnable-track { height: 4px; border-radius: 999px; background: linear-gradient(to right, var(--accent-on-dark) var(--p, 0%), rgba(255, 255, 255, 0.28) var(--p, 0%)); transition: height 0.12s; }
  .seekrow input:hover::-webkit-slider-runnable-track { height: 7px; }
  .seekrow input::-webkit-slider-thumb { -webkit-appearance: none; width: 14px; height: 14px; margin-top: -5px; border-radius: 50%; background: #fff; box-shadow: 0 1px 6px rgba(0, 0, 0, 0.5); transform: scale(0); transition: transform 0.12s; }
  .seekrow input:hover::-webkit-slider-thumb, .seekrow input:focus-visible::-webkit-slider-thumb { transform: scale(1); }
  .tm { font-size: 12.5px; font-weight: 600; min-width: 52px; text-align: center; font-variant-numeric: tabular-nums; color: rgba(255, 255, 255, 0.82); }
  /* menus: frosted glass, like tvOS */
  .qwrap { position: relative; }
  .qmenu { position: absolute; inset-inline-end: 0; bottom: calc(100% + 12px); min-width: 280px; max-width: 360px; max-height: 62vh; overflow-y: auto; padding: 8px; display: flex; flex-direction: column; gap: 2px; border-radius: 16px; background: rgba(48, 48, 52, 0.72); backdrop-filter: blur(30px) saturate(1.5); border: 1px solid rgba(255, 255, 255, 0.12); box-shadow: 0 24px 56px -12px rgb(0 0 0 / 0.85); }
  .qmenu h4 { margin: 6px 12px 6px; font-size: 13px; font-weight: 700; opacity: 0.7; }
  .qmenu > button { display: flex; justify-content: space-between; align-items: center; gap: 12px; padding: 10px 12px; border-radius: 9px; color: #fff; font-size: 14px; text-align: start; }
  .qmenu > button:hover { background: rgba(255, 255, 255, 0.14); }
  .qmenu > button.cur { font-weight: 650; color: var(--accent-on-dark); }
  .qmenu .lbl { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .qmenu small { opacity: 0.6; font-size: 11px; white-space: nowrap; }
  .qmenu hr { border: 0; height: 1px; background: rgba(255, 255, 255, 0.14); margin: 6px 4px; width: 100%; }
  .qmenu .hint { margin: 8px 12px; font-size: 13px; opacity: 0.65; line-height: 1.5; }
  .chips { display: flex; align-items: center; gap: 6px; padding: 4px 6px; }
  .chips span { flex: 1; font-size: 13px; opacity: 0.8; }
  .chips button { flex: 1; padding: 7px 10px; border-radius: 8px; background: rgba(255, 255, 255, 0.1); font-size: 13px; color: #fff; }
  .chips button:hover { background: rgba(255, 255, 255, 0.2); }
  .chips button.cur { background: var(--accent-on-dark); color: #0b0b0c; font-weight: 650; }
  .chips span + button { flex: 0 0 44px; }
  /* captions: calm semi-bold type on a soft dark box (or a clean outline), drag to move */
  .cap { position: absolute; inset-inline: 6%; display: flex; flex-direction: column; align-items: center; gap: 3px; text-align: center; cursor: grab; touch-action: none; user-select: none; --cs: 4.2vh; font-weight: 600; font-family: 'Segoe UI Semibold', 'SF Pro Text', system-ui, sans-serif; }
  .cap.small { --cs: 3.4vh; }
  .cap.large { --cs: 5.2vh; }
  .cap p { margin: 0; font-size: clamp(15px, var(--cs), 60px); line-height: 1.3; unicode-bidi: plaintext; white-space: pre-line; }
  .cap.box p { background: rgba(0, 0, 0, 0.7); padding: 2px 14px; border-radius: 8px; }
  .cap.outline p { text-shadow: 0 0 3px #000, 0 0 3px #000, 0 1px 6px #000, 0 0 10px rgba(0, 0, 0, 0.8); }
  .mid { position: absolute; inset: 0; margin: auto; width: fit-content; height: fit-content; max-width: min(520px, 90vw); display: flex; flex-direction: column; align-items: center; gap: 12px; text-align: center; padding: 24px; }
  .mid.err { background: rgba(0, 0, 0, 0.78); border: 1px solid rgba(255, 255, 255, 0.2); border-radius: 14px; }
  .mid.err b { font-size: 20px; }
  .mid p { margin: 0; line-height: 1.5; }
  .mid .muted { font-size: 12px; color: rgba(255, 255, 255, 0.55); overflow-wrap: anywhere; }
  .rep { text-align: start; white-space: pre-wrap; margin: 0; user-select: text; }
  .ea { display: flex; gap: 8px; flex-wrap: wrap; justify-content: center; }
  .spin { width: 34px; height: 34px; border-radius: 50%; border: 3px solid rgba(255, 255, 255, 0.25); border-top-color: #fff; animation: spin 0.9s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
  @media (prefers-reduced-motion: reduce) { .spin { animation-duration: 3s; } .cb, .rb { transition: none; } }
</style>
