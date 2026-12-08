<script lang="ts">
  // A password box with an eye button that shows or hides what was typed.
  import Icon from './Icon.svelte';
  import { t } from '../lib/store.svelte';
  let { value = $bindable(''), placeholder = '', required = false, label = '', cls = '', readonly = false }: { value?: string; placeholder?: string; required?: boolean; label?: string; cls?: string; readonly?: boolean } = $props();
  let shown = $state(false);
</script>

<span class="se">
  <input class={cls} dir="ltr" type={shown ? 'text' : 'password'} bind:value {placeholder} {required} {readonly} autocomplete="off" spellcheck="false" aria-label={label || undefined} />
  <button type="button" class="eye" aria-pressed={shown} aria-label={shown ? t('pw.hide') : t('pw.show')} title={shown ? t('pw.hide') : t('pw.show')} onclick={() => (shown = !shown)}><Icon name={shown ? 'eyeoff' : 'eye'} size={18} /></button>
</span>

<style>
  .se { position: relative; display: flex; flex: 1; min-width: 0; }
  .se input { flex: 1; min-width: 0; padding-inline-end: 44px; }
  .eye { position: absolute; inset-inline-end: 4px; top: 50%; translate: 0 -50%; width: 36px; height: 36px; display: grid; place-items: center; border-radius: 50%; color: var(--muted); }
  .eye:hover, .eye[aria-pressed='true'] { color: var(--text); background: color-mix(in srgb, var(--text) 10%, transparent); }
</style>
