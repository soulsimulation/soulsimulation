// #8108: the scripted mind of one Soul in the fifty-Souls load, and the seeded plan of when each mind acts. No model.
// `plan` is pure: the same arm, count, length and seed give the same plan. `act` is one turn: it reads what this Soul's
// own client says (`look`, `find`), picks something it can see, and runs the client's own commands. Which thing it
// picks depends only on the plan's number for that turn and on what the client answered.
import { SHAPES, schedule, summarize } from '../../../../tools/bench/capacity/profiles/shapes.mjs';

/** What a Soul does with a turn, shares in percent (an estimate: a gathering's ordinary things). */
export const MIX = Object.freeze({ walk: 30, say: 22, sit: 17, gesture: 11, look: 8, table: 6, carry: 6 });
/** The party minute: every Soul acts within this many seconds, and every second one speaks to a neighbour. */
export const PARTY = Object.freeze({ withinS: 10, lengthS: 60 });
/** Uneven only: a tenth of the Souls stop their client at the window's middle and come back this much later. */
export const AWAY = Object.freeze({ share: 0.1, forS: 45, spreadS: 20 });

const mixOf = { value: MIX, source: '#8108: a gathering\'s ordinary things' };
/** A small seeded generator (mulberry32) from any text. */
export function rngOf(text) {
  let a = 2166136261;
  for (let i = 0; i < text.length; i++) a = Math.imul(a ^ text.charCodeAt(i), 16777619);
  return () => { a = (a + 0x6d2b79f5) >>> 0; let t = a; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
}

/**
 * When each Soul's mind acts, and what it means to do. `uneven` is the shared `event` shape (skewed rates, runs and
 * pauses, crowd moments, half of the Souls arriving in the first two minutes) with every Soul present once it has come,
 * and a tenth going away and coming back at the middle; `even` is `uniform` at the pace that intends as many acts.
 * Both end in the party minute. → {arm, n, seconds, seed, partyAt, souls: [{i, arrive, away: [from, to] | null,
 * acts: [{at, kind, pick, party?}]}], summary}
 */
export function plan({ arm, n, seconds, seed }) {
  const loadS = seconds - PARTY.lengthS;
  if (loadS <= 0) throw new Error(`a window is longer than the party minute (${PARTY.lengthS} s)`);
  const event = { ...SHAPES.agents.event, name: 'fifty-event', presence: { value: 1, source: '#8108: every Soul comes' }, mix: mixOf };
  const uneven = schedule(event, n, loadS, seed);
  let sched = uneven;
  if (arm === 'even') sched = schedule({ ...SHAPES.agents.uniform, name: 'fifty-uniform', mix: mixOf }, n, loadS, seed, { actSec: (n * loadS) / Math.max(1, uneven.summary.acts) });
  else if (arm !== 'uneven') throw new Error(`--arms: ${arm} is not even or uneven`);
  const r = rngOf(`${seed}|${arm}|party`), order = Array.from({ length: n }, (_, i) => i).sort((a, b) => rngOf(`${seed}|away|${a}`)() - rngOf(`${seed}|away|${b}`)());
  const goes = new Set(arm === 'uneven' ? order.slice(0, Math.round(AWAY.share * n)) : []);
  const souls = sched.agents.map((a) => {
    const from = loadS / 2 + rngOf(`${seed}|away-at|${a.i}`)() * AWAY.spreadS, away = goes.has(a.i) ? [from, from + AWAY.forS] : null;
    const acts = a.acts.filter((x) => !away || x.at < away[0] || x.at >= away[1]).map(({ at, kind, pick }) => ({ at, kind, pick }));
    acts.push({ at: Math.round((loadS + r() * PARTY.withinS) * 1000) / 1000, kind: a.i % 2 ? 'say' : 'gesture', pick: Math.floor(r() * 2 ** 31), party: true });
    return { i: a.i, arrive: a.arrive ?? 0, away, acts };
  });
  return { arm, n, seconds, seed, partyAt: loadS, souls, summary: summarize(souls.map((s) => ({ ...s, stays: [[s.arrive, seconds]] })), seconds) };
}

const WALK_TO = ['table', 'bench', 'tree', 'podium', 'pavilion', 'mat', 'lamp', 'fire circle'];
const WORDS = ['Good to see you here.', 'Shall we sit down for a while?', 'I am going to look around.', 'Have you been to the kitchen yet?', 'What a day for it.', 'I will be back in a moment.'];
const of = (xs, k) => (xs.length ? xs[k % xs.length] : null);
/** The ids `look`'s `here` lines name (`name (id, 7 m)`), in its order. */
export const idsHere = (look) => (look?.here ?? []).map((l) => /\(([0-9a-f]{32}-\d+)[,)]/.exec(String(l))?.[1]).filter(Boolean);
/** The names in `souls_near` (`Name (1 m)`), nearest first. */
export const namesNear = (look) => (look?.souls_near ?? []).map((l) => String(l).replace(/ \([^()]*\)$/, '').trim()).filter(Boolean);
/** The first `join <id>` command `to_join` offers for a thing with a free place. */
export const joinHere = (look) => (look?.to_join ?? []).map((l) => /`join ([0-9a-f]{32}-\d+)`/.exec(String(l))?.[1]).filter(Boolean)[0] ?? null;

/**
 * One turn of a Soul's mind. `cli(...words)` runs the client's command and gives its JSON answer. `partner`: the other
 * of this Soul's pair (`{name, cli, busy}`), `load`: the pair's own load
 * (`{name, at: [x, z] in metres, trips}`); `self`: what this mind remembers of itself
 * (`seated`); `nap(ms)` waits. → {did, thing?}
 */
export async function act({ kind, pick }, { cli, self = {}, partner = null, load = null, nap }) {
  if (kind === 'look') { const l = await cli('look'); const id = of(idsHere(l), pick); if (id) await cli('inspect', id); return { did: 'look' }; }
  if (kind === 'gesture') { await cli('act', 'wave'); return { did: 'gesture' }; }
  if (kind === 'say') {
    const to = of(namesNear(await cli('look')).slice(0, 3), pick), words = of(WORDS, pick >>> 3);
    await (to ? cli('say', '--to', to, words) : cli('say', words));
    return { did: to ? 'say-to' : 'say' };
  }
  // on a seat it took: it gets up first, as the client's help teaches
  if (self.seated) { await cli('act', 'stand', '--wait'); self.seated = false; }
  if (kind === 'table') {
    const table = joinHere(await cli('look'));
    if (table) {
      const joined = await cli('join', table);
      if (joined.ok !== false && joined.joined) { await nap(20_000); await cli('leave', table); return { did: 'table', thing: table }; }
      return { did: 'table-refused', thing: table };
    }
    kind = 'sit';
  }
  if (kind === 'carry' && partner && load) return carry({ cli, partner, load, nap });
  if (kind === 'sit') {
    const found = ((await cli('find', pick % 3 ? 'free chair' : 'free bench', '--limit', '12')).found ?? []).filter((f) => f.id && f.metres !== undefined);
    const first = of(found, pick >>> 2), other = of(found, (pick >>> 2) + 1);
    if (first) { const a = await cli('act', ...[...new Set([first.id, other.id])].map((id) => `sit:${id}`)); self.seated = a.ok !== false; return { did: 'sit', thing: first.id }; }
  }
  // a walk: to one of the things the look lists, or to one found by its word
  let to = null;
  if (pick % 2) to = of(idsHere(await cli('look')), pick >>> 1);
  to ??= of(((await cli('find', of(WALK_TO, pick >>> 1), '--limit', '12')).found ?? []).filter((f) => f.id && f.metres !== undefined && f.metres < 120), pick >>> 4)?.id ?? null;
  if (!to) return { did: 'nothing-seen' };
  await cli('act', `walk:${to}`);
  return { did: 'walk', thing: to };
}

/** A pair carries its load 3 m, and the next time back, by the commands `help carry` teaches, each after the answer to the one before.
 *  It stops at the first refusal, lets go, and says at which step. */
async function carry({ cli, partner, load, nap }) {
  const thing = ((await cli('find', load.name, '--limit', '1')).found ?? [])[0], refused = (a) => !a || a.ok === false || a.phase === 'refused';
  if (!thing) return { did: 'carry-no-load' };
  partner.busy = true;
  if (partner.seated) { await partner.cli('act', 'stand', '--wait'); partner.seated = false; }
  let crew = null, joined = false;
  const steps = [
    ['grip', async () => { const [a, b] = await Promise.all([cli('carry', 'grip', thing.id, 'front'), partner.cli('carry', 'grip', thing.id, 'back')]); return refused(a) ? a : b; }],
    ['offer', async () => { const a = await cli('carry', 'offer', partner.name); crew = a.crew ?? null; return a; }],
    // the offer reaches the partner's client a moment after it is made: asked again until it is heard, 5 s at most
    ['accept', async () => {
      let a = await partner.cli('carry', 'accept');
      for (let k = 0; k < 10 && a.code === 'carry-no-offer'; k++) { await nap(500); a = await partner.cli('carry', 'accept'); }
      joined = !refused(a); crew ??= a.crew ?? null; return a;
    }],
    ['lift', () => cli('carry', 'lift', crew, thing.id)],
    ['to', () => cli('carry', 'to', crew, load.trips++ % 2 ? `${load.at[0]},${load.at[1]}` : `${load.at[0]},${load.at[1] + 3}`)],
    ['set-down', () => cli('carry', 'set-down', crew)],
  ];
  try {
    for (const [name, step] of steps) {
      const a = await step();
      if (refused(a)) return { did: `carry-${name}-refused`, thing: thing.id, code: a?.code ?? a?.receipt?.answers?.at(-1)?.reason ?? null };
    }
    return { did: 'carry', thing: thing.id };
  } finally {
    if (crew) await Promise.all([cli('carry', 'leave', crew), ...(joined ? [partner.cli('carry', 'leave', crew)] : [])]);
    await nap(0);
    partner.busy = false;
  }
}
