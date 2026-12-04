// Subtitles the user picked for a movie or an episode. Files live in the app's data folder, so they
// keep working offline; this only remembers which files belong to which title.
export type SavedSub = { fileId: number; lang: string; release: string; path: string };
const KEY = 'elara.subs';

function all(): Record<string, SavedSub[]> {
  try { return JSON.parse(localStorage.getItem(KEY) ?? '{}'); } catch { return {}; }
}
function put(m: Record<string, SavedSub[]>) {
  try { localStorage.setItem(KEY, JSON.stringify(m)); } catch {}
}
export const subsOf = (k: string): SavedSub[] => all()[k] ?? [];
export const subPaths = (k: string): string[] => subsOf(k).map((s) => s.path);
export function addSub(k: string, s: SavedSub) {
  const m = all();
  m[k] = [...(m[k] ?? []).filter((x) => x.fileId !== s.fileId), s];
  put(m);
}
export function removeSub(k: string, fileId: number) {
  const m = all();
  m[k] = (m[k] ?? []).filter((x) => x.fileId !== fileId);
  if (!m[k].length) delete m[k];
  put(m);
}
