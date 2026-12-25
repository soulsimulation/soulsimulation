// What a message to the creator's agent is about, sent with it: the thing or place selected in Build, a box drawn or a
// point clicked there, and where the camera stands and looks. So "make THAT one red" reaches the agent with the id of
// that one. The panel shows each part before it is sent (GodModal.tsx `AboutLine`) and each can be left out; nothing
// else of the page, the account or another person goes with it.
//
// The creator's mailbox carries words alone, so it travels as the message's last line, `about: {…}`. The Soul client
// takes that line off and gives its agent the facts beside the words (src/daemon/mail-about.mjs there); a client from
// before it reads the line as words, ids included. It belongs to one message: sending it clears what was chosen.
import { useSyncExternalStore } from 'react';
import { namingOf, shortKind, type BuildNode } from '../v2-engine/creator-build.ts';

type P3 = [number, number, number];
/** What is chosen in Build: a node's id, a box ([x0, z0, x1, z1]) or a point on the ground, metres, the world's frame. */
export type Chosen = { selected?: string; box?: [number, number, number, number]; point?: P3 };
export type View = { from: P3; to: P3 };
export type About = { selected?: { id: string; name?: string; kind?: string }[]; more?: number; box?: [number, number, number, number]; point?: P3; view?: View };

let now: Chosen | null = null;
const subs = new Set<() => void>();
/** Build's choice, kept while the God panel takes Build's place; null: nothing. */
export const chosen = (): Chosen | null => now;
export function choose(c: Chosen | null): void {
  const next = c && (c.selected || c.box || c.point) ? c : null;
  if (JSON.stringify(next) === JSON.stringify(now)) return;
  now = next; for (const f of [...subs]) f();
}
export const useChosen = (): Chosen | null => useSyncExternalStore((f) => { subs.add(f); return () => { subs.delete(f); }; }, chosen, () => null);

const r2 = (n: number) => Math.round(n * 100) / 100 + 0;
const plain = (k: string) => k.replace(/@.*$/, '');
const oneLine = (t: string) => t.replace(/[\p{C}\p{Zl}\p{Zp}]+/gu, ' ').trim().slice(0, 60);
/** A node's id as a creator's commands take it. */
const commandId = (id: string) => id.replace(/\.(\d+)$/, '-$1');

/** What is chosen, as it is sent: a selected node by its id, name and kind as the stream shows it now; one that has left
 *  the world, or that the stream has not shown yet, is not named. Null when nothing is left. */
export function aboutOf(c: Chosen | null, nodes: ReadonlyMap<string, BuildNode> | null): About | null {
  const n = c?.selected ? nodes?.get(c.selected) : undefined, name = n ? oneLine(namingOf(n).name) : '';
  const about: About = { ...(n ? { selected: [{ id: commandId(n.id), ...(name ? { name } : {}), kind: plain(n.kind) }] } : {}),
    ...(c?.box ? { box: c.box.map(r2) as About['box'] } : {}), ...(c?.point ? { point: c.point.map(r2) as P3 } : {}) };
  return Object.keys(about).length ? about : null;
}

/** The parts as the owner reads them, each with the key it is left out by. */
export function partsOf(a: About | null): { key: 'selected' | 'box' | 'point' | 'view'; words: string }[] {
  if (!a) return [];
  const things = (a.selected ?? []).map((s) => s.name || (s.kind ? shortKind(s.kind) : 'a thing'));
  return [...(things.length ? [{ key: 'selected' as const, words: things.join(', ') + (a.more ? ` and ${a.more} more` : '') }] : []),
    ...(a.box ? [{ key: 'box' as const, words: 'the box you drew' }] : []), ...(a.point ? [{ key: 'point' as const, words: 'the spot you clicked' }] : []),
    ...(a.view ? [{ key: 'view' as const, words: 'your view' }] : [])];
}

/** The longest message the mailbox takes and the longest `about` line, bytes. */
export const MESSAGE_BYTES = 2000, LINE_BYTES = 700;
const bytes = (t: string) => new TextEncoder().encode(t).length;
const START = 'about: ';

/** `words` with what they are about as their last line. The words are never cut: a line with no room for it loses the
 *  view first, then the names, then goes whole. */
export function withAbout(words: string, about: About | null): string {
  if (!about) return words;
  const { view, ...rest } = about, bare = { ...rest, ...(rest.selected ? { selected: rest.selected.map(({ id }) => ({ id })) } : {}) };
  const line = [{ ...rest, ...(view ? { view: { from: view.from.map(r2), to: view.to.map(r2) } } : {}) }, rest, bare].filter((a) => Object.keys(a).length).map((a) => START + JSON.stringify(a))
    .find((l) => bytes(l) <= LINE_BYTES && bytes(words) + 1 + bytes(l) <= MESSAGE_BYTES);
  return line ? `${words}\n${line}` : words;
}

/** A sent message as the command log shows it: the owner's words, and what they were about in words. */
export function wordsOf(text: string): { text: string; about?: string } {
  const at = text.lastIndexOf(`\n${START}{`);
  if (at <= 0 || text.indexOf('\n', at + 1) >= 0) return { text };
  try { return { text: text.slice(0, at), about: partsOf(JSON.parse(text.slice(at + 1 + START.length)) as About).map((p) => p.words).join(' · ') || undefined }; } catch { return { text }; }
}
