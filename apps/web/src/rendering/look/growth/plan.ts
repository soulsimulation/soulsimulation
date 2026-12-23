// From the shapes a kind is published with to what grows in their place (#9941). The record's rules say which shape grows
// as what; no rule, no change. Pure: a kind's published arguments in, geometries out.
import * as THREE from 'three';
import { lookMatches } from '../groups/subjects.ts';
import { BUD, bud, CROWN, crown as leaves, leaf, ROSETTE, rosette, STEM, stem, type BudLook, type CrownLook, type RosetteLook, type StemLook, type V3 } from './forms.ts';
import { blend, dice, Growth, rgb, type Dice, type Rgb } from './sheet.ts';

/** Which published shapes a rule is for: the first rule that fits one takes it. */
type From = { /** 'sphere', 'sweep', 'capsule' ... */ kind: string; /** repeated round an axis */ radial?: boolean; /** least and most radius, in the kind's own metres */ r?: readonly [number, number] };
/** What it grows as, with the values that differ from the form's own (growth/forms.ts). */
export type GrowthRule = { from: From } & (
  | { as: 'rosette' } & Partial<RosetteLook> | { as: 'stem' | 'trunk' } & Partial<StemLook> | { as: 'bud' } & Partial<BudLook> | { as: 'crown' } & Partial<CrownLook> & { /** Small crowns grown between the published ones. */ extra?: number }
  /** Strands grown round a body in its place, and no body. */ | { as: 'tangle' } & Partial<StemLook>
  /** Left out: part of what another form draws. */ | { as: 'none' });
export type GrownKind = {
  /** The kind, by name ('*' for any text). */
  of: string;
  /** The parts of its drawing that are replaced, by material class as the page names them ('kit:ceramic:0*'). Others stay. */
  part: string;
  /** How many different plants are grown; each placed one is one of them, by its id. */
  variants: number;
  /** Degrees it may lean. */
  lean: number;
  /** Metres a form may stand off its published place, and how far its size may differ (0.15: 15 % less to as much more). */
  stray: number; size: number;
  rules: readonly GrowthRule[];
};
/** One published shape, as far as it is read here (packages/generators, kit). */
export type Shape = { kind: string; at: V3; r?: number; r2?: number; h?: number; scale?: V3; color?: string; material?: string; glow?: number; path?: readonly V3[]; profile?: readonly (readonly [number, number])[]; from?: V3; to?: V3; radial?: { n: number; r: number }; when?: unknown };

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
/** The page's own name for the part a shape is drawn in (kit.mesh.ts, classOf). */
export const partOf = (s: Shape) => `kit:${s.material ?? 'paint'}:${s.glow ? Math.min(4, Math.ceil(s.glow * 4)) : 0}`;
export function ruleFor(s: Shape, rules: readonly GrowthRule[]): GrowthRule | null {
  return rules.find(({ from: f }) => f.kind === s.kind && (f.radial === undefined || f.radial === !!s.radial) && (!f.r || ((s.r ?? 0) >= f.r[0] && (s.r ?? 0) <= f.r[1]))) ?? null;
}

type Job = (g: Growth, fine: number) => void;
/** What one plant is made of, in groups that are drawn, and made coarser, each on its own. `error`: how far, in metres, the
 *  finest level's flat faces stray from the true curve; a level half as fine strays four times as far. */
export type Group = { name: 'crown' | 'stems'; error: number; jobs: Job[] };

/** The `variant`th plant of a kind. */
export function plan(shapes: readonly Shape[], kind: GrownKind, variant: number): Group[] {
  const d = dice(`${kind.of}/${variant}`), crown: Group = { name: 'crown', error: 0, jobs: [] }, stems: Group = { name: 'stems', error: 0, jobs: [] };
  const mine = shapes.map((s) => ({ s, rule: lookMatches([kind.part], { name: partOf(s) } as THREE.Material, null) ? ruleFor(s, kind.rules) : null })), taken = new Set<Shape>();
  const moved = (at: V3, c: Dice, k = 1): V3 => [at[0] + c.between(-1, 1) * kind.stray * k, at[1], at[2] + c.between(-1, 1) * kind.stray * k];
  const put = (to: Group, size: number, share: number, job: Job) => { to.error = Math.max(to.error, size * share); to.jobs.push(job); };
  const lines = layLines(mine, d), caps = mine.filter((m) => m.rule?.as === 'crown').map((m) => m.s);
  /** A root from a stem's foot: over the ground, winding, and down into it. */
  const root = (path: readonly V3[], r: number, colour: Rgb, k: StemLook, c: Dice, n: number) => {
    const [x, , z] = path[0], away = Math.atan2(path[0][2] - path[1][2], path[0][0] - path[1][0]) + (n - (k.roots - 1) / 2) * 1.1 + c.between(-0.45, 0.45), long = r * c.between(5, 11), thick = r * c.between(0.36, 0.6), bend = c.between(-0.7, 0.7);
    const line = [0, 0.3, 0.55, 0.8, 1].map((t, at): V3 => { const a = away + bend * t + c.between(-0.12, 0.12); return [x + Math.cos(a) * long * t, thick * [0.9, 0.35, 0, -0.3, -1.2][at], z + Math.sin(a) * long * t]; });
    put(stems, thick, 0.01, (g, fine) => stem(g, { path: line, radius: thick, colour: colour, laid: true, born: 1.9 }, { ...k, ribs: 4, taper: 0.2, uneven: 0.16 }, c.fork('grow'), fine, 0));
  };
  /** A side shoot with a leaf or two. */
  const twig = (path: readonly V3[], r: number, colour: Rgb, k: StemLook, c: Dice) => {
    if (c() < 0.3) return;   // not every one
    const curve = new THREE.CatmullRomCurve3(path.map((p) => new THREE.Vector3(...p))), p = curve.getPointAt(c.between(0.3, 0.8)), a = c() * Math.PI * 2, long = r * c.between(5, 10), thick = r * c.between(0.2, 0.3), dx = Math.cos(a), dz = Math.sin(a);
    if (p.y < 5 * r) return;   // none on what runs along the ground
    const line: V3[] = [[p.x, p.y, p.z], [p.x + dx * long * 0.55, p.y + long * 0.2, p.z + dz * long * 0.55], [p.x + dx * long, p.y + long * c.between(0.5, 0.9), p.z + dz * long]], length = Math.min(0.75, r * c.between(6, 10));
    put(stems, thick, 0.01, (g, fine) => stem(g, { path: line, radius: thick, colour, laid: true, born: 1.7 }, { ...k, ribs: 3 }, c.fork('grow'), fine, c.fork('sway')()));
    const cap = caps[0], own = blend(rgb(cap?.color ?? '#86a271'), colour, 0.3), look = CROWN, e = c.fork('leaf');
    for (let n = 0, many = e() < 0.5 ? 1 : 2; n < many; n++) {
      const s = { from: line[2], azimuth: a + (n ? 2.4 : 0) + e.between(-0.5, 0.5), rise: e.between(0.2, 0.8), droop: e.between(0.9, 1.6), length: length * (n ? 0.7 : 1), width: length * 0.27, thick: Math.max(0.006, length * look.thick), fold: e.between(0.3, 0.6), wave: look.wave, waves: 2, swing: e() * 6.28, roll: e.between(-0.4, 0.4), splits: [], colour: own, heart: blend(own, rgb(look.heart), 0.5), under: rgb(look.under), edge: rgb(look.edge), dry: e.between(0, 0.8), open: 1, thin: look.thin, phase: e() };
      put(crown, length, 0.0008, (g, fine) => leaf(g, s, fine));
    }
  };
  /** Strands that climb a turned body, each its own way; alone they are a tangle that stands in for it. */
  const strands = (at: V3, y0: number, y1: number, widths: (y: number) => number, usual: number, colour: Rgb, k: StemLook, c: Dice, alone: boolean) => {
    for (let n = 0; n < k.strands; n++) {
      const e = c.fork(n), a0 = ((n + e.between(-0.3, 0.3)) / k.strands) * Math.PI * 2, wind = e.between(-1.6, 1.6), up = y0 + (y1 - y0) * (alone ? e.between(0.75, 1.35) : e.between(0.7, 1.12)), thick = usual * (alone ? e.between(0.24, 0.42) : e.between(0.08, 0.17)), inner = e.between(0.25, 0.7);
      const line = Array.from({ length: 6 }, (_, i): V3 => { const t = i / 5, y = y0 + (up - y0) * t, a = a0 + wind * t + e.between(-0.14, 0.14), w = widths(Math.min(y, y1)) * (alone ? 1.15 - (1.15 - inner) * t : 1.0) + (i === 0 ? thick * 1.5 : 0); return [at[0] + Math.cos(a) * w, i === 0 ? Math.max(0, y0) + thick * 0.4 : y, at[2] + Math.sin(a) * w]; });
      put(stems, thick, 0.008, (g, fine) => stem(g, { path: line, radius: thick, colour: blend(colour, rgb(k.furrow), e() * 0.7) }, { ...k, taper: 0.3, ribs: 4, toes: 3 }, e.fork('grow'), fine, 0));
    }
  };
  mine.forEach(({ s, rule }, i) => {
    if (!rule || rule.as === 'none' || taken.has(s)) return;
    const c = d.fork(i), colour = rgb(s.color ?? '#ffffff'), r = s.r ?? 0.1, sizes = c.between(1 - kind.size, 1);
    if (rule.as === 'rosette') {
      // the rings of petals and the heart that stand on one axis are one flower
      const ring = mine.filter((o) => o.s !== s && !o.s.glow && o.s.kind === s.kind && Math.hypot(o.s.at[0] - s.at[0], o.s.at[2] - s.at[2]) < 1e-3).map((o) => o.s); for (const o of ring) taken.add(o);
      const reach = (o: Shape) => (o.radial?.r ?? 0) + (o.r ?? 0) * (o.radial ? 0.95 : 1), top = Math.max(...[s, ...ring].map((o) => o.at[1] + (o.r ?? 0) * (o.radial ? 0.5 : 1)));
      const radius = reach(s) * sizes, height = top, inner = ring.find((o) => o.radial), k = { ...ROSETTE, ...rule }, at = moved([s.at[0], 0, s.at[2]], c.fork('at'));
      put(crown, radius, 0.0012, (g, fine) => rosette(g, { at, radius, height, outer: colour, inner: rgb((inner ?? s).color ?? '#ffffff') }, k, c.fork('grow'), fine));
    } else if (rule.as === 'bud') {
      const span: V3 | null = s.from && s.to ? [(s.from[0] + s.to[0]) / 2, (s.from[1] + s.to[1]) / 2, (s.from[2] + s.to[2]) / 2] : null, k = { ...BUD, ...rule };
      const flat = s.scale ?? [1, 1, 1], radius = r * flat[0], height = ((s.h ?? 0) + 2 * r) * flat[1];
      put(stems, radius, 0.004, (g, fine) => bud(g, { at: span ?? s.at, radius, height, colour }, k, c.fork('grow'), fine));
    } else if (rule.as === 'crown') {
      const [sx, sy] = s.scale ?? [1, 1, 1], k = { ...CROWN, ...rule }, radius = r * sx * c.between(1 - kind.size, 1 + kind.size * 0.4), half = r * sy, at = moved(s.at, c.fork('at'), 0.6);
      put(crown, radius, 0.0008, (g, fine) => leaves(g, { at, radius, half, colour, out: [s.at[0], s.at[2]] }, k, c.fork('grow'), fine));
    } else {
      const k = { ...STEM, ...rule }, path = lines.get(s);
      if (path) {
        const phase = c(), top = path[path.length - 1], collar = caps.some((o) => Math.hypot(o.at[0] - top[0], o.at[2] - top[2]) < (o.r ?? 1) * 0.35 && Math.abs(o.at[1] - top[1]) < (o.r ?? 1)) ? 0.25 : 0;
        put(stems, r, 0.006, (g, fine) => stem(g, { path, radius: r, colour, collar, born: s.from ? 0.55 : 1 }, k, c.fork('grow'), fine, phase));
        if (path[0][1] < r * 2 && path[path.length - 1][1] > r * 6) for (let n = 0; n < k.roots; n++) root(path, r, colour, k, c.fork(`root${n}`), n);
        if (path.length > 2) for (let n = 0; n < k.twigs; n++) twig(path, r, colour, k, c.fork(`twig${n}`));
        return;
      }
      // a turned body: a lathe's outline or a cylinder's two radii, read as a width for each height
      const outline: readonly (readonly [number, number])[] | null = s.profile ?? (s.h ? [[r, -s.h / 2], [s.r2 ?? r, s.h / 2]] : null); if (!outline) return;
      const y0 = s.at[1] + outline[0][1], y1 = s.at[1] + outline[outline.length - 1][1], line = Array.from({ length: 7 }, (_, n): V3 => [s.at[0], y0 + ((y1 - y0) * n) / 6 - (n === 0 && y0 < 0.1 ? 0.4 * r : 0), s.at[2]]);
      const widest = Math.max(...outline.map(([w]) => w)), usual = outline.map(([w]) => w).sort((a, b) => a - b)[outline.length >> 1], points = outline.filter(([w], n) => w > 0 || n > 0);
      const widths = (y: number) => { const h = y - s.at[1]; if (h <= points[0][1]) return points[0][0]; for (let n = 1; n < points.length; n++) if (h <= points[n][1]) { const [w0, h0] = points[n - 1], [w1, h1] = points[n], t = (h - h0) / (h1 - h0 || 1), e = t * t * (3 - 2 * t); return w0 + (w1 - w0) * e; } return points[points.length - 1][0]; };
      if (rule.as === 'trunk') put(stems, widest, 0.004, (g, fine) => stem(g, { path: line, radius: usual, colour, widths }, k, c.fork('grow'), fine, 0.5));
      strands(s.at, y0, y1, widths, usual, colour, k, c.fork('strands'), rule.as === 'tangle');
    }
  });
  // small crowns between the published ones, lower: the foliage is never a single layer
  const tops = mine.filter((m): m is { s: Shape; rule: GrowthRule & { as: 'crown' } } => m.rule?.as === 'crown');
  if (tops.length) {
    const c = d.fork('extra'), k = { ...CROWN, ...tops[0].rule }, n = Math.round((k.extra ?? 0) * c.between(0.6, 1.4));
    for (let i = 0; i < n; i++) {
      const a = tops[Math.floor(c() * tops.length)].s, b = tops[Math.floor(c() * tops.length)].s, e = c.fork(i), radius = Math.min(a.r ?? 1, b.r ?? 1) * 0.55 * e.between(0.7, 1.3), half = radius * 0.3, t = e.between(0.25, 0.75);
      const at: V3 = [a.at[0] + (b.at[0] - a.at[0]) * t, Math.min(a.at[1], b.at[1]) - half * e.between(0.6, 1.8), a.at[2] + (b.at[2] - a.at[2]) * t];
      put(crown, radius, 0.0008, (g, fine) => leaves(g, { at, radius, half, colour: blend(rgb(a.color ?? '#ffffff'), rgb(b.color ?? '#ffffff'), e()), out: [at[0], at[2]] }, k, e.fork('grow'), fine));
    }
  }
  return [crown, stems].filter((g) => g.jobs.length);
}
const blendAt = (a: V3, b: V3, t: number): V3 => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];

/** The line each stem follows: the published one, wandering a little. One that ends close under a crown goes on to its middle;
 *  a straight one is a branch, and starts inside the stem it stands nearest to. */
function layLines(mine: readonly { s: Shape; rule: GrowthRule | null }[], d: Dice): Map<Shape, V3[]> {
  const out = new Map<Shape, V3[]>(), trunks: THREE.CatmullRomCurve3[] = [], of = (as: GrowthRule['as']) => mine.filter((m) => m.rule?.as === as).map((m) => m.s), pads = of('crown'), buds = of('bud');
  /** The bud a stem ends at. */ const budAt = (p: V3) => buds.find((b) => Math.hypot(b.at[0] - p[0], b.at[1] - p[1], b.at[2] - p[2]) < (b.r ?? 0) * 3);
  /** The end goes on into the bud's collar. */ const into = (b: Shape): V3 => [b.at[0], b.at[1] - ((b.h ?? 0) / 2 + (b.r ?? 0)) * (b.scale?.[1] ?? 1) * 0.8, b.at[2]];
  /** Corners cut twice: no kink in the curve through them. */
  const eased = (line: readonly V3[]): V3[] => { let l = [...line]; for (let pass = 0; pass < 2 && l.length > 2; pass++) l = l.flatMap((p, n) => n === 0 || n === l.length - 1 ? [p] : [blendAt(p, l[n - 1], n === 1 ? 0.4 : 0.25), blendAt(p, l[n + 1], n === l.length - 2 ? 0.4 : 0.25)]); return l; };
  mine.forEach(({ s, rule }, i) => {
    if (!rule || !s.path || s.path.length < 2 || (rule.as !== 'stem')) return;
    const c = d.fork(`line${i}`), r = s.r ?? 0.05, stray = (rule.wander ?? STEM.wander) * r, last = s.path.length - 1;
    const line = s.path.map(([x, y, z], n): V3 => { const k = n === 0 || n === last ? 0 : stray; return [x + s.at[0] + c.between(-k, k), y + s.at[1] + c.between(-k, k) * 0.4, z + s.at[2] + c.between(-k, k)]; }), end = line[last];
    let over: Shape | null = null, near = 1.05; const bud = budAt(end); if (bud) line[last] = into(bud);
    if (!bud) for (const p of pads) { const far = Math.hypot(p.at[0] - end[0], p.at[2] - end[2]) / (p.r ?? 1); if (far < near && p.at[1] > line[Math.max(0, last - 2)][1] && Math.abs(p.at[1] - end[1]) < (p.r ?? 1)) { near = far; over = p; } }
    if (over) { const from = line[last - 1]; line[last] = [mixed(over.at[0], end[0], 0.06), over.at[1] - (over.r ?? 1) * (over.scale?.[1] ?? 1) * 0.25, mixed(over.at[2], end[2], 0.06)]; if (last > 2) line[last - 1] = blendAt(from, blendAt(line[last - 2], line[last], 0.62), 0.7); }   // no elbow: it sweeps up into the crown
    const path = eased(line); out.set(s, path); trunks.push(new THREE.CatmullRomCurve3(path.map((p) => new THREE.Vector3(...p))));
  });
  mine.forEach(({ s, rule }, i) => {
    if (!rule || !s.from || !s.to || (rule.as !== 'stem')) return;
    const c = d.fork(`branch${i}`), start = new THREE.Vector3(...s.from), end = new THREE.Vector3(...s.to), best = new THREE.Vector3(), p = new THREE.Vector3(); let least = Infinity;
    for (const t of trunks) for (let n = 0; n <= 60; n++) { const e = t.getPoint(n / 60, p).distanceTo(start); if (e < least && p.y < end.y - 0.1) { least = e; best.copy(p); } }
    if (least < start.distanceTo(end) * 1.5) start.copy(best); const bud = budAt(s.to); if (bud) end.set(...into(bud));
    // it leaves the stem outward and turns up
    const knee = start.clone().lerp(end, 0.5); knee.y -= start.distanceTo(end) * c.between(0.06, 0.16);
    out.set(s, eased([start, knee, end].map((q): V3 => [q.x, q.y, q.z])));
  });
  return out;
}
const mixed = (a: number, b: number, t: number) => a + (b - a) * t;

/** A group's geometry, a form a step. */
export function* grow(group: Group, fine: number): Generator<void, THREE.BufferGeometry> {
  const g = new Growth(); for (const job of group.jobs) { job(g, fine); yield; }
  return g.geometry();
}
