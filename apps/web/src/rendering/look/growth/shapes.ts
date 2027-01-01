// What the page itself needs of a grown kind (#10813): its published shapes read, and what a worker grew taken over. All that grows
// (plan.ts, forms.ts) is a file of its own, which the page fetches only where no worker can do it.
import * as THREE from 'three';
import { lookMatches } from '../groups/subjects.ts';
import type { Shape } from './plan.ts';
import type { Sheet } from './sheet.ts';

/** Deterministic numbers from a text: every viewer grows the same plant. */
export type Dice = { (): number; between(a: number, b: number): number; /** another, independent of how far this one has been read */ fork(of: string | number): Dice };
export function dice(seed: string): Dice {
  let h = 2166136261; for (let i = 0; i < seed.length; i++) h = Math.imul(h ^ seed.charCodeAt(i), 16777619);
  let a = h >>> 0;
  const next = (() => { a = (a + 0x6d2b79f5) >>> 0; let t = Math.imul(a ^ (a >>> 15), a | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; }) as Dice;
  next(); next();
  next.between = (lo, hi) => lo + (hi - lo) * next();
  next.fork = (of) => dice(`${seed}/${of}`);
  return next;
}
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
/** The page's own name for the part a shape is drawn in (kit.mesh.ts, classOf). */
export const partOf = (s: Shape) => `kit:${s.material ?? 'paint'}:${s.glow ? Math.min(4, Math.ceil(s.glow * 4)) : 0}`;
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
/** Its bounds come with it: nobody need read the points again. */
export function unpacked({ parts, index, low, high, radius }: Sheet): THREE.BufferGeometry {
  const g = new THREE.BufferGeometry(); for (const [name, { array, size, share }] of Object.entries(parts)) g.setAttribute(name, new THREE.BufferAttribute(array, size, share));
  g.setIndex(new THREE.BufferAttribute(index, 1)); g.boundingBox = new THREE.Box3(new THREE.Vector3(...low), new THREE.Vector3(...high)); g.boundingSphere = new THREE.Sphere(g.boundingBox.getCenter(new THREE.Vector3()), radius); return g;
}
