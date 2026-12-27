// #10998: things of one kind that a looks table draws alike share one picture (EntityInstancer), as things of a kind with
// no table do. One whose every part is as built, or hidden, is drawn without its moving parts (`atRest`): a village's
// stoves that are out, its shut fridges and its full bowls cost the draws of one each. One in use, with a part turned,
// moved, sized or coloured, is shared by those in the same state (`alike`), for a table with few states.
import type * as THREE from 'three';
import { declaredState, isTimed, looks, type LookRow, type Placement } from '../../../../packages/form-rules/src/looks.ts';
import type { MeshCtx } from './registry.ts';
import { lastDrawn, lookOf, onOutlineOf } from './vocab-look.ts';

type Shape = { role?: string; pivot?: unknown; glow?: number; tint?: string } & Record<string, unknown>;
const all = (v: readonly number[] | undefined, n: number) => !v || v.every((x) => x === n);
/** What the placement `p` leaves of a part's shape: the shape without its role, null when it is not seen, or undefined when it is not as built. */
function placed(s: Shape, p: Placement): Shape | null | undefined {
  if (p.show === false || p.scale_permille?.includes(0)) return null;
  if (!all(p.rotate_mdeg, 0) || !all(p.slide_mm, 0) || !all(p.scale_permille, 1000)) return undefined;
  if (p.tint !== undefined) return undefined;   // the table's tint is laid over the part's own colour, so even the same colour darkens it
  if (p.steam_permille !== undefined || p.flame_permille !== undefined || p.growth_permille !== undefined || p.wilt_permille !== undefined || p.sounds) return undefined;
  const { role, pivot, glow, ...rest } = s;
  if (p.glow_permille !== undefined && p.glow_permille !== 0 && p.glow_permille !== 1000) return undefined;
  return p.glow_permille === 0 || glow === undefined ? rest : { ...rest, glow };
}

/** The most states a number may have for things in each of them to be shared. */
const FEW = 8;
/** #11005: whether thing `id` goes to `state` just now, by a move that takes time: it needs a picture of its own, which eases
 *  from the state drawn last (vocab-look.ts tableRoles). Its first picture eases from nothing, and one made once the move is over
 *  has nothing left to ease: those may be shared. What the first shows is noted here, where alone `lastDrawn` is written from outside, so that the next change has something to start from. */
function moving(id: string, state: ReturnType<typeof declaredState>, span_ms: number): boolean {
  const key = JSON.stringify(state), was = lastDrawn.get(id);
  if (!was) lastDrawn.set(id, { key, state });
  return !!was && (was.key !== key || (was.since !== undefined && performance.now() - was.since < span_ms));
}
/** What the table makes of each part now, for a kit whose picture is still between changes of state; null for any other thing. */
function still(ctx: MeshCtx): Record<string, Placement> | null {
  const { def, args } = ctx, table = args?.looks_table as LookRow[] | undefined;
  if (def.make.kind !== 'gen' || def.make.gen !== 'kit/2' || !Array.isArray(table) || !table.length || !Array.isArray(args.shapes) || ctx.preview || def.tags?.includes('beat')) return null;
  if (table.some((r) => ['steam', 'flame', 'grow', 'wilt', 'sound'].includes(r.do))) return null;
  if ((args.shapes as Shape[]).some((s) => s.role === 'hang')) return null;   // #11134: it goes to and fro with whoever is in it, which no state says: its picture is its own, empty as well
  const look = lookOf(ctx);
  if (!look || look.recolour || look.sx !== 1 || look.sy !== 1 || look.sz !== 1 || look.taper || look.bend || look.skew || look.tint || look.vary > 0 || look.condition !== 'new' || onOutlineOf(ctx)) return null;
  const state = declaredState(look.state, (args.looks_units ?? {}) as Record<string, string>);
  if (Object.values(state).some(isTimed)) return null;
  const span = Math.max(0, ...table.map((r) => r.over_us ?? 0));
  if (span && moving(ctx.entity.id, state, span / 1000)) return null;
  return looks({ table, state, fields: (def.state ?? {}) as Record<string, { min?: number; max?: number }> });
}

/** The arguments of each picture at rest, by the kit's own: read once by the kit for all that share it. */
const resting = new WeakMap<object, Map<string, MeshCtx['args']>>();
/** The same thing with nothing left to move, for a kit whose table has every part as built or hidden; null when it is not so. */
export function atRest(ctx: MeshCtx): MeshCtx | null {
  const parts = still(ctx); if (!parts) return null;
  const shapes = ctx.args.shapes as Shape[], left: Shape[] = [], lit = new Set(shapes.map((s) => (s.glow ? s.role : undefined)));
  let seen = '';   // what is left names the picture: two states that leave the same parts share it
  for (const s of shapes) {
    // a shape that glows and is no part is a flame or a bulb that the thing's own state puts out (applyLook); a part that
    // glows in one shape glows as a whole
    if (s.role === undefined ? s.glow : !s.glow && lit.has(s.role)) return null;
    const p = s.role === undefined ? undefined : parts[s.role], now = p ? placed(s, p) : s;
    if (now === undefined || now?.role !== undefined) return null;
    if (now) left.push(now);
    if (p) seen += now ? p.glow_permille ?? '+' : '-';
  }
  if (!left.length) return null;
  let known = resting.get(ctx.args); if (!known) resting.set(ctx.args, known = new Map());
  let args = known.get(seen);
  if (!args) { const { looks_table: _table, ...rest } = ctx.args; known.set(seen, args = { ...rest, shapes: left }); }
  return { ...ctx, args, def: { ...ctx.def, hash: `${ctx.def.hash}|rest:${seen}` } };
}

/** The name of the picture a thing in use shares with those in the same state; null when it has one of its own. */
export function alike(ctx: MeshCtx): string | null {
  const table = ctx.args?.looks_table as LookRow[] | undefined, parts = still(ctx);
  if (!parts) return null;
  const now = lookOf(ctx)!.state, kinds = (ctx.def.state ?? {}) as Record<string, { default?: unknown }>;
  // a number with many states is shared where it is as its kind has it: nobody has touched those (a trough as it was filled)
  if (table!.some((r) => r.range && r.range[1] - r.range[0] > FEW && (now[r.field] ?? kinds[r.field]?.default) !== kinds[r.field]?.default)) return null;
  // what the table does not read but the picture shows (a hearth's `lit`, a lamp's `on`) is part of the name; an amount is not shared
  const more = Object.entries(now).filter(([k]) => !table!.some((r) => r.field === k));
  if (more.some(([, x]) => typeof x === 'number')) return null;
  // a part with a role the table does not name may be moved by other hands
  return (ctx.args.shapes as Shape[]).every((s) => s.role === undefined || parts[s.role]) ? JSON.stringify(more.length ? [parts, more] : parts) : null;
}
/** Its parts stay where the table put them: none is anybody's to move any more, so the picture can be shared. */
export function fixed(obj: THREE.Object3D | null): THREE.Object3D | null {
  if (!obj) return obj;
  const hidden: THREE.Object3D[] = [];
  obj.traverse((o) => { if (!o.visible) hidden.push(o); if (o.userData.role) o.userData = { ...o.userData, role: undefined }; });
  for (const o of hidden) o.removeFromParent();
  return obj;
}
