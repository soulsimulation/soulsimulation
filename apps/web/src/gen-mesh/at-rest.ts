// #10998: a thing whose looks table leaves every part as it is built, or hides it, is drawn without its moving parts: one
// picture, shared by all of its kind (EntityInstancer), as a kind with no table is. A village's stoves that are out,
// its shut fridges and its full bowls cost the draws of one each. A part that is turned, moved, sized or coloured needs a
// picture of its own, so a thing in use has one.
import { declaredState, isTimed, looks, type LookRow, type Placement } from '../../../../packages/form-rules/src/looks.ts';
import type { MeshCtx } from './registry.ts';
import { lookOf, onOutlineOf } from './vocab-look.ts';

type Shape = { role?: string; pivot?: unknown; glow?: number; tint?: string } & Record<string, unknown>;
const all = (v: readonly number[] | undefined, n: number) => !v || v.every((x) => x === n);
/** What the placement `p` leaves of a part's shape: the shape without its role, null when it is not seen, or undefined when it is not as built. */
function placed(s: Shape, p: Placement, tint: MeshCtx['tint']): Shape | null | undefined {
  if (p.show === false || p.scale_permille?.includes(0)) return null;
  if (!all(p.rotate_mdeg, 0) || !all(p.slide_mm, 0) || !all(p.scale_permille, 1000)) return undefined;
  if (p.tint !== undefined && p.tint.toLowerCase() !== tint(s.tint, '').toLowerCase()) return undefined;
  if (p.steam_permille !== undefined || p.flame_permille !== undefined || p.growth_permille !== undefined || p.wilt_permille !== undefined || p.sounds) return undefined;
  const { role, pivot, glow, ...rest } = s;
  if (p.glow_permille !== undefined && p.glow_permille !== 0 && p.glow_permille !== 1000) return undefined;
  return p.glow_permille === 0 || glow === undefined ? rest : { ...rest, glow };
}

/** The same thing with nothing left to move, for a kit whose table has every part as built or hidden; null when it is not so. */
export function atRest(ctx: MeshCtx): MeshCtx | null {
  const { def, args } = ctx, table = args?.looks_table as LookRow[] | undefined, shapes = args?.shapes as Shape[] | undefined;
  if (def.make.kind !== 'gen' || def.make.gen !== 'kit/2' || !Array.isArray(table) || !table.length || !Array.isArray(shapes) || ctx.preview) return null;
  // a move that takes time starts from the thing's own last picture (vocab-look.ts tableRoles), which a shared one is not
  if (table.some((r) => r.over_us)) return null;
  const look = lookOf(ctx);
  if (!look || look.recolour || look.sx !== 1 || look.sy !== 1 || look.sz !== 1 || look.taper || look.bend || look.skew || look.tint || look.vary > 0 || look.condition !== 'new' || onOutlineOf(ctx)) return null;
  const state = declaredState(look.state, (args.looks_units ?? {}) as Record<string, string>);
  if (Object.values(state).some(isTimed)) return null;
  const parts = looks({ table, state, fields: (def.state ?? {}) as Record<string, { min?: number; max?: number }> });
  const left: Shape[] = [];
  for (const s of shapes) {
    const p = s.role === undefined ? undefined : parts[s.role], now = p ? placed(s, p, ctx.tint) : s;
    if (now === undefined) return null;
    if (now) left.push(now);
  }
  if (!left.length || left.some((s) => s.role !== undefined)) return null;
  const { looks_table: _table, ...rest } = args;
  // what is left names the picture: two states that leave the same parts share it
  const seen = shapes.map((s) => (s.role !== undefined && parts[s.role] ? (placed(s, parts[s.role], ctx.tint) ? (parts[s.role].glow_permille ?? '+') : '-') : '')).join('');
  return { ...ctx, args: { ...rest, shapes: left }, def: { ...def, hash: `${def.hash}|rest:${seen}` } };
}
