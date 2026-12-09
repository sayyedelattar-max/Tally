// Launch sound, synthesised with Web Audio (no audio files). Timed to the splash animation: a soft sweep as the TV draws,
// a tick when the T builds, two rising pings as the signal arcs appear, then a warm chord. Quiet by design.
export function playLaunch(volume = 0.5) {
  try {
    const AC = window.AudioContext ?? (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
    const ctx = new AC();
    void ctx.resume();
    const t0 = ctx.currentTime + 0.05;
    const master = ctx.createGain();
    master.gain.value = 0.22 * volume;
    master.connect(ctx.destination);
    const tone = (freq: number, at: number, dur: number, peak: number, type: OscillatorType = 'sine') => {
      const o = ctx.createOscillator(); const g = ctx.createGain();
      o.type = type; o.frequency.value = freq;
      g.gain.setValueAtTime(0.0001, t0 + at);
      g.gain.exponentialRampToValueAtTime(peak, t0 + at + 0.02);
      g.gain.exponentialRampToValueAtTime(0.0001, t0 + at + dur);
      o.connect(g); g.connect(master); o.start(t0 + at); o.stop(t0 + at + dur + 0.05);
    };
    // 1. sweep while the TV draws
    const o = ctx.createOscillator(); const f = ctx.createBiquadFilter(); const g = ctx.createGain();
    o.type = 'sawtooth'; o.frequency.setValueAtTime(110, t0 + 0.2); o.frequency.exponentialRampToValueAtTime(440, t0 + 1.1);
    f.type = 'lowpass'; f.frequency.setValueAtTime(300, t0 + 0.2); f.frequency.exponentialRampToValueAtTime(2400, t0 + 1.1);
    g.gain.setValueAtTime(0.0001, t0 + 0.2); g.gain.exponentialRampToValueAtTime(0.35, t0 + 0.7); g.gain.exponentialRampToValueAtTime(0.0001, t0 + 1.25);
    o.connect(f); f.connect(g); g.connect(master); o.start(t0 + 0.2); o.stop(t0 + 1.3);
    // 2. tick as the T bar sweeps in
    tone(880, 1.2, 0.18, 0.5, 'triangle');
    // 3. two rising pings for the signal arcs
    tone(1319, 1.52, 0.6, 0.45);
    tone(1760, 1.66, 0.8, 0.4);
    // 4. warm resolving chord (A major) with the wordmark
    [440, 554.4, 659.3].forEach((fr, i) => tone(fr, 1.75 + i * 0.03, 1.5, 0.3));
    setTimeout(() => void ctx.close(), 4000);
  } catch { /* audio unavailable: stay silent */ }
}
