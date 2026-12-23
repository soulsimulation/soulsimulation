// The growth forms (#9941): petals, rosettes, buds, leaves, crowns of leaves, stems and trunks. Each grows into a Growth at a fineness:
// `fine` 1 is the near level, 1/2 and 1/4 the far ones. All chance comes from the dice, and is thrown before the fineness
// matters, so that a plant keeps its shape from level to level.
import * as THREE from 'three';
import { blend, clamp, mix, rgb, SKIN, smooth, tint, toward, type Dice, type Growth, type Point, type Rgb, type Skin } from './sheet.ts';

const { PI, sin, cos, abs, max, min, exp, pow, hypot, round } = Math, TURN = PI * 2;
/** The angle between one leaf and the next in most plants. */
const GOLDEN = PI * (3 - Math.sqrt(5));
const cuts = (n: number, fine: number, least: number) => max(least, 2 * round((n * fine) / 2));
export type V3 = readonly [number, number, number];

export type PetalShape = {
  /** Where it starts, and the way it points: azimuth, and radians above level at its foot. */
  from: V3; azimuth: number; rise: number;
  /** Radians it bends up along its length, and how much of that in the last third. */
  bend: number; tip: number;
  length: number; /** half of it */ width: number; thick: number;
  /** How far its sides curl up, times its half width. */
  cup: number;
  /** Where it is widest, 0..1 along; and how pointed its end is. */
  belly: number; point: number;
  wave: number; waves: number; swing: number;
  /** A bite or a tear: where along (0 none), which side, how deep. */
  bite: number; biteSide: number; biteDeep: number;
  foot: Rgb; body: Rgb; edge: Rgb; under: Rgb;
  /** How far the edge colour reaches in. */
  blush: number;
  /** Openness at the foot. */
  hollow: number; thin: number; phase: number; skin: Skin;
};
const STEPS = 24, rise = new Float32Array(STEPS + 1), out = new Float32Array(STEPS + 1), up = new Float32Array(STEPS + 1);

/** A thick leaf: a closed body round its middle line, hollowed above, keeled below, thinner at the edges. */
export function petal(g: Growth, s: PetalShape, fine: number, along = 14, around = 16) {
  const da = cos(s.azimuth), db = sin(s.azimuth);
  rise[0] = s.rise; out[0] = up[0] = 0;
  for (let i = 1; i <= STEPS; i++) {
    const u = i / STEPS; rise[i] = s.rise + s.bend * pow(u, 1.4) + s.tip * smooth(0.66, 1, u);
    const a = (rise[i] + rise[i - 1]) / 2; out[i] = out[i - 1] + (s.length / STEPS) * cos(a); up[i] = up[i - 1] + (s.length / STEPS) * sin(a);
  }
  g.grid(cuts(along, fine, 4), cuts(around, fine, 4), true, s.skin, s.phase, (row, turn, p) => {
    const u = 1 - pow(1 - row, 1.6), f = min(STEPS - 1e-4, u * STEPS), k = f | 0, t = f - k;
    const angle = mix(rise[k], rise[k + 1], t), o = mix(out[k], out[k + 1], t), h = mix(up[k], up[k + 1], t);
    // the outline: a narrow foot, widest at the belly, a round end drawn out to a small point
    const past = clamp((u - s.belly) / (1 - s.belly)), side = cos(turn * TURN), lid = sin(turn * TURN);
    let wide = s.width * mix(0.42, 1, smooth(0, s.belly, u)) * Math.sqrt(smooth(-0.02, 0.14, u)) * pow(max(0, 1 - pow(past, mix(2.6, 1.9, s.point))), mix(0.5, 0.78, s.point));
    if (s.bite && side * s.biteSide > 0) wide *= 1 - s.biteDeep * exp(-(((u - s.bite) / 0.075) ** 2)) * smooth(0.15, 0.7, abs(side));
    const across = Math.sign(side) * pow(abs(side), 0.86), edge = abs(across), x = across * wide;
    const body = s.thick * mix(0.85, 1, smooth(0, 0.35, u)) * mix(1, 0.42, past * past) * min(1, (wide / s.width) * 2.2);
    let y = lid > 0 ? body * 0.38 * lid : body * 0.62 * lid * (1 + 0.55 * exp(-((across / 0.28) ** 2)));   // a keel along the underside
    y -= lid > 0 ? body * 0.16 * exp(-((across / 0.16) ** 2)) * smooth(0.02, 0.3, u) * (1 - past) : 0;      // a groove above it
    y += s.cup * wide * edge * edge * mix(1.15, 0.75, u) + s.wave * s.width * edge * edge * edge * smooth(0.25, 0.75, u) * sin(s.waves * u * TURN + s.swing + (across > 0 ? 1.9 : 0));
    const drawn = s.point * 0.075 * s.length * exp(-((across / 0.6) ** 2)) * smooth(0.72, 1, u), m = o + drawn * cos(angle) - y * sin(angle);
    p.x = s.from[0] + da * m - db * x; p.y = s.from[1] + h + drawn * sin(angle) + y * cos(angle); p.z = s.from[2] + db * m + da * x;
    p.along = u * s.length; p.across = x; p.upper = lid >= 0 ? 1 : 0;
    const rim = max(pow(edge, 5) * smooth(0.12, 0.5, u), smooth(1 - 0.32 * s.blush, 1.02, u + 0.05 * edge));
    tint(p, s.foot, s.body, smooth(0.12, 0.85, u + 0.12 * edge)); if (lid < 0) toward(p, s.under, 0.55 * smooth(0.1, 0.5, u) * -lid);
    toward(p, s.edge, clamp(rim * (0.55 + 0.45 * s.blush)));
    p.open = mix(s.hollow, 1, smooth(0.05, 0.75, u)) * (lid < 0 ? mix(1, 0.72, -lid) : 1);
    p.thin = s.thin * clamp(mix(0.38, 1, max(edge * edge, past)));
  });
}

export type RosetteLook = {
  /** Fewest and most petals. */
  petals: readonly [number, number];
  /** Half width and thickness, times the length. */
  width: number; thick: number;
  /** Radians above level: the lowest petals, the heart. */
  open: number; shut: number;
  bend: number; cup: number; wave: number; point: number;
  edge: string; under: string; dry: string;
  /** The colour at a petal's foot, and the one its end turns to; how much of each (0: the published colour all over). */
  base: string; tip: string; turned: number;
  /** How far the edge colour reaches in, 0..1. */
  blush: number;
  /** Chance that one of the lowest petals is dry, and that a petal is bitten. */
  old: number; bitten: number;
  thin: number;
};
export const ROSETTE: RosetteLook = { petals: [26, 36], width: 0.3, thick: 0.2, open: 0.16, shut: 1.2, bend: 0.42, cup: 0.55, wave: 0.07, point: 0.9, edge: '#b4566a', under: '#a9a29a', dry: '#8a6a4c', base: '#a5b59a', tip: '#cf7c8a', turned: 0.6, blush: 0.5, old: 0.22, bitten: 0.12, thin: 0.8 };

/** Petal over petal, each turned by the golden angle: flat and long below, short and shut at the heart. */
export function rosette(g: Growth, { at, radius, height, outer, inner }: { at: V3; radius: number; height: number; outer: Rgb; inner: Rgb }, k: RosetteLook, d: Dice, fine: number) {
  const n = round(d.between(k.petals[0], k.petals[1])), turn = d() * TURN, opened = d.between(-0.1, 0.12), broad = d.between(0.9, 1.14), lean = d.between(0, 0.14), leanTo = d() * TURN;
  const edge = rgb(k.edge), under = rgb(k.under), dry = rgb(k.dry), hue = d.between(0, 1), sage = rgb(k.base), rose = rgb(k.tip), turned = k.turned * d.between(0.25, 1.1);   // some stay nearly as published
  const lay = blend(outer, inner, hue * 0.35);
  for (let i = 0; i < n; i++) {
    const c = d.fork(i), t = i / (n - 1), azimuth = turn + i * GOLDEN + c.between(-0.13, 0.13), low = i < n * 0.14;
    const isOld = low && c() < k.old, isBitten = !isOld && t < 0.6 && c() < k.bitten;
    const long = radius * mix(1, 0.56, pow(t, 1.2)) * c.between(0.9, 1.05) * (isOld ? 0.74 : 1), shut = pow(t, 1.05);
    const own = blend(lay, inner, clamp(t * 1.1 + c.between(-0.14, 0.14))), colour = blend(own, rose, turned * c.between(0.75, 1.15));
    petal(g, {
      from: [at[0] + cos(azimuth) * radius * 0.05 * (1 - t), at[1] + height * mix(0.05, 0.3, t), at[2] + sin(azimuth) * radius * 0.05 * (1 - t)],
      azimuth, rise: mix(k.open + opened, k.shut, shut) + lean * cos(azimuth - leanTo) - (isOld ? 0.16 : 0), bend: k.bend * mix(1, 0.42, t) * c.between(0.75, 1.25) * (isOld ? -0.1 : 1), tip: isOld ? -0.5 : mix(0.3, -0.25, t) + c.between(-0.2, 0.2),
      length: long, width: long * k.width * broad * mix(1, 1.18, t) * c.between(0.92, 1.08) * (isOld ? 0.8 : 1), thick: long * k.thick * mix(1, 1.25, t) * (isOld ? 0.5 : 1), cup: k.cup * mix(1, 1.5, t) * (isOld ? 2 : 1) * c.between(0.8, 1.2),
      belly: 0.58, point: clamp(k.point + c.between(-0.15, 0.15)), wave: k.wave * c.between(0.5, 1.4) * (isOld ? 2 : 1), waves: c.between(1.2, 2.1), swing: c() * TURN,
      bite: isBitten ? c.between(0.55, 0.85) : 0, biteSide: c() < 0.5 ? -1 : 1, biteDeep: c.between(0.35, 0.7),
      foot: isOld ? dry : blend(own, sage, clamp(turned * 1.4)), body: isOld ? blend(dry, colour, 0.2) : colour, edge: isOld ? blend(dry, [0.03, 0.015, 0.01], 0.5) : edge, under: isOld ? dry : blend(under, colour, 0.4),
      blush: clamp(k.blush * c.between(0.6, 1.4)), hollow: mix(0.3, 0.42, t), thin: k.thin * (isOld ? 1 : mix(1, 0.7, t)), phase: c(), skin: SKIN.petal,
    }, fine, t > 0.6 ? 16 : 24, t > 0.6 ? 16 : 26);
  }
}

export type BudLook = { scales: readonly [number, number]; edge: string; collar: string; thin: number; /** Chance of one that has begun to open. */ opening: number; /** Wider and longer than published. */ swell: number };
export const BUD: BudLook = { scales: [7, 10], edge: '#a04a5c', collar: '#8fa382', thin: 0.55, opening: 0.3, swell: 1.12 };

/** Scales wrapped round each other to a point, on a green collar. */
export function bud(g: Growth, { at, radius, height, colour }: { at: V3; radius: number; height: number; colour: Rgb }, k: BudLook, d: Dice, fine: number) {
  const n = round(d.between(k.scales[0], k.scales[1])), turn = d() * TURN, opening = d() < k.opening ? d.between(0.25, 0.6) : d.between(0, 0.08), r = radius * k.swell * d.between(0.9, 1.1), tall = height * k.swell * d.between(0.92, 1.12), edge = rgb(k.edge), collar = rgb(k.collar), bright = blend(colour, [0.9, 0.55, 0.5], 0.22);
  const y0 = at[1] - height / 2;
  // the body the scales lie on: it closes the gaps between them
  g.grid(cuts(8, fine, 4), cuts(10, fine, 4), true, SKIN.bud, 0.5, (u, v, p) => {
    const a = v * TURN, w = r * 0.8 * sin(PI * pow(u, 0.8)) * mix(1, 0.75, u);
    p.x = at[0] + sin(a) * w; p.z = at[2] + cos(a) * w; p.y = y0 + tall * 0.9 * u; p.along = u * tall; p.across = a * r; p.thin = 0.1; p.upper = 1; p.open = 0.5; tint(p, colour, edge, 0.35);
  });
  const scale = (i: number, azimuth: number, t: number, c: Dice, own: Partial<PetalShape>) => petal(g, {
    from: [at[0], y0 + tall * 0.02 * t, at[2]], azimuth, rise: mix(0.42, 0.95, t) - opening * 0.3 * (1 - t), bend: mix(1.55, 0.95, t) - opening * 1.5 * mix(1, 0.4, t), tip: opening * -0.7 + 0.12,
    length: tall * mix(0.98, 1.1, t), width: r * mix(0.92, 0.7, t) * c.between(0.92, 1.08), thick: r * 0.16, cup: 0.5, belly: 0.46, point: 0.7, wave: 0.05, waves: 1.5, swing: c() * TURN, bite: 0, biteSide: 1, biteDeep: 0,
    foot: blend(collar, colour, 0.35), body: blend(colour, bright, c()), edge, under: colour, blush: 0.4, hollow: 0.45, thin: k.thin, phase: 0.5, skin: SKIN.bud, ...own }, fine, 9, 10);
  for (let i = 0; i < n; i++) scale(i, turn + i * GOLDEN, 1 - i / (n - 1), d.fork(i), {});
  for (let i = 0; i < 4; i++) { const c = d.fork(`c${i}`); scale(i, turn + 0.4 + (i * TURN) / 4 + c.between(-0.2, 0.2), 0, c, { length: tall * c.between(0.36, 0.5), width: r * 0.55, thick: r * 0.14, rise: 0.25, bend: c.between(0.6, 1.3), tip: -0.5, foot: collar, body: collar, under: collar, edge: blend(collar, edge, 0.6), point: 1, skin: SKIN.stem }); }
}

export type StemLook = {
  /** Thickness at the far end, times the published. */
  taper: number;
  /** Ribs round it, how deep (times the radius), and turns they make over ten radii. */
  ribs: number; rib: number; twist: number;
  /** Swellings along it: how strong, and radii between them. */
  knots: number; knotEvery: number;
  /** The foot: how much wider at the ground, how high it reaches (radii), how many toes. */
  foot: number; footHigh: number; toes: number;
  /** Radii it may wander from its published line. */
  wander: number;
  /** Colour low down, and how high that reaches (metres). */
  low: string; lowHigh: number; furrow: string;
  thin: number;
  /** Uneven thickness along it, times the radius. */
  uneven: number;
  /** Roots that leave the foot over the ground; side shoots with a leaf; strands that climb a trunk. */
  roots: number; twigs: number; strands: number;
};
export const STEM: StemLook = { taper: 0.55, ribs: 5, rib: 0.085, twist: 0.16, knots: 0.13, knotEvery: 8, foot: 1.1, footHigh: 3.2, toes: 4, wander: 1.2, low: '#6d5a3f', lowHigh: 0.8, furrow: '#6b6a4c', thin: 0.1, uneven: 0.12, roots: 0, twigs: 0, strands: 0 };
const tangent = new THREE.Vector3(), here = new THREE.Vector3(), side = new THREE.Vector3(), over = new THREE.Vector3();

/** A tube along the published line that swells, twists, wanders, and goes into the ground with toes. `widths` (0..1 along)
 *  replaces the even radius. An end nearer the ground than its own radius is a foot and is carried on into the earth. */
export function stem(g: Growth, { path, radius, colour, widths, laid, collar = 0, born = 1 }: { path: readonly V3[]; radius: number; colour: Rgb; widths?: (y: number) => number; /** Its ends are where they should be: no foot is made. */ laid?: boolean; /** How much it widens at the far end, where it goes into a crown. */ collar?: number; /** Its width where it starts, times its own: a branch starts slim inside its stem, a root broad. */ born?: number }, k: StemLook, d: Dice, fine: number, phase: number) {
  const line = path.map(([x, y, z]) => new THREE.Vector3(x, y, z)), low = rgb(k.low), furrow = blend(rgb(k.furrow), colour, 0.6), last = line.length - 1;
  const near = (p: THREE.Vector3) => p.y < radius * 1.3 + 0.08, footed = !laid && near(line[0]), ends = !laid && near(line[last]);
  const bury = (end: number, next: number, sign: number) => { const p = line[end], q = line[next]; here.subVectors(p, q).setY(0); if (here.length() > 1e-6) here.normalize(); return p.clone().addScaledVector(here, radius * 0.7).setY(-radius * 1.5 * sign); };
  if (footed && !widths) line.unshift(bury(0, 1, 1));
  if (ends) line.push(bury(line.length - 1, line.length - 2, 1));
  const curve = new THREE.CatmullRomCurve3(line), long = curve.getLength(), ribTurn = d() * TURN, twist = k.twist * d.between(0.5, 1.5) * (d() < 0.5 ? -1 : 1), knotAt = d() * TURN, toeTurn = d() * TURN, lumpAt = d() * TURN, lumps = d.between(0.75, 1.3), lobes = d.fork('toes'), toes = max(2, k.toes + round(lobes.between(-1, 1)));
  const tip = 4, rows = max(9, round((laid ? Math.min(32, (long / radius) * 0.9 + 8) : Math.min(76, (long / radius) * 1.2 + (footed ? 14 : 8))) * fine)), around = cuts(laid ? 16 : footed && radius > 0.1 ? 40 : 24, fine, radius > 0.2 ? 12 : 6);
  const cells = clamp(4 * round(TURN * radius * 4), 8, 252);   // about 16 a metre
  let row = -1, r = radius, run = 0, h = 0, cap = 1, wide = 1;
  over.set(1, 0, 0.0001);
  // rows stand closer together at the foot, where the shape changes most
  const crowd = footed ? 1.6 : 1;
  g.grid(rows, around, true, SKIN.stem, phase, (at, v, p) => {
    // the last rows round the end off
    const n = round(at * rows), q = max(0, n - rows + tip) / tip, tail = min(0.12, (1.3 * radius * (widths ? 1 : k.taper)) / long), u = q > 0 ? 1 - tail + tail * sin((q * PI) / 2) : pow(n / (rows - tip), crowd) * (1 - tail);
    if (v === 0) {
      row++;
      curve.getPoint(u, here); curve.getTangent(u, tangent).normalize();
      // carried along the line without turning
      over.addScaledVector(tangent, -over.dot(tangent)); if (over.lengthSq() < 1e-8) over.set(0, 0, 1).addScaledVector(tangent, -tangent.z); over.normalize(); side.crossVectors(over, tangent);
      run = u * long; h = here.y;
      cap = q >= 1 ? 0 : cos((q * PI) / 2);
      const down = footed && ends ? 0 : 1;
      r = widths ? widths(h) * mix(1, 0.6, smooth(0.6, 1, u)) : radius * mix(1.04, k.taper, smooth(0.1, 1, u)) * (1 + k.knots * pow(0.5 + 0.5 * sin((run / (radius * k.knotEvery)) * TURN + knotAt), 6))
        * (1 + k.uneven * (sin((run / radius) * 0.31 * lumps + lumpAt) * 0.6 + sin((run / radius) * 0.83 * lumps + 2 * lumpAt) * 0.4)) * (1 + collar * smooth(1 - (3 * radius) / long, 1, u));
      r *= mix(born, 1, smooth(0, 0.22, u));
      wide = footed || widths ? k.foot * exp(-pow(max(0, h) / (k.footHigh * radius), 1.3)) : 0;
      if (ends && !widths) r *= mix(1, 0.34, pow(u, 1.5)) * down + (1 - down);
    }
    const a = v * TURN, rib = cos(a * k.ribs + ribTurn + (twist * run * TURN) / (radius * 10)), toe = 0.5 + 0.5 * cos(a * toes + toeTurn + 0.7 * sin(a + toeTurn));
    const R = r * cap * (1 + k.rib * rib * (1 - 0.4 * abs(rib)) * (1 + 0.6 * sin(a + ribTurn + run / (radius * 7))) + k.uneven * 0.5 * sin(2 * a + lumpAt + run / (radius * 11)) + wide * mix(0.3, 1, toe * toe)), c = cos(a), s = sin(a);
    p.x = here.x + (over.x * c + side.x * s) * R; p.y = here.y + (over.y * c + side.y * s) * R; p.z = here.z + (over.z * c + side.z * s) * R;
    p.along = run; p.across = v * cells; p.cells = cells;
    p.upper = 0.5; p.thin = k.thin;
    tint(p, furrow, colour, smooth(-0.9, 0.5, rib)); toward(p, low, 0.8 * (1 - smooth(0, k.lowHigh * (1 + 0.35 * sin(a * 2 + lumpAt)), h)) * mix(1, 0.7, toe));
    p.open = mix(0.55, 1, smooth(-0.05, radius * 3, h)) * mix(0.78, 1, smooth(-1, 0.2, rib));
  });
}

export type LeafShape = {
  from: V3; azimuth: number; /** Radians above level at its foot, and how far it arches over. */ rise: number; droop: number;
  length: number; /** half of it */ width: number; thick: number;
  /** The two halves fold up from the middle rib (times the half width); the edge waves. */
  fold: number; wave: number; waves: number; swing: number;
  /** Radians it rolls over sideways from foot to tip. */
  roll: number;
  /** Splits that run in from the edge: where along, side (-1, 1), how deep. */
  splits: readonly (readonly [number, number, number])[];
  colour: Rgb; heart: Rgb; under: Rgb; edge: Rgb; /** How far its edge and tip have turned to that colour, 0..1. */ dry: number;
  open: number; thin: number; phase: number;
};
/** One broad leaf: a thin blade on a short stalk, folded along its rib, waved and uneven at the edge, arching over. */
export function leaf(g: Growth, s: LeafShape, fine: number) {
  const da = cos(s.azimuth), db = sin(s.azimuth);
  rise[0] = s.rise; out[0] = up[0] = 0;
  for (let i = 1; i <= STEPS; i++) { const u = i / STEPS; rise[i] = s.rise - s.droop * pow(u, 1.5); const a = (rise[i] + rise[i - 1]) / 2; out[i] = out[i - 1] + (s.length / STEPS) * cos(a); up[i] = up[i - 1] + (s.length / STEPS) * sin(a); }
  g.grid(cuts(s.length > 1.1 ? 30 : 22, fine, 6), cuts(s.length > 1.1 ? 20 : 16, fine, 6), true, SKIN.leaf, s.phase, (row, turn, p) => {
    const u = 1 - pow(1 - row, 1.35), f = min(STEPS - 1e-4, u * STEPS), k = f | 0, t = f - k, angle = mix(rise[k], rise[k + 1], t), o = mix(out[k], out[k + 1], t), h = mix(up[k], up[k + 1], t);
    const c = cos(turn * TURN), lid = sin(turn * TURN), across = Math.sign(c) * pow(abs(c), 0.8), edge = abs(across), hand = across < 0 ? -1 : 1;
    // the outline: a stalk, broadest before the middle, a long point; the two sides are not the same
    const blade = smooth(0.05, 0.2, u), body = pow(sin(PI * pow(clamp((u - 0.04) / 0.96), 0.72)), mix(0.7, 1.2, smooth(0.45, 0.95, u))) * (1 + 0.05 * sin(u * 6 + s.swing * 2 + hand));
    let wide = max(s.width * 0.055 * (1 - u), s.width * body * blade);
    for (const [at, side, deep] of s.splits) if (side === hand) wide *= 1 - deep * exp(-(((u - at) / 0.055) ** 2)) * smooth(0.25, 0.8, edge);
    const x = across * wide, rib = exp(-((across / 0.1) ** 2)), wavy = s.wave * s.width * pow(edge, 2.4) * blade * sin(s.waves * TURN * u + s.swing + hand * 1.3) * (1 - 0.6 * pow(u, 4));
    const thick = s.thick * mix(0.28, 1, 1 - edge) * mix(1, 0.4, u) * mix(2.2, 1, blade);
    let y = s.fold * wide * pow(edge, 1.3) * (1 - 0.7 * u) + wavy + thick * 0.5 * lid; if (lid < 0) y -= s.thick * 1.5 * rib * (1 - 0.8 * u) * -lid;   // the rib stands out below
    const r = s.roll * u, X = x * cos(r) - y * sin(r), Y = x * sin(r) + y * cos(r), m = o - Y * sin(angle);
    p.x = s.from[0] + da * m - db * X; p.y = s.from[1] + h + Y * cos(angle); p.z = s.from[2] + db * m + da * X;
    p.along = u * s.length; p.across = x; p.upper = lid >= 0 ? 1 : 0;
    tint(p, s.heart, s.colour, smooth(0.02, 0.45, u + 0.35 * edge * blade)); if (lid < 0) toward(p, s.under, 0.6);
    // it turns from the tip and from places along the edge, never as an even rim
    toward(p, s.edge, clamp(s.dry * (smooth(0.5, 1.02, u) * 0.85 + 0.6 * smooth(0.55, 1, edge) * smooth(-0.4, 0.9, sin(u * 5 + s.swing * 3 + hand)))));
    p.open = s.open * mix(0.6, 1, smooth(0, 0.5, u)) * (lid < 0 ? 0.8 : 1); p.thin = s.thin * (1 - 0.75 * rib) * smooth(0.06, 0.22, u);
  });
}

export type CrownLook = {
  /** Fewest and most leaves on a crown a metre across; a wider one carries more. */
  leaves: readonly [number, number];
  /** Half width and thickness, times the length. */
  width: number; thick: number;
  /** Radians above level: the lowest leaves, and those at the heart; how far they arch over. */
  low: number; high: number; droop: number;
  fold: number; wave: number; /** Chance of a split at each of four places of a leaf. */ split: number;
  /** How different their colours are, 0..1; chance of an old leaf. */
  mixed: number; old: number;
  edge: string; under: string; heart: string; dry: string;
  thin: number;
};
export const CROWN: CrownLook = { leaves: [11, 15], width: 0.29, thick: 0.06, low: 0.0, high: 0.6, droop: 0.95, fold: 0.42, wave: 0.07, split: 0.02, mixed: 0.5, old: 0.08, edge: '#c07682', under: '#aebb9a', heart: '#bccaa8', dry: '#8f7350', thin: 0.95 };
const OLIVE: Rgb = rgb('#93a87c'), DEEP: Rgb = rgb('#5f8a78');

/** Leaves over leaves round the end of a stem, in the room of a published cap: long and hanging below, young and upright at
 *  the heart. The light comes through between and through them. */
export function crown(g: Growth, { at, radius, half, colour, out: away }: { at: V3; radius: number; half: number; colour: Rgb; /** The plant's middle to this crown, level. */ out: readonly [number, number] }, k: CrownLook, d: Dice, fine: number) {
  const n = round(d.between(k.leaves[0], k.leaves[1]) * mix(0.8, 1.6, smooth(0.4, 2.4, radius))), turn = d() * TURN, far = hypot(away[0], away[1]), lean = far > radius * 0.25 ? d.between(0.12, 0.34) : d.between(0, 0.1), to = Math.atan2(away[1], away[0]) + d.between(-0.5, 0.5);
  const heart = rgb(k.heart), under = rgb(k.under), edge = rgb(k.edge), dry = rgb(k.dry), shade = d();
  // the knot the stalks come from
  g.grid(cuts(8, fine, 4), cuts(12, fine, 6), true, SKIN.stem, 0.5, (u, v, p) => {
    const a = -v * TURN, w = radius * 0.1 * sin(PI * pow(u, 0.7)) * (1 + 0.12 * cos(a * 5)); p.x = at[0] + cos(a) * w; p.z = at[2] + sin(a) * w; p.y = at[1] + half * mix(0.35, -0.95, u);
    p.along = u * half; p.across = a * w; p.thin = 0; p.upper = 0.5; p.open = 0.5; tint(p, heart, colour, u);
  });
  for (let i = 0; i < n; i++) {
    const c = d.fork(i), t = i / max(1, n - 1), azimuth = turn + i * GOLDEN + c.between(-0.25, 0.25), aged = t < 0.45 && c() < k.old, long = radius * mix(1.12, 0.5, pow(t, 1.4)) * c.between(0.8, 1.08);
    const own = blend(blend(colour, OLIVE, k.mixed * c() * 0.7), DEEP, k.mixed * 0.7 * c() * mix(0.4, 1, shade)), young = blend(own, heart, 0.55 * t), splits: [number, number, number][] = [];
    for (let j = 0; j < 4; j++) { const where = c.between(0.3, 0.85), side = c() < 0.5 ? -1 : 1, deep = c.between(0.2, 0.55); if (c() < k.split * (aged ? 2 : 1)) splits.push([where, side, deep]); }
    leaf(g, {
      from: [at[0] + cos(azimuth) * radius * 0.04, at[1] + half * mix(-0.35, 0.3, t), at[2] + sin(azimuth) * radius * 0.04], azimuth,
      rise: mix(k.low, k.high, pow(t, 1.25)) + 0.35 + c.between(-0.16, 0.16) - lean * cos(azimuth - to) - (aged ? 0.3 : 0), droop: k.droop * mix(1, 0.7, t) * c.between(0.75, 1.35) + (aged ? 0.3 : 0),
      length: long, width: long * k.width * c.between(0.84, 1.16), thick: max(0.006, long * k.thick), fold: k.fold * c.between(0.4, 1.5) * (aged ? 1.8 : 1), wave: k.wave * c.between(0.5, 1.5), waves: c.between(1.4, 2.8), swing: c() * TURN, roll: c.between(-0.45, 0.45), splits,
      colour: aged ? blend(own, dry, 0.65) : young, heart: blend(heart, own, 0.3), under: blend(under, own, 0.45), edge, dry: aged ? 1 : c.between(0.25, 0.95), open: mix(0.72, 1, t), thin: k.thin, phase: c(),
    }, fine);
  }
}
