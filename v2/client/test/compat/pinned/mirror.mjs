// A second copy of the world kept beside a daemon's, from the frames that go by on its socket and nothing else: what the
// relays of `served/speech.test.mjs` and `served/ground-walk.test.mjs` read (soulsimulation/soulsimulation#8347). The
// view's entries are applied by the pinned client's own keeper, as the daemon applies them; this is what the world's
// answers do to it.
//
// The daemon asks for hashes for two reasons, and its frames do not say which: to compare its whole copy, or to fetch one
// body that came near (`sync/near.mjs`), when it leaves whatever else differs alone. Taken as a compare, a body's fetch
// never ended here: what else differed was never sent. Each entry was then held for the compare's end, so the next
// compare, which asks only for what the daemon lacks, did not end either, and the copies never met again.
//
// So nothing here waits on what the daemon meant. Every record that goes by is kept by its hash, and after each answer:
// all of the newest hashes' records seen or held, the copy takes them, as a compare; else each body that came near, all
// of whose records are, is put in the copy, as a fetch. An entry is applied as it comes, and again after either.

/**
 * `copy` a `wire.Copy`; `Keep` (`sync/keep.mjs`), `encode`, `belowOf` (`sync/apply.mjs`), `decode`, `idText` and
 * `sequenceOf` (`brief/copy.mjs`) the pinned client's.
 */
export function mirrorOf({ copy, Keep, encode, belowOf, decode, idText, sequenceOf }) {
  const hex = (b) => Buffer.from(b).toString('hex');
  const asked = new Map(); // a records request's number → its hashes
  const seen = new Map(); // hash → the record, as the world sent it (empty: withheld)
  const near = new Map(); // a body that came near → the newest entry heard then
  let version = null, now = null, fetching = false, wanted = [];
  const keep = new Keep({ copy, version: () => sequenceOf(version), canAsk: () => fetching,
    near: { askRoots: () => 0, ask: (hashes) => { wanted = hashes; return 1; }, took: () => {} } });
  const frame = (n, hashes) => encode(new Map([[20, n], [22, hashes.map((h) => seen.get(h))]]));

  /** Whether every record under the newest hashes is held or was seen; walks on from where it stopped. */
  function whole() {
    const todo = now.missing.splice(0);
    while (todo.length) {
      const h = todo.pop(), b = copy.record(h) ? null : seen.get(h);
      if (b === undefined) now.missing.push(h);
      else if (b?.length) for (const c of belowOf(decode(b))) todo.push(c.h);
    }
    return now.missing.length === 0;
  }

  /** The newest hashes taken as a compare's; false when a record is missing after all (one let go since `whole`). */
  function compared() {
    const at = copy.onHashes(now.bytes);
    for (let n = 1; ; n++) {
      const ask = copy.next(BigInt(n));
      if (ask.length === 0) break;
      const hashes = decode(ask).get(22).map(hex);
      if (!hashes.every((h) => seen.has(h))) { now.missing = [...now.roots]; return false; }
      copy.onRecords(frame(n, hashes));
    }
    const done = JSON.parse(copy.finish());
    version = at;
    keep.compared({ hashes: now.bytes, done });
    for (const [id, seq] of near) if (seq < sequenceOf(version)) near.delete(id); // what it was fetched for is in
    now = null;
    return true;
  }

  /** Body `id` put in the copy as the newest hashes have it, once each record on the way to it was seen. */
  function placed(id) {
    keep.nearWanted = new Map([[id, 0]]);
    keep.nearNeed = 0; // the daemon judges whether the answer is too old; one it refuses it asks again
    fetching = true;
    keep.fetchNear();
    fetching = false;
    let answered = keep.near.job !== null && keep.nearAnswer(0, false, now.bytes);
    while (keep.near.job) {
      if (!wanted.every((h) => seen.get(h)?.length)) { keep.near.stop(); answered = false; break; }
      keep.nearAnswer(1, false, frame(1, wanted));
    }
    keep.nearWanted.clear();
    return answered;
  }

  function settle() {
    if (!now || (whole() && (compared() || (whole() && compared())))) return;
    for (const id of near.keys()) if (!now.placed.has(id) && placed(id)) now.placed.add(id);
  }

  return {
    keep,
    /** A sign-in: what an earlier socket was asked for is not answered on this one. */
    signedIn() { keep.signedIn(); near.clear(); asked.clear(); now = null; },
    /** A request the daemon sent, decoded. */
    ask(m) { if (m.has(22) && !m.has(21)) asked.set(m.get(20), m.get(22).map(hex)); },
    /** An answer of the world's, decoded, and its bytes; whether it was one of the copy's. */
    answer(m, bytes) {
      if (m.has(25) || m.has(21)) {
        for (const [h, b] of seen) if (!b.length) seen.delete(h); // whether a record is withheld can have changed
        const roots = m.get(21).filter((h) => h?.length).map(hex);
        now = { bytes: Uint8Array.from(bytes), roots, missing: [...roots], placed: new Set() };
      } else if (m.has(22) && asked.has(m.get(20))) {
        const hashes = asked.get(m.get(20));
        asked.delete(m.get(20));
        hashes.forEach((h, k) => seen.set(h, m.get(22)[k]));
      } else return false;
      settle();
      return true;
    },
    /** An item of the view: its kind, decoded, `raw` the entry in it decoded, and of the view's own entries its `seq`
     *  and how many `changes` it has (`stream`). */
    item(kind, item, raw = null, stream = null) {
      keep.item(kind, item);
      if (kind === 2) {
        for (const id of item.get(3) ?? []) near.delete(idText(id));
        for (const id of item.get(2) ?? []) near.set(idText(id), keep.entrySeq);
      }
      if (stream) keep.entry(raw, stream); else if (kind === 9) keep.addressed(raw);
    },
    /** Whether the copy stands at these roots (the daemon's, from its `status`). */
    at(roots) {
      const mine = JSON.parse(copy.roots());
      const ids = Object.keys(mine);
      return ids.length === Object.keys(roots ?? {}).length && ids.every((id) => roots[id] === mine[id]);
    },
  };
}
