// #11506: Undo and Redo in Build's bar and on the keys, for what was made by hand on this page (hand-edits.ts).
import { useEffect, useRef, useSyncExternalStore } from 'react';
import type { V2Creator } from '../v2-engine/creator-socket.ts';
import { handEdits, keyTurns, turnByHand, type Which } from './hand-edits.ts';
import { refusedName, refusedPlainly } from './refused-plainly.ts';

const icon = (d: string) => <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true"><path d={d} fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" /></svg>;
const UNDO = icon('M5.5 3.5 2.5 6.5l3 3M2.8 6.5h6.7a3.5 3.5 0 0 1 0 7H7'), REDO = icon('M10.5 3.5l3 3-3 3M13.2 6.5H6.5a3.5 3.5 0 0 0 0 7H9');
const NONE: Record<Which, string> = { undo: 'Nothing you made here is left to undo. Older edits are in God Mode.', redo: 'There is nothing to redo.' };

/** `turned`: told when an edit was undone or redone. */
export function HandUndo({ creator, busy, setBusy, setNote, turned }: { creator: Promise<V2Creator>; busy: boolean; turned?: () => void; setBusy: (on: boolean) => void; setNote: (n: { text: string; bad?: boolean; name?: string } | null) => void }) {
  const edits = handEdits(creator), undos = useSyncExternalStore(edits.watch, edits.undos), redos = useSyncExternalStore(edits.watch, edits.redos);
  /** Presses not carried out yet: one made while the world still answers is kept, and has its turn. */
  const waiting = useRef<Which[]>([]), at = useRef(false);
  const next = useRef(() => {});
  next.current = () => {
    if (busy || at.current || !waiting.current.length) return;
    const which = waiting.current.shift()!; at.current = true; setBusy(true); setNote(null);
    void turnByHand(creator, which).then((said) => { turned?.(); setNote({ text: said ?? NONE[which] }); }, (e: Error) => { waiting.current = []; setNote({ text: refusedPlainly(e.message), bad: true, name: refusedName(e.message) }); })
      .finally(() => { at.current = false; setBusy(false); next.current(); });
  };
  const press = useRef((which: Which) => { waiting.current.push(which); next.current(); }).current;
  useEffect(() => { next.current(); }, [busy]);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const t = e.target, which = keyTurns(e);
      if (!which || (t instanceof HTMLElement && (/^(INPUT|SELECT|TEXTAREA)$/.test(t.tagName) || t.isContentEditable))) return;
      e.preventDefault(); e.stopPropagation(); if (!e.repeat) press(which); // held down it is still one
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  }, [press]);
  return <div className="gm-tool-group" role="group" aria-label="Undo and redo what you made here">
    <button type="button" className="gp-btn gp-small" data-hand-undo={undos} disabled={!undos} title="Undo what you made last here (Ctrl or Cmd Z)" aria-label="undo" onClick={() => press('undo')}>{UNDO}</button>
    <button type="button" className="gp-btn gp-small" data-hand-redo={redos} disabled={!redos} title="Redo (Ctrl or Cmd Shift Z)" aria-label="redo" onClick={() => press('redo')}>{REDO}</button>
  </div>;
}
