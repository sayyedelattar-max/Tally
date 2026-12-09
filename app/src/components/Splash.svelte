<script lang="ts">
  import { t } from '../lib/store.svelte';
  import { BRAND, BRAND_SUFFIX } from '../lib/brand';
  // Launch animation: the TV draws itself, the K pops in, the signal arcs pulse, the name slides in.
  // It stays until the app is ready (and at least `minMs`), then fades. Reduced-motion users get the final frame.
  let { ready = false, minMs = 1400, onDone }: { ready?: boolean; minMs?: number; onDone?: () => void } = $props();
  let minElapsed = $state(false);
  let fading = $state(false);
  let hidden = $state(false);
  $effect(() => { const id = setTimeout(() => (minElapsed = true), minMs); return () => clearTimeout(id); });
  $effect(() => {
    if (ready && minElapsed && !fading) {
      fading = true;
      const id = setTimeout(() => { hidden = true; onDone?.(); }, 400);
      return () => clearTimeout(id);
    }
  });
</script>

{#if !hidden}
  <div class="splash" class:fade={fading} role="status" aria-live="polite">
    <div class="center">
      <svg class="icon" viewBox="0 0 120 120" fill="none" aria-hidden="true">
        <path class="tv" d="M44 24 L60 42 L76 24 M34 42 H86 A12 12 0 0 1 98 54 V82 A12 12 0 0 1 86 94 H34 A12 12 0 0 1 22 82 V54 A12 12 0 0 1 34 42 Z" stroke="#fff" stroke-width="5.5" stroke-linecap="round" stroke-linejoin="round" />
        <g class="k"><path d="M 72.1 58.7 C 68.1 55.2 54.4 54.4 53.1 61.7 C 52.6 66.1 57.2 68.7 61.7 70.8 L 67.2 73.4 C 73.1 76.5 73.5 81.7 69.0 84.3 C 64.0 86.9 54.0 86.9 47.6 82.5" stroke="#fff" stroke-width="6.2" stroke-linecap="butt" stroke-linejoin="round" /></g>
        <path class="arc a1" d="M84.8 22.1 A9 9 0 0 0 77.9 15.2" stroke="#fff" stroke-width="3.6" stroke-linecap="round" />
        <path class="arc a2" d="M92.6 20.5 A17 17 0 0 0 79.5 7.4" stroke="#8e9aa8" stroke-width="3.6" stroke-linecap="round" />
      </svg>
      <div class="word" dir="ltr"><span class="main">{BRAND}</span><span class="sub">{BRAND_SUFFIX}</span></div>
    </div>
    <div class="loader"><div class="track"><div class="bar"></div></div><p>{t('splash.sync')}</p></div>
  </div>
{/if}

<style>
  .splash { position: fixed; inset: 0; z-index: 9999; display: flex; flex-direction: column; align-items: center; justify-content: center; background: radial-gradient(circle at center, #14171f 0%, #0a0b0e 65%); transition: opacity 0.4s ease; }
  .splash.fade { opacity: 0; pointer-events: none; }
  .center { display: flex; flex-direction: column; align-items: center; gap: 18px; }
  .icon { width: 112px; height: 112px; }
  .tv { stroke-dasharray: 340; stroke-dashoffset: 340; animation: draw 0.75s cubic-bezier(0.22, 1, 0.36, 1) forwards; }
  .k { transform-origin: 60px 68px; opacity: 0; transform: scale(0.7); animation: pop 0.45s cubic-bezier(0.22, 1, 0.36, 1) 0.45s forwards; }
  .arc { opacity: 0; animation: arcIn 0.4s ease 0.65s forwards, wave 2s ease-in-out 1.1s infinite; }
  .a2 { animation-delay: 0.8s, 1.3s; }
  .word { display: flex; align-items: baseline; gap: 8px; font-size: 32px; line-height: 1; color: #fff; font-family: var(--font-ui, system-ui, sans-serif); }
  .main { font-weight: 700; opacity: 0; letter-spacing: 0.14em; transform: translateY(14px); animation: nameIn 0.6s cubic-bezier(0.22, 1, 0.36, 1) 0.6s forwards; }
  .sub { font-weight: 300; color: #cbd5e1; opacity: 0; transform: translateX(14px); animation: subIn 0.55s cubic-bezier(0.22, 1, 0.36, 1) 0.8s forwards; }
  .loader { position: absolute; bottom: 48px; display: flex; flex-direction: column; align-items: center; gap: 10px; opacity: 0; animation: fadeIn 0.4s ease 0.85s forwards; }
  .track { width: 160px; height: 3px; background: rgba(255, 255, 255, 0.12); border-radius: 999px; overflow: hidden; }
  .bar { width: 45%; height: 100%; background: linear-gradient(90deg, #94a3b8, #fff); border-radius: 999px; animation: slide 1.3s ease-in-out infinite; }
  p { margin: 0; font-size: 12px; letter-spacing: 0.03em; color: #64748b; }
  @keyframes draw { to { stroke-dashoffset: 0; } }
  @keyframes pop { to { opacity: 1; transform: scale(1); } }
  @keyframes arcIn { to { opacity: 1; } }
  @keyframes wave { 0%, 100% { opacity: 1; } 50% { opacity: 0.35; } }
  @keyframes nameIn { to { opacity: 1; letter-spacing: -0.02em; transform: none; } }
  @keyframes subIn { to { opacity: 1; transform: none; } }
  @keyframes fadeIn { to { opacity: 1; } }
  @keyframes slide { 0% { transform: translateX(-100%); } 100% { transform: translateX(250%); } }
  @media (prefers-reduced-motion: reduce) {
    .tv { stroke-dashoffset: 0; animation: none; }
    .k, .main, .sub, .arc, .loader { opacity: 1; transform: none; animation: none; }
    .main { letter-spacing: -0.02em; }
    .bar { animation: none; }
  }
</style>
