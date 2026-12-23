// The release probe's creator edits (#9551): what release-probe.mjs does with each `--cli` folder, and what it may say of
// it. A test creator places one barrel about once a second while the release comes in, through the client the world serves
// today (`node eden.mjs god ...`), to show that no edit is lost or done twice. Nothing here opens a browser.
//
// The folder is a creator's Souls folder, as tools/release/probe-creator.mjs leaves it: the served client `eden.mjs`, its
// paired home `.souls`, and `seat.json` ({ok: true}, or {ok: false, why} when the creator could not be seated).
//
// An edit is measured only when it was placed. 0.194 to 0.197 asked the old engine's tool, which the worlds no longer
// answer: 0 of 84 to 100 edits placed, so "lost 0, duplicates 0", and the check passed. `notMeasured` names that case, and
// a loop that placed nothing from the release on: such a run never passes.
import { execFile } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

export const KIND = 'eden:barrel';
/** An edit's field for the name Souls see a thing by, in an export (the client's `ABOUT.title`). */
const TITLE = 4;
/** The barrels' spots on the open ground (metres), 1.5 m apart, clear of the middle, where people arrive: a refused spot
 *  is passed over. Once they have all been asked for, the barrels are read back and taken away (a release may be waited
 *  for an hour), so an edit is refused for the world's reasons and never for the probe's own. */
const COLS = 14, ROWS = 14;
export const spotOf = (k) => { const i = k % (COLS * ROWS); return [6 + 1.5 * (i % COLS), -9.75 + 1.5 * Math.floor(i / COLS)]; };
export const ROUND = COLS * ROWS;
/** How long the client's copy may take to hold what the world has answered, before a missing edit is lost. */
const SETTLE_MS = 20_000;

const pause = (ms) => new Promise((r) => setTimeout(r, ms));
/** The last JSON object a command printed, or null. */
export function answerOf(text) {
  for (const l of String(text ?? '').trim().split('\n').reverse()) {
    try { const j = JSON.parse(l); if (j && typeof j === 'object' && !Array.isArray(j)) return j; } catch { /* not a JSON line */ }
  }
  return null;
}
/** A refusal's own name; only a name-shaped word is kept (the bar is public), never an answer's text. */
const codeOf = (r) => (!r.answer ? 'no-answer' : /^[a-z][A-Za-z0-9._-]{0,60}$/.test(r.answer.code ?? '') ? r.answer.code : 'refused');

/** What a folder lacks to edit with, or null. */
export function seatMissing(dir) {
  let seat = null; try { seat = JSON.parse(readFileSync(join(dir, 'seat.json'), 'utf8')); } catch { /* a folder paired by hand has none */ }
  if (seat?.ok === false) return `no creator's seat: ${String(seat.why ?? 'no reason given').slice(0, 200)}`;
  return existsSync(join(dir, 'eden.mjs')) && existsSync(join(dir, '.souls')) ? null : 'no creator\'s seat: the folder holds no paired client';
}

/** `node eden.mjs god <words>` in the folder, with only what an agent's shell has. → {code, ms, answer, out} */
export const godIn = (dir) => (words, timeout = 240_000) => new Promise((yes) => {
  const s = Date.now(), env = { PATH: process.env.PATH, HOME: process.env.HOME, SOULS_HOME: join(dir, '.souls'), BRAIN_MODE: 'fake', ...(process.env.TMPDIR ? { TMPDIR: process.env.TMPDIR } : {}) };
  execFile(process.execPath, [join(dir, 'eden.mjs'), 'god', ...words], { cwd: dir, timeout, maxBuffer: 64 << 20, env },
    (err, stdout, stderr) => yes({ code: err ? (err.code ?? 1) : 0, ms: Date.now() - s, answer: answerOf(stdout), out: `${stdout}${stderr}`.trim() }));
});

/** Any run of the probe, for `placedIn`. */
const ANY_RUN = '[0-9a-z]+';
/** The things of an export (`souls-world/1`) this run placed: [{id, name}], one a thing. */
export function placedIn(world, runId) {
  const of = new RegExp(`^z1-${runId}-\\d+$`);
  return (world.nodes ?? []).flatMap((n) => {
    const ref = n.fields?.[TITLE]?.map?.[0]?.[1]?.id, name = world.words?.[ref];
    return of.test(name ?? '') ? [{ id: n.id, name }] : [];
  });
}

/** Places an edit about every `every` ms until `stopped()`, then reads the world back and takes its own barrels away.
 *  A call that fails is tried again up to 3 times, as an agent would: the world is read first, and an edit that did land
 *  is not sent twice. `file`: where the client writes the world. `at()`: the probe's clock.
 *  → {calls, placed: [{name, id, from, at, ms, attempt}], failures, retries, lost, duplicates, unclean, notSeated?, swept?, readError?, cleanup?} */
export async function editLoop({ dir, runId, stopped, at, file, every = 1000, keep = false, god = godIn(dir), sleep = pause, settleMs = SETTLE_MS }) {
  const c = { dir, calls: 0, placed: [], failures: [], retries: 0, slowestMs: 0, unclean: 0, lost: [], duplicates: [] };
  const missing = seatMissing(dir);
  if (missing) { c.notSeated = missing; return c; }
  const read = async (of = runId) => {
    const r = await god(['export', file]);
    if (r.answer?.ok !== true) throw Object.assign(new Error(codeOf(r)), { out: r.out.slice(-300) });
    return placedIn(JSON.parse(readFileSync(file, 'utf8')), of);
  };
  const remove = async (things) => {
    const refused = [];
    // half an edit's 256 operations: what a kind brings with it counts too
    for (let i = 0; i < things.length; i += 128) {
      const r = await god(['batch', JSON.stringify(things.slice(i, i + 128).map((x) => ({ op: 'remove', node: x.id })))]);
      if (r.answer?.ok !== true) refused.push(codeOf(r));
    }
    return refused;
  };
  let round = [];   // placed and not yet read back
  // what is in the world now, held against what was answered as placed; then this run's own barrels go
  const settle = async () => {
    let there = null, lost = [];
    for (const until = Date.now() + settleMs; ;) {
      try { there = await read(); delete c.readError; } catch (e) { c.readError = e.message; }
      lost = there ? round.filter((p) => !there.some((x) => x.id === p.id)).map((p) => p.name) : [];
      if ((there && !lost.length) || Date.now() >= until) break;
      await sleep(1000);
    }
    c.lost.push(...lost);
    if (!there) return;   // not read: the round is kept, and read with the next
    round = [];
    const count = new Map(); for (const x of there) count.set(x.name, (count.get(x.name) ?? 0) + 1);
    c.duplicates.push(...[...count].filter(([n, k]) => k > 1 && !c.duplicates.includes(n)).map(([n]) => n));
    c.inWorld = (c.inWorld ?? 0) + there.length;
    if (keep || !there.length) return;
    c.cleanup ??= { refused: [] };
    c.cleanup.refused.push(...await remove(there));
    try { c.cleanup.left = (await read()).length; delete c.cleanup.error; } catch (e) { c.cleanup.error = e.message; }
  };
  const landed = (p) => { c.placed.push(p); round.push(p); };
  try {
    // a run that was stopped, or lost the world, left its barrels on these spots: they go first (by the probe's own names)
    try { const old = await read(ANY_RUN); if (old.length) c.swept = { found: old.length, refused: await remove(old) }; } catch (e) { c.swept = { error: e.message }; }
    let ground = null, lastStart = 0, spot = 0;
    for (let n = 1; !stopped(); n++) {
      const name = `z1-${runId}-${n}`;
      let done = false;
      for (let attempt = 0; attempt < 4 && !done; attempt++) {
        if (attempt) {
          c.retries++; await sleep(1000);
          const there = (await read().catch(() => [])).find((x) => x.name === name);
          if (there) { done = true; landed({ name, id: there.id, from: at(), at: at(), ms: 0, attempt, byRetry: true }); break; }
        }
        if (!keep && spot >= ROUND) { await settle(); spot = 0; }
        const wait = lastStart + every - Date.now(); if (wait > 0) await sleep(wait);
        lastStart = Date.now();
        const from = at(); c.calls++;
        let r = null;
        if (!ground) { r = await god(['describe']); ground = r.answer?.nodes?.find((x) => /:ground(@|$)/.test(x.kind ?? ''))?.id ?? null; }
        if (ground) r = await god(['place', KIND, '--in', ground, '--at', spotOf(spot++).join(','), '--title', name]);
        c.slowestMs = Math.max(c.slowestMs, r.ms);
        if (r.ms > 5000) (c.slow ??= []).push({ name, from, ms: r.ms, code: r.code, out: r.out.slice(-1500) });
        const id = r.answer?.ok === true ? Object.values(r.answer.names ?? {})[0] : null;
        if (id) { done = true; landed({ name, id, from, at: at(), ms: r.ms, attempt }); break; }
        const clean = !!r.answer;   // the client answers one line of JSON, a refusal too: anything else is a crash or a page
        if (!clean) c.unclean++;
        c.failures.push({ name, from, at: at(), ms: r.ms, code: codeOf(r), clean, out: r.out.slice(-300) });
      }
      if (!done) c.failures.push({ name, at: at(), gaveUp: true });
    }
    await settle();
  } finally { await god(['quit'], 30_000); }   // the client's background process is this loop's own
  return c;
}

/** How often each refusal came, by its name. */
export const failureCodes = (loops) => {
  const by = {};
  for (const f of loops.flatMap((c) => c.failures)) if (!f.gaveUp) by[f.code] = (by[f.code] ?? 0) + 1;
  return by;
};

/** Why a folder's edits say nothing of the release, or null: "lost 0, duplicates 0" of none placed is no result.
 *  `releasedAt`: when the release was told to have landed (the probe's clock), null when it never was. */
export function notMeasured(c, releasedAt) {
  const [worst] = Object.entries(failureCodes([c])).sort((a, b) => b[1] - a[1]);
  const why = worst ? `; ${worst[1]} of ${c.calls} calls answered ${worst[0]}` : '';
  if (c.notSeated) return c.notSeated;
  if (!c.placed.length) return `no edit was placed${why}`;
  if (releasedAt !== null && !c.placed.some((p) => p.from >= releasedAt)) return `no edit was placed after the release${why}`;
  if (c.readError) return `the world could not be read back (${c.readError})`;
  return null;
}
