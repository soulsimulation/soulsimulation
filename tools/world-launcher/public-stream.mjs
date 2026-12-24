// A world's public stream read once, as a new viewer reads it, for what the launcher says about a world: its Souls'
// names (soul-names-worker.mjs) and its things (things-worker.mjs). Runs on a worker thread; nothing is read that a
// viewer is not given.
import { createHash } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { cbor } from './soul-names.mjs';

// The viewers' origin joins a generation's files into a few objects (#5239, v2/tools/origin/origin.mjs): blocks from a
// fixed start, the last to a multiple of STEP, each file as its length (4 bytes) and its bytes.
const STEP = 4, LEAST = 8, MOST = { parts: 128, words: 1024 };

/**
 * The newest generation of `stream` (an absolute URL): its `baseline` and that baseline's words (`said`), and `whole()`,
 * the public state now, as node records, with every words file read, oldest first. `whole` plays the parts after the
 * baseline on `replica`, the page's own two files (`{js, wasm}`); it is null when there are none to play or no replica.
 */
export async function openStream({ stream, replica: files, signal }) {
  const get = async (rel) => {
    const r = await fetch(new URL(rel, stream), { signal });
    if (!r.ok) throw new Error(`${rel.split('/').pop()}-${r.status}`);
    return Buffer.from(await r.arrayBuffer());
  };
  /** Files 0 to `newest` of one sort (`parts`, or their `words`), in order: joined, and the few past the last object alone. */
  const filesTo = async (dir, newest, sort) => {
    const end = newest + 1 < LEAST ? 0 : Math.floor((newest + 1) / STEP) * STEP, asks = [];
    for (let from = 0; from < end; from += MOST[sort]) {
      const to = Math.min(from + MOST[sort], end) - 1;
      asks.push(get(`${dir}${from}-${to}.${sort}`).then((b) => {
        const out = [];
        for (let at = 0; at < b.length;) { const size = b.readUInt32BE(at); out.push(b.subarray(at + 4, at += 4 + size)); }
        if (out.length !== to - from + 1) throw new Error('joined-short');
        return out;
      }));
    }
    for (let n = end; n <= newest; n++) asks.push(get(`${dir}${n}${sort === 'words' ? '.text' : ''}`).then((b) => [b]));
    return (await Promise.all(asks)).flat();
  };
  const pointer = cbor(await get('pointer')), generation = pointer.get(8), newest = pointer.get(1);
  if (!(generation instanceof Uint8Array)) throw new Error('no-generation');   // an old stream with no baseline
  const id = Buffer.from(generation).toString('hex'), dir = `g/${id}/`;
  const [baseline, said] = await Promise.all([get(`${dir}baseline`), get(`${dir}baseline.text`)]);
  // a generation is named by its baseline's SHA-256
  if (createHash('sha256').update(baseline).digest('hex') !== id) throw new Error('baseline-digest');
  const play = async () => {
    const parts = Number.isSafeInteger(newest) ? newest : -1;
    const [acts, texts, header, replica] = await Promise.all([filesTo(dir, parts, 'parts'), filesTo(dir, parts, 'words'),
      get(`../../../headers/${Buffer.from(pointer.get(3)).toString('hex')}`),
      Promise.all([readFile(files.js), readFile(files.wasm)]).then(async ([js, wasm]) => {
        const m = await import(`data:text/javascript;base64,${js.toString('base64')}`);
        await m.default({ module_or_path: wasm });
        return m;
      })]);
    const player = replica.StreamPlayer.fromBaseline(header, baseline);
    for (const act of acts) player.playDeferred(act);
    if (acts.length) player.verify();
    return { records: cbor(player.snapshot()), said: [said, ...texts] };
  };
  return { baseline, said, more: Number.isSafeInteger(newest), whole: files ? play : null };
}
