<script lang="ts">
  import { untrack } from 'svelte';
  import { t, ui } from '../lib/store.svelte';
  import { playLaunch } from '../lib/sfx';
  import Logo from './Logo.svelte';
  // Launch animation: the TV draws itself, the T builds, the signal arcs pulse, the name rises. It stays until the app is ready
  // (and at least `minMs`), then fades. Reduced-motion users get the final frame.
  let { ready = false, minMs = 4200, onDone }: { ready?: boolean; minMs?: number; onDone?: () => void } = $props();
  let go = $state(false);
  let minElapsed = $state(false);
  let fading = $state(false);
  let hidden = $state(false);
  // The animation and the sound start together, only after the window has really painted (two frames after load).
  // Starting at mount made WebView2 play the sound while the page was still blank, so the animation was over before it showed.
  $effect(() => {
    let alive = true;
    const begin = () => { if (alive) go = true; };
    const start = () => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(begin, 60)));
    if (document.readyState === 'complete') start(); else addEventListener('load', start, { once: true });
    const safety = setTimeout(begin, 4000);
    return () => { alive = false; clearTimeout(safety); removeEventListener('load', start); };
  });
  $effect(() => { if (go) untrack(() => { if (ui.settings.splashSound) playLaunch(); }); });
  $effect(() => { if (!go) return; const id = setTimeout(() => (minElapsed = true), minMs); return () => clearTimeout(id); });
  $effect(() => {
    if (ready && minElapsed && !fading) {
      fading = true;
      const id = setTimeout(() => { hidden = true; onDone?.(); }, 400);
      return () => clearTimeout(id);
    }
  });
</script>

{#if !hidden}
  <div class="splash" class:go class:fade={fading} role="status" aria-live="polite">
    <div class="tile"><Logo size={176} /></div>
    <div class="wordmark" dir="ltr"><span class="tidy">Tidy</span><span class="cast">Play</span></div>
    <p class="status">{t('splash.sync')}</p>
  </div>
{/if}

<style>
  .splash { position: fixed; inset: 0; z-index: 9999; display: flex; flex-direction: column; align-items: center; justify-content: center; background: #06070a; transition: opacity 0.4s ease; color: #fff; }
  .splash.fade { opacity: 0; pointer-events: none; }
  .tile { width: 176px; height: 176px; border-radius: 38px; background: #000; border: 1px solid rgba(255, 255, 255, 0.1); box-shadow: 0 24px 80px rgba(0, 0, 0, 0.9); display: grid; place-items: center; color: #fff; }
  .splash :global(.lg-tv) { stroke-dasharray: 620; stroke-dashoffset: 620;  }
  .splash.go :global(.lg-tv) { animation: drawTv 0.85s cubic-bezier(0.45, 0, 0.25, 1) 0.22s forwards; }
  .splash :global(.lg-antenna) { stroke-dasharray: 160; stroke-dashoffset: 160;  }
  .splash.go :global(.lg-antenna) { animation: drawAnt 0.45s ease-out 0.68s forwards; }
  .splash :global(.lg-stem) { stroke-dasharray: 80; stroke-dashoffset: 80;  }
  .splash.go :global(.lg-stem) { animation: drawStem 0.42s cubic-bezier(0.22, 1, 0.36, 1) 0.95s forwards; }
  .splash :global(.lg-bar) { transform-box: fill-box; transform-origin: center; transform: scaleX(0); opacity: 0;  }
  .splash.go :global(.lg-bar) { animation: sweepX 0.42s cubic-bezier(0.22, 1, 0.36, 1) 1.22s forwards; }
  .splash :global(.lg-accent) { opacity: 0;  }
  .splash.go :global(.lg-accent) { animation: slideAccent 0.38s cubic-bezier(0.22, 1, 0.36, 1) 1.42s forwards; }
  .splash :global(.lg-a1) { transform-origin: 164px 54px; opacity: 0;  }
  .splash.go :global(.lg-a1) { animation: arcIn 0.42s cubic-bezier(0.22, 1, 0.36, 1) 1.52s forwards, waveInner 1.8s ease-in-out 2.05s infinite; }
  .splash :global(.lg-a2) { transform-origin: 164px 54px; opacity: 0;  }
  .splash.go :global(.lg-a2) { animation: arcOut 0.44s cubic-bezier(0.22, 1, 0.36, 1) 1.66s forwards, waveOuter 1.8s ease-in-out 2.24s infinite; }
  .splash :global(.lg-echo) { transform-origin: 164px 54px;  }
  .splash.go :global(.lg-echo) { animation: arcEcho 1.8s cubic-bezier(0.16, 1, 0.3, 1) 2.28s infinite; }
  .wordmark { margin-top: 24px; font-size: 2rem; font-weight: 700; opacity: 0; font-family: var(--font-ui, system-ui, sans-serif);  }
  .splash.go .wordmark { animation: rise 0.5s ease 1.65s forwards; }
  .tidy { color: #fff; }
  .cast { color: #8b98a8; font-weight: 600; }
  .status { margin: 10px 0 0; font-size: 0.85rem; color: #94a3b8; opacity: 0;  }
  .splash.go .status { animation: rise 0.45s ease 1.9s forwards; }
  @keyframes drawTv { to { stroke-dashoffset: 0; } }
  @keyframes drawAnt { to { stroke-dashoffset: 0; } }
  @keyframes drawStem { to { stroke-dashoffset: 0; } }
  @keyframes sweepX { to { transform: scaleX(1); opacity: 1; } }
  @keyframes slideAccent { from { transform: translateX(-14px) scaleX(0.3); opacity: 0; } to { transform: none; opacity: 1; } }
  @keyframes arcIn { 0% { opacity: 0; transform: translate(-5px, 5px) scale(0.45); } 50% { opacity: 1; transform: translate(2px, -2px) scale(1.1); } 100% { opacity: 1; transform: none; } }
  @keyframes arcOut { 0% { opacity: 0; transform: translate(-7px, 7px) scale(0.45); } 55% { opacity: 1; transform: translate(3px, -3px) scale(1.12); } 100% { opacity: 0.95; transform: none; } }
  @keyframes waveInner { 0%, 100% { opacity: 1; transform: none; } 30% { opacity: 1; transform: translate(2.5px, -2.5px) scale(1.09); } 65% { opacity: 0.42; transform: scale(0.96); } }
  @keyframes waveOuter { 0%, 100% { opacity: 0.95; transform: none; } 30% { opacity: 1; transform: translate(4px, -4px) scale(1.13); } 65% { opacity: 0.3; transform: scale(0.95); } }
  @keyframes arcEcho { 0% { opacity: 0; transform: none; } 15% { opacity: 0.55; } 100% { opacity: 0; transform: translate(12px, -12px) scale(1.32); } }
  @keyframes rise { from { opacity: 0; transform: translateY(8px); } to { opacity: 1; transform: none; } }
  @media (prefers-reduced-motion: reduce) {
    .splash :global(.lg-tv), .splash :global(.lg-antenna), .splash :global(.lg-stem) { stroke-dashoffset: 0; }
    .splash :global(.lg-bar), .splash :global(.lg-accent), .splash :global(.lg-a1), .splash :global(.lg-a2) { opacity: 1; transform: none; }
    .wordmark, .status { opacity: 1; }
    .splash.go :global(.lg-tv), .splash.go :global(.lg-antenna), .splash.go :global(.lg-stem) { stroke-dashoffset: 0; animation: none; }
    .splash.go :global(.lg-bar), .splash.go :global(.lg-accent), .splash.go :global(.lg-a1), .splash.go :global(.lg-a2) { opacity: 1; transform: none; animation: none; }
    .splash.go :global(.lg-echo) { animation: none; }
    .splash.go .wordmark, .splash.go .status { opacity: 1; animation: none; }
  }
</style>
