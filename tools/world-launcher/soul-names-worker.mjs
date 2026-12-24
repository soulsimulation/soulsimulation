// #8167: one read of a world's public stream for its Souls' names (soul-names.mjs), on a thread of its own: the
// pointer, then the baseline of the generation it names and that baseline's words, answered as `{names: [[grant, name],
// ...]}`. Asked then for the `parts`, it reads those after the baseline with their words, plays them on the replica the
// world's page loads, as the page does (public-stream.mjs), and answers `{names, whole: true}`. A failure is `{error}`.
import { parentPort, workerData } from 'node:worker_threads';
import { openStream } from './public-stream.mjs';
import { addWords, cbor, namesOf, namesOfRecords } from './soul-names.mjs';

const { stream, readMs, replica } = workerData;

async function run() {
  const more = new Promise((ok) => parentPort.once('message', ok)), words = new Map();
  const s = await openStream({ stream, replica, signal: AbortSignal.timeout(readMs) });
  addWords(words, s.said);
  const names = [...namesOf(cbor(s.baseline), words)];
  // no part after it, or no replica to play one on: the baseline is all there is to read
  if (!s.more || !s.whole) return parentPort.postMessage({ names, whole: true });
  parentPort.postMessage({ names });
  await more;
  const now = await s.whole();
  parentPort.postMessage({ names: [...namesOfRecords(now.records, now.said)], whole: true });
}
run().catch((e) => parentPort.postMessage({ error: e?.message ?? String(e) }));
