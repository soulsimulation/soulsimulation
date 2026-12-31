// Joists and plywood decks — Mars assembly model v1, approximate (rule-based
// plausibility, NOT structural engineering; spec §7, §12). Assumed build-up
// (how Mars decks are made): plywood on 2x4 framing on rack beams.
//   * A 2x4 joist stands on edge ACROSS the bay depth (between the two columns),
//     bearing on the pair of installed beams (left + right column) at one seat
//     height; joists are spaced along the bay. Ends must reach the beam
//     centrelines and may cantilever ≤ 12 in past them (a 6 ft joist on a 4 ft
//     deep bay gives a 6 ft deck).
//   * A plywood sheet rests on the highest parallel members under it: ≥ 2
//     supports, each bearing along ≥ half the sheet, clear gaps ≤ 24 in (3/4 in
//     ply rated 24 in o.c.), edge overhang ≤ 12 in. Directly on a beam pair is
//     allowed only when the beams are ≤ 24 in apart — every Mars frame is 3–4 ft
//     deep, so in practice decks need joists (deviation from the brief's 4 ft,
//     which would make joists optional on every bay; see PROGRESSIVE.md).
//   * Support is a chain: sheet → joists → beams → uprights (held or stable).
//     Supports are recorded as `bears-on` connections on the supported part.
import { type OBB2 } from '../../../../../packages/protocol/src/math.ts';
import type { Entity, Pose, WorldState } from '../catalog/types.ts';
import { def } from '../catalog/catalog.ts';
import { isBeam, isStanding, isSupported, isUpright } from './rules.ts';

export const isJoist = (e?: Entity) => !!e && e.def.startsWith('2x4-');
export const isPlywood = (e?: Entity) => !!e && def(e.def).category === 'plywood';
const size = (e: Entity) => def(e.def).size;
export const memberTop = (e: Entity) => e.pose.p[1] + size(e)[1];
export const flatObb = (p: Pose, e: Entity): OBB2 => ({ c: [p.p[0], p.p[2]], half: [size(e)[0] / 2, size(e)[2] / 2], yaw: p.yaw });
export const bearsOn = (e: Entity) => (e.connections ?? []).filter((c) => c.socket === 'bears-on').map((c) => c.to);

/** Why a beam cannot carry load right now ([] = it can). */
export function beamProblems(w: WorldState, b: Entity): string[] {
  if (b.phase !== 'installed') return [`beam ${b.id} is not installed`];
  const out: string[] = [];
  for (const c of b.connections ?? []) {
    const u = w.entities[c.to];
    if (!isUpright(u)) continue;
    if (!isStanding(u) || !isSupported(w, u)) out.push(`upright ${u.id} (under beam ${b.id}) is neither held nor stable`);
  }
  return out;
}

/** Why an installed joist / sheet / stair / tread is not (fully) supported ([] = supported). */
export function supportProblems(w: WorldState, e: Entity, depth = 0): string[] {
  if (depth > 6) return [];
  const sub = (id: string): string[] => {
    const s = w.entities[id];
    if (!s) return [`support ${id} no longer exists`];
    if (isBeam(s)) return beamProblems(w, s);
    if (s.phase !== 'installed') return [`${s.id} is not installed`];
    return supportProblems(w, s, depth + 1);
  };
  if (isJoist(e) || isPlywood(e)) {
    const on = bearsOn(e);
    if (on.length < 2) return [`${e.id} bears on ${on.length} support(s); needs 2`];
    return on.flatMap(sub);
  }
  const cat = def(e.def).category;
  if (cat === 'stair') {
    const top = (e.connections ?? []).find((c) => c.socket === 'top');
    return top ? sub(top.to) : [`stair ${e.id} has no top support`];
  }
  if (e.def === 'stair-tread') {
    const seat = (e.connections ?? []).find((c) => c.socket === 'seat');
    const st = seat && w.entities[seat.to];
    if (!st || st.phase !== 'installed') return [`tread ${e.id} has no installed stair flight under it`];
    return [];
  }
  return [];
}
