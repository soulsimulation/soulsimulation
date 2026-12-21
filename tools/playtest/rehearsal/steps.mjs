// A cast's steps, sent through a Soul's client: a scripted member's in every run, a stand-in's in a dry run.
import { sleep } from '../lib/clock.mjs';

/** Codes a step is sent again for: another Soul's act holds the thing, the way is busy, the one it needs is not there yet. */
export const AGAIN = ['thing-reserved', 'souls:no-way', 'souls:held-thing-busy', 'place-way-taken', 'daemon-not-answering'];
/** An answer's refusal code, or null: the command's own, or its act's as the world ended it. */
export const codeOf = (a) => (a?.ok === false || a?.phase === 'refused' || a?.phase === 'failed' ? String(a.code ?? a.reason ?? 'refused')
  : (a?.receipt?.answers ?? []).find((x) => x.answer === 'refused')?.reason ?? null);
export const bound = (words, things) => words.map((w) => w.replace(/\{(\w+)\}/g, (_, k) => things[k]));
/** Whether a listener's answer says the turn is this Soul's. */
export const myTurn = (a) => /"your (turn|move)/.test(JSON.stringify(a ?? {}));

/** `run(words)` → the client's JSON answer. Steps at the same time go one after another, as one Soul does things.
 *  → [{at, words, code, tries}] */
export async function runSteps({ steps, startAt, endAt, things, run, over = () => false, againFor = 60_000, pause = sleep, now = Date.now }) {
  const did = [];
  const send = async (words, until, again) => {
    for (let tries = 1; ; tries++) {
      const code = codeOf(await run(bound(words, things)));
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
      if (myTurn(await run(['next', '--within', `${left}s`])) && !over()) { await send(s.turns[k], until, s.again); k++; }
    }
  }
  return did;
}
