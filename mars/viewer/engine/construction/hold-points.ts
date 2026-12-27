// Where hands hold a part and where feet stand on an upright, and how a body goes down to a deck's edge and up again. The page draws people with these;
// they are here, apart from the actions that use them, so that the page doesn't carry the actions along (#11354).
import { datan2, rot2, type Vec2, type Vec3 } from '../core/math.ts';
import type { Entity, Pose } from '../world/types.ts';
import { def } from '../world/catalog.ts';
import { BODY_MODEL } from '../body/model.ts';
import { seatPoint } from './rules.ts';

export const LIFT_HAND = 1.9; // m above the ground: where lifters hold the frame (≤ 2.0 m overhead reach)

export const STATION_SLOT = 'lift-station';

export type Hand = { p: Vec3; out: Vec2 };

/**
 * Hand point of grip `slot` on part `e` at pose `q`, with the outward direction:
 * `lift-end-0/1` = the ends (∓0.45·length on local x, out along x); `lift-edge-0/1` = the long-edge
 * midpoints (∓half-width on local z, out along z); `lift-corner-EK` = near corner K (∓0.4·width) of
 * end E (∓0.45·length), out along x. Height = the part's underside. null = not a follow slot.
 */
export function handPoint(e: Entity, q: Pose, slot: string): Hand | null {
  const m = /^lift-(end|edge|corner)-([01])([01])?$/.exec(slot);
  if (!m || (m[1] === 'corner') !== !!m[3]) return null;
  const sg = (c: string) => (c === '1' ? 1 : -1);
  const [lx, , lz] = def(e.def).size;
  const loc: Vec2 = m[1] === 'edge' ? [0, (sg(m[2]) * lz) / 2] : [sg(m[2]) * 0.45 * lx, m[3] ? sg(m[3]) * 0.4 * lz : 0];
  const o = rot2(loc, q.yaw);
  return { p: [q.p[0] + o[0], q.p[1], q.p[2] + o[1]], out: rot2(m[1] === 'edge' ? [0, sg(m[2])] : [sg(m[2]), 0], q.yaw) };
}

// ---- on an upright ----
export const STANCE_IN = 0.3, STANCE_OFF = 0.36, FOOT_OUT = 0.35, FOOT_BACK = 0.25;
export type StanceRef = { upright: string; col: 'l' | 'r'; face: 'f' | 'b'; feet: number };
export const stanceId = (s: StanceRef) => `stance:${s.upright}:${s.col}:${s.face}@${s.feet.toFixed(2)}`;
export function parseStance(id: string | undefined): StanceRef | null {
  const m = /^stance:(.+):([lr]):([fb])@(\d+\.\d\d)$/.exec(id ?? '');
  return m ? { upright: m[1], col: m[2] as 'l' | 'r', face: m[3] as 'f' | 'b', feet: Number(m[4]) } : null;
}

/** World geometry of a stance: body point, feet height, climb foot on the ground. */
export function stanceGeo(u: Entity, s: StanceRef): { body: Vec2; y: number; foot: Vec2; groundY: number; facing: number } {
  const cs = s.col === 'l' ? -1 : 1, fs = s.face === 'f' ? 1 : -1;
  const sp = seatPoint(u, cs, 0);
  const colP: Vec2 = [sp[0], sp[2]];
  const e = rot2([cs, 0], u.pose.yaw), n = rot2([0, 1], u.pose.yaw);
  const body: Vec2 = [colP[0] - e[0] * STANCE_IN + n[0] * fs * STANCE_OFF, colP[1] - e[1] * STANCE_IN + n[1] * fs * STANCE_OFF];
  const foot: Vec2 = [colP[0] + e[0] * FOOT_OUT - n[0] * fs * FOOT_BACK, colP[1] + e[1] * FOOT_OUT - n[1] * fs * FOOT_BACK];
  return { body, y: u.pose.p[1] + s.feet, foot, groundY: u.pose.p[1], facing: datan2(-n[1] * fs, -n[0] * fs) };
}

// ---- at a deck's edge ----
/** How long each part of handing a load up takes, s. */
export const T = { crouch: 0.6, lift: 0.6, reachDown: 0.6, take: 0.4, stand: 0.4, setDown: 0.5, lieDown: 0.8, pushUp: 0.8, kneelUp: 0.6 } as const;
/** A prone receiver's station S (their pose.p) is this far behind the deck lip, facing out over it. */
export const PRONE_BACK = BODY_MODEL.prone.back;
/** Activities a prone receiver publishes, in order (then stand_with_load, lay, set_down as a kneeling one). */
export const PRONE_ACTIVITY = { lieDown: 'lie-down', wait: 'prone-wait', reach: 'prone-reach', pushUp: 'push-up', kneelUp: 'kneel-up' } as const;
