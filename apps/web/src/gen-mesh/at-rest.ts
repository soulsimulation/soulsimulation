// #10998: things of one kind that a looks table draws alike share one picture (EntityInstancer), as things of a kind with
// no table do. One whose every part is as built, or hidden, is drawn without its moving parts (`atRest`): a village's
// stoves that are out, its shut fridges and its full bowls cost the draws of one each. One in use, with a part turned,
// moved, sized or coloured, is shared by those in the same state (`alike`), for a table with few states.
import type * as THREE from 'three';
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

/** The most states a number may have for things in each of them to be shared. */
const FEW = 8;
/** What the table makes of each part now, for a kit whose picture is still between changes of state; null for any other thing. */
function still(ctx: MeshCtx): Record<string, Placement> | null {
  const { def, args } = ctx, table = args?.looks_table as LookRow[] | undefined;
  if (def.make.kind !== 'gen' || def.make.gen !== 'kit/2' || !Array.isArray(table) || !table.length || !Array.isArray(args.shapes) || ctx.preview || def.tags?.includes('beat')) return null;
  // a move that takes time starts from the thing's own last picture (vocab-look.ts tableRoles), which a shared one is not
  if (table.some((r) => r.over_us || ['steam', 'flame', 'grow', 'wilt', 'sound'].includes(r.do))) return null;
  const look = lookOf(ctx);
  if (!look || look.recolour || look.sx !== 1 || look.sy !== 1 || look.sz !== 1 || look.taper || look.bend || look.skew || look.tint || look.vary > 0 || look.condition !== 'new' || onOutlineOf(ctx)) return null;
  const state = declaredState(look.state, (args.looks_units ?? {}) as Record<string, string>);
  if (Object.values(state).some(isTimed)) return null;
  return looks({ table, state, fields: (def.state ?? {}) as Record<string, { min?: number; max?: number }> });
}

/** The same thing with nothing left to move, for a kit whose table has every part as built or hidden; null when it is not so. */
export function atRest(ctx: MeshCtx): MeshCtx | null {
  const parts = still(ctx); if (!parts) return null;
  const shapes = ctx.args.shapes as Shape[], left: Shape[] = [];
  let seen = '';   // what is left names the picture: two states that leave the same parts share it
  for (const s of shapes) {
    const p = s.role === undefined ? undefined : parts[s.role], now = p ? placed(s, p, ctx.tint) : s;
    if (now === undefined || now?.role !== undefined) return null;
    if (now) left.push(now);
    if (p) seen += now ? p.glow_permille ?? '+' : '-';
  }
  if (!left.length) return null;
  const { looks_table: _table, ...rest } = ctx.args;
  return { ...ctx, args: { ...rest, shapes: left }, def: { ...ctx.def, hash: `${ctx.def.hash}|rest:${seen}` } };
}

/** The name of the picture a thing in use shares with those in the same state; null when it has one of its own. */
export function alike(ctx: MeshCtx): string | null {
  const table = ctx.args?.looks_table as LookRow[] | undefined, parts = still(ctx);
  if (!parts || table!.some((r) => r.range && r.range[1] - r.range[0] > FEW)) return null;
  // a part with a role the table does not name may be moved by other hands
  return (ctx.args.shapes as Shape[]).every((s) => s.role === undefined || parts[s.role]) ? JSON.stringify(parts) : null;
}
/** Its parts stay where the table put them: none is anybody's to move any more, so the picture can be shared. */
export function fixed(obj: THREE.Object3D | null): THREE.Object3D | null {
  if (!obj) return obj;
  const hidden: THREE.Object3D[] = [];
  obj.traverse((o) => { if (!o.visible) hidden.push(o); if (o.userData.role) o.userData = { ...o.userData, role: undefined }; });
  for (const o of hidden) o.removeFromParent();
  return obj;
}
