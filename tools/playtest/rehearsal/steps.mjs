// A cast's steps, sent through a Soul's client: a scripted member's in every run, a stand-in's in a dry run.
import { sleep } from '../lib/clock.mjs';

/** Codes a step is sent again for: another Soul's act holds the thing, the way is busy, the one it needs is not there yet. */
export const AGAIN = ['thing-reserved', 'souls:no-way', 'souls:held-thing-busy', 'place-way-taken', 'daemon-not-answering'];
/** An answer's refusal code, or null: the command's own, or its act's as the world ended it. */
export const codeOf = (a) => (a?.ok === false || a?.phase === 'refused' || a?.phase === 'failed' ? String(a.code ?? a.reason ?? 'refused')
  : (a?.receipt?.answers ?? []).find((x) => x.answer === 'refused')?.reason ?? null);
export const bound = (words, things) => words.map((w) => w.replace(/\{(\w+)\}/g, (_, k) => things[k]));
/** Whether a listener's lines say that act `words` (`act <verb>:<id> …`) is this Soul's to send now: the turn at that thing is its, or
 *  that very move is open. Another move's line there (`your move: act deal:<id>`) is not it. */
export const myTurn = (a, words) => {
  const [verb, id] = String(words[1]).split(':');
  return (a?.lines ?? [a]).some((l) => l && ((l.what === 'your-turn' && l.activity === id) || (l.what === 'your-move' && JSON.stringify(l).includes(`act ${verb}:${id}`))));
};

/** Where a new Soul lands in the town, [x, z] metres: its middle lawn. */
export const LANDING = [0, 0];
/** A walk's metres a second over the straight line, slower than the body's own: a real way bends. Measured: 117 m to the
 *  music room in 104 s. */
export const WALK = 1.1;
/** A thing's [x, z] from the town's list: its own place added to those of what it is in (turned rooms are read unturned:
 *  a few metres off at most). */
export function whereIs(nodes, id) {
  const by = new Map(nodes.map((n) => [String(n.id), n])), at = [0, 0];
  for (let n = by.get(String(id)); n; n = by.get(String(n.parent))) { at[0] += n.at?.[0] ?? 0; at[1] += n.at?.[2] ?? 0; }
  return at;
}
/** Each step with its `at_s`: one with `arrive_s` sets out the walk's expected time before it. `where`: [x, z] by name. */
export const setOut = (steps, where) => steps.map((s) => (Number.isFinite(s.arrive_s)
  ? { ...s, at_s: s.arrive_s - Math.ceil(Math.hypot(where[s.to][0] - LANDING[0], where[s.to][1] - LANDING[1]) / WALK) } : s));

/** `run(words)` → the client's JSON answer. Steps at the same time go one after another, as one Soul does things.
 *  → [{at, words, code, tries}] */
export async function runSteps({ steps, startAt, endAt, things, run, over = () => false, againFor = 60_000, pause = sleep, now = Date.now }) {
  const did = [];
  const send = async (words, until, again, told = {}) => {
    for (let tries = 1; ; tries++) {
      const answer = await run(bound(words, things)), code = codeOf(answer);
      // a refusal that names another act (`told`: a word of it → the acts to send instead, one after another)
      const instead = code ? Object.entries(told).find(([word]) => JSON.stringify(answer).includes(word))?.[1] : null;
      if (instead) {
        did.push({ at: now(), words, code, tries });
        for (const w of instead) if (over() || await send(w, until, again)) return code;
        return null;
      }
      if (!code || !(AGAIN.includes(code) || again?.includes(code)) || now() + 2000 > until || over()) { did.push({ at: now(), words, code, tries }); return code; }
      await pause(2000);
    }
  };
  for (const s of [...steps].sort((a, b) => a.at_s - b.at_s)) {
    while (now() < startAt + s.at_s * 1000 && !over()) await pause(Math.min(500, startAt + s.at_s * 1000 - now()));
    if (over()) break;
    if (s.do) { await send(s.do, now() + againFor, s.again); continue; }
    const until = Math.min(endAt, startAt + s.until_s * 1000);
    // the client's listener takes no less than 10 s
    for (let k = 0; k < s.turns.length && now() + 10_000 <= until && !over();) {
      const left = Math.min(60, Math.floor((until - now()) / 1000));
      const turn = Array.isArray(s.turns[k]) ? { do: s.turns[k] } : s.turns[k];
      if (!myTurn(await run(['next', '--within', `${left}s`]), bound(turn.do, things)) || over()) continue;
      await pause((s.think_s ?? 0) * 1000);
      await send(turn.do, until, s.again, turn.told); k++;
    }
  }
  return did;
}
