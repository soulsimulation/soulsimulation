// From the shapes a kind is published with to what grows in their place (#9941). The record's rules say which shape grows
// as what; no rule, no change. Pure: a kind's published arguments in, geometries out.
import * as THREE from 'three';
import { Curve } from './curve.ts';
import { lookMatches } from '../groups/subjects.ts';
import { BUD, bud, CROWN, crown as leaves, FOLIAGE, foliage, leaf, ROSETTE, rosette, STEM, stem, stemStrays, type BudLook, type CrownLook, type FoliageLook, type RosetteLook, type StemLook, type Stalk, type StemShape, type V3 } from './forms.ts';
import { blend, dice, Growth, rgb, type Dice, type Rgb, type Sheet } from './sheet.ts';

/** Which published shapes a rule is for: the first rule that fits one takes it. */
type From = { /** 'sphere', 'sweep', 'capsule' ... */ kind: string; /** repeated round an axis */ radial?: boolean; /** least and most radius, in the kind's own metres */ r?: readonly [number, number] };
/** What it grows as, with the values that differ from the form's own (growth/forms.ts). */
export type GrowthRule = { from: From } & (
  | { as: 'rosette' } & Partial<RosetteLook> | { as: 'stem' | 'trunk' } & Partial<StemLook> | { as: 'bud' } & Partial<BudLook> | { as: 'crown' } & Partial<CrownLook> & { /** Small crowns grown between the published ones. */ extra?: number }
  /** Every ball the rule is for, together: one crown of small leaves. */ | { as: 'foliage' } & Partial<FoliageLook>
  /** Strands grown round a body in its place, and no body. */ | { as: 'tangle' } & Partial<StemLook>
  /** Left out: part of what another form draws. */ | { as: 'none' });
export type GrownKind = {
  /** The kind, by name ('*' for any text). */
  of: string;
  /** The parts of its drawing that are replaced, by material class as the page names them ('kit:ceramic:0*'). Others stay. */
  part: string;
  /** Parts that are balls (a lamp among the petals): drawn with a round outline, in their own material. */
  round?: string;
  /** How many different plants are grown; each placed one is one of them, by its id. */
  variants: number;
  /** Degrees it may lean. */
  lean: number;
  /** Metres a form may stand off its published place, and how far its size may differ (0.15: 15 % less to as much more). */
  stray: number; size: number;
  rules: readonly GrowthRule[];
  /** Its shapes, written as a kind's own are, for a plant the world only scatters (`also`): no kind of this name need stand anywhere. */
  shapes?: readonly Partial<Shape>[];
  /** How far the placed ones differ in brightness and warmth from one another, times the usual. */
  tones?: number;
  /** For a kind with hundreds of plants: plain leaves without veins (plant-surface.ts), the far ones drawn as copies, each
   *  with the shadow of the level it is drawn at, not of a middle one. */
  woods?: true;
  /** The same plants in the place of things the world scatters, by the names of their drawing ('scatter:*'): `size` is how
   *  large this kind is there, for one of theirs. They are drawn with the kind's own, so it must stand somewhere itself, or bring its `shapes`. */
  also?: readonly { of: string; size: number }[];
};
/** One published shape, as far as it is read here (packages/generators, kit). */
export type Shape = { kind: string; at: V3; r?: number; r2?: number; h?: number; scale?: V3; color?: string; material?: string; glow?: number; path?: readonly V3[]; profile?: readonly (readonly [number, number])[]; from?: V3; to?: V3; /** turned, radians */ pitch?: number; yaw?: number; roll?: number; /** the parameter that colours it */ tint?: string; radial?: { n: number; r: number }; when?: unknown };

const numbers = (x: unknown): boolean => typeof x === 'number' ? Number.isFinite(x) : Array.isArray(x) && x.every(numbers);
/** The kind's shapes, or null when one of them is not plain numbers (a shape worked out from a thing's own values). */
export function shapesOf(args: unknown): Shape[] | null {
  const all = (args as { shapes?: unknown } | null)?.shapes; if (!Array.isArray(all)) return null;
  const out: Shape[] = [];
  for (const s of all as Record<string, unknown>[]) {
    const ok = typeof s.kind === 'string' && s.when === undefined && (['at', 'from', 'to', 'path', 'profile', 'scale', 'r', 'r2', 'h'].every((k) => s[k] === undefined || numbers(s[k]))) && (s.color === undefined || typeof s.color === 'string');
    if (!ok) return null;
    out.push({ at: [0, 0, 0], ...s } as unknown as Shape);
  }
  return out;
}
/** The kind's arguments with each shape's colour written in, where a parameter of the kind gives it. */
export function painted(args: unknown, colours: Readonly<Record<string, unknown>>): unknown {
  const all = (args as { shapes?: unknown } | null)?.shapes; if (!Array.isArray(all) || !all.some((s) => typeof colours[(s as Shape).tint ?? ''] === 'string')) return args;
  return { ...args as object, shapes: (all as Shape[]).map((s) => typeof colours[s.tint ?? ''] === 'string' ? { ...s, color: colours[s.tint!] } : s) };
}
/** A cylinder that grows as a stem, as the line in its middle: an upright one is a trunk, and goes on into the crown it ends under. */
function lined(s: Shape, balls: readonly Shape[]): Shape {
  if (s.kind !== 'cyl' || !s.h || s.path || s.from) return s;
  const up = new THREE.Vector3(0, 1, 0).applyEuler(new THREE.Euler(s.pitch ?? 0, s.yaw ?? 0, s.roll ?? 0, 'YXZ')), at = (t: number): V3 => [s.at[0] + up.x * s.h! * t, s.at[1] + up.y * s.h! * t, s.at[2] + up.z * s.h! * t];
  if (up.y < 0.97) return { ...s, from: at(-0.5), to: at(0.5) };
  const top = at(0.5), over = balls.filter((b) => b.at[1] > top[1]).sort((a, b) => Math.hypot(a.at[0] - top[0], a.at[2] - top[2]) - Math.hypot(b.at[0] - top[0], b.at[2] - top[2]))[0], path = [at(-0.5), at(-0.2), at(0.1), top];
  return { ...s, at: [0, 0, 0], path: over ? [...path, blendAt(top, over.at, 0.75)] : path };
}
const girthed = (s: Shape, by: number): Shape => ({ ...s, ...(s.r === undefined ? {} : { r: s.r * by }), ...(s.r2 === undefined ? {} : { r2: s.r2 * by }), ...(s.profile ? { profile: s.profile.map(([w, h]) => [w * by, h] as const) } : {}) });
/** The page's own name for the part a shape is drawn in (kit.mesh.ts, classOf). */
export const partOf = (s: Shape) => `kit:${s.material ?? 'paint'}:${s.glow ? Math.min(4, Math.ceil(s.glow * 4)) : 0}`;
export function ruleFor(s: Shape, rules: readonly GrowthRule[]): GrowthRule | null {
  return rules.find(({ from: f }) => f.kind === s.kind && (f.radial === undefined || f.radial === !!s.radial) && (!f.r || ((s.r ?? 0) >= f.r[0] && (s.r ?? 0) <= f.r[1]))) ?? null;
}

/** Grows one form; one made of many parts stops after each, so that no frame waits for all of it. */
type Job = (g: Growth, fine: number) => void | Generator<void>;
/** What one plant is made of, in groups that are drawn, and made coarser, each on its own. `error`: how far, in metres, the
 *  finest level's flat faces stray from the true curve; a level half as fine strays four times as far. `sooner`: how much
 *  farther away than that this one takes its finer levels (below 1: nearer), so that a tree's parts change one after another. */
export type Group = { name: 'crown' | 'stems'; error: number; sooner: number; jobs: Job[] };

/** The first ball of a crown takes its leaves this much farther away than the middle one, the last as much nearer. */
const SPREAD = 1.5;

/** The `variant`th plant of a kind. */
export function plan(shapes: readonly Shape[], kind: GrownKind, variant: number): Group[] {
  const d = dice(`${kind.of}/${variant}`), crown: Group = { name: 'crown', error: 0, sooner: 1, jobs: [] }, stems: Group = { name: 'stems', error: 0, sooner: 1, jobs: [] }, balls: Group[] = [];
  const mine = shapes.map((s) => ({ s, rule: lookMatches([kind.part], { name: partOf(s) } as THREE.Material, null) ? ruleFor(s, kind.rules) : null })).map((m, _i, all) => m.rule?.as === 'stem' ? { ...m, s: lined(m.s, all.filter((o) => o.rule?.as === 'foliage').map((o) => o.s)) } : m).map((m) => m.rule && 'girth' in m.rule ? { ...m, s: girthed(m.s, m.rule.girth ?? 1) } : m), taken = new Set<Shape>();
  const moved = (at: V3, c: Dice, k = 1): V3 => [at[0] + c.between(-1, 1) * kind.stray * k, at[1], at[2] + c.between(-1, 1) * kind.stray * k];
  const put = (to: Group, size: number, share: number, job: Job) => { to.error = Math.max(to.error, size * share); to.jobs.push(job); };
  const { lines, feed } = layLines(mine, d), caps = mine.filter((m) => m.rule?.as === 'crown').map((m) => m.s), crownRule = kind.rules.find((q) => q.as === 'crown');
  const long = (path: readonly V3[]) => path.reduce((sum, p, n) => (n ? sum + Math.hypot(p[0] - path[n - 1][0], p[1] - path[n - 1][1], p[2] - path[n - 1][2]) : 0), 0);
  const rod = (shape: StemShape, k: StemLook, c: Dice, phase: number) => put(stems, 1, stemStrays(shape.radius, long(shape.path)), (g, fine) => stem(g, shape, k, c.fork('grow'), fine, phase));
  /** A side shoot with a leaf or two. */
  const twig = (path: readonly V3[], r: number, colour: Rgb, k: StemLook, c: Dice) => {
    if (c() < 0.3) return;   // not every one
    const curve = new Curve(path.map((p) => new THREE.Vector3(...p))), t = c.between(0.3, 0.8), p = curve.getPointAt(t), a = c() * Math.PI * 2, long = r * c.between(5, 10), thick = r * c.between(0.2, 0.3), dx = Math.cos(a), dz = Math.sin(a);
    if (p.y < 5 * r) return;   // none on what runs along the ground
    const go = curve.getTangentAt(t).multiplyScalar(r * 2.2), line: V3[] = [[p.x, p.y, p.z], [p.x + go.x + dx * r * 0.5, p.y + go.y, p.z + go.z + dz * r * 0.5], [p.x + go.x + dx * long * 0.5, p.y + go.y + long * 0.3, p.z + go.z + dz * long * 0.5], [p.x + dx * long, p.y + go.y + long * c.between(0.5, 0.9), p.z + dz * long]], length = Math.min(0.75, r * c.between(6, 10));
    rod({ path: line, radius: thick, colour, laid: true, joint: thickAt(r, k.taper, t) }, { ...k, ribs: 3 }, c, c.fork('sway')());
    const cap = caps[0], own = rgb(cap?.color ?? '#a3bd8e'), look = { ...CROWN, ...crownRule }, e = c.fork('leaf');
    for (let n = 0, many = e() < 0.5 ? 1 : 2; n < many; n++) {
      const s = { from: line[3], azimuth: a + (n ? 2.4 : 0) + e.between(-0.5, 0.5), rise: e.between(0.2, 0.8), droop: e.between(0.8, 1.4), length: length * (n ? 0.7 : 1), width: length * e.between(0.27, 0.36), thick: Math.max(0.005, length * look.thick), belly: e.between(0.7, 1.05), point: e(), fold: e.between(0.2, 0.6), wave: look.wave, waves: 2, swing: e() * 6.28, roll: e.between(-0.4, 0.4), colour: own, heart: blend(own, rgb(look.heart), 0.5), under: blend(rgb(look.under), own, 0.45), edge: rgb(look.edge), dry: e.between(0, 0.8), open: 1, thin: look.thin, phase: e() };
      put(crown, length, 0.0014, (g, fine) => leaf(g, s, fine));
    }
  };
  /** Strands that climb a turned body, each its own way; alone they are a tangle that stands in for it. */
  const strands = (at: V3, y0: number, y1: number, widths: (y: number) => number, usual: number, colour: Rgb, k: StemLook, c: Dice, alone: boolean) => {
    for (let n = 0; n < k.strands; n++) {
      const e = c.fork(n), a0 = ((n + e.between(-0.3, 0.3)) / k.strands) * Math.PI * 2, wind = e.between(-1.6, 1.6), up = y0 + (y1 - y0) * (alone ? e.between(0.75, 1.35) : e.between(0.7, 1.12)), thick = usual * (alone ? e.between(0.24, 0.42) : e.between(0.1, 0.2)), inner = e.between(0.25, 0.7);
      const line = Array.from({ length: 6 }, (_, i): V3 => { const t = i / 5, y = y0 + (up - y0) * t, a = a0 + wind * t + e.between(-0.14, 0.14), w = widths(Math.min(y, y1)) * (alone ? 1.15 - (1.15 - inner) * t : 1.0) + (i === 0 ? thick * 1.5 : 0); return [at[0] + Math.cos(a) * w, i === 0 ? Math.max(0, y0) + thick * 0.4 : y, at[2] + Math.sin(a) * w]; });
      rod({ path: line, radius: thick, colour }, { ...k, taper: 0.3, ribs: 4, toes: 3, foot: Math.min(k.foot, 2.5), dyed: k.dyed * e.between(0.7, 1.15) }, e, 0);
    }
  };
  /** What carries a crown: the stem that ends in it, or a branch that grows to it from the nearest one. */
  const carried = (cap: Shape | null, at: V3, radius: number, half: number, c: Dice): Stalk | undefined => {
    const own = cap && [...lines].find(([, l]) => l.over === cap), hub: V3 = [at[0], at[1] - half * 0.75, at[2]];
    if (own) { const [s, { path }] = own, k = { ...STEM, ...ruleFor(s, kind.rules) }; return { at: backAlong(path, dividesOver(cap) * 0.35), radius: (s.r ?? 0.1) * k.taper * 0.6 }; }
    const branch = feed(hub, radius, c); if (!branch) return;
    const { path, r, joint, wood, rule } = branch; rod({ path, radius: r, colour: wood, laid: true, joint, wood, narrows: radius * 0.6 }, { ...STEM, ...rule, taper: 0.6, twigs: 0 }, c, c.fork('sway')());
    return { at: backAlong(path, radius * 0.22), radius: r * 0.45 };
  };
  mine.forEach(({ s, rule }, i) => {
    if (!rule || rule.as === 'none' || taken.has(s)) return;
    const c = d.fork(i), colour = rgb(s.color ?? '#ffffff'), r = s.r ?? 0.1, sizes = c.between(1 - kind.size, 1);
    if (rule.as === 'rosette') {
      // the rings of petals and the heart that stand on one axis are one flower
      const ring = mine.filter((o) => o.s !== s && !o.s.glow && o.s.kind === s.kind && Math.hypot(o.s.at[0] - s.at[0], o.s.at[2] - s.at[2]) < 1e-3).map((o) => o.s); for (const o of ring) taken.add(o);
      const reach = (o: Shape) => (o.radial?.r ?? 0) + (o.r ?? 0) * (o.radial ? 0.95 : 1), top = Math.max(...[s, ...ring].map((o) => o.at[1] + (o.r ?? 0) * (o.radial ? 0.5 : 1)));
      const radius = reach(s) * sizes, height = top, inner = ring.find((o) => o.radial), k = { ...ROSETTE, ...rule }, at = moved([s.at[0], 0, s.at[2]], c.fork('at'));
      put(crown, radius, 0.0016, (g, fine) => rosette(g, { at, radius, height, outer: colour, inner: rgb((inner ?? s).color ?? '#ffffff') }, k, c.fork('grow'), fine));
    } else if (rule.as === 'bud') {
      const span: V3 | null = s.from && s.to ? [(s.from[0] + s.to[0]) / 2, (s.from[1] + s.to[1]) / 2, (s.from[2] + s.to[2]) / 2] : null, k = { ...BUD, ...rule };
      const flat = s.scale ?? [1, 1, 1], radius = r * flat[0], height = ((s.h ?? 0) + 2 * r) * flat[1];
      put(stems, radius, 0.006, (g, fine) => bud(g, { at: span ?? s.at, radius, height, colour }, k, c.fork('grow'), fine));
    } else if (rule.as === 'foliage') {
      const all = mine.filter((m) => m.rule === rule).map((m) => m.s); for (const o of all) taken.add(o);
      const k = { ...FOLIAGE, ...rule }, round = all.map((o, n) => { const e = c.fork(`ball${n}`), size = (o.r ?? 1) * e.between(1 - kind.size, 1 + kind.size * 0.4), w = o.scale ?? [1, 1, 1]; return { at: n ? moved(o.at, e) : o.at, r: [size * w[0], size * w[1], size * w[2]] as V3, colour: rgb(o.color ?? '#ffffff') }; });
      // a part a ball: a crown that got all its leaves in one picture would be seen to jump
      const first = Math.floor(c.fork('first')() * round.length);
      round.forEach((_, n) => balls.push({ name: 'crown', error: k.stray, sooner: round.length > 1 ? SPREAD ** ((2 * ((n + first) % round.length)) / (round.length - 1) - 1) : 1, jobs: [(g, fine) => foliage(g, round, k, c.fork('grow'), fine, n)] }));
    } else if (rule.as === 'crown') {
      const [sx, sy] = s.scale ?? [1, 1, 1], k = { ...CROWN, ...rule }, radius = r * sx * c.between(0.97, 1.05), half = r * sy, at = moved(s.at, c.fork('at'), 0.6), stalk = carried(s, at, radius, half, c.fork('stalk'));
      put(crown, radius, 0.0006 / k.fine ** 2, (g, fine) => leaves(g, { at, radius, half, colour, stalk }, k, c.fork('grow'), fine * k.fine));
    } else {
      const k = { ...STEM, ...rule }, laid = lines.get(s);
      if (laid) {
        const { path, joint, wood } = laid;
        const phase = c();
        rod({ path, radius: r, colour, narrows: laid.over && dividesOver(laid.over), joint, wood }, k, c, phase);
        if (path.length > 2) for (let n = 0; n < k.twigs; n++) twig(path, r, colour, k, c.fork(`twig${n}`));
        return;
      }
      // a turned body: a lathe's outline or a cylinder's two radii, read as a width for each height
      const outline: readonly (readonly [number, number])[] | null = s.profile ?? (s.h ? [[r, -s.h / 2], [s.r2 ?? r, s.h / 2]] : null); if (!outline) return;
      const y0 = s.at[1] + outline[0][1], y1 = s.at[1] + outline[outline.length - 1][1], line = Array.from({ length: 7 }, (_, n): V3 => [s.at[0], y0 + ((y1 - y0) * n) / 6 - (n === 0 && y0 < 0.1 ? 0.4 * r : 0), s.at[2]]);
      const widest = Math.max(...outline.map(([w]) => w)), usual = outline.map(([w]) => w).sort((a, b) => a - b)[outline.length >> 1], points = outline.filter(([w], n) => w > 0 || n > 0);
      const widths = (y: number) => { const h = y - s.at[1]; if (h <= points[0][1]) return points[0][0]; for (let n = 1; n < points.length; n++) if (h <= points[n][1]) { const [w0, h0] = points[n - 1], [w1, h1] = points[n], t = (h - h0) / (h1 - h0 || 1), e = t * t * (3 - 2 * t); return w0 + (w1 - w0) * e; } return points[points.length - 1][0]; };
      if (rule.as === 'trunk') put(stems, usual, 0.0025, (g, fine) => stem(g, { path: line, radius: usual, colour, widths }, k, c.fork('grow'), fine, 0.5));
      strands(s.at, y0, y1, widths, usual, colour, k, c.fork('strands'), rule.as === 'tangle');
    }
  });
  // small crowns between the published ones, lower: the foliage is never a single layer
  const tops = mine.filter((m): m is { s: Shape; rule: GrowthRule & { as: 'crown' } } => m.rule?.as === 'crown');
  if (tops.length) {
    const c = d.fork('extra'), k = { ...CROWN, ...tops[0].rule }, n = Math.round((k.extra ?? 0) * c.between(0.6, 1.4));
    for (let i = 0; i < n; i++) {
      const a = tops[Math.floor(c() * tops.length)].s, b = tops[Math.floor(c() * tops.length)].s, e = c.fork(i), radius = Math.min(a.r ?? 1, b.r ?? 1) * 0.55 * e.between(0.7, 1.3), half = radius * 0.32, t = e.between(0.25, 0.75);
      const at: V3 = [a.at[0] + (b.at[0] - a.at[0]) * t, Math.min(a.at[1], b.at[1]) - half * e.between(0.6, 1.8), a.at[2] + (b.at[2] - a.at[2]) * t], stalk = carried(null, at, radius, half, e.fork('stalk'));
      put(crown, radius, 0.0006 / k.fine ** 2, (g, fine) => leaves(g, { at, radius, half, stalk, colour: blend(rgb(a.color ?? '#ffffff'), rgb(b.color ?? '#ffffff'), e()) }, k, e.fork('grow'), fine * k.fine));
    }
  }
  return [crown, ...balls, stems].filter((g) => g.jobs.length);
}
const blendAt = (a: V3, b: V3, t: number): V3 => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];

/** A stem's radius `u` of its length up, without its swellings. */
const thickAt = (r: number, taper: number, u: number) => r * (1.04 + (taper - 1.04) * u * u * (3 - 2 * u));
/** Metres over which the stem under a crown divides. */
const dividesOver = (cap: Shape) => (cap.r ?? 1) * 0.9;
/** The point this far before a line's end. */
const backAlong = (path: readonly V3[], far: number): V3 => { const c = new Curve(path.map((p) => new THREE.Vector3(...p))), p = c.getPointAt(Math.max(0, 1 - far / c.getLength())); return [p.x, p.y, p.z]; };
/** The line each stem follows: the published one, wandering a little. One that ends close under a crown goes on to its middle;
 *  a straight one is a branch, and starts inside the stem it stands nearest to. */
function layLines(mine: readonly { s: Shape; rule: GrowthRule | null }[], d: Dice) {
  const out = new Map<Shape, { path: V3[]; /** how thick the stem is that it grows out of, there (0: none) */ joint: number; wood?: Rgb; /** the crown it ends in */ over?: Shape }>(), trunks: { curve: Curve; /** its points, 60 steps along it */ walk: THREE.Vector3[]; r: number; rule: GrowthRule; taper: number; colour: Rgb }[] = [], of = (as: GrowthRule['as']) => mine.filter((m) => m.rule?.as === as).map((m) => m.s), pads = of('crown'), buds = of('bud');
  /** The bud a stem ends at. */ const budAt = (p: V3) => buds.find((b) => Math.hypot(b.at[0] - p[0], b.at[1] - p[1], b.at[2] - p[2]) < (b.r ?? 0) * 3);
  /** The end goes on into the bud's collar. */ const into = (b: Shape): V3 => [b.at[0], b.at[1] - ((b.h ?? 0) / 2 + (b.r ?? 0)) * (b.scale?.[1] ?? 1) * 0.8, b.at[2]];
  /** Points that crowd together (a line may even turn back on itself) made one; corners cut twice: no kink in the curve through them. */
  const eased = (line: readonly V3[], r: number): V3[] => {
    let l = [line[0]]; for (let n = 1; n < line.length; n++) { const p = line[n], q = l[l.length - 1], near = Math.hypot(p[0] - q[0], p[1] - q[1], p[2] - q[2]) < 4.5 * r; if (!near) l.push(p); else if (n === line.length - 1) { if (l.length > 1) l.pop(); l.push(p); } else if (l.length > 1) l[l.length - 1] = blendAt(p, q, 0.5); }
    for (let pass = 0; pass < 2 && l.length > 2; pass++) l = l.flatMap((p, n) => n === 0 || n === l.length - 1 ? [p] : [blendAt(p, l[n - 1], n === 1 ? 0.4 : 0.25), blendAt(p, l[n + 1], n === l.length - 2 ? 0.4 : 0.25)]);
    return l;
  };
  mine.forEach(({ s, rule }, i) => {
    if (!rule || !s.path || s.path.length < 2 || (rule.as !== 'stem')) return;
    const c = d.fork(`line${i}`), r = s.r ?? 0.05, stray = (rule.wander ?? STEM.wander) * r, last = s.path.length - 1;
    const line = s.path.map(([x, y, z], n): V3 => { const k = n === 0 || n === last ? 0 : stray; return [x + s.at[0] + c.between(-k, k), y + s.at[1] + c.between(-k, k) * 0.4, z + s.at[2] + c.between(-k, k)]; }), end = line[last];
    let over: Shape | null = null, near = 1.05; const bud = budAt(end); if (bud) line[last] = into(bud);
    if (!bud) for (const p of pads) { const far = Math.hypot(p.at[0] - end[0], p.at[2] - end[2]) / (p.r ?? 1); if (far < near && p.at[1] > line[Math.max(0, last - 2)][1] && Math.abs(p.at[1] - end[1]) < (p.r ?? 1)) { near = far; over = p; } }
    if (over) { const from = line[last - 1]; line[last] = [mixed(over.at[0], end[0], 0.06), over.at[1] - (over.r ?? 1) * (over.scale?.[1] ?? 1) * 0.72, mixed(over.at[2], end[2], 0.06)]; if (last > 2) line[last - 1] = blendAt(from, blendAt(line[last - 2], line[last], 0.62), 0.7); }   // no elbow: it sweeps up into the crown
    // a root that comes out of the foot of a trunk and runs along the ground begins well inside it
    if (end[1] < r && line[0][1] > 1.5 * r) { const [a, b] = line, f = (5 * r) / (Math.hypot(b[0] - a[0], b[2] - a[2]) || 1); line.unshift([a[0] + (a[0] - b[0]) * f, a[1] + 2.5 * r, a[2] + (a[2] - b[2]) * f]); }
    const path = eased(line, r); out.set(s, { path, joint: 0, over: over ?? undefined }); const curve = new Curve(path.map((p) => new THREE.Vector3(...p))); trunks.push({ curve, walk: Array.from({ length: 61 }, (_, n) => curve.getPointAt(n / 60)), r, rule, taper: rule.taper ?? STEM.taper, colour: rgb(s.color ?? '#ffffff') });
  });
  mine.forEach(({ s, rule }, i) => {
    if (!rule || !s.from || !s.to || (rule.as !== 'stem')) return;
    const c = d.fork(`branch${i}`), start = new THREE.Vector3(...s.from), end = new THREE.Vector3(...s.to), best = new THREE.Vector3(), along = new THREE.Vector3(); let least = Infinity, joint = 0, wood: Rgb | undefined;
    for (const t of trunks) for (let n = 0; n <= 60; n++) { const p = t.walk[n], e = p.distanceTo(start); if (e < least && p.y < end.y - 0.1) { least = e; best.copy(p); joint = thickAt(t.r, t.taper, n / 60); wood = t.colour; t.curve.getTangentAt(n / 60, along); } }
    if (least < start.distanceTo(end) * 1.5) start.copy(best); else joint = 0; const bud = budAt(s.to); if (bud) end.set(...into(bud));
    // it leaves the stem along it, parts from it slowly, and hangs a little on its way out
    const far = start.distanceTo(end), knee = start.clone().lerp(end, 0.55), line = [start, knee, end]; knee.y -= far * c.between(0.04, 0.12);
    if (joint) { start.addScaledVector(along, -Math.min(far * 0.3, joint * 2)); line.splice(1, 0, start.clone().addScaledVector(along, joint * 2.4).lerp(knee, 0.14)); }
    out.set(s, { path: eased(line.map((q): V3 => [q.x, q.y, q.z]), 0), joint, wood });
  });
  /** A branch to a place under a crown, out of the stem that reaches it best from below. */
  const feed = (to: V3, radius: number, c: Dice) => {
    const end = new THREE.Vector3(...to), p = new THREE.Vector3(), start = new THREE.Vector3(); let least = Infinity, from: (typeof trunks)[number] | null = null, at = 0;
    for (const t of trunks) for (let n = 10; n <= 46; n++) { const p = t.walk[n], far = p.distanceTo(end), cost = far * (1 + 3 * Math.max(0, 0.6 - (end.y - p.y) / far)) + radius * 0.4 * c.between(0, 1); if (cost < least && p.y < end.y - radius * 0.25 && p.y > end.y * 0.3 /* not from a root */) { least = cost; from = t; at = n / 60; start.copy(p); } }
    if (!from) return null;
    const joint = thickAt(from.r, from.taper, at), far = start.distanceTo(end), along = from.curve.getTangentAt(at, p), out = start.clone().addScaledVector(along, Math.min(far * 0.3, joint * 2.4)), knee = out.clone().lerp(end, 0.5); out.lerp(knee, 0.14); knee.y -= far * 0.04; start.addScaledVector(along, -joint * 2);
    return { path: [start, out, knee, end].map((q): V3 => [q.x, q.y, q.z]), r: Math.min(joint * 0.8, Math.max(radius * 0.035, joint * 0.45)), joint, wood: from.colour, rule: from.rule };
  };
  return { lines: out, feed };
}
const mixed = (a: number, b: number, t: number) => a + (b - a) * t;

/** The balls of a part as round ones; `like` is the published shape, whose one colour they keep. Null: it has none. */
export function balls(shapes: readonly Shape[], part: string, like: THREE.BufferGeometry): THREE.BufferGeometry | null {
  const all = shapes.filter((s) => s.kind === 'sphere' && !s.radial && lookMatches([part], { name: partOf(s) } as THREE.Material, null)); if (!all.length) return null;
  const own = like.getAttribute('color') as THREE.BufferAttribute | undefined, place: number[] = [], normal: number[] = [], color: number[] = [], index: number[] = [], v = new THREE.Vector3();
  for (const s of all) {
    const g = new THREE.SphereGeometry(1, 32, 18), p = g.attributes.position, first = place.length / 3, [x, y, z] = s.scale ?? [1, 1, 1], r = s.r ?? 0.5;
    for (let i = 0; i < p.count; i++) { v.fromBufferAttribute(p, i); place.push(s.at[0] + v.x * r * x, s.at[1] + v.y * r * y, s.at[2] + v.z * r * z); v.set(v.x / x, v.y / y, v.z / z).normalize(); normal.push(v.x, v.y, v.z); if (own) for (let k = 0; k < own.itemSize; k++) color.push(own.getComponent(0, k)); }
    for (const i of g.index!.array) index.push(first + i);
  }
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(place, 3)); g.setAttribute('normal', new THREE.Float32BufferAttribute(normal, 3)); if (own) g.setAttribute('color', new THREE.Float32BufferAttribute(color, own.itemSize)); g.setIndex(index);
  return g;
}
/** Metres that hold every plant of a kind: its places are kept as fractions of it (sheet.ts). */
export const unitOf = (shapes: readonly Shape[]) => 1.4 * Math.max(0.5, ...shapes.map((s) => { const r = (s.r ?? 0) * Math.max(...(s.scale ?? [1])) + (s.radial?.r ?? 0), h = (s.h ?? 0) / 2, far = (p: readonly number[], more: number) => Math.max(...p.map((x) => Math.abs(x) + more)); return Math.max(far(s.at, r + h), ...(s.path ?? []).map((p) => far(p, r) + Math.max(...s.at.map(Math.abs))), ...(s.profile ?? []).map((p) => far(p, 0) + Math.max(...s.at.map(Math.abs))), s.from ? far(s.from, r) : 0, s.to ? far(s.to, r) : 0); }));
/** The room a group takes at a fineness, without growing it. */
export function* measure(group: Group, fine: number): Generator<void, { points: number; corners: number }> { const g = new Growth(); for (const job of group.jobs) { yield* job(g, fine) ?? []; yield; } return { points: g.points, corners: g.corners }; }
/** All of a growth at once. */
export function whole<T>(steps: Generator<void, T>): T { let n = steps.next(); while (!n.done) n = steps.next(); return n.value; }
/** A group grown, a form a step. */
export function* grow(group: Group, fine: number, unit: number, room = whole(measure(group, fine))): Generator<void, Sheet> {
  const g = new Growth(unit, room); for (const job of group.jobs) { yield* job(g, fine) ?? []; yield; }
  return g.data()!;
}
/** What a worker hands over: a group's error, how much sooner it is fine, and its levels. */
export type Packed = { error: number; sooner: number; levels: Sheet[] };
/** Every plant of a kind, group by group, at every level; null when its shapes cannot be read or nothing grows. */
export function packed(args: unknown, rule: GrownKind, levels: readonly number[]): Packed[][] | null {
  const shapes = shapesOf(args); if (!shapes) return null; const unit = unitOf(shapes), out: Packed[][] = [];
  // only what is used goes over, not the room it was grown in
  const own = <T extends Int16Array | Int8Array | Uint8Array | Uint32Array>(a: T) => (a.byteLength === a.buffer.byteLength ? a : a.slice()) as T;
  for (let v = 0; v < rule.variants; v++) {
    const groups = plan(shapes, rule, v); if (!groups.length) return null;
    out.push(groups.map((group) => ({ error: group.error, sooner: group.sooner, levels: levels.map((fine) => { const g = whole(grow(group, fine, unit)); return { ...g, index: own(g.index), parts: Object.fromEntries(Object.entries(g.parts).map(([name, a]) => [name, { ...a, array: own(a.array) }])) }; }) })));
  }
  return out;
}
/** Its bounds come with it: nobody need read the points again. */
export function unpacked({ parts, index, low, high, radius }: Sheet): THREE.BufferGeometry {
  const g = new THREE.BufferGeometry(); for (const [name, { array, size, share }] of Object.entries(parts)) g.setAttribute(name, new THREE.BufferAttribute(array, size, share));
  g.setIndex(new THREE.BufferAttribute(index, 1)); g.boundingBox = new THREE.Box3(new THREE.Vector3(...low), new THREE.Vector3(...high)); g.boundingSphere = new THREE.Sphere(g.boundingBox.getCenter(new THREE.Vector3()), radius); return g;
}
