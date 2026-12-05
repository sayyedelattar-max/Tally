// Reads SRT / WebVTT subtitle text into timed cues for the built-in player.
export type Cue = { s: number; e: number; text: string };

const T = /(?:(\d+):)?(\d{1,2}):(\d{2})[.,](\d{1,3})\s*-->\s*(?:(\d+):)?(\d{1,2}):(\d{2})[.,](\d{1,3})/;
const secs = (h: string | undefined, m: string, s: string, ms: string) => (+(h ?? 0)) * 3600 + +m * 60 + +s + +ms.padEnd(3, '0') / 1000;

export function parseCues(src: string): Cue[] {
  const out: Cue[] = [];
  for (const block of src.replace(/\r/g, '').split(/\n{2,}/)) {
    const lines = block.split('\n');
    const i = lines.findIndex((l) => T.test(l));
    if (i < 0) continue;
    const m = T.exec(lines[i])!;
    const text = lines
      .slice(i + 1)
      .join('\n')
      .replace(/<[^>]*>/g, '')
      .replace(/\{\\[^}]*\}/g, '')
      .replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&amp;/g, '&').replace(/&nbsp;/g, ' ')
      .trim();
    if (text) out.push({ s: secs(m[1], m[2], m[3], m[4]), e: secs(m[5], m[6], m[7], m[8]), text });
  }
  return out.sort((a, b) => a.s - b.s);
}

/** The text on screen at time `t` (binary search; cues rarely overlap). */
export function cueAt(cues: Cue[], t: number): string {
  let lo = 0, hi = cues.length - 1, best = -1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    if (cues[mid].s <= t) { best = mid; lo = mid + 1; } else hi = mid - 1;
  }
  for (let k = best; k >= 0 && k > best - 4; k--) if (t < cues[k].e) return cues[k].text;
  return '';
}
