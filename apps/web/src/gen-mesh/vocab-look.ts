// VOCAB-MECH: the catalogue's look conventions, for any def's picture (kit, generator or imported GLB). The physics half
// is in world-compiler vocab (stretch scales the bake). Applied by the gen-mesh registry around every builder, so lanes
// write nothing to get them: a def opts in by declaring the params (vocab `conventions()`), or by having the state.
//
//   stretch  sx sy sz           a per-axis scale (wrapper group; the layer's uniform scale stays outside)
//   warp     taper bend skew    vertex deformation over the def's height (geometry cloned per look)
//   paint    tint vary          multiply every surface by a colour; per-instance colour variation from the seed
//   wear     condition          worn (faded), damaged (dark, askew), construction (a scaffold round it)
//   state    open lit on level  role:door / role:lid swing open; role:flame shows when lit; glow off when on=false;
//                               role:fill rises with level (0..1); station: role:needle slides, role:knob turns
import * as THREE from 'three';
import type { MeshCtx } from './registry.ts';
import { slowest } from './slow-parts.ts';
import { DRAWER_TRAVEL } from '@souls/world-compiler';
import { foldCanopy } from '../things/opening-motion.ts';
import { variantOf } from './material-variants.ts';
import { keepRealism } from '../ground/WorldEdenRealism.ts';
import { keepNightWindows } from './building-windows.ts';
import { fitOutline, type OnOutline } from './on-outline.ts';
import { declaredState, isTimed, looks as tableLooks, TIME_OF_DAY, type LookRow, type Placement } from '../../../../packages/form-rules/src/looks.ts';
import { glowOut } from './light-on.ts';
import { throwRole } from './thrown.ts';
import { HOUSE_PARTS } from './building-buffers.ts';

const num = (v: unknown, d: number) => (typeof v === 'number' && Number.isFinite(v) ? v : d);
const declared = (ctx: MeshCtx, k: string) => Object.hasOwn(ctx.def.params ?? {}, k);
const STATE_LOOKS = ['open', 'lit', 'on', 'level', 'moisture', 'locked', 'station'] as const;

export type Look = { sx: number; sy: number; sz: number; taper: number; bend: number; skew: number; tint: string | null; vary: number; condition: string; state: Record<string, unknown>;
  /** R4 (0.134): a creator's recolour (the entity's `state.tint`, v2-engine/world-state.ts tintState): the whole thing's
   *  colour and each named part's, a part found by its `role` or its object's name. */
  recolour?: Recolour };
export type Recolour = { all: string | null; parts: Record<string, string> };
/** The entity layer's `MeshCtx.tint` (WorldEntityLayer build): a creator's recolour of a palette key (`state.tint`'s
 *  `<key>=#rrggbb`, R4) sets that part's colour exactly; else the instance's param, the def's palette, the fallback. */
export function paletteTint(def: { palette?: Record<string, string> }, params: Record<string, unknown>, state: Record<string, unknown> | undefined): (key: string | undefined, fallback: string) => string {
  const recoloured = recolourOf(state?.tint)?.parts ?? {};
  return (key, fallback) => {
    if (!key) return fallback;
    const r = recoloured[key.toLowerCase()];
    if (r) return r;
    const v = params[key];
    return typeof v === 'string' && /^#/.test(v) ? v : def.palette?.[key] ?? fallback;
  };
}
/** `state.tint` read: `#rrggbb` for the whole thing and `<part>=#rrggbb` for a part, space-separated; null when none. */
export function recolourOf(t: unknown): Recolour | null {
  if (typeof t !== 'string' || !t.trim()) return null;
  const out: Recolour = { all: null, parts: {} }, hex = /^#[0-9a-f]{6}$/i;
  for (const w of t.trim().split(/\s+/)) {
    const [part, c] = w.includes('=') ? w.split('=') : ['', w];
    if (!hex.test(c)) continue;
    if (part) out.parts[part.toLowerCase()] = c; else out.all = c;
  }
  return out.all || Object.keys(out.parts).length ? out : null;
}
export function lookOf(ctx: MeshCtx): Look | null {
  const p = ctx.params, st = (ctx.entity.state ?? {}) as Record<string, unknown>, defState = ctx.def.state ?? {};
  const g = (k: string, d: number) => (declared(ctx, k) ? num(p[k], d) : d);
  const state: Record<string, unknown> = {};
  for (const k of [...STATE_LOOKS, ...tableOf(ctx).map((r) => r.field)]) if (Object.hasOwn(defState, k) || st[k] !== undefined) state[k] = st[k] ?? (defState as Record<string, { default?: unknown }>)[k]?.default;
  const look: Look = { sx: g('sx', 1), sy: g('sy', 1), sz: g('sz', 1), taper: g('taper', 0), bend: g('bend', 0), skew: g('skew', 0),
    tint: declared(ctx, 'tint') && typeof p.tint === 'string' && /^#[0-9a-f]{6}$/i.test(p.tint) ? p.tint : null, vary: g('vary', 0),
    condition: declared(ctx, 'condition') && typeof p.condition === 'string' ? p.condition : 'new', state };
  const recolour = recolourOf(st.tint);
  if (recolour) look.recolour = recolour;
  const active = !!recolour || look.sx !== 1 || look.sy !== 1 || look.sz !== 1 || look.taper || look.bend || look.skew || look.tint || look.vary > 0 || look.condition !== 'new' || stateMatters(look.state, ctx) || tableOf(ctx).length > 0;
  return active ? look : null;
}
/** SA-D1a: a kind's looks table rides in the def's make.args (`looks_table`); a def without one is drawn exactly as before. */
const tableOf = (ctx: MeshCtx): LookRow[] => (Array.isArray(ctx.args?.looks_table) ? (ctx.args.looks_table as LookRow[]) : []);
/** The table's parts placed by the plain function, in whole units. The entry's whole numbers reach the function in their stated unit; the page holds a permille field as a fraction (`looks_units` names it), so only that is scaled back. Parts are found by role; the rest pose is kept so the same state gives the same picture every time. */
/** SA-D1b: world time on this viewer in whole microseconds (null: not known yet). A timed field is drawn at it, worked
 *  out here from its three stored numbers each frame, with nothing sent by the world; the page that knows world time sets it. */
let looksClock: () => number | bigint | null = () => null, dayHour: () => number | null = () => null;
/** `hour`: the world's hour of day at that moment, as the sun and the sky have it (16.5 is half past four): a clock's hands follow it. */
export function setLooksClock(clock: () => number | bigint | null, hour: () => number | null = () => null) { looksClock = clock; dayHour = hour; }
/** That moment, for what else is drawn by world time; null while the page has none. */
export const looksNow = (): number | bigint | null => looksClock();
/** Things with a part that changes by itself (a clock's hand, a lamp that comes and goes). They are placed before each picture, for the moment it is made
 *  from: placed while they are drawn, the first picture of a still or of a jump back would show where the hand was before. */
const looksDay = (): number | undefined => { const h = dayHour(); return h === null ? undefined : Math.floor(h * 3600 + 1e-3) % 86_400; };
/** What a row only notes and other code draws from there (plumes, plants, the sounds, what is thrown): it is no change of the part itself. */
const OTHERS: ReadonlySet<string> = new Set(['sound', 'steam', 'grow', 'wilt', 'throw']), GLOW_STEP = 1000 / 32;
/** What the layer keeps of a thing it refused rest because a part of it changes, by the thing's object: how such a thing lets itself rest
 *  again. Not in `userData`: a copy of the object would take it along, and the record holds the object. A thing taken away is let go of. */
export const keptAwake = new WeakMap<THREE.Object3D, { thaw?: boolean; noFreeze?: boolean }>();
/** Such a thing wakes when it will look different within the longest of these times, and otherwise rests (a plant whose soil
 *  turns pale once in two days, a value that has come to its end). It is asked once a second, and at once after a jump. The
 *  shorter ones are there for what goes round: after exactly one turn it looks the same. One that is awake goes to rest only
 *  when it will look the same for STAY_US too: going and waking at each step of a gate that slides for hours would have the
 *  page merge what rests round it again each time. */
const AHEAD_US = [370_000, 1_000_000, 10_000_000], STAY_US = 60_000_000, ASK_US = 1_000_000;
type Goes = { root: THREE.Object3D; step(): void; away: number };
const going = new Set<Goes>();
/** Places every such thing for the moment `setLooksClock` tells; the page calls it once that moment is set. One that is in
 *  no scene for AWAY pictures is let go of, and taken up again when it is drawn. */
const AWAY = 300;
export function placeGoing(): void {
  for (const g of going) {
    // a look that stretches the thing, or a building site, hangs it in a wrapper, and that is what leaves the scene
    let top = g.root; while (top.parent) top = top.parent;
    if ((top as THREE.Scene).isScene) g.away = 0; else if (++g.away > AWAY) { going.delete(g); continue; }
    g.step();
  }
}
function tableRoles(root: THREE.Object3D, look: Look, ctx: MeshCtx) {
  const table = tableOf(ctx); if (!table.length) return;
  throwRole(root, table, ctx);
  const state = declaredState(look.state, (ctx.args?.looks_units ?? {}) as Record<string, string>);
  const fields = (ctx.def.state ?? {}) as Record<string, { min?: number; max?: number }>;
  const slow = slowest(table), span_ms = slow / 1000, key = JSON.stringify(state);
  // #11563: in a picture of another moment, how far its slow parts were is said by the world's time of the change and the moment shown, whichever way that
  // goes; the page's own clock and what the live thing drew last have no say in it
  const then = slow ? ctx.then : undefined, before = then && declaredState(lookOf({ ...ctx, entity: { ...ctx.entity, state: then.prev as typeof ctx.entity.state } })?.state ?? {}, (ctx.args?.looks_units ?? {}) as Record<string, string>); let gone_us = slow;
  /** While a part is on its way from the state before (`over_us`, below): that state, and how long it has been going. */
  const onItsWay = (ahead_us: number) => {
    if (ctx.preview) return before && gone_us + ahead_us < slow ? { prev: before, t_us: gone_us + ahead_us } : {};
    const l = lastDrawn.get(ctx.entity.id), ms = l?.prev && l.since !== undefined && l.key === key ? performance.now() - l.since : span_ms; return ms < span_ms ? { prev: l!.prev, t_us: Math.round(ms * 1000) + ahead_us } : {};
  };
  const placeAt = (now: number | bigint | null, day: number | undefined, ahead_us = 0) => tableLooks({ table, state, fields, ...onItsWay(ahead_us),
    now_us: now === null ? undefined : typeof now === 'bigint' ? now + BigInt(ahead_us) : now + ahead_us, day_s: day === undefined ? undefined : Math.floor(day + ahead_us / 1e6) % 86_400 });
  const place = () => (ctx.preview ? placeAt(looksClock(), looksDay()) : tableLooks({ table, state, now_us: looksClock() ?? undefined, day_s: looksDay(), fields }));
  let inSteps = (all: Record<string, Placement>) => all;
  // a timed field: placed again each frame the picture is drawn, from the one record, when its placement has changed; the
  // hook rides on a mesh no row moves or hides (a hidden mesh is not drawn, so it would never show again)
  const byDay = (r: LookRow) => r.field === TIME_OF_DAY; // or the world's time of day
  if ((table.some(byDay) || Object.values(state).some(isTimed)) && !root.userData.looksTimed) {
    const moved = new Set(table.flatMap((r) => [r.part, ...Object.values(r.at ?? {})]).filter((x): x is string => typeof x === 'string'));
    const inPart = (o: THREE.Object3D | null): boolean => !!o && o !== root && (moved.has(o.userData.role as string) || inPart(o.parent));
    let mesh: THREE.Object3D | undefined; root.traverse((o) => { if ((o as THREE.Mesh).isMesh && !inPart(o)) mesh ??= o; });
    // all of it moves (a mill's sails alone): on one that none hides
    if (!mesh && !table.some((r) => r.do === 'show' || r.do === 'pick' || r.do === 'scale')) root.traverse((o) => { if ((o as THREE.Mesh).isMesh) mesh ??= o; });
    // a part that changes by itself, whatever its row does to it, is kept from rest while it changes (WorldEntityLayer.freeze): its
    // matrix stays live, as a turning wheel's does, and it is merged into no batch, which would go on showing it as it was
    const bySelf = table.filter((r) => { const v = state[r.field]; return !OTHERS.has(r.do) && typeof r.part === 'string' && (byDay(r) || isTimed(v) && Number(v.per_s) !== 0); });
    const goes = new Set(bySelf.map((r) => r.part as string)), pulses = new Set(bySelf.filter((r) => r.do === 'glow').map((r) => r.part as string));
    // a glow that comes and goes does so in steps: each strength is a material of its own
    inSteps = (all: Record<string, Placement>) => { for (const part of pulses) { const p = all[part]; if (p?.glow_permille !== undefined) p.glow_permille = Math.round(p.glow_permille / GLOW_STEP) * GLOW_STEP; } return all; };
    const hourly = bySelf.some(byDay); let last = '', awake = false, asked: { us: number; day: number | undefined } | undefined;
    const put = (all: Record<string, Placement>) => { const placed = inSteps(all), as = JSON.stringify(placed); if (as === last) return false; last = as; placeParts(root, placed); return true; };
    const seen = (all: Record<string, Placement>) => JSON.stringify([...goes].map((part) => { const { steam_permille, growth_permille, wilt_permille, sounds, ...own } = all[part] ?? {}; return own; }));
    /** Taken out of rest, or let go back to it, as hanging.ts does: the layer looks at it again. */
    const stir = (now: boolean) => {
      awake = now; root.traverse((o) => { if (!goes.has(o.userData.role as string)) return; if (now) o.userData.animates = true; else delete o.userData.animates; });
      for (let o: THREE.Object3D | null = root; o; o = o.parent) { const d = (o.userData.frozenDrawn as { thaw?: boolean; noFreeze?: boolean } | undefined) ?? keptAwake.get(o); if (d) { d.noFreeze = false; d.thaw = true; break; } }
    };
    const step = () => {
      if (!goes.size) { put(place()); return; }
      const now = looksClock(), day = looksDay(), us = Number(now ?? 0), ask = !asked || Math.abs(us - asked.us) >= ASK_US || hourly && day !== asked.day;
      if (!ask && !awake) return;
      const all = placeAt(now, day), changed = put(all);
      if (!ask) return;
      const first = !asked, here = seen(all); asked = { us, day };
      const soon = (awake ? [...AHEAD_US, STAY_US] : AHEAD_US).some((a) => seen(inSteps(placeAt(now, day, a))) !== here);
      if (soon !== awake || changed && !awake && !first) stir(soon);
    };
    const self: Goes | null = goes.size ? { root, step, away: 0 } : null;
    if (self) { going.add(self); step(); }
    if (mesh) {
      root.userData.looksTimed = true; const before = mesh.onBeforeRender;
      mesh.onBeforeRender = function (...a) { before.apply(this, a); if (self) going.add(self); step(); };
    }
  }
  if (ctx.preview) { // a picture of another moment under a live thing's id: nothing eases from it, nor to it
    if (then) {
      const moved = new Set(table.filter((r) => r.over_us).map((r) => r.part)); root.traverse((o) => { if (moved.has(o.userData.role as string)) o.userData.animates = true; });
      then.place.push((us) => { const gone = Math.max(0, Math.min(slow, Math.round(us - then.since))); if (gone !== gone_us) { gone_us = gone; placeParts(root, inSteps(place())); } });
    }
    placeParts(root, inSteps(place())); return;
  }
  // #8444: a row with `over_us` takes that long to go from the state before to this one, counted from when the page has
  // the world's change (the state the picture of this thing drew last); a new picture comes with each change of state
  const was = lastDrawn.get(ctx.entity.id);
  if (!was) lastDrawn.set(ctx.entity.id, { key, state });
  else if (was.key !== key) lastDrawn.set(ctx.entity.id, { key, state, prev: was.state, since: performance.now() });
  const now = lastDrawn.get(ctx.entity.id)!;
  if (now.prev && now.since !== undefined && span_ms > 0 && performance.now() - now.since < span_ms) {
    const prev = now.prev, from = now.since, eased = () => tableLooks({ table, state, prev, t_us: Math.round((performance.now() - from) * 1000), now_us: looksClock() ?? undefined, day_s: looksDay(), fields });
    const moved = new Set(table.map((r) => r.part).filter((x): x is string => typeof x === 'string'));
    const inPart = (o: THREE.Object3D | null): boolean => !!o && o !== root && (moved.has(o.userData.role as string) || inPart(o.parent));
    let mesh: THREE.Object3D | undefined; root.traverse((o) => { if ((o as THREE.Mesh).isMesh && !inPart(o)) mesh ??= o; });
    // the moving parts keep their matrices live while they move (WorldEntityLayer.freeze), as a turning wheel's do
    root.traverse((o) => { if (moved.has(o.userData.role as string)) o.userData.animates = true; });
    if (mesh && !root.userData.looksEased) {
      // placed each frame until the move is over, then once more at its end (the table clamps the time to over_us)
      root.userData.looksEased = true; const before = mesh.onBeforeRender; let done = false;
      mesh.onBeforeRender = function (...a) { before.apply(this, a); if (done) return; done = performance.now() - from >= span_ms; placeParts(root, eased()); };
    }
    placeParts(root, eased());
    return;
  }
  placeParts(root, inSteps(place()));
}
/** #8444: each thing's state as its picture last drew it, and when that state reached the page (ms, performance.now()),
 *  so the next picture eases its moving parts from it over the row's `over_us`. */
export const lastDrawn = new Map<string, { key: string; state: ReturnType<typeof declaredState>; prev?: ReturnType<typeof declaredState>; since?: number }>();
function placeParts(root: THREE.Object3D, placed: Record<string, Placement>) {
  const tint = new THREE.Color();
  root.traverse((o) => {
    const p: Placement | undefined = placed[o.userData.role as string]; if (!p) return;
    const rest = (o.userData.looksRest ??= { rot: [o.rotation.x, o.rotation.y, o.rotation.z], pos: o.position.toArray(), scale: o.scale.toArray(), visible: o.visible }) as { rot: number[]; pos: number[]; scale: number[]; visible: boolean };
    // SA-D2: steam and growth are read by the page's plume and plant code from the part and the picture's root; flame is shown or put out here
    if (p.steam_permille !== undefined) { o.userData.lookSteam = p.steam_permille; root.userData.lookSteamPart = o; }
    if (p.growth_permille !== undefined) root.userData.lookGrowth = p.growth_permille;
    if (p.wilt_permille !== undefined) root.userData.lookWilt = p.wilt_permille;
    const d = Math.PI / 180000;
    o.rotation.set(rest.rot[0] + (p.rotate_mdeg?.[0] ?? 0) * d, rest.rot[1] + (p.rotate_mdeg?.[1] ?? 0) * d, rest.rot[2] + (p.rotate_mdeg?.[2] ?? 0) * d);
    o.position.set(rest.pos[0] + (p.slide_mm?.[0] ?? 0) / 1000, rest.pos[1] + (p.slide_mm?.[1] ?? 0) / 1000, rest.pos[2] + (p.slide_mm?.[2] ?? 0) / 1000);
    o.scale.set(rest.scale[0] * (p.scale_permille?.[0] ?? 1000) / 1000, rest.scale[1] * (p.scale_permille?.[1] ?? 1000) / 1000, rest.scale[2] * (p.scale_permille?.[2] ?? 1000) / 1000);
    o.visible = p.show === undefined ? rest.visible : p.show;
    if (p.flame_permille !== undefined) { const f = p.flame_permille / 1000; o.visible = f > 0; o.scale.set(rest.scale[0] * f, rest.scale[1] * f, rest.scale[2] * f); }
    if (p.glow_permille !== undefined || p.tint) o.traverse((c) => { const m = ((c.userData.looksBase ??= (c as THREE.Mesh).material) as THREE.MeshStandardMaterial | undefined); if (!m) return;
      (c as THREE.Mesh).material = lookMaterial(m, `table:${p.glow_permille ?? ''}:${p.tint ?? ''}`, (x) => { if (p.glow_permille !== undefined && x.emissive) x.emissiveIntensity *= p.glow_permille / 1000; if (p.tint) x.color.copy(tint.set(p.tint)); }); });
  });
}

/** S03 (#6220): a thing tagged `beat` (a dance floor) keeps time while its state `playing` is true: its `wheel` part (a
 *  mirror ball) turns about its pivot's vertical once every BEAT_TURN_S, and its `light` parts pulse once a beat, brightest
 *  on each whole beat of world time (BEAT_S: the half-second beat the dancers' loop keeps, v2-engine/take-gestures.ts).
 *  A pure function of world time, so every viewer sees the same; when it stops (a new state, so a new picture) the parts
 *  rest as built and as the looks table placed them. */
export const BEAT_S = 0.5, BEAT_TURN_S = 8, BEAT_LEVELS = 8;
/** At world time `t` (s): the ball's turn (radians) and the lights' level (a multiple of their glow, in BEAT_LEVELS steps). */
export function beatAt(t: number): { turn: number; level: number } {
  const turn = (((t % BEAT_TURN_S) + BEAT_TURN_S) % BEAT_TURN_S) / BEAT_TURN_S * Math.PI * 2;
  const phase = (((t % BEAT_S) + BEAT_S) % BEAT_S) / BEAT_S, q = Math.round((1 - phase) ** 2 * (BEAT_LEVELS - 1));
  return { turn, level: 0.25 + (0.75 * q) / (BEAT_LEVELS - 1) };
}
/** World time on this viewer, s: the looks clock when the page set it, else the shared wall clock (motion.ts worldSeconds). */
const beatSeconds = () => { const us = looksClock(); return us !== null ? Number(us) / 1e6 : (performance.timeOrigin + performance.now()) / 1000; };
function beatRoles(root: THREE.Object3D, ctx: MeshCtx) {
  if (!ctx.def.tags?.includes('beat') || (ctx.entity.state as Record<string, unknown> | undefined)?.playing !== true || root.userData.beatHooked) return;
  root.userData.beatHooked = true;
  const roleOf = (o: THREE.Object3D | null): THREE.Object3D | null => { for (let x = o; x; x = x === root ? null : x.parent) if (x.userData.role === 'wheel' || x.userData.role === 'light') return x; return null; };
  // each moving mesh keeps its own part in time as it is drawn (a mesh out of view needs nothing)
  const hook = (mesh: THREE.Mesh, step: () => void) => { const before = mesh.onBeforeRender; mesh.onBeforeRender = function (...a) { before.apply(this, a); step(); }; step(); };
  const rests = new Map<THREE.Object3D, number>(); // a part's own, read before its first mesh turns it (#12100: it may have two)
  root.traverse((o) => {
    const mesh = o as THREE.Mesh, part = mesh.isMesh ? roleOf(mesh) : null; if (!part) return;
    // animates: a turning part's thing never freezes its matrices (WorldEntityLayer.freeze), or the turn would never show
    if (part.userData.role === 'wheel') { const rest = rests.get(part) ?? part.rotation.y; rests.set(part, rest); part.userData.animates = true; hook(mesh, () => { part.rotation.y = rest + beatAt(beatSeconds()).turn; }); }
    else if (!Array.isArray(mesh.material)) {
      // a level is a shared variant of the light's own material (material-variants.ts), BEAT_LEVELS of them at most
      const base = mesh.material as THREE.MeshStandardMaterial;
      hook(mesh, () => { const { level } = beatAt(beatSeconds()); mesh.material = level >= 1 ? base : lookMaterial(base, `beat:${level.toFixed(3)}`, (m) => { if (m.emissive) m.emissiveIntensity *= level; }); });
    }
  });
}

/** State only changes the picture when it differs from what the plain build shows (doors closed, flames on, glow on, full). */
function stateMatters(s: Record<string, unknown>, ctx: MeshCtx) {
  return s.open === true || s.locked === true || s.lit === false || (glowOut(s) && !ctx.def.components.light) || (typeof s.level === 'number' && s.level < 1) || (typeof s.moisture === 'number' && s.moisture < 1) || typeof s.station === 'string';
}

/** A material changed for a look, shared by every instance with the same look (a variant of the source material,
 *  material-variants.ts: released with its source instead of a uuid-keyed map). */
function lookMaterial(m: THREE.Material, key: string, edit: (m: THREE.MeshStandardMaterial) => void): THREE.Material {
  return variantOf(m, 'look:' + key, (c) => { edit(c as THREE.MeshStandardMaterial); keepRealism(m, c); keepNightWindows(m, c); }); // the planks and the lit rooms stay (#11586)
}
function hashSeed(s: string) { let h = 2166136261; for (let i = 0; i < s.length; i++) { h ^= s.charCodeAt(i); h = Math.imul(h, 16777619); } return (h >>> 0) / 4294967296; }

/** Paint, wear and glow on one subtree (also run on GLB children that arrive later). */
function paintSubtree(root: THREE.Object3D, look: Look, ctx: MeshCtx) {
  const seed = ctx.entity.seed ?? hashSeed(ctx.entity.id) * 1e9, r = hashSeed(String(seed));
  const mul = new THREE.Color(1, 1, 1);
  if (look.tint) mul.multiply(new THREE.Color(look.tint));
  if (look.recolour?.all) mul.multiply(new THREE.Color(look.recolour.all));
  // a part named by a palette key was coloured exactly by the layer's tint (paletteTint): never multiplied again here
  const palette = new Set(Object.keys(ctx.def.palette ?? {}).map((k) => k.toLowerCase()));
  // nor one of a house its builder has coloured (building-buffers.ts, #12090)
  if (ctx.def.make?.kind === 'gen' && ctx.def.make.gen === 'building/1') for (const part of HOUSE_PARTS) palette.add(part);
  const parts = Object.fromEntries(Object.entries(look.recolour?.parts ?? {}).filter(([k]) => !palette.has(k))), partNames = Object.keys(parts);
  // a named part's colour: the nearest object at or above the mesh, inside the picture, whose role or name is the part
  const partOf = (o: THREE.Object3D | null): string | null => {
    for (let x = o; x; x = x === root ? null : x.parent) {
      const role = typeof x.userData.role === 'string' ? x.userData.role.toLowerCase() : '', name = x.name.toLowerCase();
      if (parts[role]) return parts[role];
      if (parts[name]) return parts[name];
    }
    return null;
  };
  // `rest`: without its creator's colours, for a house whose builder laid them round the parts named (building-buffers.ts `over`, #12090)
  const rest = new THREE.Color(look.tint ?? '#ffffff'), both = (red: number, g: number, b: number) => { for (const c of [mul, rest]) c.multiply(new THREE.Color(red, g, b)); };
  if (look.condition === 'worn') both(0.86, 0.83, 0.78);
  if (look.condition === 'damaged') both(0.64, 0.6, 0.56);
  if (look.condition === 'construction') both(0.93, 0.9, 0.86);
  const dh = look.vary ? (r - 0.5) * 0.08 * look.vary : 0, dl = look.vary ? (hashSeed(String(seed) + 'l') - 0.5) * 0.24 * look.vary : 0;
  const glowOff = glowOut(look.state) && !ctx.def.components.light;
  const key = `${mul.getHexString()}|${dh.toFixed(3)}|${dl.toFixed(3)}|${look.condition}|${glowOff}`;
  if (key === `ffffff|0.000|0.000|new|false` && !partNames.length) return;
  root.traverse((o) => {
    const mesh = o as THREE.Mesh; if (!mesh.isMesh || mesh.name === 'asset frame hook' || mesh.userData.shadowProxy) return;   // (a shadow proxy draws no colour)
    const mixed = mesh.userData.partsMixed === true, part = partNames.length && !mixed ? partOf(mesh) : null, own = mixed ? rest : part ? mul.clone().multiply(new THREE.Color(part)) : mul;
    const meshKey = mixed ? key.replace(/^[^|]*/, rest.getHexString()) : part ? `${key}|${own.getHexString()}` : key;
    if (mesh.userData.vocabPainted === meshKey || meshKey === `ffffff|0.000|0.000|new|false`) return;
    const edit = (m: THREE.MeshStandardMaterial) => {
      if (m.color) { m.color.multiply(own); if (dh || dl) m.color.offsetHSL(dh, 0, dl); }
      if (look.condition === 'worn' || look.condition === 'damaged') { if (typeof m.roughness === 'number') m.roughness = Math.min(1, m.roughness + 0.15); }
      if (glowOff && m.emissive) m.emissiveIntensity = 0;
    };
    mesh.material = Array.isArray(mesh.material) ? mesh.material.map((m) => lookMaterial(m, meshKey, edit)) : lookMaterial(mesh.material, meshKey, edit);
    mesh.userData.vocabPainted = meshKey;
  });
}

/** Warp every mesh in the root frame: taper narrows towards the top, bend leans forward (+z), skew shears sideways (+x). */
function warpSubtree(root: THREE.Object3D, look: Look, height: number) {
  if (!look.taper && !look.bend && !look.skew) return;
  root.updateMatrixWorld(true);
  const inv = new THREE.Matrix4().copy(root.matrixWorld).invert(), v = new THREE.Vector3(), h = Math.max(0.05, height);
  root.traverse((o) => {
    const mesh = o as THREE.Mesh; if (!mesh.isMesh || mesh.userData.vocabWarped || mesh.name === 'asset frame hook') return;
    const rel = new THREE.Matrix4().multiplyMatrices(inv, mesh.matrixWorld), back = rel.clone().invert();
    const g = mesh.geometry.clone(), pos = g.attributes.position as THREE.BufferAttribute;
    for (let i = 0; i < pos.count; i++) {
      v.fromBufferAttribute(pos, i).applyMatrix4(rel);
      const t = Math.max(0, Math.min(1.2, v.y / h)), k = 1 - look.taper * t;
      v.x = v.x * k + look.skew * h * t; v.z = v.z * k + look.bend * h * t * t;
      v.applyMatrix4(back); pos.setXYZ(i, v.x, v.y, v.z);
    }
    pos.needsUpdate = true; g.computeVertexNormals(); g.computeBoundingSphere(); g.computeBoundingBox();
    mesh.geometry = g; mesh.userData.vocabWarped = true;
  });
}

/** Entry 37: a radio's needle slides along the dial to its station's mark (± RADIO_NEEDLE_STEP m) and its tuning knob turns. */
export const RADIO_NEEDLE_STEP = 0.06, RADIO_KNOB_TURN = -1.35;
export function stationIndex(def: MeshCtx['def'], station: unknown): number {
  const values = (def.state as Record<string, { values?: string[] }> | undefined)?.station?.values ?? [];
  return Math.max(0, values.indexOf(String(station)));
}
/** State drawn by roles (kit parts with `role`): door/lid swing, flame shows, fill rises, a radio's needle and knob. */
function stateRoles(root: THREE.Object3D, look: Look, ctx: MeshCtx) {
  const s = look.state;
  const tuned = typeof s.station === 'string' ? stationIndex(ctx.def, s.station) - 1 : null;
  // a role the looks table names is posed by the table alone (tableRoles), never here as well
  const tabled = new Set(tableOf(ctx).flatMap((r) => [r.part, ...Object.values(r.at ?? {})]));
  root.traverse((o) => {
    const role = o.userData.role as string | undefined; if (!role || tabled.has(role)) return;
    if (role === 'door' && s.open !== undefined) o.rotation.y = s.open === true ? -Math.PI * 0.48 : 0;
    if (role === 'lid' && s.open !== undefined) o.rotation.x = s.open === true ? -Math.PI * 0.6 : 0;
    // Soul Actions entry 23: curtains draw back to their outer ends (pleats bunch), a roller blind rolls up to its top
    if ((role === 'curtain-l' || role === 'curtain-r') && s.open !== undefined) o.scale.x = s.open === true ? 0.22 : 1;
    if (role === 'blind' && s.open !== undefined) o.scale.y = s.open === true ? 0.08 : 1;
    // #427: an Open / Closed sign's board turns when it changes
    if (role === 'flip' && s.open !== undefined) o.rotation.y = s.open === true ? Math.PI : 0;
    // #427: a parasol's canopy spreads from along its pole
    if (role === 'canopy' && s.open !== undefined) foldCanopy(o, s.open === true ? 1 : 0);
    // Soul Actions entry 24: a drawer slides straight out of the front; its closed place is kept for the hand's timeline
    if (role === 'drawer' && s.open !== undefined) { o.userData.restZ = o.position.z; if (s.open === true) o.position.z += DRAWER_TRAVEL; }
    // Soul Actions entry 32: a lock's bolt thrown across into the keeper, the thumb-turn turned across; the key only in the hand
    if (role === 'bolt' || role === 'thumb' || role === 'key') lockPose(o, role, s.locked === true ? 1 : 0, false);
    if (role === 'flame' && s.lit !== undefined) o.visible = s.lit !== false;
    if (role === 'fill' && typeof s.level === 'number') { o.scale.y = Math.max(0.001, Math.min(1, s.level)); o.visible = s.level > 0.001; }
    // W5: a bed's damp patch (role fill on a thing with `moisture`, no `level`) spreads across the soil as it is watered
    else if (role === 'fill' && typeof s.moisture === 'number') { const m = Math.max(0.001, Math.min(1, s.moisture)); o.scale.set(m, 1, m); o.visible = s.moisture > 0.02; }
    // Entry 16: a planter's plant (parts with role head on a thing with moisture) droops and browns when dry
    if (role === 'head' && typeof s.moisture === 'number' && s.moisture < 1) { const dry = 1 - Math.max(0, Math.min(1, s.moisture));
      o.scale.y *= 1 - 0.45 * dry; o.rotation.z += (o.position.x >= 0 ? -1 : 1) * 0.5 * dry;
      const q = Math.round(dry * 4) / 4; if (q > 0) o.traverse((c) => { const m = (c as THREE.Mesh).material as THREE.MeshStandardMaterial | undefined; if (m?.color) (c as THREE.Mesh).material = lookMaterial(m, 'dry' + q, (x) => x.color.lerp(new THREE.Color('#8a7246'), 0.7 * q)); }); }
    if (role === 'needle' && tuned !== null) { o.userData.restX ??= o.position.x; o.position.x = (o.userData.restX as number) + tuned * RADIO_NEEDLE_STEP; }
    if (role === 'knob' && tuned !== null) o.rotation.z = (tuned + 1) * RADIO_KNOB_TURN;
    if ((role === 'light' || role === 'screen') && glowOut(s)) o.traverse((c) => { const m = (c as THREE.Mesh).material as THREE.MeshStandardMaterial | undefined; if (m?.emissive) (c as THREE.Mesh).material = lookMaterial(m, 'off', (x) => { x.emissiveIntensity = 0; }); });
  });
}

/** Entry 32: a lock's moving part at `k` (0 unlocked … 1 locked): the bolt slides 6 cm across the gap into the keeper, the
 *  thumb-turn and the key turn a quarter; the key is drawn only while a hand turns it. Shared with the entity layer, which
 *  drives `k` from the hand's recorded turn. */
export const LOCK_BOLT_TRAVEL = 0.06;
export function lockPose(o: THREE.Object3D, role: string, k: number, keyShown: boolean) {
  if (role === 'bolt') { const rest = o.userData.restPos as number[] | undefined; o.position.x = (rest?.[0] ?? o.position.x) + LOCK_BOLT_TRAVEL * k; }
  else if (role === 'thumb') o.rotation.z = (Math.PI / 2) * k;
  else if (role === 'key') { o.rotation.z = (Math.PI / 2) * k; o.visible = keyShown; }
}
/** A scaffold of poles and boards round the def's box: "under construction". */
function scaffold(box: [number, number, number]): THREE.Object3D {
  const g = new THREE.Group(); g.name = 'vocab:scaffold';
  const [w, h, d] = box, pad = 0.35, x = w / 2 + pad, z = d / 2 + pad, top = h + 0.4;
  const pole = new THREE.MeshStandardMaterial({ color: '#b9a27a', roughness: 0.9 }), board = new THREE.MeshStandardMaterial({ color: '#c8a46a', roughness: 0.95 });
  const cols = Math.max(2, Math.ceil(w / 2.2) + 1), rows = Math.max(2, Math.ceil(d / 2.2) + 1);
  const poleGeo = new THREE.CylinderGeometry(0.04, 0.04, top, 6); poleGeo.translate(0, top / 2, 0);
  for (let i = 0; i < cols; i++) for (const zz of [-z, z]) { const m = new THREE.Mesh(poleGeo, pole); m.position.set(-x + (2 * x * i) / (cols - 1), 0, zz); g.add(m); }
  for (let j = 1; j < rows - 1; j++) for (const xx of [-x, x]) { const m = new THREE.Mesh(poleGeo, pole); m.position.set(xx, 0, -z + (2 * z * j) / (rows - 1)); g.add(m); }
  for (let y = 1.6; y < top; y += 1.8) {
    for (const zz of [-z, z]) { const b = new THREE.Mesh(new THREE.BoxGeometry(2 * x, 0.05, 0.4), board); b.position.set(0, y, zz); g.add(b); }
    for (const xx of [-x, x]) { const b = new THREE.Mesh(new THREE.BoxGeometry(0.4, 0.05, 2 * z), board); b.position.set(xx, y, 0); g.add(b); }
  }
  g.traverse((o) => { if ((o as THREE.Mesh).isMesh) { o.castShadow = true; o.receiveShadow = true; } });
  return g;
}

/** Wrap a built picture with its look. Returns the object the entity layer places (a wrapper when stretched). */
export function applyLook(obj: THREE.Object3D | null, ctx: MeshCtx): THREE.Object3D | null {
  if (!obj) return obj;
  const look = lookOf(ctx); if (!look) return obj;
  const box = ctx.baked.box as [number, number, number];
  const h = box[1] / (look.sy || 1);   // the picture is built at the unstretched size
  const apply = (root: THREE.Object3D) => { warpSubtree(root, look, h); paintSubtree(root, look, ctx); stateRoles(root, look, ctx); tableRoles(root, look, ctx); beatRoles(root, ctx); };
  apply(obj);
  // imported meshes arrive after build (mesh.mesh.ts adds the GLB later): give them the same look when they land
  // the event object is reused (its child is null again by the microtask): keep the child itself (entry 34 found it)
  obj.addEventListener('childadded', (e: { child?: THREE.Object3D }) => { const child = e.child; if (child) queueMicrotask(() => apply(child)); });
  if (look.condition === 'damaged') { obj.rotation.z = (hashSeed(ctx.entity.id) - 0.5) * 0.06; obj.rotation.x = (hashSeed(ctx.entity.id + 'x') - 0.5) * 0.05; }
  const stretched = look.sx !== 1 || look.sy !== 1 || look.sz !== 1;
  if (!stretched && look.condition !== 'construction') return obj;
  const wrap = new THREE.Group(); wrap.name = obj.name; wrap.userData = { ...obj.userData, vocabWrap: true };
  delete wrap.userData.instanceKey;
  obj.scale.set(look.sx, look.sy, look.sz); wrap.add(obj);
  if (look.condition === 'construction') wrap.add(scaffold(box));
  return wrap;
}
/** Builders' instance keys must not merge a looked-at instance with plain ones. */
export const lookKey = (ctx: MeshCtx) => { const l = lookOf(ctx), o = onOutlineOf(ctx); return l || o ? JSON.stringify([l, o]) : ''; };

export type { OnOutline };
/** #6895: a thing placed on an outline (its node's field 11, the entity's `outline` param: `[x, z]` metres in its own
 *  frame) is drawn as the world lays it (on-outline.ts). Each of a kit's parts stands at its point laid so; a flat part
 *  lying on the ground (a floor's tiles) is stretched with it, so the parts fill the box; every other part keeps its
 *  size. Only a kit's parts are laid: another picture is drawn as before. */
const GROUND = 0.05, FLAT = 10;
export function onOutlineOf(ctx: Pick<MeshCtx, 'entity' | 'def' | 'args'>): OnOutline | null {
  const outline = ctx.entity.params?.outline;
  if (!Array.isArray(outline) || !Array.isArray(ctx.args?.shapes)) return null;
  // the footprint is the def's bounds (an entry's `bounds_mm`), as the world's is
  const box = ctx.def.size.box;
  return fitOutline(outline, [box[0], box[2]]);
}
type Part = { kind?: unknown; at?: unknown; size?: unknown; pivot?: unknown };
const xyz = (v: unknown): v is [number, number, number] => Array.isArray(v) && v.length === 3 && v.every((n) => typeof n === 'number');
/** The kit's parts laid on the outline, in the entry's frame (the box's middle and the turn are the wrapper's). */
export function laidParts(args: Record<string, unknown>, o: OnOutline): Record<string, unknown> {
  const [kx, kz] = o.stretch, lay = (p: [number, number, number]) => [p[0] * kx, p[1], p[2] * kz];
  const shapes = (args.shapes as Part[]).map((s) => {
    if (!s || !xyz(s.at)) return s;
    const flat = s.kind === 'box' && xyz(s.size) && s.size[1] * FLAT <= Math.min(s.size[0], s.size[2]) && s.at[1] - s.size[1] / 2 <= GROUND;
    return { ...s, at: lay(s.at), ...(xyz(s.pivot) ? { pivot: lay(s.pivot) } : {}), ...(flat ? { size: [(s.size as number[])[0] * kx, (s.size as number[])[1], (s.size as number[])[2] * kz] } : {}) };
  });
  return { ...args, shapes };
}
/** Build a looked picture on its outline, when it has one: its parts laid, then placed at the box's middle and turned. */
export function buildOnOutline(build: (ctx: MeshCtx) => THREE.Object3D | null, ctx: MeshCtx): THREE.Object3D | null {
  const o = onOutlineOf(ctx);
  if (!o) return build(ctx);
  return onOutline(build(laidOn(ctx, o)), o);
}
/** #7047: buildOnOutline for a builder that gives steps (registry.ts `buildSteps`): the same picture, in its steps. */
export function* buildOnOutlineSteps(steps: (ctx: MeshCtx) => Generator<void, THREE.Object3D | null>, ctx: MeshCtx): Generator<void, THREE.Object3D | null> {
  const o = onOutlineOf(ctx);
  if (!o) return yield* steps(ctx);
  return onOutline(yield* steps(laidOn(ctx, o)), o);
}
// a laid picture is a prototype of its own (kit.mesh.ts keys its cache by the def's hash)
const laidOn = (ctx: MeshCtx, o: NonNullable<ReturnType<typeof onOutlineOf>>): MeshCtx => ({ ...ctx, args: laidParts(ctx.args, o), def: { ...ctx.def, hash: `${ctx.def.hash}|${JSON.stringify(o)}` } });
function onOutline(obj: THREE.Object3D | null, o: NonNullable<ReturnType<typeof onOutlineOf>>): THREE.Object3D | null {
  if (!obj) return obj;
  const wrap = new THREE.Group(), laid = new THREE.Group(); wrap.name = obj.name; wrap.userData = { ...obj.userData, onOutline: o };
  delete wrap.userData.instanceKey;
  // #11008: in a group of its own: the entity layer writes the thing's own pose to the outermost one
  laid.position.set(o.middle[0], 0, o.middle[1]);
  if (o.turned) laid.rotation.y = Math.PI / 2;
  laid.add(obj); wrap.add(laid);
  return wrap;
}
