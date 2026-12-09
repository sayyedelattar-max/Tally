<script lang="ts">
  import { MARK } from '../lib/mark';
  import { BRAND, BRAND_SUFFIX } from '../lib/brand';
  // `mark`: the symbol alone. `lockup`: the symbol followed by the name. Colours follow the theme, so it works in light and dark.
  let { variant = 'mark', size = 32, label = false }: { variant?: 'mark' | 'lockup'; size?: number; label?: boolean } = $props();
</script>

<span class="logo" role={label ? 'img' : undefined} aria-label={label ? `${BRAND} ${BRAND_SUFFIX}` : undefined} aria-hidden={label ? undefined : 'true'}>
  <svg viewBox="28 12 200 212" width={size * 200 / 212} height={size} fill="none" stroke="currentColor">
    <path class="lg-antenna" d={MARK.antenna} stroke-width="8" stroke-linecap="round" stroke-linejoin="round" />
    <path class="lg-arc lg-a1" d={MARK.arcInner} stroke-width="8" stroke-linecap="round" />
    <path class="lg-arc lg-a2" d={MARK.arcOuter} stroke-width="8" stroke-linecap="round" style="stroke: var(--muted, #8b98a8)" />
    <path class="lg-echo" d={MARK.arcOuter} stroke-width="4" stroke-linecap="round" style="stroke: var(--muted, #8b98a8)" />
    <path class="lg-tv" d={MARK.tv} stroke-width="8.5" stroke-linecap="round" stroke-linejoin="round" />
    <path class="lg-stem" d={MARK.tStem} stroke-width="14" stroke-linecap="round" />
    <path class="lg-bar" d={MARK.tBar} stroke-width="14" stroke-linecap="round" />
    <path class="lg-accent" d={MARK.tAccent} stroke-width="7.5" stroke-linecap="round" style="stroke: var(--muted, #8b98a8)" />
  </svg>
  {#if variant === 'lockup'}
    <span class="word" dir="ltr"><b>{BRAND}</b><i>{BRAND_SUFFIX}</i></span>
  {/if}
</span>

<style>
  .logo { display: inline-flex; align-items: center; gap: 10px; color: var(--text, #fff); line-height: 1; }
  svg { flex: none; display: block; overflow: visible; }
  .lg-echo { opacity: 0; }
  .word { display: inline-flex; align-items: baseline; gap: 6px; }
  b { font-size: 20px; font-weight: 700; letter-spacing: -0.01em; }
  i { font-style: normal; font-size: 11px; font-weight: 600; letter-spacing: 0.14em; color: var(--muted); }
</style>
