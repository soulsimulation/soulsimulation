// A deck along a line as the world walks it (#11070): the world's own planks, each level, and what holds and rails them.
// Nothing here knows how a deck is laid: the planks are the thing's floor surfaces, so the picture is where feet stand.
import type { MeshCtx } from './registry.ts';
import { Soup, h01, rgb, scale, soupMesh, type RGB, type V3 } from './soup.ts';

/** One level piece of a deck: its height and its ring, metres in the world. The ring is `[left, right]` of the edge it is
 *  come to by, then `[right, left]` of the one it is left by; two planks in turn share the corners between them. */
export type Plank = { y: number; ring: [number, number][] };
type P2 = [number, number];

const LIFT = 0.01; // over the world's own height, so ground at the same height never flickers through
const BOARD = 0.3, GAP = 0.02, THICK = 0.16, POST = 0.1, RAIL = 1.0, INSET = 0.06;
/** The beam along each side: over the highest plank beside it, and deep enough to hide a step of 0.15 m. */
const BEAM = 0.09, OVER = 0.03, DEEP = 0.34;
/** Legs stand under every third post, at both ends and where the line bends (0.2 rad from the last pair's way). */
const EVERY = 3, BEND = 0.2, LEG = 0.16;
/** An end this near the ground is come to from there: no rail across it. */
const LANDS = 0.45;

const mix = (p: P2, q: P2, t: number): P2 => [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t];
const far = (p: P2, q: P2) => Math.hypot(q[0] - p[0], q[1] - p[1]);
/** `p` moved `d` m towards `to`. */
const inwards = (p: P2, to: P2, d: number): P2 => mix(p, to, d / Math.max(far(p, to), 0.01));

/** The colours of a deck of a material, or of one painted `color`. */
export function deckColors(material: unknown, color?: unknown): { deck: RGB; post: RGB } {
  if (typeof color === 'string') return { deck: rgb(color), post: scale(rgb(color), 0.65) };
  if (material === 'stone') return { deck: rgb('#b3aa9c'), post: rgb('#8f877b') };
  return material === 'metal' ? { deck: rgb('#8d8f91'), post: rgb('#5d6468') } : { deck: rgb('#9b6f47'), post: rgb('#70533b') };
}

/** Draws `planks`, in turn from the first end; one last plank that is wider than the one before it is a platform. */
export function plankDeck(soup: Soup, planks: Plank[], ground: (x: number, z: number) => number, o: { deck: RGB; post: RGB; rails: boolean }): void {
  const last = planks.length - 1, wide = (k: Plank) => far(k.ring[0], k.ring[1]);
  const plat = last > 0 && wide(planks[last]) > wide(planks[last - 1]) + 0.01 ? planks[last] : null, run = plat ? planks.slice(0, -1) : planks;
  planks.forEach((k, i) => {
    const y = k.y + LIFT, [a, b, c, d] = k.ring as [P2, P2, P2, P2];
    const deep = (far(a, d) + far(b, c)) / 2, boards = Math.max(1, Math.round(deep / BOARD)), gap = GAP / Math.max(deep, 0.1);
    for (let q = 0; q < boards; q++) {
      const t0 = q / boards, t1 = (q + 1) / boards - (q + 1 < boards ? gap : 0), at = (p: P2): V3 => [p[0], y, p[1]];
      soup.topQuad(at(mix(a, d, t0)), at(mix(a, d, t1)), at(mix(b, c, t1)), at(mix(b, c, t0)), scale(o.deck, 0.88 + h01(i, q, 3) * 0.2));
    }
    // its four faces, down to under the lower neighbour's top, so that a step is closed; and its underside
    const low = Math.min(k.y, planks[i - 1]?.y ?? k.y, planks[i + 1]?.y ?? k.y) - THICK, mid = mix(mix(a, b, 0.5), mix(d, c, 0.5), 0.5);
    k.ring.forEach((p, e) => {
      const q = k.ring[(e + 1) % 4], out = (p[1] - q[1]) * ((p[0] + q[0]) / 2 - mid[0]) + (q[0] - p[0]) * ((p[1] + q[1]) / 2 - mid[1]) > 0, [m, n] = out ? [q, p] : [p, q];
      soup.quad([m[0], low, m[1]], [n[0], low, n[1]], [n[0], y, n[1]], [m[0], y, m[1]], scale(o.deck, 0.8));
    });
    soup.quad([a[0], low, a[1]], [d[0], low, d[1]], [c[0], low, c[1]], [b[0], low, b[1]], scale(o.deck, 0.55));
  });
  /** A post to the rail, and under a leg's one the leg, into the ground. */
  const post = (p: P2, y: number, leg: boolean, rails = o.rails) => {
    const g = ground(p[0], p[1]), top = rails ? y + RAIL : y, foot = Math.max(g - 0.3, y - 8), under = y + OVER - DEEP;
    if (rails) soup.box([p[0], (top + under) / 2, p[1]], [POST, top - under, POST], 0, o.post, 0.015);
    if (leg && under - foot > 0.05) soup.box([p[0], (under + foot) / 2 + 0.05, p[1]], [LEG, under - foot + 0.1, LEG], 0, o.post, 0.02);
  };
  /** From one post to the next: the beam, over the boards' ends, and the rails. `to`: the way inwards from each of the two. */
  const rail = (p: P2, to: P2, y0: number, q: P2, on: P2, y1: number, rails = o.rails) => {
    const bar = (inset: number, up: number, w: number, h: number) => { // `up`: its underside
      const [a, b] = [inwards(p, to, inset), inwards(q, on, inset)]; soup.beam([a[0], y0 + up, a[1]], [b[0], y1 + up, b[1]], w, h, o.post, 0.015);
    };
    bar(0.02, OVER - DEEP, BEAM, DEEP);
    if (rails) { bar(INSET, RAIL - 0.02, 0.09, 0.07); bar(INSET, RAIL / 2, 0.05, 0.05); }
  };
  // Where two planks meet, and at both ends: the two corners, and the height a rail has there. Beam and rails run from one
  // such place to the next, over the higher of two planks, so the side is one line and no step shows its end in it.
  const cuts = run.map((k, i) => ({ l: k.ring[0], r: k.ring[1], y: Math.max(k.y, run[i - 1]?.y ?? k.y) }));
  const end = run[run.length - 1]; cuts.push({ l: end.ring[3], r: end.ring[2], y: end.y });
  let since = 0, way = 0;
  const heading = (i: number) => { const a = cuts[Math.max(0, i - 1)], b = cuts[Math.min(cuts.length - 1, i + 1)]; return Math.atan2(b.l[1] + b.r[1] - a.l[1] - a.r[1], b.l[0] + b.r[0] - a.l[0] - a.r[0]); };
  cuts.forEach((c, i) => {
    const h = heading(i), turned = Math.abs(Math.atan2(Math.sin(h - way), Math.cos(h - way))) > BEND, leg = i === 0 || i === cuts.length - 1 || i - since >= EVERY || turned;
    if (leg) { since = i; way = h; }
    post(inwards(c.l, c.r, INSET), c.y, leg); post(inwards(c.r, c.l, INSET), c.y, leg);
    const n = cuts[i + 1]; if (!n) return;
    rail(c.l, c.r, c.y, n.l, n.r, n.y); rail(c.r, c.l, c.y, n.r, n.l, n.y);
  });
  const across = (p: P2, q: P2, y: number) => { const m = mix(p, q, 0.5); return y - ground(m[0], m[1]) > LANDS; };
  if (!plat) { const c = cuts[cuts.length - 1]; if (across(c.l, c.r, c.y)) rail(c.l, c.r, c.y, c.r, c.l, c.y); return; }
  // the platform: from where the run comes onto it on either side, round its three other edges. The world has no rail
  // there, and boats are got into over its edge (#11181): only the beam.
  const [a, b, c, d] = plat.ring as [P2, P2, P2, P2], on = cuts[cuts.length - 1], heart = mix(a, c, 0.5), y = plat.y;
  for (const [from, corner, next] of [[on.l, a, d], [on.r, b, c]] as [P2, P2, P2][]) {
    for (const p of [corner, next]) post(inwards(p, heart, INSET), y, true, false);
    rail(from, heart, y, corner, heart, y, false); rail(corner, heart, y, next, heart, y, false);
  }
  if (across(c, d, y)) { post(inwards(mix(c, d, 0.5), heart, INSET), y, true, false); rail(c, heart, y, d, heart, y, false); }
}

/** The picture of a thing whose `planks` the world has laid (`v2-engine/laid-planks.ts`); undefined for one without. */
export function plankMesh(ctx: MeshCtx) {
  const planks = ctx.params.planks as unknown as Plank[] | undefined; if (!planks?.length) return undefined;
  const soup = new Soup();
  plankDeck(soup, planks, (x, z) => ctx.model.terrain.sample(x, z), { ...deckColors(ctx.params.material, ctx.params.color), rails: ctx.params.rails !== false });
  return soupMesh(soup, `deck ${ctx.entity.name ?? ctx.entity.id}`);
}
