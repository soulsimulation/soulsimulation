// #10216: one job of things.mjs on a thread of its own: `list` reads a world's things from its public stream; `glb`
// fetches a place's models, as a viewer does, and joins them (glb-join.mjs). Answers one message.
import { createHash } from 'node:crypto';
import { parentPort, workerData } from 'node:worker_threads';
import { joinGlbs } from './glb-join.mjs';
import { openStream } from './public-stream.mjs';
import { cbor } from './soul-names.mjs';
import { thingsOf } from './things.mjs';

/** The most model bytes one place's file is made from. */
const MOST = 64 * 1024 * 1024;
const { world, place, parts, readMs } = workerData, signal = AbortSignal.timeout(readMs);

async function list() {
  const read = async () => {
    const s = await openStream({ stream: world.stream, replica: world.replica, signal });
    if (!s.whole) throw new Error('no-replica');
    return s.whole();
  };
  // once more after a dropped connection, or a generation that ended while it was read
  return { things: thingsOf(await read().catch((e) => { if (signal.aborted) throw e; return read(); }), cbor) };
}

/** One model's bytes; null only when the world no longer serves it. Any other failure is tried once more, then fails the
 *  file: a hole in a building is never passed off as something removed. */
async function model(hash, again = true) {
  try {
    const r = await fetch(new URL(hash, world.uploads), { signal });
    if (r.status === 404 || r.status === 410) return null;
    if (!r.ok) throw new Error(`upload-${r.status}`);
    return Buffer.from(await r.arrayBuffer());
  } catch (e) { if (!again || signal.aborted) throw e; return model(hash, false); }
}

async function glb() {
  const hashes = [...new Set(parts.models.map((m) => m.hash))], got = new Map();
  let sum = 0;
  const next = async () => {
    for (let h; (h = hashes.pop());) {
      const b = await model(h);
      if (!b) { got.set(h, null); continue; }   // removed since the world was read: left out, and said
      if ((sum += b.length) > MOST) throw Object.assign(new Error('too-large'), { tooLarge: true });
      got.set(h, b);
    }
  };
  await Promise.all(Array.from({ length: 6 }, next));
  const { bytes, left } = joinGlbs({
    name: place.name, models: parts.models.map((m) => ({ ...m, bytes: got.get(m.hash) })),
    // the middle of its outline, on the ground, is the file's origin
    origin: [0, 1].map((i) => (Math.min(...place.outline.map((p) => p[i])) + Math.max(...place.outline.map((p) => p[i]))) / 2),
    extras: { world: world.name, from: world.url, about: place.about, licence: 'What each maker stated is in asset.copyright. Where nothing is stated, ask the world\'s creator before publishing or selling this.' },
    without: parts.left,
  });
  return { bytes, etag: createHash('sha256').update(bytes).digest('hex'), left: [...parts.left, ...left] };
}

(workerData.do === 'glb' ? glb() : list()).then((m) => parentPort.postMessage(m), (e) => parentPort.postMessage(e?.tooLarge ? { tooLarge: true } : { error: e?.message ?? String(e) }));
