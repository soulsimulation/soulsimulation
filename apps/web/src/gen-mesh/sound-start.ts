// #6854: the soundscape (sound.ts with its plan, music, voice, flute and the piano score) is loaded on the page's first
// gesture, not in its first phase: nothing sounds before one (browsers refuse audio until then). The AudioContext is
// made here, inside that gesture, so a browser that allows audio only within the gesture itself (Safari) starts it.
// #10218: it is the page's one context: making one holds the picture (over 100 ms), so whatever sounds (the soundscape,
// the thunder) asks for this one and never closes it. The sound layer's own listeners wake it on every later gesture.
import { loadAlone } from '../start/quietly.ts';

const GESTURES = ['pointerdown', 'keydown', 'touchstart', 'touchend', 'click'] as const;
let context: AudioContext | null = null, loading: Promise<void> | null = null;

/** The page's sound context; null before the first gesture, or without Web Audio. */
export const pageSound = (): AudioContext | null => context;
/** The same, made if there is none yet: only for a gesture's work. */
export function openPageSound(): AudioContext | null {
  try { if (!context && typeof AudioContext !== 'undefined') context = new AudioContext(); } catch { context = null; }
  return context;
}

function first() {
  for (const ev of GESTURES) window.removeEventListener(ev, first, { capture: true });
  if (loading) return;
  void openPageSound()?.resume().catch(() => {});
  // a load that fails (the network dropped) is tried again on the next gesture
  loading = loadAlone(() => import('./sound.ts')).then((s) => s.soundGesture(), () => { loading = null; listen(); });
}
const listen = () => { for (const ev of GESTURES) window.addEventListener(ev, first, { capture: true, passive: true }); };

if (typeof window !== 'undefined') listen();
