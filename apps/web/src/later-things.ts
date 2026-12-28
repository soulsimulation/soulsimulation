// #10723: what can come after a world's first picture. A builder says so (`later`, gen-mesh/registry.ts): a wide ground that shows as a
// tint from far away costs tenths of a second to build, and a visitor who arrives a kilometre from it sees none of its detail.
// Here: which of them wait, and how what waited comes into the picture without anybody seeing it come.
import type * as THREE from 'three';
import { linkPlace } from './place-link.ts';

/** `look`: things of one look are one to the eye (two halves of a field) and come together; `program`: what they are drawn with. */
export type Later = { look: string; program: string };
/** Nearer to the arrival than this nothing waits: who starts in a town, or is sent there by a link, gets it whole. Asked twice: of the
 *  layer's own guess before it builds, and of the page's camera just before the cover goes (`WorldEntityLayer.buildBefore`). */
export const LATER_BEYOND_M = 500;
/** So long a thing that waited takes to come in, from nothing to what it is. */
export const COMES_IN_MS = 1500;

/** Those of `list` that wait. Never one whose look also lies near, and of each program the nearest look stays: the first use of a
 *  program holds the picture for a moment, and that belongs behind the arrival's cover. `first`: those nearest looks. */
export function waits<T>(list: readonly { of: T; later: Later; away: number }[]): { wait: Map<T, string>; first: T[] } {
  const near = new Map<string, { away: number; program: string }>();
  for (const { later: { look, program }, away } of list) { const had = near.get(look); if (!had || away < had.away) near.set(look, { away, program }); }
  const nearest = new Map<string, string>();
  for (const [look, { away, program }] of near) { const had = nearest.get(program); if (had === undefined || away < near.get(had)!.away) nearest.set(program, look); }
  const stay = new Set(nearest.values()), wait = new Map<T, string>(), first: T[] = [];
  for (const { of, later: { look, program } } of list) if (stay.has(look)) { if (nearest.get(program) === look) first.push(of); } else if (near.get(look)!.away > LATER_BEYOND_M) wait.set(of, look);
  return { wait, first };
}

/** Whether a page's address says where its camera opens, or says nothing of it. A named place, or somebody to follow, is found only once
 *  the world and its Souls are known, maybe after the cover is gone: then nothing may wait. `moment`: the hash names a time, not a place. */
export function viewKnown(search: string, hash: string, moment: boolean): boolean {
  const q = new URLSearchParams(search), place = linkPlace(search);
  return !(place && 'place' in place) && !q.has('follow') && (moment || ['', '#', '#watch'].includes(hash));
}

/** What comes in: held at nothing until all of its look stand, then all of them at once from nothing to what they are. */
export class ComingIn {
  private readonly looks = new Map<string, { of: { opacity: number }; from: number | null }>();
  get size() { return this.looks.size; }
  hold(look: string, of: { opacity: number }) { if (!this.looks.has(look)) { of.opacity = 0; this.looks.set(look, { of, from: null }); } }
  go(look: string, now: number) { const c = this.looks.get(look); if (c) c.from ??= now; }
  step(now: number) {
    for (const [look, { of, from }] of this.looks) {
      if (from === null) continue;
      const t = Math.min(1, Math.max(0, (now - from) / COMES_IN_MS)); of.opacity = t * t * (3 - 2 * t); if (t >= 1) this.looks.delete(look);
    }
  }
  /** This look is what it is, now. */
  whole(look: string) { const c = this.looks.get(look); if (c) { c.of.opacity = 1; this.looks.delete(look); } }
  /** Everything is what it is, now: the materials outlive the layer. */
  end() { for (const { of } of this.looks.values()) of.opacity = 1; this.looks.clear(); }
}

/** Drawn once wherever it lies, also behind the camera: a program's first use holds the picture, and that is to be over with the arrival. */
export function firstUse(o: THREE.Object3D | undefined) {
  const mesh = o as THREE.Mesh | undefined; if (!mesh?.isMesh || !mesh.frustumCulled) return;
  const had = mesh.onAfterRender; mesh.frustumCulled = false;
  mesh.onAfterRender = function (...a) { mesh.frustumCulled = true; mesh.onAfterRender = had; had.apply(this, a); };
}
