// #11506: Build's Undo and Redo turn what was made by hand on this page, and nothing else. The world's own "undo the
// newest" takes the newest edit of the creator's side, and the creator's agent is on that side too: pressed while the
// agent builds, it would take back the agent's work. So each edit made in Build is kept here by its number (`first`,
// kept-edits.ts) and turned by that number alone.
import type { V2Creator } from '../v2-engine/creator-socket.ts';
import { refusedName } from './refused-plainly.ts';

export type Which = 'undo' | 'redo';

export class HandEdits {
  private readonly lists: Record<Which, number[]> = { undo: [], redo: [] };
  private readonly told = new Set<() => void>();
  watch = (f: () => void): (() => void) => { this.told.add(f); return () => { this.told.delete(f); }; };
  /** How many can be undone or redone. */
  readonly undos = () => this.lists.undo.length;
  readonly redos = () => this.lists.redo.length;
  /** An edit made by hand, by the log entries its receipt lists: a new one leaves nothing to redo. One that wrote nothing is none. */
  did(entries: readonly number[]): void {
    if (!entries.length) return;
    this.lists.undo.push(Math.min(...entries)); this.lists.redo = []; this.tell();
  }
  next(which: Which): number | undefined { return this.lists[which].at(-1); }
  /** The newest was turned, or could not be. Its number is from now on that of the write that turned it (`replica::edit::kept`). */
  turned(which: Which, entries: readonly number[]): void {
    this.lists[which].pop();
    if (entries.length) this.lists[which === 'undo' ? 'redo' : 'undo'].push(Math.min(...entries));
    this.tell();
  }
  private tell() { for (const f of this.told) f(); }
}

const kept = new WeakMap<object, HandEdits>();
/** The edits made by hand through this sign-in's creator: they outlast Build, which goes while God Mode is open. */
export function handEdits(creator: object): HandEdits {
  let h = kept.get(creator); if (!h) kept.set(creator, h = new HandEdits());
  return h;
}

/** Turns the newest edit made by hand and says what that did; null when none is left. One the world no longer has in that
 *  state (undone in God Mode or by the agent since, or too old) is passed over for the one before it. */
export async function turnByHand(creator: Promise<Pick<V2Creator, 'turn'>>, which: Which, edits: HandEdits = handEdits(creator)): Promise<string | null> {
  for (let first = edits.next(which); first !== undefined; first = edits.next(which)) {
    try { const r = await (await creator).turn(which, first); edits.turned(which, r.entries); return r.said; }
    catch (e) { if (refusedName((e as Error).message) !== 'undo.not-kept') throw e; edits.turned(which, []); }
  }
  return null;
}

/** What a key asks for: Ctrl or Cmd with Z undoes, with Shift and Z, or with Y, redoes. */
export function keyTurns(e: { key: string; ctrlKey: boolean; metaKey: boolean; shiftKey: boolean; altKey: boolean }): Which | null {
  if (e.ctrlKey === e.metaKey || e.altKey) return null;
  const k = e.key.toLowerCase();
  return k === 'z' ? (e.shiftKey ? 'redo' : 'undo') : k === 'y' && e.ctrlKey && !e.shiftKey ? 'redo' : null;
}
