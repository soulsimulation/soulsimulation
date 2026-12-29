// What a message to the creator's agent is about, sent with it: the thing or place selected in Build, a box drawn or a
// point clicked there, and where the camera stands and looks. So "make THAT one red" reaches the agent with the id of
// that one. The panel shows each part before it is sent (GodModal.tsx `AboutLine`) and each can be left out; nothing
// else of the page, the account or another person goes with it.
//
// The creator's mailbox carries words alone, so it travels as the message's last line, `about: {…}`. The Soul client
// takes that line off and gives its agent the facts beside the words (src/daemon/mail-about.mjs there); a client from
// before it reads the line as words. So the line holds ids and numbers alone: a thing's name can be anybody's words, and
// never goes among the owner's; the panel looks the name up by the id. It belongs to one message: sending it clears
// what was chosen.
import { useSyncExternalStore } from 'react';
import { isThing, namingOf, placedAt, shortKind, type BuildNode } from '../v2-engine/creator-build.ts';

type P3 = [number, number, number];
/** What is chosen in Build: a node's id, a box ([x0, z0, x1, z1]) or a point on the ground, metres, the world's frame. */
export type Chosen = { selected?: string; box?: [number, number, number, number]; point?: P3 };
export type View = { from: P3; to: P3 };
export type About = { selected?: { id: string; at?: [number, number] }[]; more?: number; box?: [number, number, number, number]; point?: P3; view?: View };

let now: Chosen | null = null;
const subs = new Set<() => void>();
/** Build's choice, kept while the God panel takes Build's place; null: nothing. */
export const chosen = (): Chosen | null => now;
export function choose(c: Chosen | null): void {
  const next = c && (c.selected || c.box || c.point) ? c : null;
  if (JSON.stringify(next) === JSON.stringify(now)) return;
  now = next; for (const f of [...subs]) f();
}
const watch = (f: () => void) => { subs.add(f); return () => { subs.delete(f); }; };
export const useChosen = (): Chosen | null => useSyncExternalStore(watch, chosen, () => null);
let viewGoes = true;
/** Whether the owner's view goes with a message: until they leave it out, and then not again in this visit unless they put it back. */
export const useViewGoes = (): boolean => useSyncExternalStore(watch, () => viewGoes, () => true);
export function sendView(on: boolean): void { if (on !== viewGoes) { viewGoes = on; for (const f of [...subs]) f(); } }

const r2 = (n: number) => Math.round(n * 100) / 100 + 0;
const oneLine = (t: string) => t.replace(/[\p{C}\p{Zl}\p{Zp}]+/gu, ' ').trim().slice(0, 60);
/** A node's id as a creator's commands take it. */
const commandId = (id: string) => id.replace(/\.(\d+)$/, '-$1');

type Nodes = ReadonlyMap<string, BuildNode> | null;

/** What is chosen, as it is sent: a selected node by its id, and where a thing stands (x, z). One that has left the
 *  world, or that the stream has not shown yet, does not go. Null when nothing is left. */
export function aboutOf(c: Chosen | null, nodes: Nodes): About | null {
  const n = c?.selected ? nodes?.get(c.selected) : undefined, at = n && nodes && isThing(n) ? placedAt(nodes, n.id) : null;
  const about: About = { ...(n ? { selected: [{ id: commandId(n.id), ...(at ? { at: [r2(at[0]), r2(at[2])] as [number, number] } : {}) }] } : {}),
    ...(c?.box ? { box: c.box.map(r2) as About['box'] } : {}), ...(c?.point ? { point: c.point.map(r2) as P3 } : {}) };
  return Object.keys(about).length ? about : null;
}

/** What this page last called a thing, by the id commands take: the log still names one that has gone since. */
const called = new Map<string, string>();
function nameOf(id: string, nodes: Nodes): string {
  const n = nodes?.get(id.replace(/-(\d+)$/, '.$1'));
  if (n) called.set(id, oneLine(namingOf(n).name) || shortKind(n.kind));
  return called.get(id) ?? 'a thing';
}

export type Part = 'selected' | 'box' | 'point' | 'view';
/** The parts as the owner reads them, each with the key it is left out by. */
export function partsOf(a: About | null, nodes: Nodes): { key: Part; words: string }[] {
  if (!a) return [];
  const things = (a.selected ?? []).map((s) => nameOf(s.id, nodes));
  return [...(things.length ? [{ key: 'selected' as const, words: things.join(', ') + (a.more ? ` and ${a.more} more` : '') }] : []),
    ...(a.box ? [{ key: 'box' as const, words: 'the box you drew' }] : []), ...(a.point ? [{ key: 'point' as const, words: 'the spot you clicked' }] : []),
    ...(a.view ? [{ key: 'view' as const, words: 'your view' }] : [])];
}

/** The longest message the mailbox takes, bytes. */
export const MESSAGE_BYTES = 2000;
const bytes = (t: string) => new TextEncoder().encode(t).length;
const START = 'about: ', FAR = 1e6, far: P3 = [-999_999.99, -999_999.99, -999_999.99];
/** The longest a view is written: what has room with it has room with any. */
export const ANY_VIEW: View = { from: far, to: far };

/** `words` with what they are about as their last line. A view farther than the client reads does not go. */
export function withAbout(words: string, about: About | null): string {
  const { view, ...rest } = about ?? {}, near = view && [...view.from, ...view.to].every((v) => Math.abs(v) < FAR);
  const line = { ...rest, ...(near ? { view: { from: view.from.map(r2), to: view.to.map(r2) } } : {}) };
  return Object.keys(line).length ? `${words}\n${START}${JSON.stringify(line)}` : words;
}

/** What has room beside `words` in one message, and the parts that have none (long texts in letters of several bytes).
 *  The words are never cut: the view goes first, then the spot, the box, and the selected thing last. Asked before
 *  sending with `ANY_VIEW` in the view's place, so the panel says what will not go, and what it shows does go. */
export function roomFor(words: string, about: About | null): { about: About | null; left: Part[] } {
  const a: About = { ...about }, left: Part[] = [];
  for (const key of ['view', 'point', 'box', 'selected'] as const) {
    if (bytes(withAbout(words, a)) <= MESSAGE_BYTES) break;
    if (a[key]) { delete a[key]; left.push(key); }
  }
  return { about: a.selected || a.box || a.point || a.view ? a : null, left };
}

/** A sent message as the command log shows it: the owner's words, and what they were about in words. */
export function wordsOf(text: string, nodes: Nodes): { text: string; about?: string } {
  const at = text.lastIndexOf(`\n${START}{`);
  if (at <= 0 || text.indexOf('\n', at + 1) >= 0) return { text };
  try { return { text: text.slice(0, at), about: partsOf(JSON.parse(text.slice(at + 1 + START.length)) as About, nodes).map((p) => p.words).join(' · ') || undefined }; } catch { return { text }; }
}
