<script lang="ts">
  // A small live picture beside the channel list. It plays the channel's chosen quality,
  // and closes its stream as soon as it is replaced or the page is left, so it never holds a
  // second connection of the provider's subscription while a channel is open full screen.
  import mpegts from 'mpegts.js';
  import Icon from './Icon.svelte';
  import { t, ui } from '../lib/store.svelte';
  import { api, type Chan } from '../lib/backend';

  let { chan, onopen }: { chan: Chan; onopen: () => void } = $props();

  let video: HTMLVideoElement | undefined = $state();
  let st = $state<'loading' | 'playing' | 'buffering'>('loading');
  // sound follows the choice made with the speaker button (kept between visits) and the app's volume
  let blocked = $state(false);
  const muted = $derived(ui.settings.previewSound === false || blocked);
  // set the property directly: the markup attribute is only read once
  $effect(() => { if (video) video.muted = muted; });
  $effect(() => { if (video) { try { video.volume = Math.min(1, Math.max(0, parseFloat(localStorage.getItem('elara.vol') ?? '1') || 1)); } catch {} } });
  let ts: ReturnType<typeof mpegts.createPlayer> | null = null;
  let ticket = 0;
  // exactly what the full-screen player uses, so the preview is as steady as the real thing
  const BUFFER = { low: { live: 3, stash: 384 }, balanced: { live: 5, stash: 1536 }, stable: { live: 8, stash: 4096 } };
  const pre = $derived(BUFFER[ui.settings.buffer as keyof typeof BUFFER] ?? BUFFER.balanced);

  function stop() {
    try { ts?.destroy(); } catch {}
    ts = null;
    if (video) { video.removeAttribute('src'); video.load(); }
  }
  // The picture stays until another channel is picked: a stall or a dropped stream reconnects by itself
  // (slowly backing off) and the last frame stays on screen meanwhile.
  $effect(() => {
    const c = chan; // the same stream that full screen would play (your chosen quality)
    if (!video) return;
    const mine = ++ticket;
    let tries = 0;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let lastT = -1;
    const connect = async () => {
      if (mine !== ticket) return;
      stop();
      try {
        const { url } = await api.play(c.id);
        if (mine !== ticket || !video || !mpegts.isSupported()) return;
        const p = mpegts.createPlayer({ type: 'mpegts', isLive: true, url: `${url}?lead=${pre.live}` }, { enableWorker: true, enableStashBuffer: true, stashInitialSize: pre.stash, liveBufferLatencyChasing: false, lazyLoad: false });
        p.on(mpegts.Events.ERROR, () => retry());
        ts = p;
        p.attachMediaElement(video);
        p.load();
        p.play()?.catch?.(() => { /* the system refused sound before any click: play muted, the speaker button turns it on */ blocked = true; if (video) { video.muted = true; video.play().catch(() => {}); } });
      } catch { retry(); }
    };
    const retry = () => {
      if (mine !== ticket) return;
      st = st === 'playing' ? 'buffering' : 'loading';
      clearTimeout(timer);
      timer = setTimeout(connect, Math.min(8000, 1000 * ++tries));
    };
    // a picture that stops moving for 8 seconds is started again
    const dog = setInterval(() => {
      if (!video || mine !== ticket) return;
      if (st === 'playing' || st === 'buffering') {
        if (video.currentTime === lastT && !video.paused) retry();
        lastT = video.currentTime;
      }
    }, 8000);
    st = 'loading';
    connect();
    return () => { ticket++; clearTimeout(timer); clearInterval(dog); stop(); };
  });
</script>

<aside class="pv" aria-label={t('pv.title')}>
  <div class="scr">
    <video bind:this={video} {muted} playsinline onplaying={() => (st = 'playing')} onwaiting={() => st === 'playing' && (st = 'buffering')}></video>
    {#if st === 'loading'}
      <div class="cover"><span class="spin"></span></div>
    {:else if st === 'buffering'}
      <span class="spin small" aria-hidden="true"></span>
    {/if}
    <button class="hit" onclick={onopen} aria-label={t('pv.full')}></button>
    <button class="mute" onclick={() => { blocked = false; ui.settings.previewSound = muted; if (video) { video.muted = !muted; if (video.paused) video.play().catch(() => {}); } }} aria-label={muted ? t('player.unmute') : t('player.mute')} aria-pressed={!muted}><Icon name={muted ? 'volumeOff' : 'volume'} size={18} /></button>
  </div>
  <div class="inf">
    <b>{chan.name}</b>
    <span class="muted">{chan.group}</span>
    <button class="btn primary" onclick={onopen}><Icon name="expand" size={16} /> {t('pv.full')}</button>
    <p class="muted hint">{t('pv.hint')}</p>
  </div>
</aside>

<style>
  .pv { position: sticky; top: 0; display: flex; flex-direction: column; gap: 14px; }
  .scr { position: relative; aspect-ratio: 16 / 9; border-radius: 18px; overflow: hidden; background: #000; box-shadow: 0 18px 40px -16px rgb(0 0 0 / 0.7); }
  video { width: 100%; height: 100%; object-fit: contain; background: #000; }
  .cover { position: absolute; inset: 0; display: grid; place-items: center; background: #000; color: rgba(255, 255, 255, 0.7); font-size: 13px; text-align: center; padding: 12px; }
  .hit { position: absolute; inset: 0; cursor: pointer; }
  .mute { position: absolute; inset-block-end: 8px; inset-inline-end: 8px; width: 34px; height: 34px; display: grid; place-items: center; border-radius: 50%; color: #fff; background: rgb(0 0 0 / 0.55); backdrop-filter: blur(8px); z-index: 2; }
  .inf { display: flex; flex-direction: column; gap: 6px; align-items: flex-start; }
  .inf b { font-size: 18px; font-weight: 650; }
  .inf .btn { margin-top: 6px; }
  .hint { font-size: 12.5px; line-height: 1.5; }
  .spin { width: 28px; height: 28px; border-radius: 50%; border: 3px solid rgba(255, 255, 255, 0.25); border-top-color: #fff; animation: pvs 0.9s linear infinite; }
  .spin.small { position: absolute; inset-block-start: 10px; inset-inline-start: 10px; width: 20px; height: 20px; border-width: 2px; }
  @keyframes pvs { to { transform: rotate(360deg); } }
</style>
