// Carriers (a balloon, a punt, a cart): the facts of a ride in a recorded world, and the entity a catalogue makes of one.
import { z } from 'zod';
import type { Diagnostic } from '../actions/types.ts';
import type { Entity } from '../catalog/types.ts';
import { hypot, type Vec2, type Vec3 } from '../../../../../packages/protocol/src/math.ts';
import { CATALOG } from '../catalog/catalog.ts';

export type CarrierSeatDef = { id: string; local: Vec2; yaw: number; exit: Vec2 };
/** `doorway`: local floor points between the seats and the door, inside first (a basket's door opening): boarding walks
 *  door → doorway (reversed) → seat and stepping out seat → doorway → door, so a body never crosses a wall. */
export type CarrierDef = { seats: CarrierSeatDef[]; door: Vec2; floorY: number; transferSpeed: number; landingClear: number; doorway?: Vec2[] };
export type RouteKey = { t: number; p: Vec3 };
export type CarrierRoute = { id: string; keys: RouteKey[] };
/** A water ride transfers over a short boarding plank to dry bank points. Absolute world positions,
 * retained in the logged installation so replay never consults an author's mutable water model. */
export type CarrierBank = { door: Vec3; exits: Record<string, Vec3> };
export type CarrierInstallSpec = { id: string; def: string; label?: string; at: [number, number]; y?: number; yaw?: number; route: string; routeKeys?: RouteKey[]; bank?: CarrierBank; waitSeconds?: number };
export type CarrierState = {
  contract: 'carrier-state/1';
  phase: 'parked' | 'boarding' | 'aloft' | 'landed';
  home: Vec3; yaw: number;
  seats: Record<string, string | null>;
  route: CarrierRoute;
  /** Ticks of route progress while aloft (stops advancing while holding above a busy landing spot). */
  elapsed: number;
  waitTicks: number; departAtTick: number | null; phaseTick: number; flights: number; holding: boolean;
  /** The one body using the boarding step right now (boarding or stepping out), so transfers never cross. */
  doorBy: string | null;
  bank?: CarrierBank;
  /** together/1: places kept for invited companions (`seats`), how many of them have boarded, until when. Absent otherwise. */
  hold?: { by: string; seats: number; filled: number; untilTick: number };
  /** VEHICLE-STEER (carrier_steer): a rider's destination. `by` null = the ride flying itself home (after a hover ran out, or
   *  empty after a landing away; park-away/1: parked away, the flight home its next rider takes). `to`: where the route goes (x, cruise y, z); `land`: the ground point it lands at (absent:
   *  it holds at `to` until `hoverUntil`, then flies itself home). `built`: the route from the pose to `to`/`land` is in
   *  `route` (a boarding ride builds it at lift-off). Absent: the ride flies its own route. */
  steer?: CarrierSteer;
  /** landing/1 (#1324): what the world last did with a steered landing it could not make as planned (the spot was no longer
   *  clear at the descent): `moved` to another spot, `hover` with none, `return` home after the hover. Riders hear it once. */
  landNote?: LandNote;
};
export type LandNote = { tick: number; code: 'moved' | 'hover' | 'return'; at?: Vec2; m?: number; why?: string };
/** `ret`: fly back (punts retrace the steered legs to where they left their own route, then finish it; balloons rejoin it
 *  in the air, or fly straight home when empty or steered before lift-off). `away`: the ride's own route and where it left it. */
export type CarrierSteer = { by: string | null; to: Vec3; land?: Vec3; built: boolean; hoverUntil?: number; ret?: true;
  away: { route: CarrierRoute; elapsed: number; wake: Vec3[] };
  /** landing/1 (a steer with `landing: 'clear/1'`): the ground point asked for. Its landing is checked again through the final
   *  descent and moved, or given up for a hover, when it is no longer clear. Absent: a steer recorded before, flown as it was. */
  asked?: Vec2;
  /** landing/1: climb straight up to this height before the first leg (a landing moved low down never crosses a wall). */
  climb?: number;
  /** landing/1: hovering because no spot near `asked` was clear; it retries and lands when one is. */
  seek?: true;
  /** landing/1: how many times this steer's landing was moved on the way down (RELAND_MAX, then home). */
  relands?: number };

const TPS = 20;

/** Named routes (World data; deterministic in route time). Positions are world metres, t seconds from lift-off. */
export const CARRIER_ROUTES: Record<string, CarrierRoute> = {
  // World data (sim-wt/world-edge worlds/eden/rides/balloon-ride.v1.json, eden-rides/1, WN9): launch meadow (-20,-9), 18.7 min, over
  // the pond, west lake, river mouth, the new coast, the sea, the lighthouse, the ferris wheel, east rooftops and back.
  'eden-commons-loop': { id: 'eden-commons-loop', keys: [
    [0, -20, 0, -9], [40, -28, 25, -6], [120, -55, 55, 0], [240, -150, 75, 5], [360, -260, 85, 80], [480, -480, 95, 150], [600, -300, 90, 230],
    [720, 60, 80, 215], [840, 160, 70, 140], [960, 70, 50, 40], [1060, 0, 25, -8], [1120, -20, 0, -9]].map(([t, x, y, z]) => ({ t, p: [x, y, z] as Vec3 })) },
  // CN5 (acceptance: a flight lasted ~19 min with no way down): the same World path flown at 0.6x the time, 11.2 min (top speed stays under 6 m/s).
  'eden-commons-loop-brisk': { id: 'eden-commons-loop-brisk', keys: [
    [0, -20, 0, -9], [40, -28, 25, -6], [120, -55, 55, 0], [240, -150, 75, 5], [360, -260, 85, 80], [480, -480, 95, 150], [600, -300, 90, 230],
    [720, 60, 80, 215], [840, 160, 70, 140], [960, 70, 50, 40], [1060, 0, 25, -8], [1120, -20, 0, -9]].map(([t, x, y, z]) => ({ t: Math.round(t * 0.6 * 10) / 10, p: [x, y, z] as Vec3 })) },
  // A short hop over the commons (tests, demos): up, a small loop, down. Relative routes are moved to the home.
  'commons-hop': { id: 'commons-hop', keys: [
    { t: 0, p: [0, 0, 0] }, { t: 15, p: [-4, 8, 4] }, { t: 35, p: [6, 14, 8] }, { t: 55, p: [8, 10, -4] }, { t: 80, p: [0, 0, 0] }] },
};

const diag = (code: string, message: string, subjects?: string[]): Diagnostic => ({ code: `carrier.${code}`, message, subjects });

/** The route moved to a home (relative routes start at [0,0,0]). */
export function routeAt(id: string, home: Vec3): CarrierRoute | null {
  const r = CARRIER_ROUTES[id]; if (!r) return null;
  const rel = r.keys[0].p.every(v => v === 0);
  return { id, keys: r.keys.map(k => ({ t: k.t, p: (rel ? [k.p[0] + home[0], k.p[1] + home[1], k.p[2] + home[2]] : [...k.p]) as Vec3 })) };
}

/** A carrier entity at its home (installed by a logged rules fact). */
export function carrierEntity(spec: CarrierInstallSpec, tick: number): Entity | Diagnostic {
  const d = CATALOG[spec.def], cd = d?.capabilities?.carrier;
  if (!cd) return diag('unknown-def', `${spec.def} is not a carrier`);
  const home: Vec3 = [spec.at[0], spec.y ?? 0, spec.at[1]], route = spec.routeKeys ? { id: spec.route, keys: structuredClone(spec.routeKeys) } : routeAt(spec.route, home);
  if (!route) return diag('unknown-route', `no route ${spec.route}`);
  if (!Number.isFinite(home[1]) || !Number.isFinite(spec.yaw ?? 0) || route.keys.length < 2 || route.keys.length > 64
    || route.keys.some((k, i) => !Number.isFinite(k.t) || k.t < 0 || (i === 0 ? k.t !== 0 : k.t <= route.keys[i - 1].t) || !Array.isArray(k.p) || k.p.length !== 3 || !k.p.every(Number.isFinite)))
    return diag('bad-route', 'a route needs 2–64 finite positions with strictly increasing seconds from zero');
  if (spec.bank && (!Array.isArray(spec.bank.door) || spec.bank.door.length !== 3 || !spec.bank.door.every(Number.isFinite)
    || cd.seats.some(s => !Array.isArray(spec.bank!.exits[s.id]) || spec.bank!.exits[s.id].length !== 3 || !spec.bank!.exits[s.id].every(Number.isFinite))))
    return diag('bad-bank', 'boarding door and every seat exit must be finite world positions');
  const a = route.keys[0].p, b = route.keys[route.keys.length - 1].p;
  if (hypot(a[0] - home[0], a[1] - home[1], a[2] - home[2]) > 1e-6 || hypot(b[0] - home[0], b[1] - home[1], b[2] - home[2]) > 1e-6) return diag('route-home', 'the route must start and end at the carrier home');
  const st: CarrierState = { contract: 'carrier-state/1', phase: 'parked', home, yaw: spec.yaw ?? 0, seats: Object.fromEntries(cd.seats.map(s => [s.id, null])), route,
    elapsed: 0, waitTicks: Math.round(Math.max(5, Math.min(600, spec.waitSeconds ?? 45)) * TPS), departAtTick: null, phaseTick: tick, flights: 0, holding: false, doorBy: null,
    ...(spec.bank ? { bank: structuredClone(spec.bank) } : {}) };
  return { id: spec.id, def: spec.def, kind: 'fixture', label: spec.label ?? d.label, pose: { p: [...home] as Vec3, yaw: spec.yaw ?? 0 }, support: { kind: 'ground' },
    provenance: { origin: 'design-edit', confidence: 'hypothetical', note: 'carrier/1 ride' }, carrier: st } as Entity;
}

