// Making tea (Soul Actions entry 43): where a kettle and a cup are held, filled and poured, and how they heat and steam.
// The page reads these on its first load; the definitions built from them (tea.ts) are not wanted there, so they stay apart.
/** Kettle-local points (x forward along the spout, y up, z right of the spout; origin at the base centre). */
export const KETTLE_GRIP: [number, number, number] = [-0.135, 0.15, 0];
/** The lid opening the tap's water goes in, the spout tip the tea water leaves, the switch the thumb presses. */
export const KETTLE_OPENING: [number, number, number] = [0.0, 0.232, 0];
export const KETTLE_SPOUT: [number, number, number] = [0.268, 0.196, 0];
/** The spout's own direction above the kettle's base line (rad): the stream leaves along it, tipped by the pour. */
export const KETTLE_SPOUT_ANGLE = 38 * Math.PI / 180;
export const KETTLE_SWITCH: [number, number, number] = [-0.118, 0.236, 0];
/** Litres a full kettle holds; one cup takes CUP_LITRES of it. */
export const KETTLE_LITRES = 1.2, CUP_LITRES = 0.25;
/** The mug's rim (radius, height above its base) and the height the tea reaches in a full cup. */
export const CUP_RIM = { r: 0.04, h: 0.1, full: 0.088, floor: 0.014 } as const;
/** Entry 44: the drawn tea levels [shown while tea > x, drawn at the height of tea t]: thirds as it is poured, fifths as
 *  it is drunk (a full cup, 0.8, 2/3, 0.6, 0.4, 1/3, 0.2). */
export const TEA_STEPS: [number, number][] = [[0.9, 1], [0.75, 0.8], [0.62, 2 / 3], [0.5, 0.6], [0.36, 0.4], [0.25, 1 / 3], [0.05, 0.2]];

/** Heating clock (s): it heats for HEAT, boils for BOIL, then switches itself off and stays hot for HOT. */
export const KETTLE_CLOCK = { heat: 24, boil: 5, hot: 300 } as const;
export type KettlePhase = 'empty' | 'cold' | 'heating' | 'boiling' | 'hot';
/** The kettle's heat at engine tick `tick` (dt s per tick): a pure function of its state and world time.
 *  `temp` 0 (cold) .. 1 (boiling); `steam` 0..1 (the visible plume); `on` while the switch is down (heating, boiling). */
export function kettleHeat(state: Record<string, unknown> | undefined, tick: number, dt = 0.05): { phase: KettlePhase; temp: number; steam: number; on: boolean; seconds: number; boilsIn: number } {
  const level = typeof state?.level === 'number' ? state.level : 0, at = typeof state?.heatTick === 'number' ? state.heatTick : -1;
  const s = at >= 0 && Number.isFinite(tick) ? Math.max(0, (tick - at) * dt) : -1, C = KETTLE_CLOCK;
  if (level <= 0.02) return { phase: 'empty', temp: 0, steam: 0, on: false, seconds: s, boilsIn: Infinity };
  if (s < 0) return { phase: 'cold', temp: 0, steam: 0, on: false, seconds: s, boilsIn: Infinity };
  if (s < C.heat) { const k = s / C.heat; return { phase: 'heating', temp: k, steam: k < 0.35 ? 0 : 0.45 * ((k - 0.35) / 0.65) ** 1.6, on: true, seconds: s, boilsIn: C.heat - s }; }
  if (s < C.heat + C.boil) return { phase: 'boiling', temp: 1, steam: Math.min(1, 0.45 + (s - C.heat) / 1.2), on: true, seconds: s, boilsIn: 0 };
  const after = s - C.heat - C.boil;
  if (after < C.hot) { const k = after / C.hot; return { phase: 'hot', temp: 1 - 0.3 * k, steam: 0.9 * Math.exp(-after / 6) + 0.08 * (1 - k), on: false, seconds: s, boilsIn: 0 }; }
  return { phase: 'cold', temp: 0, steam: 0, on: false, seconds: s, boilsIn: Infinity };
}
/** A kettle's stream leaves the spout tip along the spout at this speed (m/s): the server plans the pour with it and the
 *  viewer draws the stream with it, so the planned and the drawn landing agree. */
export const SPOUT_SPEED = 0.55;
/** The stream's speed at flow `flow` (0..1): a dribble as the water first reaches the spout, the full stream once tipped. */
export const spoutSpeed = (flow: number) => SPOUT_SPEED * (0.35 + 0.65 * Math.max(0, Math.min(1, flow)));
/** Where a spout stream leaving at elevation `el` (rad, above the horizontal) lands `drop` m lower: its horizontal run (m). */
export function spoutRun(el: number, drop: number, v = SPOUT_SPEED) { const vy = v * Math.sin(el), t = (vy + Math.sqrt(vy * vy + 2 * 9.8 * Math.max(0, drop))) / 9.8; return v * Math.cos(el) * t; }
/** A cup of tea steams for this long after it was poured (s). */
export const CUP_STEAM_SECONDS = 240;
/** The cup's visible steam at `tick` (0..1): strongest just poured, gone after CUP_STEAM_SECONDS. */
export function cupSteam(state: Record<string, unknown> | undefined, tick: number, dt = 0.05): number {
  const tea = typeof state?.tea === 'number' ? state.tea : 0, at = typeof state?.brewedTick === 'number' ? state.brewedTick : -1;
  if (tea <= 0.05 || at < 0 || !Number.isFinite(tick)) return 0;
  const s = (tick - at) * dt; return s < 0 || s > CUP_STEAM_SECONDS ? 0 : 0.6 * (1 - s / CUP_STEAM_SECONDS) ** 1.5;
}
/** Plain-word state of a kettle for nearby perception ("the kettle is boiling"). */
export const kettleWord = (p: KettlePhase) => p;

/** A vessel held by its handle and poured: where it is gripped, filled and poured from (def-local), and how it pours. */
export type Vessel = { grip: [number, number, number]; opening: [number, number, number]; outlet: [number, number, number]; outletAngle: number; pour: 'rose' | 'spout' };
export const isKettleDef = (def: { name?: string; version?: number; tags?: readonly string[]; slots?: readonly { kind: string }[] } | undefined) => !!def && !!def.tags?.includes('kettle') && !!def.slots?.some((s) => s.kind === 'carry');
export const isTeaCupDef = (def: { tags?: readonly string[]; state?: Record<string, unknown> } | undefined) => !!def && !!def.tags?.includes('tea-cup') && !!def.state?.tea;
/** #437 W078: what a `tea-cup` mug makes and holds, by its tags: 'coffee' for a coffee mug, otherwise 'tea'. Its words, refusals
 *  and nearby fact say this; its state fields stay the tea faculty's (`tea` is how full it is, `bag` the unused brew in it). */
export const cupDrink = (def: { tags?: readonly string[] } | undefined): 'tea' | 'coffee' => def?.tags?.includes('coffee') ? 'coffee' : 'tea';
/** #435: a thing eaten from the hand, bite by bite: tagged `edible`, with its `left` (0..1) and `bites` in its state. */
export const isFoodDef = (def: { tags?: readonly string[]; state?: Record<string, unknown> } | undefined) => !!def && !!def.tags?.includes('edible') && !!def.state?.left && !!def.state?.bites;
