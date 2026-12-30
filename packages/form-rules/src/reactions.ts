// Things react: a rule on a kind, written as data (Soul Actions SA-F15, #2853).
//
// A kind may carry `reactions`, each `{when, needs?, do}`: one trigger, what must be so of the thing then, and the effects
// it applies, taken from the closed lists in reactions.json, the one file shared with the engine, which runs them
// (v2/crates/replica/src/kinds/reactions.rs, #11548). Two functions:
// - `react` works out what one cause (a generic change, or a timer coming due) makes the rules do: the rules it starts
//   and their changes and named events, in the shape `effects` returns, so `apply` applies them. It answers one cause;
//   running a chain of rules (its depth, a fan-out spread over ticks) is the engine's, and so is what goes by a distance
//   (`within_mm`) or a gesture: a state says neither where anything stands nor what anybody does.
// - `checkReactions` is the check gate's: it refuses a rule outside the lists, a rule that names a body, an offer or a
//   draw, and a set of rules that could feed itself, naming the cycle, on the graph of kind, field and link type.
//   Rules that only ever set each field to one value are none: they end once it is set.
// A rule never chooses and never draws. Only "set": setting a field to its own value is no change and starts nothing.
// Results are in Engine v2's encoding profile, as `effects` writes them (#2977): a flag is 0 or 1 (a rule may still
// write true or false, and compares them as 1 and 0), and an event's name is the rule's kind's namespace before it.
// No float decides anything; nothing here imports more than the rules and the lists.

import { apply, parentOf, type Change, type Done, type Event, type State } from './effects.ts';
import { loadReactionLists } from './load.ts';
import { decide, valueAt, type Entry, type Need, type Node } from './rules.ts';

const LISTS = loadReactionLists();
export const TRIGGERS = Object.freeze(Object.keys(LISTS.triggers));
export const REACTION_EFFECTS = Object.freeze(Object.keys(LISTS.effects));

export type Trigger = { on: string; field?: string; link?: string; links?: string[]; timer?: string; kind?: string; gesture?: string; within_mm?: number; at_least?: number; is?: unknown; not?: unknown };
/** A `timer` names a `form` of its own kind that a timer starts; every other effect a `field`. */
export type ReactionEffect = { change: string; field?: string; to?: unknown; by?: number; per_s?: number; form?: string; after_us?: number; keep_pending?: boolean; target?: 'this' | { link: string }; event?: string };
export type Reaction = { when: Trigger; needs?: Need[]; do: ReactionEffect[] };
export type Kinds = Record<string, Omit<Entry, 'reactions'> & { reactions?: Record<string, Reaction> }>;
/** What happened: a generic `set`, `reparent` or `unlink` change, or a timer of `node` coming due. */
export type Cause = Change | { due: string; node: string };
export type ReactState = { nodes: Record<string, Node>; now_us?: number; world?: string };
export type Reacted = Done & { fired: [string, string][] };
export type ReactRefused = { verdict: 'no'; reason: 'bad_input'; detail: Record<string, unknown> };

const has = (o: unknown, k: string): boolean => o !== null && typeof o === 'object' && Object.prototype.hasOwnProperty.call(o, k);
const sorted = (o: object | undefined): string[] => (o ? Object.keys(o).sort() : []);
const whole = (v: unknown): v is number => Number.isSafeInteger(v);
const scalar = (v: unknown) => v === null || typeof v === 'boolean' || typeof v === 'string' || whole(v);
const triggerDef = (on: string) => LISTS.triggers[on];
/** The words of a trigger that are whole numbers, and their ranges. Every other one is a name. */
const RANGES: Record<string, number[]> = { within_mm: LISTS.within_mm, at_least: LISTS.at_least };
/** A timer that comes back sooner than this is no clock but a ring (TIMER_LEAST_US in kinds/defined.rs). */
const TIMER_LEAST_US = 50_000;
// A timed value's numbers may be big integers (SA-F5a): compared by value, a safe one equal to its number. A flag
// compares as 0 or 1, so a rule's or a default's true or false meets a stored flag.
const plain = (_k: string, x: unknown) => (typeof x === 'boolean' ? Number(x) : typeof x === 'bigint' ? (x >= BigInt(Number.MIN_SAFE_INTEGER) && x <= BigInt(Number.MAX_SAFE_INTEGER) ? Number(x) : { big: String(x) }) : x);
const sameValue = (a: unknown, b: unknown) => JSON.stringify(a, plain) === JSON.stringify(b, plain);
const isTriggerValue = (v: unknown) => !!v && typeof v === 'object' && sameValue(v, LISTS.trigger_value);

/** What one cause makes the rules do. The state is as it was before the cause. Never throws: bad data is `bad_input`. */
export function react(input: { kinds: Kinds; state: ReactState; cause: Cause; receipt: string }): Reacted | ReactRefused {
  const bad = (what: string, extra: Record<string, unknown> = {}): ReactRefused => ({ verdict: 'no', reason: 'bad_input', detail: { what, ...extra } });
  if (!input || !input.kinds || !input.state || !input.cause || typeof input.receipt !== 'string') return bad('malformed');
  const { kinds, state, cause, receipt } = input;
  const nodes = state.nodes ?? {};
  const kindOf = (id: string) => (has(nodes, id) && nodes[id].kind && has(kinds, nodes[id].kind!) ? kinds[nodes[id].kind!] : undefined);
  const value = (id: string | undefined, field: string): unknown => {
    if (id === undefined || !has(nodes, id)) return undefined;
    const def = kindOf(id)?.state?.[field];
    if (!def) return undefined;
    return has(nodes[id].fields, field) ? nodes[id].fields![field] : def.default;
  };
  const rules = (id: string, on: string): [string, Reaction][] =>
    sorted(kindOf(id)?.reactions)
      .map((name) => [name, kindOf(id)!.reactions![name]] as [string, Reaction])
      .filter(([, r]) => r && r.when && r.when.on === on);
  // What rests on a node: in its slots or loose in it (a hand holds; it is not a support).
  const resting = (id: string): string[] => {
    const n = has(nodes, id) ? nodes[id] : undefined;
    if (!n) return [];
    const out = [...(n.loose ?? [])];
    for (const slot of sorted(n.slots)) out.push(...((n.slots![slot] ?? []) as string[]));
    return out.sort();
  };
  const isBody = (id: string) => kindOf(id)?.owner === 'family';

  // Whether what a rule needs is so once the cause is in: asked as an act of the world's own on its thing.
  let then: State | undefined;
  const met = (node: string, rule: string, r: Reaction): boolean => {
    if (!Array.isArray(r.needs) || r.needs.length === 0) return true;
    if (!then) {
      const caused = has(cause, 'change') ? apply({ actor: 'world', ...state }, { verdict: 'yes', receipt: `${receipt}.cause`, actor: 'world', changes: [cause as Change], events: [], timers: [] }) : undefined;
      then = caused?.ok ? caused.state : { actor: 'world', ...state };
    }
    const name = nodes[node].kind!, act = { who: 'world', starts: 'timer', needs: r.needs, steps: [], effects: [] };
    const own = { ...kinds, [name]: { ...kinds[name], forms: { ...kinds[name].forms, [rule]: act } } };
    return decide({ kinds: own, act: { this: node, form: rule }, state: { ...then, actor: node }, asker: { sees: 'all' } }).verdict === 'yes';
  };

  const all: { node: string; rule: string; r: Reaction; value?: unknown }[] = [];
  const fire = (node: string, on: string, match: (t: Trigger) => boolean, carried?: { value: unknown }) => {
    for (const [rule, r] of rules(node, on)) {
      if (r.when.within_mm !== undefined || !match(r.when)) continue;
      if (carried && has(r.when, 'is') && !sameValue(carried.value, r.when.is)) continue;
      if (carried && has(r.when, 'not') && sameValue(carried.value, r.when.not)) continue;
      all.push({ node, rule, r, ...(carried ? { value: carried.value } : {}) });
    }
  };

  if (has(cause, 'due')) {
    const c = cause as { due: unknown; node: unknown };
    if (typeof c.due !== 'string' || typeof c.node !== 'string' || !has(nodes, c.node)) return bad('malformed_cause');
    fire(c.node, 'due', (t) => t.timer === c.due);
  } else if ((cause as Change).change === 'set') {
    const c = cause as Extract<Change, { change: 'set' }>;
    if (typeof c.node !== 'string' || !has(nodes, c.node) || typeof c.field !== 'string') return bad('malformed_cause');
    // Setting a field to its own value is no change, and starts nothing.
    if (!sameValue(value(c.node, c.field), c.to)) {
      const carried = { value: c.to };
      fire(c.node, 'changed', (t) => t.field === c.field, carried);
      for (const id of sorted(nodes)) {
        // A link is indexed from both ends (T2): either end may list the other.
        const linked = (link: string) => (nodes[id].links?.[link] ?? []).includes(c.node) || (nodes[c.node].links?.[link] ?? []).includes(id);
        if (id !== c.node) fire(id, 'linked_changed', (t) => t.field === c.field && typeof t.link === 'string' && linked(t.link), carried);
      }
      for (const id of resting(c.node)) fire(id, 'support_changed', (t) => t.field === c.field, carried);
      if (state.world !== undefined && c.node === state.world) for (const id of sorted(nodes)) fire(id, 'world', (t) => t.field === c.field, carried);
    }
  } else if ((cause as Change).change === 'reparent') {
    const c = cause as Extract<Change, { change: 'reparent' }>;
    if (typeof c.node !== 'string' || !has(nodes, c.node) || !c.to || typeof c.to.node !== 'string' || !has(nodes, c.to.node)) return bad('malformed_cause');
    const from = parentOf(nodes, c.node)?.node;
    const to = c.to.node;
    if (from !== to) {
      if (from !== undefined) fire(from, 'left', () => true);
      fire(to, 'rested', () => true);
      if (isBody(c.node)) {
        if (from !== undefined) for (const id of resting(from)) if (id !== c.node) fire(id, 'body_left', () => true);
        for (const id of resting(to)) fire(id, 'body_entered', () => true);
      }
      // Its support changed: each support rule sees the new support's field, when it differs from the old one's.
      for (const [rule, r] of rules(c.node, 'support_changed')) {
        const field = r.when.field ?? '';
        const before = value(from, field), after = value(to, field);
        if (sameValue(before, after)) continue;
        if (has(r.when, 'is') && !sameValue(after, r.when.is)) continue;
        if (has(r.when, 'not') && sameValue(after, r.when.not)) continue;
        all.push({ node: c.node, rule, r, value: after });
      }
    }
  } else if ((cause as Change).change === 'unlink') {
    const c = cause as Extract<Change, { change: 'unlink' }>;
    if (typeof c.node !== 'string' || !has(nodes, c.node) || typeof c.link !== 'string') return bad('malformed_cause');
    // The last tie by any of the links it names goes, and it was one. (An end taken away with its ties is the engine's.)
    const others = (l: string) => (nodes[c.node].links?.[l] ?? []).filter((end) => !(l === c.link && end === c.end));
    if ((nodes[c.node].links?.[c.link] ?? []).includes(c.end)) fire(c.node, 'unlinked', (t) => !!t.links?.includes(c.link) && t.links.every((l) => others(l).length === 0));
  } else return bad('unknown_cause');

  const fires = all.filter((f) => met(f.node, f.rule, f.r));
  // Work the rules out in order on a copy of the fields, so a later effect sees an earlier one.
  const eventName = (id: string, name: string) => (name.includes(':') ? name : nodes[id].kind!.slice(0, nodes[id].kind!.indexOf(':') + 1) + name);
  const work: Record<string, Record<string, unknown>> = {};
  const now = (id: string, field: string) => (has(work[id], field) ? work[id][field] : value(id, field));
  const done: Reacted = { verdict: 'yes', receipt, actor: 'world', changes: [], events: [], timers: [], fired: [] };
  for (const f of fires) {
    done.fired.push([f.node, f.rule]);
    const list = Array.isArray(f.r.do) ? f.r.do : [];
    for (let i = 0; i < list.length; i++) {
      const e = list[i];
      if (e?.change === 'timer') {
        if (typeof e.form !== 'string' || !whole(e.after_us) || e.after_us <= 0) return bad('malformed_timer', { rule: f.rule, effect: i });
        const pending = (nodes[f.node].timers ?? []).filter((t) => t.form === e.form).map((t) => t.id);
        if (!(e.keep_pending && pending.length)) done.timers.push({ node: f.node, form: e.form, after_us: e.after_us, event: done.events.length, ...(pending.length ? { replaces: pending } : {}) });
        done.events.push({ event: eventName(f.node, e.event ?? f.rule), node: f.node, changes: [] });
        continue;
      }
      const targets = !e || e.target === undefined || e.target === 'this' ? [f.node] : has(e.target, 'link') ? ((nodes[f.node].links?.[(e.target as { link: string }).link] ?? []) as string[]) : null;
      if (!targets) return bad('malformed_target', { node: f.node, rule: f.rule, effect: i });
      for (const t of targets) {
        const field = e.field;
        const def = field === undefined ? undefined : kindOf(t)?.state?.[field];
        if (field === undefined || !def) return bad('no_such_field', { node: t, field: field ?? null, rule: f.rule, effect: i });
        const old = now(t, field);
        let to: unknown;
        if (e.change === 'set') {
          to = isTriggerValue(e.to) ? f.value : e.to;
          if (def.type === 'bool' && typeof to === 'boolean') to = Number(to);
        }
        else if (e.change === 'add') {
          if (!whole(old) || !whole(e.by)) return bad('not_whole_number', { node: t, field });
          let v = old + e.by;
          if (whole(def.min) && v < def.min) v = def.min;
          if (whole(def.max) && v > def.max) v = def.max;
          to = v;
        } else if (e.change === 'rate') {
          const stored = old as { per_s?: unknown };
          if (!whole(e.per_s) || !stored || typeof stored !== 'object') return bad('not_timed', { node: t, field });
          if (sameValue(stored.per_s, e.per_s)) continue;
          const settled = valueAt(def, stored, state.now_us);
          // SA-F5a's contract: a whole number (a number when safe, else a big integer), or a refusal `{bad}`.
          if (typeof settled === 'object') return bad(settled.bad, { node: t, field });
          to = { value: settled, per_s: e.per_s, set_us: state.now_us };
        } else return bad('unknown_effect', { change: e.change ?? null, rule: f.rule });
        if (sameValue(old, to)) continue;
        (work[t] ??= {})[field] = to;
        const event: Event = { event: eventName(f.node, e.event ?? f.rule), node: t, changes: [done.changes.length] };
        done.changes.push({ change: 'set', node: t, field, n: def.n, to });
        done.events.push(event);
      }
    }
  }
  return done;
}

export type CheckError = { kind: string; rule?: string; path: string; reason: string; [key: string]: unknown };

/**
 * The check gate's rule check, over every kind loaded together, in load order (the order of `kinds`' keys). Refuses a
 * rule outside the closed lists, a rule that names a body, an offer or a draw, and a set of rules that could feed
 * itself: on the graph whose nodes are (kind, field) and whose edges run from what a rule watches to what it writes,
 * across a link type to every kind that declares it, any cycle is refused, naming its fields and rules. A write leads on
 * only to a rule whose `is` and `not` take its value, and a cycle in which each field is only ever set to one value ends
 * by itself and is none. The kind refused is the one loaded last among the cycle's rules. An empty list means every rule
 * is accepted.
 */
export function checkReactions(kinds: Kinds): CheckError[] {
  const errors: CheckError[] = [];
  const order = Object.keys(kinds);
  const fieldsOf = (k: string) => kinds[k]?.state ?? {};
  const declaring = (link: string) => order.filter((k) => has(kinds[k].links, link));
  /** One write of one rule: from the field it watches to the one it writes, `value` when that is always the same. */
  type Edge = { from: string; to: string; rule: string; kind: string; when: Trigger; value?: { is: unknown } };
  const edges: Edge[] = [];
  const { refused } = LISTS;
  const named = (word: unknown) => (typeof word === 'string' ? Object.keys(refused).find((reason) => refused[reason].includes(word)) : undefined);

  for (const kind of order) {
    const reactions = kinds[kind].reactions;
    if (reactions === undefined) continue;
    if (!reactions || typeof reactions !== 'object' || Array.isArray(reactions)) {
      errors.push({ kind, path: 'reactions', reason: 'not_an_object' });
      continue;
    }
    for (const rule of Object.keys(reactions)) {
      const r = reactions[rule] as unknown as Record<string, unknown>;
      const err = (path: string, reason: string, extra: Record<string, unknown> = {}) => errors.push({ kind, rule, path: `reactions.${rule}${path}`, reason, ...extra });
      if (!r || typeof r !== 'object' || Array.isArray(r)) {
        err('', 'not_an_object');
        continue;
      }
      // A body, an offer or a draw named anywhere in the rule, as a key or as what it starts, does or acts on.
      let namedOne = false;
      const scan = (v: unknown, path: string) => {
        if (Array.isArray(v)) return v.forEach((x, i) => scan(x, `${path}[${i}]`));
        if (!v || typeof v !== 'object') return;
        for (const [k, x] of Object.entries(v)) {
          // (a timer's `form` is one the world itself starts)
          if (k === 'form' && (v as ReactionEffect).change === 'timer') continue;
          const reason = named(k) ?? (['on', 'change', 'target'].includes(k) ? named(x) : undefined);
          if (reason) {
            err(`${path}.${k}`, reason, { names: named(k) ? k : x });
            namedOne = true;
          }
          scan(x, `${path}.${k}`);
        }
      };
      scan(r, '');
      if (namedOne) continue;
      for (const k of Object.keys(r)) if (!['when', 'needs', 'do'].includes(k)) err(`.${k}`, 'unknown_key');
      const needs = r.needs ?? [];
      if (!Array.isArray(needs)) err('.needs', 'not_a_list');
      else needs.forEach((n: Need, i: number) => {
        if (!LISTS.needs.includes(n?.need)) err(`.needs[${i}].need`, 'unknown_need', { need: n?.need ?? null });
        else if (n.end !== undefined) err(`.needs[${i}].end`, 'acts_on_body', { names: n.end });
      });
      const when = r.when as Trigger | undefined;
      const def = when && typeof when === 'object' && typeof when.on === 'string' ? triggerDef(when.on) : undefined;
      if (!def) {
        err('.when.on', 'unknown_trigger', { on: (when as Trigger | undefined)?.on ?? null });
        continue;
      }
      const allowed = ['on', ...def.takes, ...(def.may ?? []), ...(def.carries_value ? LISTS.filters : [])];
      for (const k of Object.keys(when!)) if (!allowed.includes(k)) err(`.when.${k}`, 'unknown_key');
      const said = when as unknown as Record<string, unknown>;
      for (const k of def.takes) if (!has(RANGES, k) && (k === 'links' ? !Array.isArray(said[k]) || (said[k] as unknown[]).length === 0 : typeof said[k] !== 'string')) err(`.when.${k}`, 'missing');
      for (const [k, [least, most]] of Object.entries(RANGES)) {
        const n = said[k];
        if (!has(said, k) ? def.takes.includes(k) : allowed.includes(k) && !(whole(n) && n >= least && n <= most)) err(`.when.${k}`, 'out_of_range', { least, most });
      }
      for (const k of LISTS.filters) if (has(when, k) && !scalar((when as Record<string, unknown>)[k])) err(`.when.${k}`, 'not_a_constant');
      if (def.fields && !def.fields.includes(when!.field!)) err('.when.field', 'not_announced', { field: when!.field ?? null });
      if (when!.on === 'changed' && !has(fieldsOf(kind), when!.field!)) err('.when.field', 'no_such_field');
      if (when!.on === 'linked_changed' && !has(kinds[kind].links, when!.link!)) err('.when.link', 'no_such_link');

      if (when!.on === 'unlinked' && Array.isArray(when!.links) && when!.links.some((l) => typeof l !== 'string' || !has(kinds[kind].links, l))) err('.when.links', 'no_such_link');

      // What it watches, as (kind, field) graph nodes.
      const watched: string[] = [];
      const node = (k: string, f: string) => `${k}#${f}`;
      if (when!.on === 'changed') watched.push(node(kind, when!.field!));
      if (when!.on === 'linked_changed') for (const k of declaring(when!.link!)) if (has(fieldsOf(k), when!.field!)) watched.push(node(k, when!.field!));
      if (when!.on === 'near_changed') for (const k of order) if (plainKind(k) === plainKind(when!.kind) && has(fieldsOf(k), when!.field!)) watched.push(node(k, when!.field!));
      if (when!.on === 'support_changed') for (const k of order) if (has(fieldsOf(k), when!.field!)) watched.push(node(k, when!.field!));

      const effects = r.do;
      if (!Array.isArray(effects) || effects.length === 0) {
        err('.do', 'no_effects');
        continue;
      }
      effects.forEach((e: ReactionEffect, i: number) => {
        const p = `.do[${i}]`;
        const eff = e && typeof e === 'object' ? LISTS.effects[e.change] : undefined;
        if (!eff) return err(`${p}.change`, 'unknown_effect', { change: e?.change ?? null });
        for (const k of Object.keys(e)) if (!['change', 'target', 'event', ...eff.takes, ...(eff.may ?? [])].includes(k)) err(`${p}.${k}`, 'unknown_key');
        if (e.change === 'timer') {
          for (const k of ['form', 'after_us']) if (!has(e, k)) err(`${p}.${k}`, 'missing');
          if (has(e, 'form') && kinds[kind].forms?.[e.form!]?.starts !== 'timer') err(`${p}.form`, 'no_such_form', { form: e.form ?? null });
          if (has(e, 'after_us') && !(whole(e.after_us) && e.after_us > 0)) err(`${p}.after_us`, 'not_whole_number');
          if (has(e, 'keep_pending') && e.keep_pending !== true) err(`${p}.keep_pending`, 'not_true');
          // What a form started as soon as that writes is as good as written here; one that comes later is a clock.
          for (const [f, value] of soonWrites(kinds[kind], e)) for (const w of watched) edges.push({ from: w, to: node(kind, f), rule, kind, when: when!, value });
          return;
        }
        if (typeof e.event !== 'undefined' && (typeof e.event !== 'string' || !/^[a-z][a-z0-9_]*$/.test(e.event))) err(`${p}.event`, 'not_a_name');
        let targetKinds: string[];
        if (e.target === undefined || e.target === 'this') targetKinds = [kind];
        else if (e.target && typeof e.target === 'object' && Object.keys(e.target).length === 1 && typeof e.target.link === 'string') {
          const link = kinds[kind].links?.[e.target.link] as { from?: string } | undefined;
          if (!link) return err(`${p}.target.link`, 'no_such_link');
          if (link.from === 'body' || link.from === 'soul') return err(`${p}.target.link`, 'acts_on_body', { names: e.target.link });
          targetKinds = declaring(e.target.link).filter((k) => has(fieldsOf(k), e.field ?? ''));
        } else return err(`${p}.target`, 'unknown_target');
        if (targetKinds.length === 0) return err(`${p}.field`, 'no_such_field', { field: e.field ?? null });
        for (const k of targetKinds) {
          const t = fieldsOf(k)[e.field ?? '']?.type ?? '';
          if (!eff.types.includes(t)) err(`${p}.field`, 'wrong_type', { of: k, type: t });
        }
        if (e.change === 'set') {
          if (isTriggerValue(e.to)) {
            if (!def.carries_value) err(`${p}.to`, 'trigger_has_no_value');
          } else if (!scalar(e.to)) err(`${p}.to`, 'not_a_constant');
        }
        if (e.change === 'add' && !(whole(e.by) && e.by !== 0)) err(`${p}.by`, 'not_whole_number');
        if (e.change === 'rate' && !whole(e.per_s)) err(`${p}.per_s`, 'not_whole_number');
        const value = e.change === 'set' && !isTriggerValue(e.to) ? { is: e.to } : undefined;
        for (const k of targetKinds) for (const w of watched) edges.push({ from: w, to: node(k, e.field ?? ''), rule, kind, when: when!, value });
      });
    }
  }

  // Cycles: the writes that lead round to each other, in the order of what they watch, each such round reported once.
  const leads = (a: Edge, b: Edge) => a.to === b.from && (!a.value || takes(b.when, a.value.is));
  edges.sort((a, b) => (a.from < b.from ? -1 : a.from > b.from ? 1 : 0));
  const next = edges.map((a) => edges.flatMap((b, i) => (leads(a, b) ? [i] : [])));
  /** Each write that comes of `start`, with the one it comes of. */
  const after = (start: number) => {
    const by = new Map<number, number>();
    for (let q = 0, open = [start]; q < open.length; q++) {
      for (const to of next[open[q]]) if (!by.has(to)) by.set(to, open[q]) && open.push(to);
    }
    return by;
  };
  const seen = new Set<number>();
  edges.forEach((_, start) => {
    const comes = after(start);
    if (seen.has(start) || !comes.has(start)) return;
    // Every write that `start` leads to and that leads back to it: they go round for ever if one of them writes now this,
    // now that, or two of them different values of one field; else each sets its one value once, and that is the end.
    const by = new Map([...comes.keys()].map((i) => [i, after(i)] as const).filter(([, b]) => b.has(start)));
    const round = [...by.keys()].sort((a, b) => a - b);
    for (const i of round) seen.add(i);
    /** The writes after `from` that lead to `to`, `to` last. */
    const way = (from: number, to: number) => {
      const path = [to];
      for (let at = by.get(from)!.get(to)!; at !== from; at = by.get(from)!.get(at)!) path.unshift(at);
      return path;
    };
    let path: number[] | undefined;
    for (const a of round) for (const b of round) {
      const [x, y] = [edges[a], edges[b]];
      if (a === b ? x.value : a > b || !x.value || !y.value || x.to !== y.to || sameValue(x.value.is, y.value.is)) continue;
      const found = a === b ? [a, ...way(a, a).slice(0, -1)] : [a, ...way(a, b), ...way(b, a).slice(0, -1)];
      if (!path || found.length < path.length) path = found;
    }
    if (!path) return;
    const cycle = [edges[path[0]].from, ...path.map((i) => edges[i].to)];
    const rules = path.map((i) => `${edges[i].kind}/${edges[i].rule}`);
    const last = path.map((i) => edges[i].kind).sort((a, b) => order.indexOf(b) - order.indexOf(a))[0];
    errors.push({ kind: last, path: 'reactions', reason: 'cycle', cycle, rules });
  });
  return errors;
}

/** A kind's name without its version. */
const plainKind = (k: string | undefined) => k?.split('@')[0];

/** Whether a rule that begins at `when` begins at the value `v`. */
const takes = (when: Trigger, v: unknown) => (!has(when, 'is') || sameValue(v, when.is)) && !(has(when, 'not') && sameValue(v, when.not));

type Written = [string, { is: unknown } | undefined];
/** What the form of `entry` that the timer `e` starts writes, and those it starts in turn, each sooner than a clock's. */
function soonWrites(entry: Entry, e: ReactionEffect, seen = new Set<string>()): Written[] {
  if (typeof e.form !== 'string' || seen.has(e.form) || (whole(e.after_us) && e.after_us >= TIMER_LEAST_US)) return [];
  seen.add(e.form);
  return (entry.forms?.[e.form]?.effects ?? []).flatMap((x): Written[] => {
    if (x.change === 'timer') return soonWrites(entry, x as ReactionEffect, seen);
    // Any outcome of a draw may be the one, so what it sets may change each time.
    if (x.change === 'draw') return (x as { outcomes?: { set?: { field: string }[] }[] }).outcomes?.flatMap((o) => (o.set ?? []).map((s): Written => [s.field, undefined])) ?? [];
    if (!(x.change === 'set' || x.change === 'add') || typeof x.field !== 'string') return [];
    return [[x.field, scalar(x.to) && x.rate === undefined && x.by === undefined ? { is: x.to } : undefined]];
  });
}
