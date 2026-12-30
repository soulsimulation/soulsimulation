// #6933: what a creator just built comes into view once. On a world the new engine runs, the creator's agent builds from
// its own chat, so the creator's page may be looking elsewhere or from far above. When the page's stream says that a
// creator's edit placed things (creator-build.ts, `takeBuilt`: never what Souls start, a dance or a game), and they are not
// already on screen near enough to see, the camera flies to a free view of them (fresh-view.ts), once for each new batch.
// Who follows a Soul, or has just moved the view, keeps their picture; Broadcast shows the build for some seconds and goes
// on by itself; where no free view is found nothing moves (WorldRtsCamera, `flyToFound`). #8254: God Mode is never closed here: open, it stays open over the flight, so the owner
// who asked for the build sees its ticket reach Done there, and the build stands in view when they close it.
import * as THREE from 'three';
import { buildFound, buildNodes, isThing, placedAt, takeBuilt, type BuildNode } from '../v2-engine/creator-build.ts';
import { layerId } from '../v2-engine/entity-id.ts';
import type { Landing, LandingWorld } from '../camera/landing.ts';
import { PAGE_LENS } from '../camera/free-lens.ts';
import type { V3 } from '../camera/place-shot.ts';
import { freshView, type Box } from './fresh-view.ts';

type Nodes = ReadonlyMap<string, BuildNode>;
/** How often the page's nodes are looked at. */
export const LOOK_MS = 500;
/** Nearer than this, a thing about a metre across reads on the page. */
export const SEEN_M = 45;
/** In looks: a batch is whole once nothing was added for so long, at most `most` after its first thing; so long its drawing is
 *  waited for; and what is built within `series` of the thing before it goes on with the same work (a street, a park), which
 *  gets one flight. */
const BATCH = { quiet: 3, most: 16, drawn: 10, series: 40 } as const;
/** How far in from the picture's edges a thing counts as on screen (a share of the half-width and half-height). */
const EDGE = 0.85;

/** Whether `n` is held: a body, or a thing whose parent chain passes through a body. */
function held(nodes: Nodes, n: BuildNode): boolean {
  for (let p: BuildNode | undefined = n, hops = 0; p && hops < 64; p = p.parent ? nodes.get(p.parent) : undefined, hops++) {
    if (p.soul || /:(humanoid|body)$/.test(p.kind.split('@')[0]!)) return true;
  }
  return false;
}

/** Of the things creators placed, those standing in the world: no body, no frame, nothing in a hand. */
export const standing = (nodes: Nodes, built: readonly string[]): string[] =>
  built.filter((id) => { const n = nodes.get(id); return !!n && isThing(n) && !held(nodes, n); });

/** Whether every point is in the camera's picture, away from its edges, and near enough to read. */
export function inView(camera: THREE.Camera, points: readonly [number, number, number][]): boolean {
  camera.updateMatrixWorld();
  const eye = new THREE.Vector3().setFromMatrixPosition(camera.matrixWorld), v = new THREE.Vector3();
  return points.every((p) => {
    v.set(p[0], p[1], p[2]);
    if (v.distanceTo(eye) > SEEN_M) return false;
    v.project(camera);
    return v.z < 1 && Math.abs(v.x) <= EDGE && Math.abs(v.y) <= EDGE;
  });
}

type Drawn = { contextObjects?(id: string): THREE.Object3D[]; instancer?: { boxOf(id: string): THREE.Box3 | null } };
type Handle = { camera?: THREE.PerspectiveCamera; layer?: Drawn; flyToFound?(place: THREE.Vector3, choose: (w: LandingWorld, eye: V3) => Landing | null, how: { seen: boolean; hold(): boolean }): boolean };
type Host = { __soulsEntity?: Handle };

/** What the page draws of a thing, as a box in the world; null while it draws none. */
function drawnBox(layer: Drawn | undefined, n: BuildNode): THREE.Box3 | null {
  const id = layerId(n), copy = layer?.instancer?.boxOf(id); if (copy && !copy.isEmpty()) return copy;
  const o = layer?.contextObjects?.(id)[0], box = o && new THREE.Box3().setFromObject(o);
  if (box && !box.isEmpty() && [...box.min.toArray(), ...box.max.toArray()].every(Number.isFinite)) return box;
  return null;
}
/** The box round a batch: each thing as drawn, or a metre at its place. */
export function batchBox(layer: Drawn | undefined, nodes: Nodes, ids: readonly string[]): Box {
  const all = new THREE.Box3();
  for (const id of ids) {
    const [x, y, z] = placedAt(nodes, id)!;
    all.union(drawnBox(layer, nodes.get(id)!) ?? new THREE.Box3(new THREE.Vector3(x - 0.5, y, z - 0.5), new THREE.Vector3(x + 0.5, y + 1, z + 0.5)));
  }
  return { min: all.min.toArray(), max: all.max.toArray() };
}

type Stream = { nodes(): Nodes | null; found(): boolean; built(): string[] };
/** Watches the page's stream for the creator; returns its stop. The world as found is what the stream shows once it has
 *  played the parts that were there when the page opened (#8060: taken from its first nodes, the parts it was still
 *  catching up on came as one fresh build, and God Mode opened during a page's load closed and the camera flew off).
 *  `god`: whether God Mode is open over the picture (god-store.ts), which hides what is in view; `stream`: the page's
 *  nodes, whether the world as found has been shown, and what creators placed since (creator-build.ts). */
export function watchFreshBuilds(god: { open(): boolean }, stream: Stream = { nodes: buildNodes, found: buildFound, built: takeBuilt }): () => void {
  let known: Set<string> | null = null, waiting: string[] = [], n = 0, first = 0, last = -Infinity, shown = false;
  const look = () => {
    const nodes = stream.nodes(); n++;
    if (!nodes?.size || !stream.found()) { known = null; waiting = []; return; }
    const built = stream.built();
    if (!known) { known = new Set([...nodes.keys(), ...built]); return; }
    for (const id of built) if (!known.has(id)) {
      known.add(id);
      if (n - last > BATCH.series) shown = false;
      if (!waiting.length) first = n;
      waiting.push(id); last = n;
    }
    if (!waiting.length || (n - last < BATCH.quiet && n - first < BATCH.most)) return;
    // a batch is looked at once its things have places and are drawn; what is not drawn after some seconds counts by its place
    const page = (window as unknown as Host).__soulsEntity, some = waiting.filter((id) => nodes.has(id));
    if (n - last < BATCH.drawn && (some.length < waiting.length || standing(nodes, some).some((id) => !placedAt(nodes, id) || !drawnBox(page?.layer, nodes.get(id)!)))) return;
    waiting = [];
    const batch = standing(nodes, some).filter((id) => placedAt(nodes, id)), camera = page?.camera;
    if (shown || !batch.length || !camera) return;
    const box = batchBox(page.layer, nodes, batch), middle = new THREE.Vector3(...box.min).add(new THREE.Vector3(...box.max)).multiplyScalar(0.5);
    const seen = !god.open() && inView(camera, batch.map((id) => placedAt(nodes, id)!));
    page.flyToFound?.(middle, (w, eye) => { const to = freshView(w, box, eye, Math.tan((PAGE_LENS * Math.PI) / 360), camera.aspect); if (to) shown = true; return to; }, { seen, hold: god.open });
  };
  const t = setInterval(look, LOOK_MS);
  return () => clearInterval(t);
}
