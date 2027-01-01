// The growth forms (#9941): petals, rosettes, buds, leaves, crowns of leaves, stems and trunks. Each grows into a Growth at a fineness:
// `fine` 1 is the near level, 1/2 and 1/4 the far ones. All chance comes from the dice, and is thrown before the fineness
// matters, so that a plant keeps its shape from level to level.
import * as THREE from 'three';
import { Curve } from './curve.ts';
import { blend, clamp, mix, rgb, SKIN, smooth, tint, toward, type Growth, type Rgb, type Skin } from './sheet.ts';
import type { Dice } from './shapes.ts';

const { PI, sin, cos, abs, max, min, exp, pow, hypot, round } = Math, TURN = PI * 2;
/** The angle between one leaf and the next in most plants. */
const GOLDEN = PI * (3 - Math.sqrt(5));
const cuts = (n: number, fine: number, least: number) => max(least, 2 * round((n * fine) / 2));
/** Cuts round a flat closed body: a multiple of 4, so that both edges and both middles are points of it at every level. */
const rim = (n: number, fine: number) => max(4, 4 * round((n * fine) / 4));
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
  const sides = rim(around, fine), rimmed = sides > 8 ? 1 : sides > 4 ? 0.75 : 0.35;   // fewer points spread the edge's colour wider
  g.grid(cuts(along, fine, 3), sides, true, s.skin, s.phase, (row, turn, p) => {
    const u = 1 - pow(1 - row, 1.6), f = min(STEPS - 1e-4, u * STEPS), k = f | 0, t = f - k;
    const angle = mix(rise[k], rise[k + 1], t), o = mix(out[k], out[k + 1], t), h = mix(up[k], up[k + 1], t);
    // the outline: a narrow foot, widest at the belly, a round end drawn out to a small point
    const past = clamp((u - s.belly) / (1 - s.belly)), side = cos(turn * TURN), lid = sin(turn * TURN);
    let wide = s.width * mix(0.42, 1, smooth(0, s.belly, u)) * Math.sqrt(smooth(-0.02, 0.14, u)) * pow(max(0, 1 - pow(past, mix(2.6, 1.9, s.point))), mix(0.5, 0.78, s.point));
    if (s.bite && side * s.biteSide > 0) wide *= 1 - s.biteDeep * exp(-(((u - s.bite) / 0.075) ** 2)) * smooth(0.15, 0.7, abs(side));
    const across = Math.sign(side) * pow(abs(side), 0.86), edge = abs(across), x = across * wide;
    const body = s.thick * mix(0.85, 1, smooth(0, 0.35, u)) * mix(1, 0.42, past * past) * min(1, (wide / s.width) * 2.2);
    let y = lid > 0 ? body * 0.38 * lid : body * 0.68 * lid * (1 + 0.25 * exp(-((across / 0.4) ** 2)));   // a keel along the underside
    y -= lid > 0 ? body * 0.16 * exp(-((across / 0.16) ** 2)) * smooth(0.02, 0.3, u) * (1 - past) : 0;      // a groove above it
    y += s.cup * wide * edge * edge * (1.75 - 1.6 * smooth(0.22, 0.92, u)) + s.wave * s.width * edge * edge * edge * smooth(0.25, 0.75, u) * sin(s.waves * u * TURN + s.swing + (across > 0 ? 1.9 : 0));
    const drawn = s.point * 0.075 * s.length * exp(-((across / 0.6) ** 2)) * smooth(0.72, 1, u), m = o + drawn * cos(angle) - y * sin(angle);
    p.x = s.from[0] + da * m - db * x; p.y = s.from[1] + h + drawn * sin(angle) + y * cos(angle); p.z = s.from[2] + db * m + da * x;
    p.along = u * s.length; p.across = x; p.upper = lid >= 0 ? 1 : 0;
    const brim = max(rimmed * pow(edge, 5) * smooth(0.12, 0.5, u), smooth(1 - 0.32 * s.blush, 1.02, u + 0.05 * edge));
    tint(p, s.foot, s.body, smooth(0.05, 0.6, u + 0.12 * edge)); if (lid < 0) toward(p, s.under, 0.55 * smooth(0.1, 0.5, u) * -lid);
    toward(p, s.edge, clamp(brim * (0.55 + 0.45 * s.blush)));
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
  /** A tint at a petal's foot and one at its tip, over the published colour, and how much of them. */
  base: string; tip: string; turned: number;
  /** How far the edge colour reaches in, 0..1. */
  blush: number;
  /** Chance that one of the lowest petals is dry, and that a petal is bitten. */
  old: number; bitten: number;
  thin: number;
};
export const ROSETTE: RosetteLook = { petals: [26, 36], width: 0.3, thick: 0.2, open: 0.16, shut: 1.2, bend: 0.42, cup: 0.5, wave: 0.07, point: 0.9, edge: '#a83f55', under: '#a9a29a', dry: '#8a6a4c', base: '#a9ba94', tip: '#d0707f', turned: 0.3, blush: 0.42, old: 0.22, bitten: 0.12, thin: 0.8 };

/** Petal over petal, each turned by the golden angle: flat and long below, short and shut at the heart. */
export function* rosette(g: Growth, { at, radius, height, outer, inner }: { at: V3; radius: number; height: number; outer: Rgb; inner: Rgb }, k: RosetteLook, d: Dice, fine: number): Generator<void> {
  const n = round(d.between(k.petals[0], k.petals[1])), turn = d() * TURN, opened = d.between(-0.1, 0.12), broad = d.between(0.9, 1.14), lean = d.between(0, 0.14), leanTo = d() * TURN;
  const edge = rgb(k.edge), under = rgb(k.under), dry = rgb(k.dry), hue = d.between(0, 1), sage = rgb(k.base), rose = rgb(k.tip), turned = k.turned * d.between(0.5, 1.2);
  const lay = blend(outer, inner, hue * 0.35);
  for (let i = 0; i < n; i++) {
    const c = d.fork(i), t = i / (n - 1), azimuth = turn + i * GOLDEN + c.between(-0.13, 0.13), low = i < n * 0.14;
    if (fine < 0.2 && t > 0.5 && i % 2) continue;   // far away the heart needs only half of them
    const isOld = low && c() < k.old, isBitten = !isOld && t < 0.6 && c() < k.bitten;
    const long = radius * mix(1, 0.56, pow(t, 1.2)) * c.between(0.9, 1.05) * (isOld ? 0.74 : 1), shut = pow(t, 1.05);
    const own = blend(lay, inner, clamp(t * 1.1 + c.between(-0.14, 0.14))), colour = own, ending = blend(blend(own, edge, 0.55), rose, turned);
    petal(g, {
      from: [at[0] + cos(azimuth) * radius * 0.05 * (1 - t), at[1] + height * mix(0.05, 0.3, t), at[2] + sin(azimuth) * radius * 0.05 * (1 - t)],
      azimuth, rise: mix(k.open + opened, k.shut, shut) + lean * cos(azimuth - leanTo) - (isOld ? 0.16 : 0), bend: k.bend * mix(1, 0.42, t) * c.between(0.75, 1.25) * (isOld ? -0.1 : 1), tip: isOld ? -0.5 : mix(0.3, -0.25, t) + c.between(-0.2, 0.2),
      length: long, width: long * k.width * broad * mix(1, 1.18, t) * c.between(0.92, 1.08) * (isOld ? 0.8 : 1), thick: long * k.thick * mix(1, 1.25, t) * (isOld ? 0.5 : 1), cup: k.cup * mix(1, 1.5, t) * (isOld ? 2 : 1) * c.between(0.8, 1.2),
      belly: 0.58, point: clamp(k.point + c.between(-0.15, 0.15)), wave: k.wave * c.between(0.5, 1.4) * (isOld ? 2 : 1), waves: c.between(1.2, 2.1), swing: c() * TURN,
      bite: isBitten ? c.between(0.55, 0.85) : 0, biteSide: c() < 0.5 ? -1 : 1, biteDeep: c.between(0.35, 0.7),
      foot: isOld ? dry : blend(own, sage, turned), body: isOld ? blend(dry, colour, 0.2) : colour, edge: isOld ? blend(dry, [0.03, 0.015, 0.01], 0.5) : ending, under: isOld ? dry : blend(under, colour, 0.8),
      blush: clamp(k.blush * c.between(0.6, 1.4)), hollow: mix(0.3, 0.42, t), thin: k.thin * (isOld ? 1 : mix(1, 0.7, t)), phase: c(), skin: SKIN.petal,
    }, fine, t > 0.6 ? 12 : 16, t > 0.6 ? 12 : 16); yield;
  }
}

export type BudLook = { scales: readonly [number, number]; edge: string; collar: string; thin: number; /** Chance of one that has begun to open. */ opening: number; /** Wider and longer than published. */ swell: number };
export const BUD: BudLook = { scales: [7, 10], edge: '#a04a5c', collar: '#8fa382', thin: 0.55, opening: 0.3, swell: 1.12 };

/** Scales wrapped round each other to a point, on a green collar. */
export function bud(g: Growth, { at, radius, height, colour }: { at: V3; radius: number; height: number; colour: Rgb }, k: BudLook, d: Dice, fine: number) {
  const n = round(d.between(k.scales[0], k.scales[1])), turn = d() * TURN, opening = d() < k.opening ? d.between(0.25, 0.6) : d.between(0, 0.08), r = radius * k.swell * d.between(0.9, 1.1), tall = height * k.swell * d.between(0.92, 1.12), edge = rgb(k.edge), collar = rgb(k.collar), bright = blend(colour, [0.9, 0.55, 0.5], 0.22);
  const y0 = at[1] - height / 2;
  // the body the scales lie on: it closes the gaps between them
  g.grid(cuts(8, fine, 3), cuts(10, fine, 4), true, SKIN.bud, 0.5, (u, v, p) => {
    const a = v * TURN, w = r * (fine < 0.2 ? 1 : 0.8) * sin(PI * pow(u, 0.8)) * mix(1, 0.75, u);
    p.x = at[0] + cos(a) * w; p.z = at[2] + sin(a) * w; p.y = y0 + tall * (fine < 0.2 ? 1 : 0.9) * u; p.along = u * tall; p.across = a * r; p.thin = 0.1; p.upper = 1; p.open = 0.5; tint(p, colour, edge, 0.35);
  });
  if (fine < 0.2) return;   // far away the body is the bud
  const scale = (i: number, azimuth: number, t: number, c: Dice, own: Partial<PetalShape>) => petal(g, {
    from: [at[0], y0 + tall * 0.02 * t, at[2]], azimuth, rise: mix(0.42, 0.95, t) - opening * 0.3 * (1 - t), bend: mix(1.55, 0.95, t) - opening * 1.5 * mix(1, 0.4, t), tip: opening * -0.7 + 0.12,
    length: tall * mix(0.98, 1.1, t), width: r * mix(0.92, 0.7, t) * c.between(0.92, 1.08), thick: r * 0.16, cup: 0.5, belly: 0.46, point: 0.7, wave: 0.05, waves: 1.5, swing: c() * TURN, bite: 0, biteSide: 1, biteDeep: 0,
    foot: blend(collar, colour, 0.35), body: blend(colour, bright, c()), edge, under: colour, blush: 0.4, hollow: 0.45, thin: k.thin, phase: 0.5, skin: SKIN.bud, ...own }, fine, 10, 12);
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
  /** The foot: how far its roots run out over the ground and how high it begins to spread (radii), and how many roots. */
  foot: number; footHigh: number; toes: number;
  /** Radii it may wander from its published line. */
  wander: number;
  /** Colour low down, how much of it, and how high that reaches (metres); in the furrows. */
  low: string; lowMuch: number; lowHigh: number; furrow: string;
  /** Another colour over the published one, and how much of it. */
  dye: string; dyed: number;
  thin: number;
  /** Uneven thickness along it, times the radius. */
  uneven: number;
  /** Side shoots with a leaf; strands that climb a trunk. */
  twigs: number; strands: number;
  /** How thick it is, times the published. */
  girth: number;
};
export const STEM: StemLook = { taper: 0.55, ribs: 5, rib: 0.07, twist: 0.16, knots: 0.13, knotEvery: 9, foot: 3.5, footHigh: 4.4, toes: 4, wander: 1.2, low: '#9a8f6c', lowMuch: 0.4, lowHigh: 0.8, furrow: '#8f9474', dye: '#ffffff', dyed: 0, thin: 0.1, uneven: 0.12, twigs: 0, strands: 0, girth: 1 };
const tangent = new THREE.Vector3(), here = new THREE.Vector3(), side = new THREE.Vector3(), over = new THREE.Vector3();
/** How far a stem's finest level strays from the true curve (metres): by its cuts round, and by its rows along. */
export const stemStrays = (radius: number, long: number) => max(radius * (radius > 0.3 ? 0.0065 : 0.012), long * 1.6e-4);

export type StemShape = {
  path: readonly V3[]; radius: number; colour: Rgb;
  /** A turned body's own radius for each height, in place of the even one. */
  widths?: (y: number) => number;
  /** Its ends are where they should be: no foot is made. */
  laid?: boolean;
  /** Metres before its far end over which it narrows: there it divides into the spokes of a crown. */
  narrows?: number;
  /** It is one of the parts another stem divides into: how thick it leaves that one, and metres until it has its own thickness. */
  flare?: { radius: number; over: number };
  /** It grows out of another stem with this radius there: it leaves that one's side broad, as wood does. */
  joint?: number;
  /** That stem's colour, which runs a little way out along it. */
  wood?: Rgb;
};
/** How far a root's skin is from the stem's, `off` radians beside its middle and `h` above the ground. Its back falls from
 *  `high` to `tip` over its length; across, it is half an ellipse; the end is a quarter of a ball. */
function rootReach(off: number, h: number, stemR: number, long: number, high: number, tip: number, uneven: number): number {
  let near = 0, far = long;
  for (let n = 0; n < 12; n++) {
    const s = (near + far) / 2, left = 1 - s / long, end = clamp((s - long + tip) / tip), round_ = Math.sqrt(1 - end * end), tall = (tip + high * left * left * left) * round_, wide = (tip * 1.15 + (stemR * 0.95 - tip * 1.15) * left * left) * round_ * (1 + 0.22 * sin((s / stemR) * 2.6 + uneven));
    const x = ((stemR + s) * off) / wide, y = h / tall; if (x * x + y * y <= 1) near = s; else far = s;
  }
  return near;
}
/** A tube along the published line that swells, twists and wanders. Its foot is no second body: the ribs spread into roots
 *  that run out over the ground and sink into it, all one surface. An end that comes down to the ground goes into it. */
export function stem(g: Growth, { path, radius, colour: own, widths, laid, narrows = 0, flare, joint = 0, wood }: StemShape, k: StemLook, d: Dice, fine: number, phase: number) {
  const line = path.map(([x, y, z]) => new THREE.Vector3(x, y, z)), colour = blend(own, rgb(k.dye), k.dyed), low = rgb(k.low), furrow = blend(colour, rgb(k.furrow), 0.45), last = line.length - 1;
  const near = (p: THREE.Vector3) => p.y < radius * 1.3 + 0.08, footed = !laid && !widths && near(line[0]), ends = !laid && !widths && near(line[last]), deep = 0.1 + radius * 0.9;
  if (footed) { const [p, q] = line, away = here.subVectors(p, q).setY(0).multiplyScalar(0.15); line.unshift(p.clone().add(away).setY(-deep)); }
  if (ends) { const p = line[line.length - 1], q = line[line.length - 2], away = here.subVectors(p, q).setY(0); if (away.length() > 1e-6) away.setLength(radius * 2.5); line.push(p.clone().add(away).setY(-radius * 1.4)); }
  const curve = new Curve(line), long = curve.getLength(), ribTurn = d() * TURN, twist = k.twist * d.between(0.5, 1.5) * (d() < 0.5 ? -1 : 1), knotAt = d() * TURN, toeTurn = d() * TURN, lumpAt = d() * TURN, lumps = d.between(0.75, 1.3), lobes = d.fork('toes');
  const toes = max(3, k.toes + round(lobes.between(-1, 1))), windB = lobes() * TURN, high = k.footHigh * radius * lobes.between(0.85, 1.25), tipHigh = radius * 0.4, sunk = tipHigh * 0.5;   // sunk: the steep lower side of a root lies under the ground
  // where the rows lie: close together over the foot, even along the stem, and the last few round its end off
  const body = max(3, round((laid ? min(26, (long / radius) * 0.7 + 6) : min(76, (long / radius) * 1.15 + 8)) * fine)), tips = fine > 0.4 ? 3 : fine > 0.2 ? 2 : 1, feet = footed ? max(2, round(20 * fine)) : 0;
  const tail = min(0.12, (1.3 * radius * (widths ? 1 : k.taper)) / long), start = footed ? min(0.6, (deep - sunk + tipHigh + high) / long) : 0, us: number[] = [0], caps: number[] = [1];
  const nosed = min(feet - 1, max(1, round(feet * 0.3)));   // the rows over a root's round end; the others follow its back up to the stem
  for (let n = 0; n < feet; n++) { us.push(min(0.6, (deep - sunk + (n < nosed ? tipHigh * sin((n * PI) / 2 / nosed) : tipHigh + high * pow((n - nosed + 0.35) / (feet - nosed + 0.35), 2.5))) / long)); caps.push(1); }
  for (let n = footed ? 0 : 1; n <= body; n++) { us.push(start + (1 - tail - start) * pow(n / body, joint ? 1.35 : footed ? 1.3 : 1)); caps.push(1); }
  for (let n = 1; n <= tips; n++) { us.push(1 - tail + tail * sin((n * PI) / 2 / tips)); caps.push(n === tips ? 0 : cos((n * PI) / 2 / tips)); }
  const rows = us.length - 1, around = footed ? toes * (fine > 0.7 ? (toes > 4 ? 10 : toes > 3 ? 12 : 14) : fine > 0.5 ? (radius < 0.08 ? 8 : toes > 4 ? 4 : 5) : fine > 0.3 ? (radius < 0.08 ? 5 : 3) : 2) : cuts(radius > 0.6 ? 44 : radius > 0.3 ? 28 : laid ? 14 : 20, fine, radius > 0.2 ? 8 : fine > 0.2 ? 6 : 4);
  const cells = clamp(4 * round(TURN * radius * 4), 8, 252), ribbed = around >= k.ribs * 2.5 ? 1 : 0, knotted = fine > 0.4 ? 1 : 0;   // cells: about 16 a metre
  let row = -1, r = radius, run = 0, h = 0, spread = 0;
  over.set(cos(toeTurn), 0, sin(toeTurn));   // which way its roots go
  g.grid(rows, around, true, SKIN.stem, phase, (at, v, p) => {
    if (v === 0) {
      row++; const u = us[row];
      curve.getPointAt(u, here); curve.getTangentAt(u, tangent).normalize();
      // carried along the line without turning
      over.addScaledVector(tangent, -over.dot(tangent)); if (over.lengthSq() < 1e-8) over.set(0, 0, 1).addScaledVector(tangent, -tangent.z); over.normalize(); side.crossVectors(over, tangent);
      run = u * long; h = here.y;
      // swellings at uneven distances, each a place where a leaf has been
      const knot = pow(0.5 + 0.5 * sin((run / (radius * k.knotEvery)) * TURN + knotAt + 1.7 * sin((run / (radius * k.knotEvery)) * 1.9 + lumpAt)), 2);
      r = widths ? widths(h) * mix(1, 0.6, smooth(0.6, 1, u)) : radius * mix(1.04, k.taper, smooth(0.1, 1, u)) * (1 + knotted * k.knots * knot)
        * (1 + k.uneven * (sin((run / radius) * 0.31 * lumps + lumpAt) * 0.6 + sin((run / radius) * 0.6 * lumps + 2 * lumpAt) * 0.4)) * (narrows ? mix(1, 0.36, smooth(1 - min(0.5, narrows / long), 1, u)) : 1);
      if (flare) r = mix(max(r, flare.radius), r, smooth(0, flare.over, run));
      if (joint) r *= (1 + max(0, min(1.9, (0.64 * joint) / radius) - 1) * exp(-max(0, run - joint * 2.6) / (radius * 3))) * mix(0.4, 1, clamp(run / (joint * 0.6)));
      if (ends) r *= mix(1, 0.3, pow(u, 1.4));
      r *= caps[row];
      spread = footed ? pow(clamp(1 - (h + sunk) / (high + tipHigh)), 3) : 0;
    }
    // the points crowd together on the backs of the roots, where the outline is
    const crowd = 0.8 * min(1, spread * 5), a = v * TURN - (crowd * sin(v * TURN * toes)) / toes, rib = ribbed * cos(a * k.ribs + ribTurn + (twist * run * TURN) / (radius * 10));
    const R = r * (1 + k.rib * rib * (1 - 0.4 * abs(rib)) * (1 + 0.6 * sin(a + ribTurn + run / (radius * 7))) + k.uneven * 0.5 * sin(2 * a + lumpAt + run / (radius * 11))), c = cos(a), s = sin(a);
    p.x = here.x + (over.x * c + side.x * s) * R; p.y = here.y + (over.y * c + side.y * s) * R * (1 - spread); p.z = here.z + (over.z * c + side.z * s) * R;
    let toe = 0;
    if (spread > 0) {
      // a root on each of `toes` sides, winding, no two as long: half a finger, thinner the further out, with a round end
      toe = 0.5 + 0.5 * cos(a * toes);
      const off = (2 / toes) * Math.asin(min(1, abs(sin((a * toes) / 2)))), reach = rootReach(off, max(0, h + sunk), radius, radius * k.foot * (1 + 0.4 * sin(a + toeTurn)), high, tipHigh, windB + 1.5 * sin(a * toes));
      // each curves its own way as it runs out
      const turn = a + 0.55 * sin(2.4 * (round((a * toes) / TURN) % toes) + windB) * pow(reach / (radius * (k.foot + 1)), 1.6), e = cos(turn), f = sin(turn);
      p.x += (over.x * e + side.x * f) * reach; p.z += (over.z * e + side.z * f) * reach;
    }
    p.along = run; p.across = (a / TURN) * cells; p.cells = cells;
    p.upper = 0.5; p.thin = k.thin;
    tint(p, furrow, colour, ribbed ? smooth(-1, 0.3, rib) : 0.75); toward(p, low, k.lowMuch * (1 - smooth(0, k.lowHigh * (1 + 0.35 * sin(a * 2 + lumpAt)), h)));
    const grown = joint ? 1 - smooth(joint * 2, joint * 2 + radius * 6, run) : 0; if (wood && grown) { const f = blend(wood, rgb(k.dye), k.dyed); toward(p, f, grown); }
    p.open = (1 - 0.3 * grown * grown) * mix(0.6, 1, smooth(-0.05, radius * 3, h + toe * radius)) * (ribbed ? mix(0.86, 1, smooth(-1, 0.2, rib)) : 0.97);
  });
}

export type LeafShape = {
  from: V3; azimuth: number; /** Radians above level at its foot, and how far it arches over. */ rise: number; droop: number;
  length: number; /** half of it */ width: number; thick: number;
  /** Where it is broadest (0.6 low, 1.3 near its end), and how long a point it is drawn out to (0 round, 1 long). */
  belly: number; point: number;
  /** Radians its two halves stand up from the middle rib (1.4: still folded). The edge waves. */
  fold: number; wave: number; waves: number; swing: number;
  /** Radians it rolls over sideways from foot to tip. */
  roll: number;
  colour: Rgb; heart: Rgb; under: Rgb; edge: Rgb; /** How far its tip and edge have turned to that colour, 0..1. */ dry: number;
  open: number; thin: number; phase: number;
};
/** One broad leaf: a thin blade on a short stalk, folded along its rib, waved at the edge, arching over. */
export function leaf(g: Growth, s: LeafShape, fine: number) {
  const da = cos(s.azimuth), db = sin(s.azimuth), up_ = sin(s.fold), flat = cos(s.fold), ending = mix(0.62, 1.15, s.point);
  rise[0] = s.rise; out[0] = up[0] = 0;
  for (let i = 1; i <= STEPS; i++) { const u = i / STEPS; rise[i] = s.rise - s.droop * pow(u, 1.5); const a = (rise[i] + rise[i - 1]) / 2; out[i] = out[i - 1] + (s.length / STEPS) * cos(a); up[i] = up[i - 1] + (s.length / STEPS) * sin(a); }
  const sides = rim(12, fine > 0.3 ? max(fine, 0.6) : fine), brim = sides > 4 ? 1 : 0.3;   // with a point at each edge only, the edge's colour would run over the whole blade
  g.grid(cuts(s.length > 1.6 ? 20 : 17, fine, 3), sides, true, SKIN.leaf, s.phase, (row, turn, p) => {
    const u = 0.55 * row + 0.45 * (0.5 - 0.5 * cos(PI * row)), f = min(STEPS - 1e-4, u * STEPS), k = f | 0, t = f - k, angle = mix(rise[k], rise[k + 1], t), o = mix(out[k], out[k + 1], t), h = mix(up[k], up[k + 1], t);
    const c = cos(turn * TURN), lid = sin(turn * TURN), across = Math.sign(c) * pow(abs(c), 0.8), edge = abs(across), hand = across < 0 ? -1 : 1;
    // the outline: a stalk, broadest at the belly, a point; the two sides are not the same
    const blade = smooth(0.03, 0.27, u), full = pow(sin(PI * pow(clamp((u - 0.05) / 0.95), s.belly)), mix(0.62, ending, smooth(0.45, 0.95, u))) * (1 + 0.05 * sin(u * 6 + s.swing * 2 + hand));
    const start = Math.sqrt(clamp(u / 0.03)), wide = max(s.width * 0.05 * (1 - u) * start, s.width * full * blade), rib = exp(-((across / 0.12) ** 2)), bent = Math.sqrt(across * across + 0.012) - 0.11;
    const thick = s.thick * mix(0.28, 1, 1 - edge) * mix(1, 0.4, u) * mix(0.75, 1, blade) * start;
    const x = across * wide * mix(1, flat, blade); let y = bent * wide * up_ * (1 - 0.35 * u) + s.wave * s.width * pow(edge, 2.4) * blade * sin(s.waves * TURN * u + s.swing + hand * 1.3) * (1 - pow(u, 4)) + thick * 0.5 * lid; if (lid < 0) y -= s.thick * 0.9 * start * rib * (1 - 0.8 * u) * -lid;   // the rib stands out below
    const r = s.roll * u, X = x * cos(r) - y * sin(r), Y = x * sin(r) + y * cos(r), m = o - Y * sin(angle);
    p.x = s.from[0] + da * m - db * X; p.y = s.from[1] + h + Y * cos(angle); p.z = s.from[2] + db * m + da * X;
    p.along = u * s.length; p.across = across * wide; p.upper = lid >= 0 ? 1 : 0;
    tint(p, s.heart, s.colour, smooth(0.02, 0.45, u + 0.35 * edge * blade)); if (lid < 0) toward(p, s.under, 0.75);
    // it turns at the tip, and thinly along the edge in places
    toward(p, s.edge, clamp(s.dry * (0.75 * smooth(0.78, 1.02, u) + 0.4 * brim * smooth(0.82, 1, edge) * smooth(0, 0.9, sin(u * 5 + s.swing * 3 + hand)))));
    p.open = s.open * mix(0.6, 1, smooth(0, 0.5, u)) * (lid < 0 ? 0.85 : 1); p.thin = s.thin * (1 - 0.75 * rib) * smooth(0.06, 0.22, u);
  });
}

export type CrownLook = {
  /** Fewest and most leaves on a crown a metre across; a wider one carries more. */
  leaves: readonly [number, number];
  /** Shortest and longest leaf, times the crown's radius; half width and thickness, times the leaf's length. */
  long: readonly [number, number]; width: readonly [number, number]; thick: number;
  /** How far the rim of the umbrella hangs below its middle, times its published half height; how far a leaf arches over. */
  dome: number; droop: number;
  fold: number; wave: number;
  /** Chance of a leaf that is still half folded, and of an old one. */
  young: number; old: number;
  /** How different their colours are, 0..1. */
  mixed: number;
  /** How fine the finest level is, 0..1: less for a crown that nobody comes near. */
  fine: number;
  edge: string; under: string; heart: string; dry: string;
  thin: number;
};
export const CROWN: CrownLook = { fine: 1, leaves: [23, 29], long: [0.34, 0.66], width: [0.33, 0.47], thick: 0.05, dome: 0.7, droop: 0.5, fold: 0.3, wave: 0.07, young: 0.14, old: 0.06, mixed: 0.35, edge: '#c9808a', under: '#b4c4a2', heart: '#c3d0ae', dry: '#a08a5e', thin: 0.95 };
const OLIVE: Rgb = rgb('#a3b892'), DEEP: Rgb = rgb('#6d977c');

/** The stem that carries a crown: a point on it a little before its end, and how thick it is there. */
export type Stalk = { at: V3; radius: number };

/** An umbrella of leaves in the room of a published cap: as wide, flat above. Spokes spread from the stem's end, and the
 *  leaves sit along them, so that their tips are spread evenly over the whole cap; sizes, ages and tilts differ. */
export function* crown(g: Growth, { at, radius: R, half: H, colour, stalk }: { at: V3; radius: number; half: number; colour: Rgb; stalk?: Stalk }, k: CrownLook, d: Dice, fine: number): Generator<void> {
  const n = round(d.between(k.leaves[0], k.leaves[1]) * mix(0.8, 2.3, smooth(0.5, 3, R))), turn = d() * TURN, spokes = round(5 + R * 1.3), tilt = d.between(0, 0.1), to = d() * TURN;
  const heart = rgb(k.heart), under = rgb(k.under), edge = rgb(k.edge), dry = rgb(k.dry), shade = d(), hub = at[1] - H * 0.8;
  /** How high the umbrella's skin is, this far out, on this side. */
  const skin = (x: number, z: number) => { const q = hypot(x, z) / R; return at[1] + H * (0.5 - k.dome * q * q * q) + tilt * (x * cos(to) + z * sin(to)); };
  const lines = Array.from({ length: spokes }, (_, i) => { const c = d.fork(`s${i}`), a = turn + ((i + c.between(-0.22, 0.22)) * TURN) / spokes; return { a, bend: c.between(-0.35, 0.35), reach: R * c.between(0.5, 0.7), c }; });
  /** A point of a spoke: it leaves the stem steeply and flattens out under the leaves. */
  const along = (l: (typeof lines)[number], far: number): V3 => { const t = clamp(far / l.reach), a = l.a + l.bend * t * t, x = cos(a) * far, z = sin(a) * far; return [at[0] + x, mix(hub, skin(x, z) - H * 0.35, pow(t, 0.62)), at[2] + z]; };
  for (const l of lines) {
    // the stem divides into them: each begins inside it, on its own side
    const own = [0, 0.2, 0.45, 0.72, 1].map((t) => along(l, l.reach * t)), aside = (stalk?.radius ?? 0) * 0.35, begin: V3[] = stalk ? [[stalk.at[0] + cos(l.a) * aside, stalk.at[1], stalk.at[2] + sin(l.a) * aside]] : [];
    if (stalk) own[0] = [own[0][0] + cos(l.a) * aside, own[0][1], own[0][2] + sin(l.a) * aside];
    stem(g, { path: [...begin, ...own], radius: max(0.007, R * 0.015), colour: blend(colour, heart, 0.5), laid: true, flare: stalk && { radius: stalk.radius * 0.45, over: R * 0.5 } }, { ...STEM, ribs: 3, knots: 0.2, taper: 0.15 }, l.c.fork('grow'), fine, 0.5); yield; }
  for (let i = 0; i < n; i++) {
    const c = d.fork(i), q = Math.sqrt((i + 0.6) / n), a = turn + i * GOLDEN + c.between(-0.2, 0.2), tipX = cos(a) * R * q, tipZ = sin(a) * R * q, isYoung = q < 0.92 && c() < k.young, aged = !isYoung && c() < k.old;
    const l = lines.reduce((x, y) => (abs(sin((x.a - a) / 2)) < abs(sin((y.a - a) / 2)) ? x : y)), sizes = pow(c(), 1.3), wants = R * mix(1, 0.72, smooth(0.9, 2.4, R)) * mix(k.long[0], k.long[1], sizes) * (isYoung ? 0.75 : 1), from = along(l, clamp(R * q - wants, 0.05 * R, l.reach));
    const dx = at[0] + tipX - from[0], dz = at[2] + tipZ - from[2], level = max(hypot(dx, dz), wants * 0.75), lower = c() < 0.3 ? H * c.between(0.25, 0.6) : 0, climb = skin(tipX, tipZ) - lower - from[1], droop = k.droop * c.between(0.5, 1.5) * mix(0.7, 1.2, q) + (aged ? 0.5 : 0);
    const own = blend(blend(colour, OLIVE, k.mixed * c()), DEEP, k.mixed * c() * mix(0.4, 1, shade)), light = blend(own, heart, isYoung ? 0.6 : 0.25 * c()), long = hypot(level, climb) * c.between(0.95, 1.1);
    leaf(g, {
      from, azimuth: Math.atan2(dz, dx), rise: Math.atan2(climb, level) + droop * 0.42 + (isYoung ? c.between(0.35, 0.8) : c.between(-0.12, 0.16)), droop: isYoung ? droop * 0.4 : droop,
      length: long, width: long * mix(k.width[0], k.width[1], c()) * mix(1.15, 0.92, sizes), thick: max(0.005, long * k.thick), belly: c.between(0.68, 1.15), point: c(), fold: isYoung ? c.between(0.9, 1.35) : k.fold * c.between(0.2, 1.7), wave: k.wave * c.between(0.5, 1.6), waves: c.between(1.2, 2.6), swing: c() * TURN, roll: c.between(-0.4, 0.4),
      colour: aged ? blend(own, dry, 0.6) : light, heart: blend(heart, own, 0.4), under: blend(under, own, 0.3), edge: aged ? dry : edge, dry: aged ? 1 : c.between(0, 0.85), open: lower ? 0.72 : 1, thin: k.thin, phase: c(),
    }, fine); yield;
  }
}

export type FoliageLook = {
  /** How large a tuft of leaves is, times its ball's radius; how far from the ball's middle it sits, times the same. */
  tuft: number; out: number;
  /** Leaves on a square metre of a tuft close by; how long one is, in the kind's metres, and how wide for its length. */
  leaves: number; long: number; wide: number;
  /** The colour of the topmost leaves and of those deep inside, and how much of each. */
  sunny: string; sunnyMuch: number; deep: string; deepMuch: number;
  /** The published colour times this: a leaf is seldom seen in full light, a smooth ball mostly is. */
  fresh: number;
  /** How different the leaves are in brightness, 0..1. */
  mixed: number;
  /** How open the crown is below, 0..1. */
  bare: number;
  /** How much of the crown is left open all over, 0..1: fewer tufts, and less of the dark inside, so that sky shows through. */
  gaps: number;
  /** How high a tuft is for its width. */
  tall: number;
  /** How far the leaves hang from the way they grow, times their length; less than 0: they stand up along it. */
  hang: number;
  thin: number;
  /** How early the coarser levels are taken: metres the finest one counts as straying. */
  stray: number;
};
export const FOLIAGE: FoliageLook = { tuft: 0.4, out: 0.72, leaves: 36, long: 0.25, wide: 0.72, sunny: '#a9c95a', sunnyMuch: 0.5, deep: '#1f4a2c', deepMuch: 0.24, fresh: 1, mixed: 0.2, bare: 0.15, gaps: 0, tall: 1, hang: 0.35, thin: 0.7, stray: 0.005 };

/** A round crown of small leaves in the room of the published balls: the balls carry tufts, a tuft carries leaves that lie
 *  over it like shingles, and between the tufts one sees in, and through at the rim. Farther away there are fewer and larger
 *  leaves on fuller tufts, and last of all one bumpy body with the tufts' outline. `only`: this ball's share of it. */
export function* foliage(g: Growth, balls: readonly { at: V3; r: V3; colour: Rgb }[], k: FoliageLook, d: Dice, fine: number, only?: number): Generator<void> {
  const mine = (n: number) => only === undefined || n === only;
  const sunny = rgb(k.sunny), deep = rgb(k.deep), low = min(...balls.map((b) => b.at[1] - b.r[1])), high = max(...balls.map((b) => b.at[1] + b.r[1])), middle: V3 = [0, 1, 2].map((n) => balls.reduce((sum, b) => sum + b.at[n] * b.r[0] ** 2, 0) / balls.reduce((sum, b) => sum + b.r[0] ** 2, 0)) as unknown as V3;
  const unit = (x: number, y: number, z: number): V3 => { const l = hypot(x, y, z) || 1; return [x / l, y / l, z / l]; }, height = (y: number) => clamp((y - low) / (high - low));
  type Tuft = { at: V3; r: number; to: V3; colour: Rgb; c: Dice; inside?: boolean };
  const tufts: Tuft[][] = balls.map((b, n) => {
    const e = d.fork(`b${n}`), many = round(2.1 / k.tuft ** 2), turn = e() * TURN, out: Tuft[] = [];
    for (let i = 0; i < many; i++) {
      const c = e.fork(i), y = clamp(1 - (2 * (i + 0.5)) / many + c.between(-0.08, 0.08), -1, 1), w = Math.sqrt(1 - y * y), a = turn + i * GOLDEN + c.between(-0.3, 0.3), to = unit(cos(a) * w, y, sin(a) * w), r = b.r[0] * k.tuft * c.between(0.78, 1.18), far = k.out * c.between(0.9, 1.1);
      const at: V3 = [b.at[0] + to[0] * b.r[0] * far, b.at[1] + to[1] * b.r[1] * far, b.at[2] + to[2] * b.r[2] * far];
      if (y < -0.55 && c() < k.bare * 1.6) continue;
      if (k.gaps && y < 0.6 && c.fork('gap')() < k.gaps * smooth(0.18, 0.5, fine)) continue;   // none at the top; they close with the distance
      if (balls.some((o, m) => m !== n && hypot((at[0] - o.at[0]) / o.r[0], (at[1] - o.at[1]) / o.r[1], (at[2] - o.at[2]) / o.r[2]) < (m < n ? 0.62 : 0.5))) continue;   // inside another ball nobody sees it
      out.push({ at, r, to, colour: b.colour, c });
    }
    return out;
  });
  // with gaps, one that touches no other would hang in the air
  if (k.gaps) { const all = tufts.flat(); tufts.forEach((ts, n) => { tufts[n] = ts.filter((t) => all.some((o) => o !== t && hypot(o.at[0] - t.at[0], (o.at[1] - t.at[1]) / k.tall, o.at[2] - t.at[2]) < 0.95 * (o.r + t.r))); }); }
  const own = (t: Tuft, y: number, light: number) => blend(blend([t.colour[0] * k.fresh, t.colour[1] * k.fresh, t.colour[2] * k.fresh], sunny, k.sunnyMuch * smooth(0.35, 1, height(y)) * light), deep, k.deepMuch * (1 - light));
  if (fine < 0.2) {
    for (const [n, b] of balls.entries()) if (mine(n)) {
      // how far the tufts reach this way, from the ball's middle
      const reach = (x: number, y: number, z: number) => { let far = 0.66 * (1 - 0.5 * k.gaps) * hypot(x * b.r[0], y * b.r[1], z * b.r[2]); const long = hypot(x, y / k.tall, z), [ax, ay, az] = [x / long, y / k.tall / long, z / long]; for (const t of tufts[n]) { const px = t.at[0] - b.at[0], py = (t.at[1] - b.at[1]) / k.tall, pz = t.at[2] - b.at[2], along = px * ax + py * ay + pz * az, left = t.r * t.r * 1.14 - (px * px + py * py + pz * pz - along * along); if (left > 0) far = max(far, (along + Math.sqrt(left)) / long); } return mix(far, 0.95 * hypot(x * b.r[0], y * b.r[1], z * b.r[2]), min(1, 1.8 * k.gaps)); };
      const c = d.fork(`far${n}`), full = b.r[0], spots = Array.from({ length: 120 }, () => c.between(-1, 1)); let nth = 0;
      g.grid(7, b.r[0] > 1.7 ? 12 : 9, true, SKIN.leaf, c(), (u, v, p) => {
        const a = v * TURN + n, s = sin(PI * u), y = -cos(PI * u), x = cos(a) * s, z = sin(a) * s, f = reach(x, y, z); p.x = b.at[0] + x * f; p.y = b.at[1] + y * f; p.z = b.at[2] + z * f;
        const spot = u > 0 && u < 1 && v < 1 ? spots[nth++ % 120] : 0, gap = min(...balls.map((o, m) => m === n ? 9 : abs(hypot((p.x - o.at[0]) / o.r[0], (p.y - o.at[1]) / o.r[1], (p.z - o.at[2]) / o.r[2]) - 1.05) * o.r[0])), shut = 1 - smooth(0, min(0.55, 0.47 * full), gap);   // where two balls meet it is dark, as between the tufts
        const light = clamp(0.5 + 0.36 * y + 0.7 * (f / full - 0.95) + 0.2 * spot - 0.5 * shut), h = own(tufts[n][0] ?? { colour: b.colour } as Tuft, p.y, light); p.r = h[0] * 0.8; p.g = h[1] * 0.82; p.b = h[2] * 0.75; p.open = mix(0.5, 1, light) * (1 - 0.3 * shut); p.thin = 0.45; p.upper = 0.5;   // darker where the sun lies on it and lighter where not, as the leaves together are: near and far stand side by side p.along = 0; p.across = 0.3;
      });
      yield;
    }
    return;
  }
  // the dark inside, that no sky shows through the middle
  for (const [n, b] of balls.entries()) if (mine(n)) g.grid(cuts(12, fine, 4), cuts(18, fine, 6), true, SKIN.leaf, d.fork(`in${n}`)(), (u, v, p) => {
    const a = v * TURN, s = sin(PI * u), y = -cos(PI * u), f = 0.6 * (1 - 1.5 * k.gaps) + 0.05 * sin(5 * a + 9 * u + n) * s * smooth(0.3, 0.6, fine); p.x = b.at[0] + cos(a) * s * b.r[0] * f; p.y = b.at[1] + y * b.r[1] * f; p.z = b.at[2] + sin(a) * s * b.r[2] * f;
    tint(p, b.colour, deep, 0.75 * (1 - 2 * min(0.5, k.gaps))); p.open = 0.4 + k.gaps; p.thin = 0; p.upper = 0; p.along = 0; p.across = 0.3;
  });
  yield;
  const share = clamp((fine / 0.8) ** 2), grown = pow(share, -0.33), full = smooth(0.4, 0, share), rows = fine > 0.3 ? 3 : 2, all = tufts.flat();
  // close by the dark inside has leaves too, most of them below, where one looks in
  const inner: Tuft[] = fine > 0.3 ? balls.map((b, n) => ({ at: b.at, r: b.r[1] * 0.68, to: [0, -1, 0], colour: b.colour, c: d.fork(`inner${n}`), inside: true })) : [];
  for (const t of [...tufts.filter((_, n) => mine(n)).flat(), ...inner.filter((_, n) => mine(n))]) {
    const phase = t.c.fork('sway')(), e = t.c.fork('leaves'), [ox, oy, oz] = t.to, up = abs(oy) > 0.9 ? unit(0, oz, -oy) : unit(oz, 0, -ox), side = unit(oy * up[2] - oz * up[1], oz * up[0] - ox * up[2], ox * up[1] - oy * up[0]), body = t.r * mix(0.74 * (1 - 1.2 * k.gaps), 0.88 + 0.8 * k.gaps, full), tall = t.inside ? 1 : k.tall, start = e(), start2 = e(), m = round(9.1 * t.r * t.r * k.leaves * share * (t.inside ? 0.8 : 1)), beside = t.inside ? [] : all.filter((o) => o !== t && hypot(o.at[0] - t.at[0], (o.at[1] - t.at[1]) / tall, o.at[2] - t.at[2]) < o.r + t.r);
    if (!t.inside) g.grid(fine > 0.6 ? 6 : fine > 0.3 ? 5 : 4, fine > 0.6 ? 9 : fine > 0.3 ? 7 : 6, true, SKIN.leaf, phase, (u, v, p) => {
      const a = v * TURN + start * TURN, s = sin(PI * u), y = -cos(PI * u); p.x = t.at[0] + cos(a) * s * body; p.y = t.at[1] + y * body * tall; p.z = t.at[2] + sin(a) * s * body;
      const face = cos(a) * s * ox + y * oy + sin(a) * s * oz, light = clamp((0.42 + 0.3 * face + 0.2 * y) * mix(0.75, 1.25, full)), h = own(t, p.y, light); p.r = h[0]; p.g = h[1]; p.b = h[2]; p.open = clamp(mix(0.48, 0.8, clamp(0.5 + 0.5 * face)) * mix(1, 1.3, full)); p.thin = 0.12; p.upper = 0.5; p.along = 0; p.across = 0.3;
    });
    for (let i = 0; i < m; i++) {
      // evenly spread whatever their number: a coarser level has the first ones of the finer
      const c = e.fork(i), q = 1 - 1.45 * ((start + (i + 1) * 0.7548776662) % 1), w = Math.sqrt(max(0, 1 - q * q)), a = TURN * ((start2 + (i + 1) * 0.5698402910) % 1);
      const x = ox * q + (up[0] * cos(a) + side[0] * sin(a)) * w, y = oy * q + (up[1] * cos(a) + side[1] * sin(a)) * w, z = oz * q + (up[2] * cos(a) + side[2] * sin(a)) * w;
      if (beside.some((o) => hypot(t.at[0] + x * t.r - o.at[0], (t.at[1] - o.at[1]) / tall + y * t.r, t.at[2] + z * t.r - o.at[2]) < o.r * 0.86)) continue;   // in the next one
      // it leaves the tuft slantwise, the way it lies, and hangs a little
      const b = c() * TURN, tx = up[0] * cos(b) + side[0] * sin(b), ty = up[1] * cos(b) + side[1] * sin(b), tz = up[2] * cos(b) + side[2] * sin(b), slant = c.between(0.25, 0.75), go = unit(tx + x * slant, ty + y * slant - k.hang, tz + z * slant), on = go[0] * x + go[1] * y + go[2] * z, face = unit(x - go[0] * on * 0.9, y - go[1] * on * 0.9, z - go[2] * on * 0.9), cross: V3 = [go[1] * face[2] - go[2] * face[1], go[2] * face[0] - go[0] * face[2], go[0] * face[1] - go[1] * face[0]];
      const long = k.long * grown * c.between(0.75, 1.2), half = (long * k.wide) / 2, r = t.r * c.between(0.8, 1.02), from: V3 = [t.at[0] + x * r - go[0] * long * 0.4, t.at[1] + y * r * tall - go[1] * long * 0.4, t.at[2] + z * r - go[2] * long * 0.4], bend = long * c.between(0.05, 0.22);
      const outward = unit(t.at[0] + x * t.r - middle[0], t.at[1] + y * t.r - middle[1], t.at[2] + z * t.r - middle[2]), way = unit(x * 0.55 + outward[0] * 0.6 + face[0] * 0.3 + c.between(-0.22, 0.22), y * 0.55 + outward[1] * 0.6 + face[1] * 0.3 + 0.12, z * 0.55 + outward[2] * 0.6 + face[2] * 0.3 + c.between(-0.22, 0.22));
      const light = clamp(0.62 + 0.28 * (x * ox + y * oy + z * oz) + 0.16 * y + c.between(-k.mixed, k.mixed)) * (t.inside ? 0.45 : 1), h = own(t, t.at[1] + y * t.r, light), open = clamp(mix(0.7, 1.08, light) * mix(0.88, 1, height(t.at[1])));
      g.grid(rows, 1, false, SKIN.leaf, c(), (u, v, p) => {
        const width = u <= 0 || u >= 1 ? 0 : half * pow(sin(PI * pow(u, 0.85)), 0.7), s = (v * 2 - 1) * width, f = u * long, down = -bend * u * u * 2;
        p.x = from[0] + go[0] * f + cross[0] * s + face[0] * down; p.y = from[1] + go[1] * f + cross[1] * s + face[1] * down; p.z = from[2] + go[2] * f + cross[2] * s + face[2] * down;
        p.r = h[0]; p.g = h[1]; p.b = h[2]; p.open = open * mix(0.8, 1, u); p.thin = k.thin; p.upper = 0.4; p.along = u * 0.5; p.across = (s / long) * 0.5;
      }, way);
    }
    yield;
  }
}
