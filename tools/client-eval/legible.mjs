#!/usr/bin/env node
// What the world tells a Soul's agent against what then happens (#8122). The every-act sweep (every-act.mjs) asks for
// every act the things of a world offer; this adds three readings to each first try, all through the client's own
// commands, as an agent has them:
//
//   offer against outcome   the client checked the act on its copy and found nothing against it (`checked: true`), sent
//                           it, and the world refused it at once (`check-passed-refused`); the world took it and then
//                           refused it (`taken-then-refused`); took it and never ended it (`unfinished`)
//   the refusal's next step the answer's own next step (a `fix`, a `try`) is taken, then the act is asked again, and so
//                           on for up to MAX_STEPS answers: `cured` in so many commands, `not-cured` (the step was done
//                           and the same refusal came back), `step-refused` (the step itself was refused and named no
//                           further one), `loop` (a step came round over MAX_REPEATS times), `found-none` (the step was to find
//                           a thing and `find` names none), `unread` (a set-down was sent and the hand could not be read after), `gave-up` (more than MAX_STEPS answers), `already` (refused
//                           because it is so already: nothing to do), or no step at all: `none`,
//                           `words` (a next step in words only), `wait`, `another` (only another Soul can), `other`
//                           (the answer names something else to do and says it is no way to this act). Every step
//                           named that was itself refused to the same Soul then, or led nowhere, is listed (`nowhere`)
//   receipt against state   an act the world ended as done whose own entry says what it sets (`set` to a value, the
//                           thing into the hand, the body into the thing) and the Soul's reads do not show it two
//                           seconds later (`effect-unseen`); an act never taken after which the thing or the Soul
//                           reads differently (`changed-unasked`)
//
//   node tools/client-eval/legible.mjs run --dir .local/<fresh> [--seats 6] [--kinds a,b] [--template <t>] [--out t.json] [--md t.md]
//   node tools/client-eval/legible.mjs run --provoke --dir .local/<fresh> [--only <words>] [--out t.json] [--md t.md]
//     (in place of the sweep: the refusals of PROVOKED, by two Souls, each followed the same way; a few minutes)
//   node tools/client-eval/legible.mjs table <t.json> [<t2.json>] [--md t.md]     (two files: before and after, side by side)
//
// Nightly-sized (a full Eden takes about half an hour with six Souls); never part of a pull request's check. Fake
// minds, loopback only. Run tools/proof/publication.mjs on what leaves the machine.
import { execFileSync } from 'node:child_process';
import { appendFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { isMain } from '../lib/is-main.mjs';
import { REPO_ROOT } from '../lib/paths.mjs';
import { TEMPLATE, finish, heldIds, judge, run, settle, summary } from './every-act.mjs';

const ID = /[0-9a-f]{32}-\d+/g;
/** The most answers whose next step is taken for one act. */
export const MAX_STEPS = 4;
/** How many times one step is taken again while each time moves the refusal's words (a count on its way). */
export const MAX_REPEATS = 12;
const SETTLE_MS = 2000;
const scrub = (t) => String(t ?? '').replace(ID, '<id>');
const pause = (ms) => new Promise((ok) => setTimeout(ok, ms));

/** What a Soul reads of a thing and of itself: the thing's state, parts and holder, its own seat and hands. */
export async function read(seat, id) {
  const i = await seat.cli('inspect', id), l = await seat.cli('look');
  return {
    state: i?.state ?? {}, parts: Object.fromEntries((i?.parts ?? []).map((p) => [p.name, p.state ?? null])), parent: i?.parent ?? null,
    holding: heldIds(l?.holding).sort(), seat: l?.seat?.id ?? null,
  };
}

/** The names of what differs between two reads: `state.level`, `parts.seat`, `parent`, `holding`, `seat`. */
export function differs(a, b) {
  const out = [];
  for (const k of ['state', 'parts']) for (const n of new Set([...Object.keys(a[k]), ...Object.keys(b[k])])) if (JSON.stringify(a[k][n]) !== JSON.stringify(b[k][n])) out.push(`${k}.${n}`);
  for (const k of ['parent', 'holding', 'seat']) if (JSON.stringify(a[k]) !== JSON.stringify(b[k])) out.push(k);
  return out;
}

/** What a form's entry says a done act leaves behind, as far as a read can show it: [{what, want}]. A form with a
 *  timer, or more than one stage, may have moved on by the time of the read: nothing is expected of it. */
export function expects(form, id) {
  const effects = form?.effects ?? [];
  if (!effects.length || form.stages || effects.some((e) => e?.change === 'timer')) return [];
  const out = [], last = new Map();
  for (const e of effects) {
    const plain = Object.keys(e).every((k) => ['change', 'field', 'to', 'event'].includes(k));
    if (e.change === 'set' && plain && ['string', 'number', 'boolean'].includes(typeof e.to)) last.set(e.field, e.to);
    else if (e.change === 'set') last.delete(e.field);
    if (e.change === 'reparent' && e.what === 'this' && e.into === 'actor_hand') out.push({ what: 'holding', want: id });
  }
  for (const [field, to] of last) out.push({ what: `state.${field}`, want: to });
  return out;
}

/** Whether read `r` shows expectation `x`; null when the read cannot tell (a field the Soul is not shown). */
export function shows(r, x) {
  if (x.what === 'holding') return r.holding.includes(x.want);
  const field = x.what.slice(6);
  // a field the read does not list is one the Soul is not shown; a yes or no is read as 1 or 0
  if (!Object.hasOwn(r.state, field)) return null;
  const plain = (v) => (typeof v === 'boolean' ? Number(v) : v);
  return plain(r.state[field]) === plain(x.want);
}

/** How the world answered act `a`: `sent`, the client's own `checked`, and whether the world took it before any refusal. */
export function taken(a) {
  const answers = a?.receipt?.answers ?? [];
  return { sent: a?.sent === true, checked: a?.checked ?? null, accepted: answers.some((x) => x.answer === 'accepted'), refused: answers.some((x) => x.answer === 'refused') };
}

/** Words split as a shell would, for a `try`'s command (`say --to Bo "Please walk 1,2"`). */
export const words = (line) => [...String(line).matchAll(/"([^"]*)"|'([^']*)'|(\S+)/g)].map((m) => m[1] ?? m[2] ?? m[3]);

/** The next step answer `a` to an act on thing `id` names, as a command an agent would send. → {kind, cli?, key} with
 *  kind `act` (cli: the words after the client's name), `find`, or one that no command of this Soul's takes: `words`
 *  (a next step in the answer's words only), `wait`, `another` (another Soul must); or null when it names none. */
export function stepOf(a, id) {
  const local = a?.code === 'stopped-locally' ? a.dropped?.[0] : null;
  if (local?.fix?.form) {
    const act = `${local.fix.form}:${local.fix.this ?? id}`;
    return { kind: 'act', cli: ['act', act, '--wait'], key: act };
  }
  const t = a?.try ?? a?.receipt?.try ?? null, said = String(local?.detail ?? a?.detail ?? '');
  const line = t == null ? null : typeof t === 'string' ? t : t.act ? `act ${t.act}` : t.command ?? null;
  // another act the answer offers in place of this one, and says so (`other`, soul#466): no way to the act refused
  if (line && t?.other === true) return { kind: 'other', key: line };
  if (!line) return t?.next || /\bnext: /.test(said) ? { kind: 'words', key: scrub(t?.next ?? said.slice(said.lastIndexOf('next: '))) } : null;
  const w = words(line);
  if (w[0] === 'plan' || w[0] === 'wait') return { kind: 'wait', key: line };
  if (w[0] === 'say' || w[0] === 'give' || w[0] === 'converse') return { kind: 'another', key: line };
  if (w[0] === 'find') return { kind: 'find', cli: w, key: line };
  return { kind: 'act', cli: [...w, ...(w[0] === 'act' || w[0] === 'join' ? ['--wait'] : [])], key: line };
}

/** The refusals of a word the thing does not offer. */
const WRONG_WORD = new Set(['bad_input', 'act-not-offered', 'form-unknown']);

/** Takes step `s` for `seat` at thing `id`. A `find` is taken as its own words say: the nearest found thing that
 *  offers a take is taken, and the Soul walks back. → {ok, commands, answer} */
async function take(seat, s, id) {
  if (s.kind === 'act') {
    const a = await finish(seat, await seat.cli(...s.cli));
    // `set-down <id>` has no receipt to wait for: sent is not yet an outcome, so the hand is read afterwards
    if (s.cli[0] === 'set-down' && a?.ok === true && a?.sent === true) {
      await new Promise((r) => setTimeout(r, 3000));
      const look = await seat.cli('look');
      // no read of the hand (the look failed, or names no `holding`): not known, neither done nor misled
      if (!look || look.ok === false || look.holding === undefined) return { ok: false, commands: 1, answer: null, code: 'unread' };
      const down = !heldIds(look.holding).includes(s.cli[1]);
      return { ok: down, commands: 1, answer: a, code: down ? null : 'still-in-hand' };
    }
    const v = a?.sent === undefined && a?.ok !== false ? { result: 'done' } : judge(a);
    return { ok: v.result === 'done', commands: 1, answer: a, code: v.code ?? v.why ?? null };
  }
  const found = ((await seat.cli(...s.cli)).found ?? []).filter((r) => r.id && r.id !== id).slice(0, 4);
  if (!found.length) return { ok: false, commands: 1, answer: null, code: 'found-none' };
  for (const r of found) {
    const take1 = ((await seat.cli('inspect', r.id)).offers ?? []).find((o) => o.name === 'take' || o.name === 'pick_up');
    if (!take1) continue;
    const a = await finish(seat, await seat.cli('act', take1.act, '--wait'));
    if (judge(a).result !== 'done') return { ok: false, commands: 3, answer: a, code: judge(a).code ?? null };
    await finish(seat, await seat.cli('act', `walk:${id}`, 'gait=run', '--wait'));
    return { ok: true, commands: 4, answer: a };
  }
  // nothing found is taken in hand (a tap, a sink): the Soul goes near the first, as "find one, go near it" says
  const near = await finish(seat, await seat.cli('act', `walk:${found[0].id}`, 'gait=run', '--wait'));
  return judge(near).result === 'done' ? { ok: true, commands: 2, answer: near } : { ok: false, commands: 2, answer: near, code: judge(near).code ?? null };
}

/** Follows the next step of refused answer `a` to act `again` (the client's words) on thing `id`, answer after answer.
 *  → {end, commands, steps: [scrubbed words], code?} */
export async function follow(seat, a, id, again, code) {
  // a word the thing does not offer: what the answer names is another act or another thing, never a way to this one
  if (WRONG_WORD.has(code)) return { end: stepOf(a, id) ? 'other' : 'none', commands: 0, steps: [] };
  const steps = [], seenKeys = new Map(), said = (x) => { const v = judge(x); return { code: v.code ?? v.why ?? null, reason: scrub(v.reason ?? '').slice(0, 200) }; };
  // refused because it is so already ("it is already not locked; nothing needs doing"): nothing to follow
  if (/nothing needs doing/.test(String(a?.dropped?.[0]?.detail ?? a?.detail ?? ''))) return { end: 'already', commands: 0, steps: [] };
  let cur = a, commands = 0, before = said(a).reason;
  // a step that comes again after the refusal's words moved (a count one nearer: five slices before `finish`) is the
  // same advice still true: it is taken again, up to MAX_REPEATS times, and does not use up the steps
  let repeats = 0;
  for (let n = 0; n < MAX_STEPS + repeats; n++) {
    const s = stepOf(cur, id);
    if (!s) return { end: n ? 'step-refused' : 'none', commands, steps, ...(n ? { last: said(cur) } : {}) };
    if (s.kind !== 'act' && s.kind !== 'find') return { end: n ? `then-${s.kind}` : s.kind, commands, steps: [...steps, scrub(s.key)] };
    seenKeys.set(s.key, (seenKeys.get(s.key) ?? 0) + 1);
    if (seenKeys.get(s.key) > 1) repeats++;
    if (repeats > MAX_REPEATS) return { end: 'loop', commands, steps: [...steps.slice(0, 3), `… ${steps.length - 3} more`, scrub(s.key)] };
    const t = await take(seat, s, id);
    // the step is the act itself, once more ("send the same again")
    if (s.cli?.[1] === again[1]) return { end: t.ok ? 'cured' : 'not-cured', commands: commands + 1, steps: [...steps, 'the same again'], ...(t.ok ? {} : { code }) };
    commands += t.commands;
    steps.push(`${scrub(s.key)} → ${t.ok ? 'done' : `refused ${t.code ?? ''}`.trim()}`);
    // the same act on another thing ("find one like it, then ask again", of a loaf already eaten): done is done
    if (t.ok && s.kind === 'act' && said(cur).code === 'thing-missing' && s.cli[0] === again[0] && String(s.cli[1]).split(':')[0] === String(again[1]).split(':')[0]) return { end: 'cured', commands, steps };
    if (!t.ok) { if (!t.answer) return { end: t.code === 'found-none' || t.code === 'unread' ? t.code : 'step-refused', commands, steps, code: t.code }; cur = t.answer; continue; }
    const b = await finish(seat, await seat.cli(...again));
    commands += 1;
    const v = judge(b);
    if (v.result === 'done') { if (b?.phase === 'running' || b?.ongoing) await seat.cli('stop'); return { end: 'cured', commands, steps }; }
    // the step was done and the same refusal comes back word for word: it does not cure (words that moved, a count
    // one nearer, are a step on the way)
    const now = said(b);
    if (now.code === code && now.reason === before) return { end: 'not-cured', commands, steps, last: now };
    before = now.reason;
    cur = b;
  }
  return { end: 'gave-up', commands, steps, last: said(cur) };
}

/** The probe every-act's sweep calls around each act's first try. */
export function probe({ followSteps = true } = {}) {
  return {
    before: (who, id) => read(who, id),
    async after(who, { id, act, args, a, v, before, form }) {
      // the first try's own verdict stays with its readings: the sweep's row may be a second try's
      const t = taken(a), out = { result: v.result, code: v.code ?? v.why ?? null, reason: v.reason ?? null, sent: t.sent, checked: t.checked, accepted: t.accepted };
      let now = await read(who, id);
      if (v.result === 'done') {
        const want = expects(form, id), unseen = (r) => want.filter((x) => shows(r, x) === false);
        if (unseen(now).length) { await pause(SETTLE_MS); now = await read(who, id); }
        const miss = unseen(now);
        out.effects = want.length;
        if (miss.length) out.unseen = miss.map((x) => `${x.what} is not ${JSON.stringify(x.want)}`.replace(ID, '<id>'));
      } else if (!t.accepted && !a?.hang) {
        let d = differs(before, now);
        if (d.length) { await pause(SETTLE_MS); now = await read(who, id); d = differs(before, now); }
        if (d.length) out.changedUnasked = d;
      }
      if (v.result !== 'done' && !a?.hang && followSteps) out.follow = await follow(who, a, id, ['act', `${act}:${id}`, ...args, '--wait'], v.code ?? v.why ?? null);
      return out;
    },
  };
}

/** Refusals the sweep does not meet, each provoked on purpose by two Souls (`a` asks, `b` is in the way), in words an
 *  agent might send: a taken seat, a walk while seated, full hands, a thing in another's hand, a wrong word, a thing
 *  that is not there, a place out of reach. Each: `set` puts the world so and gives the command (`cli`) and the thing
 *  its next step is about (`id`); null when the world here has not what it needs. */
export const PROVOKED = {
  'sit on a seat another Soul sits on': async (a, b, w) => {
    const chair = await w.first(b, 'chair', (r) => /chair/.test(r.kind));
    if (!chair || judge(await finish(b, await b.cli('act', `sit:${chair.id}`, '--wait'))).result !== 'done') return null;
    await finish(a, await a.cli('act', `walk:${chair.id}`, 'gait=run', '--wait'));
    return { id: chair.id, cli: ['act', `sit:${chair.id}`, '--wait'] };
  },
  'sit on a Soul': async (a, b, w) => { const id = await w.body(a, b); return id ? { id, cli: ['act', `sit:${id}`, '--wait'] } : null; },
  'walk to a thing while seated': async (a, b, w) => {
    const chair = await w.first(a, 'chair', (r) => /chair/.test(r.kind)), lamp = await w.first(a, 'lamp', () => true);
    if (!chair || !lamp || judge(await finish(a, await a.cli('act', `sit:${chair.id}`, '--wait'))).result !== 'done') return null;
    return { id: lamp.id, cli: ['act', `walk:${lamp.id}`, '--wait'] };
  },
  'sit on a second seat while seated': async (a, b, w) => {
    const chairs = ((await a.cli('find', 'chair')).found ?? []).filter((r) => r.id && /chair/.test(r.kind));
    if (chairs.length < 2 || judge(await finish(a, await a.cli('act', `sit:${chairs[0].id}`, '--wait'))).result !== 'done') return null;
    return { id: chairs[1].id, cli: ['act', `sit:${chairs[1].id}`, '--wait'] };
  },
  // A hold the client does not end by itself (it rises from a chair before a walk): lying on a rug, and aboard a thing
  // that moves. The world's words must name the thing and a step that works from there.
  'walk to a thing while lying on a rug': async (a, b, w) => {
    const rug = await w.first(a, 'carpet', (r) => /carpet|rug/.test(r.kind)), lamp = await w.first(a, 'lamp', () => true);
    if (!rug || !lamp || judge(await finish(a, await a.cli('act', `lie_down:${rug.id}`, '--wait'))).result !== 'done') return null;
    return { id: lamp.id, cli: ['act', `walk:${lamp.id}`, '--wait'] };
  },
  'walk to a thing while aboard a boat': async (a, b, w) => {
    const boat = await w.first(a, 'narrowboat', (r) => /narrowboat/.test(r.kind)), lamp = await w.first(a, 'lamp', () => true);
    if (!boat || !lamp || judge(await finish(a, await a.cli('act', `ride:${boat.id}`, '--wait'))).result !== 'done') return null;
    return { id: lamp.id, cli: ['act', `walk:${lamp.id}`, '--wait'] };
  },
  'lie on a chair': async (a, b, w) => { const c = await w.first(a, 'chair', (r) => /chair/.test(r.kind)); return c ? { id: c.id, cli: ['act', `lie:${c.id}`, '--wait'] } : null; },
  'rise while standing': async () => ({ id: null, cli: ['act', 'rise', '--wait'] }),
  'a word the thing does not offer': async (a, b, w) => { const c = await w.first(a, 'chair', (r) => /chair/.test(r.kind)); return c ? { id: c.id, cli: ['act', `switch_on:${c.id}`, '--wait'] } : null; },
  'a word no thing offers': async (a, b, w) => { const c = await w.first(a, 'chair', (r) => /chair/.test(r.kind)); return c ? { id: c.id, cli: ['act', `levitate:${c.id}`, '--wait'] } : null; },
  'an act with no thing named': async () => ({ id: null, cli: ['act', 'switch_on', '--wait'] }),
  'an act on a thing that is not there': async (a, b, w) => { const c = await w.first(a, 'chair', (r) => /chair/.test(r.kind)); return c ? { id: null, cli: ['act', `sit:${c.id.replace(/-\d+$/, '-99999999')}`, '--wait'] } : null; },
  'take a third thing with both hands full': async (a, b, w) => {
    const things = await w.takeable(a, 3);
    if (things.length < 3) return null;
    for (const t of things.slice(0, 2)) if (judge(await finish(a, await a.cli('act', t.take, '--wait'))).result !== 'done') return null;
    return { id: things[2].id, cli: ['act', things[2].take, '--wait'] };
  },
  'take a thing another Soul holds': async (a, b, w) => {
    const [t] = await w.takeable(b, 1);
    if (!t || judge(await finish(b, await b.cli('act', t.take, '--wait'))).result !== 'done') return null;
    await finish(a, await a.cli('act', `walk:${await w.body(a, b)}`, 'gait=run', '--wait'));
    return { id: t.id, cli: ['act', t.take, '--wait'] };
  },
  'put a held thing down on a thing far away': async (a, b, w) => {
    const [t] = await w.takeable(a, 1), far = ((await a.cli('find', 'table', '--limit', '8')).found ?? []).filter((r) => r.id).at(-1);
    if (!t || !far || judge(await finish(a, await a.cli('act', t.take, '--wait'))).result !== 'done') return null;
    return { id: far.id, cli: ['set-down', t.id, far.id, '--wait'] };
  },
  'give a thing to a Soul far away': async (a, b, w) => {
    const [t] = await w.takeable(a, 1), lamp = await w.first(b, 'piano', () => true);
    if (!t || !lamp || judge(await finish(a, await a.cli('act', t.take, '--wait'))).result !== 'done') return null;
    await finish(b, await b.cli('act', `walk:${lamp.id}`, 'gait=run', '--wait'));
    return { id: await w.body(a, b), cli: ['give', t.id, '--to', b.name, '--wait'] };
  },
  'give a thing not in hand': async (a, b, w) => { const [t] = await w.takeable(a, 1); return t ? { id: t.id, cli: ['give', t.id, '--to', b.name, '--wait'] } : null; },
  'put down a thing not in hand': async (a, b, w) => { const [t] = await w.takeable(a, 1); return t ? { id: t.id, cli: ['set-down', t.id, 'here', '--wait'] } : null; },
  'leave a thing the Soul is not in': async (a, b, w) => { const c = await w.first(a, 'piano', () => true); return c ? { id: c.id, cli: ['leave', c.id] } : null; },
  'join a place another Soul has': async (a, b, w) => {
    const p = await w.first(b, 'piano', (r) => /piano/.test(r.kind));
    if (!p) return null;
    const j = await finish(b, await b.cli('join', p.id, 'primo', '--wait'));
    if (j?.ok === false) return null;
    return { id: p.id, cli: ['join', p.id, 'primo', '--wait'] };
  },
  'stop with nothing going': async () => ({ id: null, cli: ['stop'] }),
};

/** In place of the sweep (`run`'s `instead`): each of PROVOKED by the first two Souls; → {rows} as the sweep's. */
export const provoking = (only = null) => async ({ seats, log }) => {
  const [a, b] = seats, rows = [];
  const w = {
    first: async (seat, said, ok) => ((await seat.cli('find', ...said.split(' '))).found ?? []).find((r) => r.id && ok(r)) ?? null,
    body: async (seat, other) => ((await seat.cli('find', other.name)).found ?? []).find((r) => r.id && /body$/.test(String(r.kind ?? '').split('@')[0]))?.id ?? null,
    // loose things nearby that offer a take, by the words an agent would look for
    takeable: async (seat, n) => {
      const out = [];
      for (const said of ['book', 'cup', 'mug', 'apple']) {
        for (const r of ((await seat.cli('find', said, '--limit', '6')).found ?? []).filter((x) => x.id)) {
          if (out.length >= n) return out;
          if (out.some((x) => x.id === r.id)) continue;
          const l = await seat.cli('inspect', r.id), take = (l.offers ?? []).find((o) => o.name === 'take');
          if (take && !l.parts?.length) out.push({ id: r.id, take: take.act });
        }
      }
      return out;
    },
  };
  for (const [name, set] of Object.entries(PROVOKED)) {
    if (only && !only.some((o) => name.includes(o))) continue;
    const base = { kind: '(provoked)', act: name };
    try {
      const c = await set(a, b, w);
      if (!c) rows.push({ ...base, result: 'not-set-up', why: 'the world here has not what it needs' });
      else {
        const ans = await finish(a, await a.cli(...c.cli));
        // a command that is no act answers `ok` and no phase
        const v = ans?.phase === undefined && ans?.ok === true ? { result: 'done' } : ans?.phase === undefined && ans?.ok === false && !ans.dropped
          ? { result: 'refused', code: ans.code ?? ans.refused ?? null, reason: [ans.detail ?? ans.say, ans.try ? `try: ${typeof ans.try === 'string' ? ans.try : ans.try.act ?? ans.try.command ?? ans.try.next}` : null].filter(Boolean).join('; ') } : judge(ans, undefined, { actor: a.name });
        const t = taken(ans), probe1 = { result: v.result, code: v.code ?? v.why ?? null, reason: v.reason ?? null, sent: ans?.sent ?? t.sent, checked: t.checked, accepted: t.accepted };
        if (v.result !== 'done' && !ans?.hang) probe1.follow = await follow(a, ans, c.id, c.cli, probe1.code);
        rows.push({ ...base, result: v.result, code: v.code, why: v.why, reason: v.reason, said: scrub(c.cli.join(' ')), probe: probe1 });
      }
    } catch (e) { rows.push({ ...base, result: 'defect', why: 'sweep-error', reason: String(e?.message ?? e).slice(0, 160) }); }
    log(`${name}: ${rows.at(-1).result} ${rows.at(-1).code ?? rows.at(-1).why ?? ''} ${rows.at(-1).probe?.follow?.end ?? ''}`);
    await settle(a); await settle(b);
  }
  return { rows };
};

/** A row's offer-against-outcome class. */
export function outcome(r) {
  if (r.result === 'done') return 'done';
  if (r.result === 'not-set-up') return 'not-set-up';
  if (r.why === 'hang' || r.code === 'hang' || r.code === 'unfinished') return 'unfinished';
  if (r.sent === false) return 'stopped-by-client';
  if (r.accepted) return 'taken-then-refused';
  if (r.checked === true) return 'check-passed-refused';
  return 'refused-unchecked';
}

/** The ends that leave the agent with a true way on, or with nothing to do. */
const GOOD = new Set(['cured', 'already', 'wait']);

/** What became of a printed next step that did not hold (#9480): every one, followed, gets the Soul further or is refused
 *  for a reason that does. `refused <code>`, the step named was itself refused to the same Soul at that moment, even
 *  when a later one cured; else the end the follow came to with no way on; else null. */
export const LED_NOWHERE = new Set(['not-cured', 'step-refused', 'found-none', 'loop', 'gave-up']);
export function ledNowhere(f) {
  const no = f?.steps?.map((s) => / → (refused.*)$/.exec(s)?.[1]).find(Boolean);
  return no ?? (LED_NOWHERE.has(f?.end) ? f.end : null);
}

const median = (xs) => { const s = [...xs].sort((a, b) => a - b); return s.length ? s[Math.floor((s.length - 1) / 2)] : null; };

/** The three readings of a sweep's rows (first tries only: `follow` and the reads are made once per act). */
export function readings(rows) {
  const first = rows.map((r) => (r.probe ? { kind: r.kind, act: r.act, ...r.probe } : r.result === 'not-set-up' || r.why === 'hang' ? r : null)).filter(Boolean);
  const count = (xs, key) => { const o = {}; for (const x of xs) { const k = key(x); if (k != null) o[k] = (o[k] ?? 0) + 1; } return Object.fromEntries(Object.entries(o).sort((a, b) => b[1] - a[1])); };
  const refused = first.filter((r) => r.follow);
  const byCode = {};
  for (const r of refused) {
    const c = `${r.code}${r.sent === false ? ' (client)' : ''}`;
    const b = byCode[c] ??= { n: 0, ends: {}, cured: [], example: null };
    b.n++; b.ends[r.follow.end] = (b.ends[r.follow.end] ?? 0) + 1;
    if (r.follow.end === 'cured') b.cured.push(r.follow.commands);
    if (!b.example || (GOOD.has(b.example.end) && !GOOD.has(r.follow.end))) b.example = { end: r.follow.end, kind: r.kind, act: r.act, reason: scrub(r.reason).slice(0, 160), steps: r.follow.steps, last: r.follow.last };
  }
  for (const b of Object.values(byCode)) { b.curedIn = median(b.cured); delete b.cured; }
  const done = first.filter((r) => r.result === 'done');
  return {
    tries: first.length, outcome: count(first, outcome),
    checkPassedRefused: first.filter((r) => outcome(r) === 'check-passed-refused').map((r) => ({ kind: r.kind, act: r.act, code: r.code, reason: scrub(r.reason) })),
    refused: refused.length, ends: count(refused, (r) => r.follow.end), curedIn: median(refused.filter((r) => r.follow.end === 'cured').map((r) => r.follow.commands)), byCode,
    nowhere: refused.filter((r) => ledNowhere(r.follow)).map((r) => ({ kind: r.kind, act: r.act, code: r.code, how: ledNowhere(r.follow), end: r.follow.end, reason: scrub(r.reason).slice(0, 200), steps: r.follow.steps })),
    doneWithEffects: done.filter((r) => r.effects > 0).length, unseen: done.filter((r) => r.unseen).map((r) => ({ kind: r.kind, act: r.act, unseen: r.unseen })),
    changedUnasked: first.filter((r) => r.changedUnasked).map((r) => ({ kind: r.kind, act: r.act, code: r.code, changed: r.changedUnasked })),
  };
}

const pct = (n, of) => (of ? `${n} (${Math.round((n / of) * 1000) / 10} %)` : String(n));
const cell = (t) => String(t ?? '').replace(/\|/g, '\\|').replace(/\n/g, ' ');

/** The readings as Markdown; with `was` (an earlier run's), side by side. */
export function markdown(now, was = null) {
  const cols = was ? [was, now] : [now], head = was ? '| | before | after |' : '| | count |', rule = was ? '|---|---|---|' : '|---|---|';
  const row = (label, f) => `| ${label} | ${cols.map((c) => cell(f(c))).join(' | ')} |`;
  const out = ['### Offer against outcome', '', head, rule, row('acts asked for (first try of each)', (c) => c.tries)];
  for (const k of ['done', 'stopped-by-client', 'check-passed-refused', 'refused-unchecked', 'taken-then-refused', 'unfinished', 'not-set-up']) out.push(row(k, (c) => pct(c.outcome[k] ?? 0, c.tries)));
  out.push('', '### A refusal\'s own next step, followed', '', head, rule, row('refusals', (c) => c.refused));
  for (const k of [...new Set(cols.flatMap((c) => Object.keys(c.ends)))]) out.push(row(k, (c) => pct(c.ends[k] ?? 0, c.refused)));
  out.push(row('a step named that was itself refused, or led nowhere', (c) => pct(c.nowhere?.length ?? 0, c.refused)));
  out.push(row('commands to the act done, median of the cured', (c) => c.curedIn ?? ''));
  out.push('', '| refusal | n | what following its next step came to | an example that was not cured |', '|---|---|---|---|');
  const codes = [...new Set(cols.flatMap((c) => Object.keys(c.byCode)))].sort((a, b) => (now.byCode[b]?.n ?? 0) - (now.byCode[a]?.n ?? 0));
  for (const c of codes) {
    const say = (x) => (x.byCode[c] ? `${x.byCode[c].n}: ${Object.entries(x.byCode[c].ends).map(([k, n]) => `${k} ${n}`).join(', ')}` : '0');
    const e = now.byCode[c]?.example ?? was?.byCode[c]?.example;
    out.push(`| ${c} | ${was ? `${was.byCode[c]?.n ?? 0} → ${now.byCode[c]?.n ?? 0}` : now.byCode[c].n} | ${cell(was ? `${say(was)} → ${say(now)}` : say(now))} | ${cell(e && !GOOD.has(e.end) ? `${e.kind} ${e.act}: ${e.reason} ⇒ ${e.steps.join('; ') || 'no step'} (${e.end}${e.last ? `: ${e.last.code}: ${e.last.reason}` : ''})` : '')} |`);
  }
  out.push('', '### Receipt against state', '', head, rule, row('acts done whose entry names an effect a read shows', (c) => c.doneWithEffects), row('of those, the effect not seen', (c) => c.unseen.length), row('refused before the world took it, yet something read differently', (c) => c.changedUnasked.length), '');
  for (const u of now.nowhere ?? []) out.push(`- next step no way on: ${u.kind} ${u.act}: ${u.how}${u.end === u.how ? '' : ` (then ${u.end})`}: ${cell(u.reason)} ⇒ ${cell(u.steps.join('; '))}`);
  for (const u of now.unseen) out.push(`- effect unseen: ${u.kind} ${u.act}: ${cell(u.unseen.join(', '))}`);
  for (const u of now.changedUnasked) out.push(`- changed unasked: ${u.kind} ${u.act} (${u.code}): ${u.changed.join(', ')}`);
  for (const u of now.checkPassedRefused) out.push(`- check passed, refused: ${u.kind} ${u.act}: ${u.code}: ${cell(u.reason)}`);
  return out.join('\n') + '\n';
}

if (isMain(import.meta.url)) {
  const argv = process.argv.slice(2), opt = (k) => { const i = argv.indexOf(`--${k}`); return i >= 0 ? argv[i + 1] : undefined; };
  if (argv[0] === 'table' && argv[1]) {
    const files = argv.slice(1).filter((a, i, all) => !a.startsWith('--') && !all[i - 1]?.startsWith('--')).map((f) => JSON.parse(readFileSync(f, 'utf8')));
    const now = readings(files.at(-1).rows), was = files.length > 1 ? readings(files[0].rows) : null;
    const md = markdown(now, was);
    if (opt('md')) writeFileSync(opt('md'), md); else process.stdout.write(md);
  } else if (argv[0] === 'run' && opt('dir')) {
    const dir = resolve(opt('dir'));
    if (existsSync(join(dir, 'world'))) { console.error('--dir: use a fresh folder'); process.exit(2); }
    mkdirSync(dir, { recursive: true });
    const { rows, ms } = argv.includes('--provoke')
      ? await run({ dir, template: opt('template') ?? TEMPLATE, seats: 2, instead: provoking(opt('only')?.split(',')) })
      : await run({ dir, template: opt('template') ?? TEMPLATE, seats: Number(opt('seats') ?? 6), kinds: opt('kinds')?.split(','),
        probe: probe({ followSteps: !argv.includes('--no-follow') }), progress: (r) => appendFileSync(join(dir, 'rows.jsonl'), JSON.stringify(r) + '\n') });
    const commit = execFileSync('git', ['rev-parse', '--short=12', 'HEAD'], { encoding: 'utf8', cwd: REPO_ROOT }).trim();
    const client = JSON.parse(readFileSync(process.env.SOUL_CLIENT_RELEASE ?? join(REPO_ROOT, 'v2/client/release.json'), 'utf8')).version;
    const r = readings(rows);
    const kept = { schema: 'souls-legible/1', commit, client, date: new Date().toISOString().slice(0, 10), template: opt('template') ?? TEMPLATE, ran_s: Math.round(ms / 1000), sweep: summary(rows), readings: r, rows };
    if (opt('out')) writeFileSync(opt('out'), JSON.stringify(kept, null, 1) + '\n');
    if (opt('md')) writeFileSync(opt('md'), markdown(r));
    console.log(JSON.stringify({ sweep: kept.sweep, outcome: r.outcome, ends: r.ends, nowhere: r.nowhere.length, unseen: r.unseen.length, changedUnasked: r.changedUnasked.length }, null, 1));
    console.log(`ran in ${kept.ran_s} s`);
  } else {
    console.error('usage: legible.mjs run --dir .local/<fresh> [--seats n] [--kinds a,b] [--template <t>] [--no-follow] [--out t.json] [--md t.md] | table <t.json> [<after.json>] [--md t.md]');
    process.exit(2);
  }
}
