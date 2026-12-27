// #11506: the turn buttons of Build. A press turns by one step at once, a button held down turns on.
import { useEffect, useRef } from 'react';

/** Held so long, a button turns on, a step each `EVERY_MS`; the keys keep the same pace. */
const HOLD_MS = 350;
export const EVERY_MS = 110;

export function TurnButtons({ step, letGo }: { step: (way: 1 | -1, held: boolean) => void; letGo: () => void }) {
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined), live = useRef({ step, letGo }); live.current = { step, letGo };
  const up = () => { if (timer.current === undefined) return; clearTimeout(timer.current); timer.current = undefined; live.current.letGo(); };
  useEffect(() => { window.addEventListener('blur', up); return () => { window.removeEventListener('blur', up); up(); }; }, []);
  const down = (way: 1 | -1) => {
    clearTimeout(timer.current); live.current.step(way, true);
    const on = () => { live.current.step(way, true); timer.current = setTimeout(on, EVERY_MS); };
    timer.current = setTimeout(on, HOLD_MS);
  };
  const button = (way: 1 | -1, side: 'left' | 'right', words: string, key: string) => <button type="button" className="gp-btn gp-small gp-hold" data-build-turn={side} title={`Turn 15° ${side} (${key}); hold to turn on`} aria-label={`turn ${side}`}
    onPointerDown={(e) => { if (e.button !== 0) return; e.currentTarget.setPointerCapture?.(e.pointerId); down(way); }} onPointerUp={up} onPointerCancel={up} onLostPointerCapture={up} onContextMenu={(e) => e.preventDefault()}
    onClick={(e) => { if (e.detail === 0) live.current.step(way, false); /* by the keyboard: a press with no pointer */ }}>{words}</button>;
  return <>{button(1, 'left', '↺ 15°', '[')}{' '}{button(-1, 'right', '↻ 15°', ']')}</>;
}
