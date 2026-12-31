// busy/happened.mjs — what truly happened in a recording of a busy world (#10942), read from the world's own public
// history and from nothing else: who, what kind, where, from when to when, how it ended and how many.
//
//   node tools/film/camera-reel/busy/happened.mjs <recording folder>      reads it again and writes happened.json, numbers.json
//
// `factsOf` turns the history's entries into plain facts, `happenings` the facts into scenes, `judge` asks for each
// planned scene whether the happenings hold it. The timetable is read by `judge` alone.
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { inflateRawSync } from 'node:zlib';
import { isMain } from '../../../lib/is-main.mjs';
import { bundlesOf } from '../../recording-meta/moments.mjs';
import { placesIn } from '../../launch-video/v2-history.mjs';
import { dayIndexKey } from '../../../../apps/web/src/v2-engine/history-keys.ts';
import { decode } from '../../../../apps/web/src/v2-engine/source/profile.ts';
import { generations, takeEnd } from './generations.mjs';
import { carryGrips, crewMembers, nativeId } from '../../../../apps/web/src/v2-engine/source/carry-fields.ts';

/** The least share of planned scenes that must have happened, in per cent; and the scene name of the walks before zero. */
export const GOOD_SHARE = 90, OPENING = 'before it begins';
/** The longest pause between two acts of one Soul, in seconds, in which it is still at it. */
const PAUSE = 30;
const num = (v) => (typeof v === 'bigint' ? Number(v) : v), utf8 = new TextDecoder();
const text = (v) => (v instanceof Uint8Array ? utf8.decode(v) : v ?? null);
const id = (v) => { try { return nativeId(v); } catch { return null; } };
const isMap = (v) => v instanceof Map, list = (v) => (Array.isArray(v) ? v : []);
/** `eden:dance_together_activity@12…` → `dance-together`. */
export const wordOf = (kind) => String(kind ?? '').replace(/@.*$/, '').replace(/^.*:/, '').replace(/_activity$/, '').replaceAll('_', '-');

/** One entry of a history bundle as plain facts, `{at µs, t, …}`; `links` keeps which link is whose membership. */
export function factsOfEntry(e, links) {
  const at = num(e.get(2)), node = id(e.get(6)), out = [], put = (t, more) => out.push({ at, t, ...more });
  for (const c of list(e.get(7))) {
    if (!isMap(c)) continue;
    const kind = num(c.get(1));
    if (kind === 1 && crewMembers(c.get(6)?.get?.(4))) put('activity', { activity: id(c.get(2)), kind: wordOf(c.get(3)) });
    if (kind === 5 && c.get(3) === 'souls:member') { const [body, activity] = c.get(4).map(id); links.set(id(c.get(2)), { body, activity }); put('member', { body, activity }); }
    if (kind === 6 && links.has(id(c.get(2)))) put('left', links.get(id(c.get(2))));
    if (kind === 2) put('removed', { activity: id(c.get(2)) });
    if (kind === 4 && num(c.get(3)) === 6) { const g = carryGrips(c.get(4)); if (g) put('grips', { activity: g.crew, load: g.load, phase: g.phase, holds: g.holds.map((h) => h.body) }); }
  }
  for (const ev of list(e.get(8))) {
    const name = String(ev.get(1)).replace(/^souls:/, ''), f = ev.get(2) ?? new Map();
    if (name === 'offer') put('offer', { activity: id(f.get(1)), kind: wordOf(f.get(2)), asked: list(f.get(3)).map(id), by: id(f.get(5)) });
    else if (name === 'activity-started') put('started', { activity: node });
    else if (name === 'activity-ended' || name === 'activity-expired' || name === 'offer-lapsed' || name === 'offer-declined') put(name.replace('activity-', ''), { activity: id(f.get(1)) ?? node, how: text(f.get(2)) });
    else if (name === 'form-started') put('act-began', { body: id(f.get(2)), thing: node });
    else if (name === 'act-ended') put('act', { body: id(f.get(1)), how: text(f.get(2)), act: text(f.get(12))?.replace(/^.*:/, '') ?? null, thing: id(f.get(13)) });
    else if (name === 'form-move') { const m = f.get(3); put('moves', { body: id(f.get(2)) }); if (isMap(m) && !m.get(10) && /rise$|step_out|alight/.test(text(m.get(2)) ?? '')) put('rose', { body: id(f.get(2)) }); }
    else if (name === 'move-started') put('walk', { body: id(f.get(1)) });
    else if (name === 'move-ended') put('walked', { body: id(f.get(1)), how: text(f.get(2)) });
    else if (name === 'said') put('said', { body: node, seconds: num(f.get(4)) / 1e6, reach: num(f.get(2)) / 1e3, to: id(f.get(5)), heard: list(f.get(3)).map(id) });
    else if (name === 'carry-grips') { const g = carryGrips(f); if (g) put('grips', { activity: g.crew, load: g.load, phase: g.phase, holds: g.holds.map((h) => h.body) }); }
    else if (name === 'placed') put('placed', { thing: node });
  }
  return out;
}

/** Every fact of a history folder in [fromUs, toUs], in order; memberships made before are known. */
export async function factsOf(history, { fromUs, toUs }) {
  const get = async (key) => { try { return new Uint8Array(readFileSync(join(history, key))); } catch { return null; } };
  const links = new Map(), facts = [];
  for (const day of readdirSync(join(history, 'bundles')).map(Number).filter((d) => d > 0).sort((a, b) => a - b)) {
    const index = await get(dayIndexKey(day));
    if (!index) continue;
    for await (const { stored } of bundlesOf(get, day, index)) {
      const m = decode(inflateRawSync(stored));
      if (num(m.get(3)) > toUs) break;
      for (const e of list(m.get(6)?.get(8))) facts.push(...factsOfEntry(e, links));
    }
  }
  return facts.filter((f) => f.at >= fromUs && f.at <= toUs).sort((a, b) => a.at - b.at);
}

/** The start of the first minute a world wrote while it ran, µs (the record it was seeded with stands at 0). */
export const firstMinute = (history) => Math.min(...readdirSync(join(history, 'bundles')).filter((d) => Number(d) > 1).flatMap((d) => readdirSync(join(history, 'bundles', d))).map((f) => Number(/^\d+/.exec(f)?.[0])).filter(Number.isFinite));

/** Where a body is at a moment, from its samples in order: between two samples on the line of its walk. */
export function whereabouts(places) {
  const by = new Map();
  for (const p of places) { let l = by.get(p.id); if (!l) by.set(p.id, l = []); l.push(p); }
  for (const l of by.values()) l.sort((a, b) => a.at - b.at);
  const found = (body, at) => {
    const l = by.get(body);
    if (!l) return null;
    let lo = 0, hi = l.length - 1;
    while (lo < hi) { const mid = (lo + hi + 1) >> 1; if (l[mid].at <= at) lo = mid; else hi = mid - 1; }
    const a = l[lo], b = l[lo + 1];
    if (at < a.at) return null;
    const k = b && b.at > a.at && b.at - a.at < 3e6 ? (at - a.at) / (b.at - a.at) : 0;
    return k ? a.p.map((v, i) => v + (b.p[i] - v) * k) : a.p;
  };
  const where = (body, at) => { const p = found(body, at); return p && [p[0], p[2]]; };
  return Object.assign(where, { height: (body, at) => found(body, at)?.[1] ?? null, bodies: [...by.keys()] });
}
const apart = (a, b) => (a && b ? Math.hypot(a[0] - b[0], a[1] - b[1]) : Infinity);
/** How far a `say` carries, m, where a line's record does not tell (v2/crates/sim/src/speech/mod.rs `LEAVE`), and how far the
 *  members of an activity hear each other (v2/crates/worldd/src/words.rs `CIRCLE_REACH_MM`). */
export const SAY_REACH = 5, CIRCLE_REACH = 30;
/** Bodies whose heights differ by less share a floor, m: the engine compares the floor's node, a recording gives heights. */
const ONE_FLOOR = 2;

/** Who hears a line, worked out by the engine's rule (v2/crates/worldd/src/views/subscription.rs: `circle_of`, `within_reach`,
 *  `reaches`), because the record of an ordinary `say` names no hearers (words.rs: "Not here: who else hears ordinary talk").
 *  Said by a member of an activity that has another member, it is heard by those activities' members within CIRCLE_REACH and
 *  by nobody else, however near; said by anybody else, by those within the line's reach; the Soul it was said to hears it
 *  besides when within that reach. (Its third sort of
 *  circle, a lecture's speaker and listeners, no timetable here has.) A record that does name hearers (a whisper) is taken
 *  as it is. `circles`: the members of each activity at that moment. */
export function hearersOf(line, { where, circles = [] }) {
  const { body: speaker, at } = line, reach = line.reach || SAY_REACH, here = where(speaker, at), level = (b) => where.height?.(b, at) ?? 0;
  const within = (b, metres) => apart(here, where(b, at)) <= metres && Math.abs(level(b) - level(speaker)) < ONE_FLOOR;
  const others = new Set(circles.filter((c) => c.has(speaker)).flatMap((c) => [...c]).filter((b) => b !== speaker)), say = Math.abs(reach - SAY_REACH) < 0.01;
  const heard = say && others.size ? [...others].filter((b) => within(b, CIRCLE_REACH)) : line.heard?.length ? line.heard : (where.bodies ?? []).filter((b) => b !== speaker && within(b, reach));
  if (line.to && line.to !== speaker && within(line.to, reach) && !heard.includes(line.to)) heard.push(line.to);
  return [...heard].filter((b) => b !== speaker).sort();
}

/** Acts after which a Soul stays where the act put it, and goes on, until it gets up. On a yoga mat too: asked again the
 *  world says "you are already its yogi". */
const STAYS = new Set(['sit', 'yoga', 'ride', 'board', 'play', 'lie', 'sleep', 'sail', 'drive', 'play_white', 'play_black']);
/** How long after a line the next one still belongs to the talk, µs: people at a table let half a minute go by. */
const TALK_GAP = 45e6;

/** The facts as happenings, in µs: `{kind, what, who, most, at [x, z], from, to, ended, …}`, in the order they began. */
export function happenings(facts, { fromUs, toUs, where = () => null, unheard = [] }) {
  const out = [], acts = new Map(), stays = new Map(), walks = new Map(), groups = new Map(), talks = [];
  const add = (h) => { out.push(h); return h; }, spot = (bodies, at) => { const p = bodies.map((b) => where(b, at)).filter(Boolean); return p.length ? [0, 1].map((i) => p.reduce((s, q) => s + q[i], 0) / p.length) : null; };
  const rise = (body, at) => { const s = stays.get(body); if (s) { s.to = at; s.ended = 'got up'; stays.delete(body); } };
  const group = (a, at) => { let g = groups.get(a); if (!g) groups.set(a, g = { activity: a, what: null, offered: at, started: null, members: [], asked: new Set(), by: null, lifted: null, over: null, how: null }); return g; };
  for (const f of facts) {
    // turning to somebody one speaks to is an act on one's own body: who sits, sits on (the world says `rose` when they get up)
    if (f.t === 'act-began') { if (f.thing !== f.body) rise(f.body, f.at); acts.set(f.body, { from: f.at, thing: f.thing }); }
    if (f.t === 'moves' && acts.has(f.body)) acts.get(f.body).begun ??= f.at;
    if (f.t === 'act') {
      const a = acts.get(f.body); acts.delete(f.body);
      if (!f.act) { if (f.how !== 'done' && f.how !== 'left') add({ kind: 'act', what: 'broken off', who: [f.body], most: 1, thing: a?.thing ?? f.thing, from: a?.from ?? f.at, begun: a?.begun ?? null, to: f.at, ended: f.how, failed: true }); continue; }
      const h = add({ kind: 'act', what: f.act, who: [f.body], most: 1, thing: f.thing, from: a?.from ?? f.at, begun: a?.begun ?? null, to: f.at, ended: f.how, ...(f.how === 'done' || f.how === 'left' ? {} : { failed: true }) });
      if (STAYS.has(f.act) && f.how === 'done') { rise(f.body, f.at); stays.set(f.body, add({ kind: 'stay', what: f.act, who: [f.body], most: 1, thing: f.thing, from: f.at, to: toUs, ended: 'still there at the end' })); h.led = true; }
    }
    if (f.t === 'rose') rise(f.body, f.at);
    if (f.t === 'walk') { rise(f.body, f.at); walks.set(f.body, f.at); }
    if (f.t === 'walked') { const from = walks.get(f.body); walks.delete(f.body); if (from !== undefined) { const a = where(f.body, from), b = where(f.body, f.at); add({ kind: 'walk', what: 'walk', who: [f.body], most: 1, from, to: f.at, ended: f.how, ends: [a, b] }); } }
    if (f.t === 'activity') group(f.activity, f.at).what ??= f.kind;
    if (f.t === 'offer') { const g = group(f.activity, f.at); g.what ??= f.kind; g.by ??= f.by; f.asked.forEach((b) => g.asked.add(b)); }
    if (f.t === 'member') group(f.activity, f.at).members.push({ body: f.body, joined: f.at, left: null });
    if (f.t === 'left') { const m = group(f.activity, f.at).members.findLast((x) => x.body === f.body && x.left === null); if (m) m.left = f.at; }
    if (f.t === 'started') group(f.activity, f.at).started ??= f.at;
    if (['ended', 'expired', 'offer-lapsed', 'removed'].includes(f.t) && groups.has(f.activity)) { const g = groups.get(f.activity); if (f.t !== 'offer-lapsed' || g.started === null) { g.over ??= f.at; g.how ??= f.how ?? (f.t === 'removed' ? 'everyone left' : f.t); } }
    if (f.t === 'grips') { const g = group(f.activity, f.at); g.load ??= f.load; g.what ??= 'carry'; if (g.lifted === null && f.holds.length) g.lifted = f.at; if (f.holds.length) g.held = f.at; }
    if (f.t === 'said') {
      const end = f.at + f.seconds * 1e6;
      // who was in which activity as the line was said; whom the world told the speaker that they did not hear it is out
      const circles = [...groups.values()].filter((g) => g.over === null).map((g) => new Set(g.members.filter((m) => m.left === null).map((m) => m.body)));
      const missed = unheard.filter((u) => u.who === f.body && u.to === f.to && u.at >= f.at - 1e6 && u.at < f.at + 8e6).map((u) => u.to);
      const heard = hearersOf(f, { where, circles }).filter((b) => !missed.includes(b)), party = new Set([f.body, ...heard]);
      // a line goes on with a talk when it shares two with it, who spoke or heard: what B says to C is no part of what A and
      // B said before. Two lines of one Soul that nobody heard are one row
      let t = talks.findLast((x) => { if (f.at - x.to >= TALK_GAP) return false; const both = [...party].filter((b) => x.party.has(b)).length; return both > 1 || (both === 1 && party.size === 1 && x.party.size === 1); });
      if (!t) talks.push(t = { from: f.at, to: end, speakers: new Set(), party: new Set(), lines: [] });
      t.speakers.add(f.body); party.forEach((b) => t.party.add(b)); t.to = Math.max(t.to, end); t.lines.push({ who: f.body, to: f.to, heard, at: f.at, seconds: f.seconds });
    }
  }
  for (const [body, a] of acts) add({ kind: 'act', what: 'unfinished', who: [body], most: 1, thing: a.thing, from: a.from, begun: a.begun ?? null, to: toUs, ended: 'still going at the end' });
  for (const [body, from] of walks) add({ kind: 'walk', what: 'walk', who: [body], most: 1, from, to: toUs, ended: 'still going at the end', ends: [where(body, from), where(body, toUs)] });
  for (const g of groups.values()) {
    if (!g.members.length && g.started === null) continue;
    const to = g.over ?? toUs, steps = g.members.flatMap((m) => [[m.joined, 1], [m.left ?? to, -1]]).sort((a, b) => a[0] - b[0] || a[1] - b[1]);
    let now = 0, most = 0; for (const [, d] of steps) most = Math.max(most, now += d);
    const who = [...new Set(g.members.map((m) => m.body))], begun = g.started ?? (g.lifted ?? null);
    add({ kind: begun === null ? 'invitation' : g.what === 'carry' ? 'carry' : 'activity', what: g.what, who, most, from: begun ?? g.offered, to, offered: g.offered, by: g.by, asked: [...g.asked], members: g.members, ended: g.how ?? 'still going at the end', ...(g.load ? { load: g.load, held: g.held ?? null, moved: g.lifted !== null && g.held ? apart(spot(who, g.lifted), spot(who, g.held)) : 0 } : {}) });
  }
  for (const t of talks) add({ kind: 'talk', what: t.speakers.size > 1 ? 'talk' : 'said', who: [...t.speakers], most: t.speakers.size, from: t.from, to: Math.min(t.to, toUs), lines: t.lines, ended: toUs - t.to < TALK_GAP ? 'the recording ended' : 'fell silent' });
  for (const h of out) {
    // an act is where it was done, its walk there behind it; a group is where those stand who are in it at its start
    const at = h.kind === 'walk' ? h.from : h.kind === 'act' ? h.to : Math.min(h.to, h.from + 1e6);
    h.at = spot(h.members ? h.members.filter((m) => m.joined <= at && (m.left ?? h.to) >= at).map((m) => m.body) : h.who, at);
  }
  return out.filter((h) => h.to >= fromUs).sort((a, b) => a.from - b.from || a.to - b.to);
}

/** The longest stretch in which none of `list` goes on: `{from, to, seconds}`. */
export function longestGap(list, fromUs, toUs) {
  let end = fromUs, best = { from: fromUs, to: fromUs };
  for (const h of [...list].sort((a, b) => a.from - b.from)) { if (h.from - end > best.to - best.from) best = { from: end, to: h.from }; end = Math.max(end, h.to); }
  if (toUs - end > best.to - best.from) best = { from: end, to: toUs };
  return { ...best, seconds: (best.to - best.from) / 1e6 };
}

/** How long, µs in all inside [from, to], at least 1, 2, … of `rows` go on together: `[_, one, two, …]`. */
function together(rows, from, to) {
  const steps = rows.flatMap((r) => { const a = Math.max(r.from, from), b = Math.min(r.to, to); return b > a ? [[a, 1], [b, -1]] : []; }).sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  const held = []; let now = 0, since = from;   // held[n]: how long at least n went on
  for (const [at, d] of steps) { for (let n = 1; n <= now; n++) held[n] = (held[n] ?? 0) + at - since; now += d; since = at; }
  return held;
}
/** How many go on together for `us` in all: the greatest such number. */
const lasting = (held, us) => held.reduce((best, t, n) => (t >= us ? n : best), 0);

/** How long a planned scene must really go on to have happened, seconds: a part of its own time, so that two who are
 *  seated together for a moment are no table. What ends by itself (a high five) has to be done, however long it takes. */
export const longEnough = (scene) => { const s = scene.to - scene.from; return Math.round({ sit: s * 0.5, together: scene.short ? 0 : s * 0.35, talk: Math.min(20, s * 0.2), ride: Math.min(60, s * 0.3), carry: 5, solo: Math.min(10, s * 0.1) }[scene.play] ?? 0); };

/** Of a planned scene (timetable.mjs `plan`), whether the happenings hold it: `{happened, how, seen, wanted_s}`. `bodyOf`
 *  is a name's body, `nameOf` a thing's name by its id; `t0` the timetable's zero in µs. */
export function judge(scene, all, bodyOf, t0, nameOf = (thing) => thing) {
  const from = t0 + (scene.from - 3) * 1e6, to = t0 + (scene.to + 25) * 1e6, who = new Set(scene.who.map(bodyOf)), wanted = longEnough(scene), us = Math.max(1, wanted * 1e6);
  const mine = all.filter((h) => h.to > from && h.from < to && h.who.some((b) => who.has(b))), least = scene.least;
  // `lasted_s`: how long as many as it takes were at it together, of the `wanted_s`
  const yes = (n, how, lasted) => ({ happened: n >= least, how: `${how}${wanted ? ` for ${wanted} s` : ''}: ${n} of ${scene.who.length} (${least} wanted)`, seen: n, wanted_s: wanted, ...(lasted === undefined ? {} : { lasted_s: r1(lasted / 1e6) }) });
  const long = (held, how) => yes(lasting(held, us), how, held[least] ?? 0), most = (list) => list.reduce((a, b) => ((b[least] ?? 0) > (a[least] ?? 0) || lasting(b, us) > lasting(a, us) ? b : a), []);
  const talks = (s) => Math.max(0, ...mine.filter((h) => h.kind === 'talk' && h.to - h.from >= s * 1e6).map((h) => h.who.filter((b) => who.has(b)).length));
  if (scene.play === 'sit') {
    const seated = long(together(mine.filter((h) => h.kind === 'stay'), from, to), 'seated together'), speakers = new Set((scene.lines ?? []).map(([n]) => n)).size;
    if (speakers < 2) return seated;
    const spoke = talks(10);
    return { ...seated, happened: seated.happened && spoke > 1, spoke: spoke > 1, how: `${seated.how}; ${spoke} of ${speakers} in one talk` };
  }
  if (scene.play === 'ride') return yes(new Set(mine.filter((h) => h.kind === 'stay' && h.to - h.from >= us).flatMap((h) => h.who)).size, 'aboard');
  if (scene.play === 'talk') return yes(talks(wanted), 'spoke in one talk');
  if (scene.play === 'together') return long(most(mine.filter((h) => h.kind === 'activity' && h.what === scene.activity).map((h) => together(h.members.filter((m) => who.has(m.body)).map((m) => ({ from: Math.max(m.joined, h.from), to: m.left ?? h.to })), from, to))), `in ${scene.activity} together`);
  if (scene.play === 'carry') return yes(Math.max(0, ...mine.filter((h) => h.kind === 'carry' && h.moved >= 2 && (h.held ?? h.to) - h.from >= us).map((h) => h.most)), 'carried it 2 m or more');
  if (scene.play === 'solo') {
    // each act counts on the thing it was planned for, and one is still at it in a pause of up to PAUSE s between two of
    // them; an act without a move of its own (`begun` null, done) counts from when it was asked. So one is at it for a time, and that has to be half of the scene, with at least half of the different acts done
    const acts = new Set(scene.acts.map((a) => { const [, verb, thing] = /^([a-z_]+)(?::@?([^ ]+))?/.exec(a) ?? []; return `${verb} ${thing ?? ''}`; }));
    const did = mine.filter((h) => !h.failed && (h.kind === 'stay' || (h.kind === 'act' && (h.begun || h.ended === 'done')))).map((h) => ({ from: h.begun ?? h.from, to: h.to, act: h.what === 'unfinished' ? [...acts].find((a) => a.endsWith(` ${nameOf(h.thing)}`)) : [`${h.what} ${nameOf(h.thing)}`, `${h.what} `].find((a) => acts.has(a)) })).filter((h) => h.act);
    const done = new Set(did.map((h) => h.act)).size, half = (scene.to - scene.from) * 0.5e6;
    let filled = 0, until = -Infinity;
    for (const h of did.map((x) => ({ from: Math.max(x.from, from), to: Math.min(x.to, to) })).sort((x, y) => x.from - y.from)) { filled += Math.max(0, h.to - (h.from - until <= PAUSE * 1e6 ? until : h.from)); until = Math.max(until, h.to); }
    return { ...yes(done >= acts.size / 2 && filled >= half ? 1 : 0, 'did it'), wanted_s: r1(half / 1e6), lasted_s: r1(filled / 1e6), how: `at it for ${r1(filled / 1e6)} of ${r1(half * 2e-6)} s (half is wanted); ${done} of ${acts.size} different acts done` };
  }
  if (scene.play === 'move') return yes([...who].filter((b) => mine.filter((h) => h.kind === 'walk' && h.who[0] === b).reduce((s, h) => s + Math.min(1e4, apart(...h.ends)), 0) > 15).length, 'went 15 m or more');
  return { happened: false, how: 'no such play', seen: 0 };
}

const r1 = (n) => Math.round(n * 10) / 10;
/** What a history holds in the shape of happened.json. `cast`: `[{name, body}]`; `names`: a thing's name by node id. */
export async function readHappened({ history, fromUs, toUs, cast, names = new Map(), unheard = [], pkg }) {
  const since = Math.max(fromUs - 60e6, firstMinute(history)); // a minute before: who was already where
  const { places, nodes } = await placesIn({ history, fromUs: since, toUs, ...(pkg ? { pkg } : {}) });
  const facts = await factsOf(history, { fromUs: since, toUs }), where = whereabouts(places);
  const body = (n) => cast.find((c) => c.name === n)?.body;
  const all = happenings(facts, { fromUs, toUs, where, unheard: unheard.map((u) => ({ who: body(u.who), to: body(u.to), at: fromUs + u.at * 1e6 })) }), name = new Map(cast.map((c) => [c.body, c.name])), s = (us) => r1((us - fromUs) / 1e6);
  const thing = new Map(nodes.map((n) => [n.id, names.get(n.origin) ?? n.placeName ?? wordOf(n.kind)]));
  const who = (b) => name.get(b) ?? b;
  const rows = all.map((h, i) => ({ id: i + 1, kind: h.kind, what: h.what, who: h.who.map(who), how_many: h.most, where: h.at ? h.at.map(r1) : null, from: s(h.from), ...(h.kind === 'act' ? { begun: h.begun === null ? null : s(h.begun) } : {}), to: s(h.to), ended: h.ended, ...(h.failed ? { failed: true } : {}),
    ...(h.thing ? { thing: thing.get(h.thing) ?? h.thing, thing_id: h.thing } : {}), ...(h.load ? { load: thing.get(h.load) ?? h.load, moved_m: r1(h.moved) } : {}),
    ...(h.ends ? { went: h.ends.map((p) => p && p.map(r1)) } : {}), ...(h.by ? { asked_by: who(h.by), asked: h.asked.map(who), offered: s(h.offered) } : {}),
    ...(h.members ? { members: h.members.map((m) => ({ who: who(m.body), joined: s(m.joined), left: m.left === null ? null : s(m.left) })) } : {}),
    ...(h.lines ? { lines: h.lines.map((l) => ({ who: who(l.who), ...(l.to ? { to: who(l.to) } : {}), heard: l.heard.map(who), at: s(l.at), seconds: r1(l.seconds) })) } : {}) }));
  return { rows, all, where, nameOf: (id) => thing.get(id) ?? id };
}

/** happened.json and numbers.json of a recording folder (busy.mjs writes the rest). */
export async function report(dir, { timetable = null, log = () => {} } = {}) {
  const cast = JSON.parse(readFileSync(join(dir, 'cast.json'), 'utf8')), names = new Map(Object.entries(JSON.parse(readFileSync(join(dir, 'names.json'), 'utf8'))));
  const played = JSON.parse(readFileSync(join(dir, 'played.json'), 'utf8')), history = join(dir, 'world/world/history');
  // the take ends where its live stream does, when that is a moment before the plan's end
  const end = takeEnd(generations(join(dir, 'world')), cast.to_us);
  if (end.trimmed_s) { Object.assign(cast, { to_us: end.toUs, trimmed_s: end.trimmed_s }); writeFileSync(join(dir, 'cast.json'), JSON.stringify(cast, null, 1) + '\n'); log(`the last ${end.trimmed_s} s are cut off: the live stream ends there`); }
  const { rows, all, nameOf } = await readHappened({ history, fromUs: cast.from_us, toUs: cast.to_us, cast: cast.souls, names, unheard: played.unheard });
  // an act the world took and then broke off is told by the world alone: the client that asked got no refusal
  const broken = rows.filter((h) => h.what === 'broken off').map((h) => ({ at: h.to, who: h.who[0], thing: h.thing ?? null, reason: h.ended }));
  writeFileSync(join(dir, 'happened.json'), JSON.stringify({ format: 'busy-happened/1', read_from: 'the world\'s own public history', from_us: cast.from_us, to_us: cast.to_us, happened: rows, refused_note: 'steps the world or the client refused, with their words; none of them happened', refused: played.refused, broken_off: broken }, null, 1) + '\n');
  if (!timetable) return { rows };
  const bodyOf = (n) => cast.souls.find((c) => c.name === n)?.body, judged = timetable.scenes.map((x) => ({ scene: x.id, play: x.play, kind: kindOfScene(x), from: x.from, to: x.to, ...judge(x, all, bodyOf, cast.from_us, nameOf) }));
  const doing = all.filter((h) => !h.failed && !['walk', 'stay', 'invitation'].includes(h.kind) && !(h.kind === 'act' && h.begun === null && h.ended !== 'done')).map((h) => (h.begun ? { ...h, from: h.begun } : h)), at = (g) => ({ seconds: r1(g.seconds), from: r1((g.from - cast.from_us) / 1e6) });
  const numbers = { ...counted(judged), refused: played.refused.length, broken_off: broken.length, late: played.late ?? [], never_came: cast.souls.filter((c) => !c.body).map((c) => c.name), opening_refused: played.refused.filter((r) => r.scene === OPENING).length, longest_quiet: at(longestGap(doing, cast.from_us, cast.to_us)), longest_still: at(longestGap([...doing, ...all.filter((h) => h.kind === 'walk')], cast.from_us, cast.to_us)), kinds: all.reduce((o, h) => ({ ...o, [`${h.kind} ${h.what}`]: (o[`${h.kind} ${h.what}`] ?? 0) + 1 }), {}), scenes: judged };
  Object.assign(numbers, { trimmed_s: cast.trimmed_s ?? 0, good_from: GOOD_SHARE, poor: poorness(numbers) });
  writeFileSync(join(dir, 'numbers.json'), JSON.stringify(numbers, null, 1) + '\n');
  log(`${numbers.happened} of ${numbers.planned} planned scenes happened (${numbers.share} %), and ${numbers.walks.happened} of ${numbers.walks.planned} walks; ${numbers.refused} refusals, ${numbers.broken_off} broken off, longest quiet ${numbers.longest_quiet.seconds} s`);
  for (const line of corrections(judged, played.refused, played.unheard)) log(line);
  for (const b of broken) log(`broken off by the world: ${b.who} at ${b.at} s, ${b.thing}: ${b.reason}`);
  for (const m of numbers.near_misses) log(`near miss: ${m.scene}, ${m.lasted_s} of ${m.wanted_s} s`);
  for (const why of numbers.poor) log(`POOR: ${why}`);
  return { rows, numbers };
}

/** What kind of scene a planned one is: what is done in it, so that a balloon ride does not stand for a dance. */
export const kindOfScene = (s) => (s.play === 'together' ? `together ${s.activity}` : s.play === 'solo' ? `solo ${/^[a-z_]+/.exec(s.acts[0])?.[0]}` : s.play === 'sit' && new Set((s.lines ?? []).map(([n]) => n)).size > 1 ? 'sit and talk' : s.play);

/** By how many seconds at most a scene fell short that is named as a near miss. It has not happened all the same. */
export const NEAR = 5;

/** The planned scenes counted: walks apart, since they nearly always happen, and each kind by itself. */
export function counted(judged) {
  const yes = (l) => l.filter((j) => j.happened).length, scenes = judged.filter((j) => j.play !== 'move'), walks = judged.filter((j) => j.play === 'move');
  return { planned: scenes.length, happened: yes(scenes), share: r1((100 * yes(scenes)) / Math.max(1, scenes.length)), walks: { planned: walks.length, happened: yes(walks) },
    near_misses: judged.filter((j) => !j.happened && j.spoke !== false && j.lasted_s > 0 && j.wanted_s - j.lasted_s <= NEAR).map((j) => ({ scene: j.scene, lasted_s: j.lasted_s, wanted_s: j.wanted_s })),
    scene_kinds: [...new Set(judged.map((j) => j.kind))].map((kind) => { const l = judged.filter((j) => j.kind === kind), n = yes(l); return { kind, planned: l.length, happened: n, ...(n ? {} : { why: l.map((j) => `${j.scene}: ${j.how}`) }) }; }) };
}

/** What a recording lacks, in words (it can still be judged by: read happened.json, not the plan): too few planned scenes happened, one kind of scene never did, or
 *  somebody never came. */
export const poorness = (n) => [...(n.share < GOOD_SHARE ? [`${n.happened} of ${n.planned} planned scenes happened, ${n.share} %; ${GOOD_SHARE} % is the least`] : []),
  ...n.scene_kinds.filter((k) => !k.happened).map((k) => `no scene of this kind happened: ${k.kind} (${k.planned} planned)${k.why ? `, ${k.why.join('; ')}` : ''}`), ...n.never_came.map((who) => `${who} never came into the world`)];

/** What a correction round reads: each planned scene that did not happen, and every refusal by scene with the words it
 *  was given, the same one once with how often. */
export function corrections(judged, refused, unheard = []) {
  const missed = judged.filter((j) => !j.happened).map((j) => `did not happen: ${j.scene} (${j.play}), ${j.how}`), by = new Map();
  for (const r of refused) { const k = `${r.scene}: ${r.asked.split(' ').slice(0, 3).join(' ')}: ${r.reason}: ${r.detail}`, o = by.get(k) ?? { n: 0, who: new Set() }; o.n++; o.who.add(r.who); by.set(k, o); }
  return [...missed, ...[...by].map(([k, o]) => `refused ${o.n} times (${[...o.who].join(', ')}): ${k}`), ...unheard.map((u) => `not heard: ${u.scene}: ${u.who} to ${u.to} at ${u.at} s`)];
}

if (isMain(import.meta.url)) {
  const dir = resolve(process.argv[2] ?? '');
  const { cut, plan } = await import('./timetable.mjs');
  const played = JSON.parse(readFileSync(join(dir, 'played.json'), 'utf8'));
  await report(dir, { timetable: cut(plan(JSON.parse(readFileSync(resolve(import.meta.dirname, played.timetable), 'utf8'))), played), log: console.log });
  process.exit(0);
}
