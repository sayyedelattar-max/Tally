// Keeping the active playlist current: one place used by the Home button, the background timer and Settings.
import { api, inApp } from './backend';
import { ui, t, toast, loadRegistry } from './store.svelte';

export const refresh = $state({ busy: false, updatedAt: 0 });

export async function syncInfo() {
  if (!inApp) return;
  try {
    const r = await api.playlists();
    refresh.updatedAt = r.items.find((x) => x.id === r.active)?.updatedAt ?? 0;
  } catch {}
}

/** `manual` forces a download now and always says what happened; the timer only acts when the copy is old. */
export async function refreshNow(manual: boolean) {
  if (!inApp || refresh.busy) return;
  const hours = Number(ui.settings.refreshHours ?? 6);
  if (!manual && !hours) return;
  refresh.busy = true;
  try {
    const r = await api.autoRefresh(manual ? 0 : hours * 3600);
    await syncInfo();
    if (r) {
      const d = r[1] - r[0];
      toast(d > 0 ? t('toast.newChans').replace('{n}', String(d)) : manual ? t('toast.upToDate') : t('toast.updatedPl'));
      loadRegistry().catch(() => {});
    } else if (manual) toast(t('toast.upToDate'));
  } catch (e) {
    if (manual) toast(String(e));
  } finally {
    refresh.busy = false;
  }
}

/** "20 min ago" in the app's language. */
export function ago(ts: number): string {
  if (!ts) return '';
  const m = Math.max(0, Math.round((Date.now() / 1000 - ts) / 60));
  if (m < 1) return t('ago.now');
  if (m < 60) return t('ago.min').replace('{n}', String(m));
  const h = Math.round(m / 60);
  if (h < 48) return t('ago.hour').replace('{n}', String(h));
  return t('ago.day').replace('{n}', String(Math.round(h / 24)));
}
