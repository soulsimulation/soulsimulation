// Where hands hold a part and where feet stand on an upright, and how a body goes down to a deck's edge and up again. The page draws people with these;
// they are here, apart from the actions that use them, so that the page doesn't carry the actions along (#11354).
import { datan2, rot2, type Vec2 } from '../../../../../packages/protocol/src/math.ts';
import type { Entity } from '../catalog/types.ts';
import { seatPoint } from './rules.ts';

// ---- on an upright ----
export const STANCE_IN = 0.3, STANCE_OFF = 0.36, FOOT_OUT = 0.35, FOOT_BACK = 0.25;
export type StanceRef = { upright: string; col: 'l' | 'r'; face: 'f' | 'b'; feet: number };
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

