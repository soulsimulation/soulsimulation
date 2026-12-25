// #10212: at page start the world's state was asked for only once the replica (its WASM) had come, though its address
// stands in the pointer, which comes first. Here the page reads that address itself, so that both come side by side. What
// the pointer says is still the replica's to say: what was asked for ahead counts only for the generation and the header
// the replica reads in it, and every check of the bytes stays where it was. Otherwise all goes as before.
import { decode } from './profile.ts';
import { unreadFormat } from '../stream-format.ts';

type Bytes = Promise<Uint8Array | null>;
/** How the reader asks for one of them, with the time limits it always gives them. */
export type Ask = (file: string, what: 'header' | 'baseline' | 'words', head?: (b: Uint8Array) => void) => Bytes;
export type Ahead = { generation: string; header: string; files: { header: Bytes; baseline: Bytes; words: Bytes }; /** The baseline's first bytes, when this page cannot read its format: the rest was not read. */ unread: Uint8Array | null };

const hex = (b: Uint8Array) => Array.from(b, (n) => n.toString(16).padStart(2, '0')).join('');

/** The generation and the header a pointer names (`replica::stream`: fields 8 and 3), or null: it names no generation, or
 *  is nothing this page can read. */
export function namedBy(pointer: Uint8Array): { generation: string; header: string } | null {
  try {
    const m = decode(pointer), generation = m instanceof Map ? m.get(8) : null, header = m instanceof Map ? m.get(3) : null;
    return generation instanceof Uint8Array && generation.length === 32 && header instanceof Uint8Array && header.length ? { generation: hex(generation), header: hex(header) } : null;
  } catch { return null; }
}

/** Asks for what the first pointer names: the header, the baseline and its words. */
export function askAhead(pointer: Uint8Array, ask: Ask): Ahead | null {
  const named = namedBy(pointer); if (!named) return null;
  const at = `g/${named.generation}/`;
  const ahead: Ahead = { ...named, unread: null, files: {
    words: ask(`${at}baseline.text`, 'words'),
    header: ask(`../../../headers/${named.header}`, 'header'),
    baseline: ask(`${at}baseline`, 'baseline', (b) => { if (unreadFormat(b) !== null) { ahead.unread = b; throw new Error('stream-format'); } }),
  } };
  for (const file of Object.values(ahead.files)) file.catch(() => {}); // said by whoever takes it
  return ahead;
}
