#!/usr/bin/env node
// One page of a served world, without the picture: the world page's own stream worker
// (apps/web/src/v2-engine/source/worker.ts) in this process, on the world's public stream. Ten times a second of world
// time it takes where each thing the world itself moves is drawn (the rows the worker gives the page) and where each Soul
// is, looks at both against the walls, the furniture and the waters of the same stream, and writes one line a minute.
//
//   node viewer.mjs --stream <url> --pkg <replica package> --out <minutes.jsonl> --name A [--track <file>] [--until <wall ms>]
//
// `sha` in a line: the SHA-256 of all it drew of them in that minute, to the micrometre. Two viewers with the same `sha`
// drew the same.
import { createHash } from 'node:crypto';
import { appendFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';
import { isMain } from '../../lib/is-main.mjs';
import { REPO_ROOT } from '../../lib/paths.mjs';
import { hookOnce } from '../observer/new-engine/stream.mjs';
import { boxesOf, hit, inWorld, inside, within } from './judge.mjs';

const STEP = 100_000, ROW = 10, MINUTE = 600;
/** How long after a moment it is drawn: the page plays two seconds behind the newest; a little less is stricter. */
const BEHIND = 1_500_000;
/** Half the thing's own size and a standing body's half width, mm; how near two middles are when one is in the other. */
export const THING = 185, BODY = 200, IN = 150;
/** Farther behind the newest than this, steps, a page goes on at the newest: what lies between was not seen. */
const LOST = 6_000;
/** A body counts as having just set out this long, steps. */
const SOON = 40;
const mm = (p) => [p[0] / 1000, p[1] / 1000, p[2] / 1000];

/** What the worker says, minute by minute. `minute(line)` takes each line, `second(step, things, souls)` each second. */
export class Watch {
  constructor({ name, minute, second = () => {} }) {
    Object.assign(this, { name, minute, second, nodes: new Map(), told: new Map(), souls: new Map(), last: new Map(), hits: new Map(), meets: new Map(), errors: [], boxes: null, waters: [], played: -Infinity, done: null, now: null, late: 0, movers: null });
  }

  /** One message of the worker to the page. */
  said(m) {
    if (m.t === 'snapshot') this.know(m.s.nodes, m.s.removed);
    else if (m.t === 'part') {
      this.know(m.p.nodes, m.p.removed);
      for (const s of m.p.samples) this.sample(s);
      this.take(m.p.moved);
      this.played = Math.max(this.played, m.p.to);
    } else if (m.t === 'pointer') {
      this.take(m.p.moved);
      if (Number.isFinite(m.p.quietUntil ?? NaN)) this.played = Math.max(this.played, m.p.quietUntil);
    } else if (m.t === 'error' || m.t === 'out-of-step' || m.t === 'format') this.errors.push(`${m.t} ${m.message ?? ''}`.slice(0, 300));
    this.draw();
  }

  know(nodes, removed) {
    this.movers = null;
    for (const id of removed) { if (this.nodes.get(id)?.solids) this.boxes = null; this.nodes.delete(id); this.souls.delete(id); }
    for (const n of nodes) {
      if (n.solids || this.nodes.get(n.id)?.solids || n.waterLevel !== undefined) this.boxes = null;
      this.nodes.set(n.id, n);
      if (n.kind.startsWith('souls:body') && !this.souls.has(n.id)) this.sample([n.id, n.parent, n.slot, n.at ?? -Infinity, ...n.pos]);
    }
  }

  sample([id, frame, , at, x, y, z]) {
    if (!this.nodes.get(id)?.kind.startsWith('souls:body')) return;
    const p = inWorld(this.nodes, frame, [x, y, z]);
    if (!p) return;
    let s = this.souls.get(id);
    if (!s) this.souls.set(id, s = []);
    if (s.length && s.at(-1).at >= at) return;
    s.push({ at, p: mm(p) });
  }

  take(moved) {
    for (const [id, { from, rows }] of Object.entries(moved ?? {})) {
      let t = this.told.get(id);
      if (!t) this.told.set(id, t = new Map());
      const first = Math.round(from / STEP);
      for (let i = 0; i * ROW < rows.length; i++) {
        const row = rows.slice(i * ROW, (i + 1) * ROW), step = first + i;
        if (this.done !== null && step <= this.done) {
          // said again for a moment already drawn: was it drawn elsewhere?
          const was = step === this.done ? this.last.get(id)?.row : null;
          if (was && Math.hypot(was[0] - row[0], was[2] - row[2]) > 10_000) this.late++;
          continue;
        }
        t.set(step, row);
      }
    }
  }

  draw() {
    if (!Number.isFinite(this.played)) return;
    const end = Math.floor((this.played - BEHIND) / STEP);
    if (this.done === null || end - this.done > LOST) {
      if (this.now) this.now.whole = false;
      this.done = end; this.last.clear();
      for (const t of this.told.values()) for (const step of t.keys()) if (step <= end) t.delete(step);
      return;
    }
    if (!this.boxes) {
      this.boxes = boxesOf(this.nodes, (id) => !!this.nodes.get(id).roam || this.nodes.get(id).kind.startsWith('souls:body'));
      this.waters = [...this.nodes.values()].filter((n) => n.waterLevel !== undefined && n.outline?.length > 2).map((n) => ({ ring: n.outline.map(([x, z]) => mm(inWorld(this.nodes, n.id, [x * 1000, 0, z * 1000]) ?? [NaN, 0, NaN])).map((p) => [p[0], p[2]]), name: n.kind }));
    }
    while (this.done < end) this.moment(++this.done);
  }

  /** Where Soul `s` is at world time `t`, mm, and whether it is on its way. */
  where(s, t) {
    while (s.length > 2 && s[1].at <= t) s.shift();
    const [a, b] = s;
    if (!b || a.at > t || b.at <= t || b.at - a.at > 1_500_000) { const p = b && b.at <= t ? b : a; return { p: p.p, goes: false }; }
    const f = (t - a.at) / (b.at - a.at);
    return { p: a.p.map((v, i) => v + (b.p[i] - v) * f), goes: Math.hypot(b.p[0] - a.p[0], b.p[2] - a.p[2]) > (b.at - a.at) / 1e6 * 100 };
  }

  moment(step) {
    const m = Math.floor(step / MINUTE);
    if (this.now?.m !== m) {
      if (this.now) this.close();
      this.now = { m, whole: step % MINUTE === 0, hash: createHash('sha256'), steps: 0, walked: {}, gaps: 0, jumps: [], nearest: Infinity, water: [], souls: {}, least: Infinity };
    }
    const now = this.now, t = step * STEP, souls = [], things = [];
    now.steps++;
    for (const [id, s] of this.souls) {
      const w = this.where(s, t), was = s.was;
      s.steps = w.goes ? (s.steps ?? 0) + 1 : 0;
      if (was) now.souls[id] = (now.souls[id] ?? 0) + Math.hypot(w.p[0] - was[0], w.p[2] - was[2]);
      s.was = w.p;
      souls.push({ id, p: w.p, goes: w.goes, soon: w.goes && s.steps <= SOON });
    }
    this.movers ??= [...this.nodes.values()].filter((n) => n.roam).map((n) => n.id).sort();
    for (const id of this.movers) {
      const row = this.told.get(id)?.get(step), n = this.nodes.get(id);
      this.told.get(id)?.delete(step);
      const p = row && !Number.isNaN(row[0]) && inWorld(this.nodes, n.parent, [row[0], row[1], row[2]]);
      if (!p) { now.gaps++; now.whole = false; this.last.delete(id); continue; }
      now.hash.update(`${step} ${id} ${row.join(',')}\n`);
      const at = mm(p), was = this.last.get(id)?.at ?? at, gone = Math.hypot(at[0] - was[0], at[2] - was[2]);
      this.last.set(id, { at, row });
      now.walked[id] = (now.walked[id] ?? 0) + gone;
      // 600 mm a second at its quickest, on a way that bows up to three tenths longer
      if (gone > 85) now.jumps.push([step, id, Math.round(gone)]);
      const h = hit(this.boxes, was, at, 60, 380), key = h && `${id} ${h.box.id}`;
      if (h) { const e = this.hits.get(key) ?? { step, thing: id, on: `${h.box.kind} ${h.box.id}`, deep: 0, steps: 0 }; e.deep = Math.max(e.deep, Math.round(h.deep)); e.steps++; e.last = step; this.hits.set(key, e); }
      for (const b of this.boxes.near(at[0], at[2])) if (b.y1 > at[1] + 60 && b.y0 < at[1] + 380) now.nearest = Math.min(now.nearest, -inside(b, at[0], at[2]));
      for (const w of this.waters) if (within(w.ring, at[0], at[2])) now.water.push([step, id, w.name]);
      for (const s of souls) {
        if (Math.abs(s.p[1] - at[1]) > 1000) continue;
        const d = Math.hypot(s.p[0] - at[0], s.p[2] - at[2]), k = `${id} ${s.id}`;
        now.least = Math.min(now.least, d);
        if (d >= THING + BODY) continue;
        const e = this.meets.get(k) ?? { step, thing: id, soul: s.id, least: Infinity, steps: 0, inside: 0, soul_goes: s.goes, soul_just_set_out: s.soon, thing_does: row[7] };
        e.least = Math.min(e.least, Math.round(d)); e.steps++; e.last = step; if (d < IN) e.inside++;
        this.meets.set(k, e);
      }
      things.push([id, at.map(Math.round), row[7]]);
    }
    if (step % 10 === 0) this.second(step, things, souls.map((s) => [s.id, s.p.map(Math.round), s.goes ? 1 : 0]));
  }

  /** Those of `all` that ended before this minute did, taken out of it. */
  ended(all, step) {
    const out = [];
    for (const [k, e] of all) if (e.last < step - 5) { out.push(e); all.delete(k); }
    return out;
  }

  close() {
    const n = this.now, r = (o) => Object.fromEntries(Object.entries(o).map(([k, v]) => [k, Math.round(v)]));
    this.minute({ m: n.m, wall: Date.now(), name: this.name, things: Object.keys(n.walked).length, steps: n.steps, sha: n.whole && n.steps === MINUTE ? n.hash.digest('hex') : null,
      walked: r(n.walked), souls: r(n.souls), gaps: n.gaps, jumps: n.jumps.slice(0, 20), nearest_mm: Number.isFinite(n.nearest) ? Math.round(n.nearest) : null, water: n.water.slice(0, 20), least_mm: Number.isFinite(n.least) ? Math.round(n.least) : null,
      in_solid: this.ended(this.hits, this.done), met: this.ended(this.meets, this.done), late: this.late, errors: this.errors.splice(0).slice(0, 10), boxes: this.boxes.all.length, waters: this.waters.length });
    this.late = 0;
  }
}

/** The page's worker on `stream`, its every word handed to `watch`. */
export async function open({ stream, pkg, watch }) {
  hookOnce(pkg);
  const self = { onmessage: null, postMessage: (m) => { try { watch.said(m); } catch (e) { watch.errors.push(`viewer ${e.stack}`.slice(0, 500)); } } };
  globalThis.self = self;
  await import(pathToFileURL(join(REPO_ROOT, 'apps/web/src/v2-engine/source/worker.ts')).href);
  self.onmessage({ data: { stream } });
}

if (isMain(import.meta.url)) {
  const { values: o } = parseArgs({ options: Object.fromEntries(['stream', 'pkg', 'out', 'name', 'track', 'until'].map((k) => [k, { type: 'string' }])) });
  const watch = new Watch({ name: o.name, minute: (l) => appendFileSync(o.out, `${JSON.stringify(l)}\n`), second: o.track ? (s, t, b) => appendFileSync(o.track, `${JSON.stringify([s, t, b])}\n`) : undefined });
  if (o.until) setTimeout(() => process.exit(0), Math.max(0, Number(o.until) - Date.now()));
  await open({ stream: o.stream, pkg: o.pkg, watch });
}
