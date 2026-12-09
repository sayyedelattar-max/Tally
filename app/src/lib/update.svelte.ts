// Updates: the app asks GitHub Releases for a newer signed build. Only an anonymous GET; the install happens only after the person clicks.
import { inApp } from './backend';

export const upd = $state({ state: 'idle' as 'idle' | 'checking' | 'none' | 'found' | 'installing' | 'error', version: '', notes: '', error: '' });
let pending: any = null;

export async function checkUpdate(): Promise<boolean> {
  if (!inApp) return false;
  upd.state = 'checking'; upd.error = '';
  try {
    const { check } = await import('@tauri-apps/plugin-updater');
    const u = await check();
    if (!u) { upd.state = 'none'; return false; }
    pending = u; upd.version = u.version; upd.notes = u.body ?? ''; upd.state = 'found';
    return true;
  } catch (e) { upd.state = 'error'; upd.error = String(e); return false; }
}

export async function installUpdate() {
  if (!pending) return;
  upd.state = 'installing';
  try {
    await pending.downloadAndInstall();
    const { relaunch } = await import('@tauri-apps/plugin-process');
    await relaunch();
  } catch (e) { upd.state = 'error'; upd.error = String(e); }
}
