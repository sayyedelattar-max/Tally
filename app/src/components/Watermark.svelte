<script lang="ts">
  import { MARK } from '../lib/mark';
  // The logo as part of the scene, not a sticker: a large mark that fades into the corner, with its signal arcs in the accent
  // colour casting a soft glow, and a slow pulse on the arcs. Static except for the opacity pulse (compositor only, off with reduced motion).
</script>

<div class="wm" aria-hidden="true">
  <div class="glow"></div>
  <svg viewBox="28 12 200 212" fill="none" stroke-linecap="round" stroke-linejoin="round">
    <defs>
      <linearGradient id="wm-body" x1="0.15" y1="0" x2="0.85" y2="1">
        <stop offset="0" stop-color="currentColor" stop-opacity="0.34" />
        <stop offset="0.55" stop-color="currentColor" stop-opacity="0.12" />
        <stop offset="1" stop-color="currentColor" stop-opacity="0.02" />
      </linearGradient>
    </defs>
    <path d={MARK.antenna} stroke="url(#wm-body)" stroke-width="5" />
    <path d={MARK.tv} stroke="url(#wm-body)" stroke-width="5" />
    <path d={MARK.tStem} stroke="url(#wm-body)" stroke-width="9" />
    <path d={MARK.tBar} stroke="url(#wm-body)" stroke-width="9" />
    <path d={MARK.tAccent} stroke="url(#wm-body)" stroke-width="5" />
    <path class="a1" d={MARK.arcInner} stroke="var(--accent-on-dark, var(--accent))" stroke-width="5" />
    <path class="a2" d={MARK.arcOuter} stroke="var(--accent-on-dark, var(--accent))" stroke-width="5" />
  </svg>
</div>

<style>
  .wm { position: fixed; inset-inline-end: -4vmin; bottom: -9vmin; width: min(62vmin, 640px); aspect-ratio: 200 / 212; z-index: 0; pointer-events: none; color: var(--text); }
  svg { position: absolute; inset: 0; width: 100%; height: 100%; overflow: visible; }
  /* soft light around the arcs (top-right of the mark) */
  .glow { position: absolute; inset: -45%; background: radial-gradient(circle closest-side at 62% 33%, color-mix(in srgb, var(--accent-on-dark, var(--accent)) 34%, transparent), transparent); }
  .a1 { opacity: 0.8; animation: pulse 5.5s ease-in-out infinite; }
  .a2 { opacity: 0.55; animation: pulse 5.5s ease-in-out 0.45s infinite; }
  @keyframes pulse { 0%, 100% { opacity: var(--lo, 0.35); } 50% { opacity: 0.95; } }
  :global(:root[data-theme='light']) .wm { opacity: 0.8; }
  :global(:root[data-theme='light']) .glow { opacity: 0.5; }
  @media (prefers-reduced-motion: reduce) { .a1, .a2 { animation: none; } }
</style>
