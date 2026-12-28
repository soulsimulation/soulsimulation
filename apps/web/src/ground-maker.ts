// Draws a world's ground with other heights than it was drawn with: a creator shaped it, or the page looks back in time. Only
// the squares of 256 m with other tiles are made again, a few ms a frame, beside the old ones; then the picture and the
// heights that the camera and the things ask for change in one frame. What lies on the ground there follows, one thing a step.
// WorldEntityLayer loads this with the first such change and calls `step` in each frame.
import type * as THREE from 'three';
import { TILE_M, Terrain } from '@souls/ground';
import type { Entity, WorldModel } from '@souls/world-compiler';
import type { Colourer, FarGround } from './FarGround.ts';
import { COLOURS_LATE_MS, landOfTiles } from './ground-size.ts';
import { differs, streamed } from './v2-engine/ground-versions.ts';
import { groundTime, type Heights } from './v2-engine/ground-time.ts';
import { fixTerrain } from './v2-engine/source/scene-offer.ts';

type Rect = [number, number, number, number];
/** What this uses of the entity layer. */
export type GroundHost = {
  model: WorldModel | null; far: FarGround | null; sectors: ReadonlyMap<string, THREE.Mesh>; coarse: Set<string>; groundShown: Heights | null; groundNext: Terrain | null;
  readonly groundChanges: { count: number }; groundWork: { key: string } | null; drawn: { get(id: string): { world?: boolean } | undefined }; readonly cover: unknown; readonly sites: { refreshAll(ground?: boolean): void };
  tileRange(land?: readonly number[]): Rect; farColours(): Colourer; placeSector(key: string, mesh: THREE.Mesh): void; dropSector(key: string): void; dropGroundWork(): void; dropParts(at?: 'parts' | 'streamParts'): void; buildHorizon(): void;
  rebuildWater(): boolean; rebuildTerrain(): void;
  draw(e: Entity, ease: boolean, force?: boolean): void; reaches(e: Entity, tiles: Set<string>): boolean;
  squareSteps(key: string, terrain: Terrain, coloured: () => void): Generator<void, THREE.Mesh>; giveBack(mesh: THREE.Mesh): void;
};
const SQUARE_TILES = 4, STEP_MS = 4, LISTED = 64;

export class GroundMaker {
  private job: { to: Heights; steps: Generator<void>; again: boolean } | null = null;
  /** Waits for a worker's colours: nothing more to do in this frame. */
  private waits = false;
  /** Tiles whose far form, or what lies on them, may still be of another ground: work that was given up leaves them here. */
  private readonly owed = new Set<string>();
  private readonly list: { n: number; rect: Rect }[] = [];
  private readonly host: GroundHost;
  constructor(host: GroundHost) { this.host = host; }
  get busy(): boolean { return !!this.job; }
  /** The ground comes otherwise from now on (WorldEntityLayer `groundOver`): what was being made is given up. */
  drop(): void { this.job?.steps.return(undefined); this.job = null; this.owed.clear(); }

  /** Towards the ground of a moment (µs; null: the present), for a few ms. Where it is not known, the one being made or shown stays. */
  step(us: number | null): void {
    const { named } = groundTime; if (named) { groundTime.named = null; streamed(named); }
    const { host } = this, to = (us === null ? groundTime.now : groundTime.past?.at(us)) ?? this.job?.to ?? host.groundShown!;
    // another moment meanwhile: the work is given up for it, but not twice running (edits faster than it takes would never show)
    if (this.job?.to !== to && !this.job?.again) {
      if (!this.job && to === host.groundShown) return;
      const again = !!this.job; this.job?.steps.return(undefined); this.job = { to, steps: this.steps(to), again };
    }
    const until = performance.now() + STEP_MS;
    do if (this.job!.steps.next().done) { this.job = null; return; } while (performance.now() < until && !this.waits);
  }
  /** Where the ground shown has changed since then; null when the list no longer reaches back that far. */
  changedSince(since: number): Rect | null {
    const { list } = this; if (since > this.host.groundChanges.count || !list.length || list[0].n > since + 1) return null;
    return list.filter((c) => c.n > since).map((c) => c.rect).reduce(around);
  }
  private *steps(to: Heights): Generator<void> {
    const { host, owed } = this, m = host.model!;
    // the land is as large as its tiles: a creator made it larger, or the page looks back to when it was not yet
    const has = landOfTiles(to.keys(), to === groundTime.now ? groundTime.bounds : null), land = has && String(m.ground().extent) !== String(has) ? has : null;
    const ground = land ? { ...m.ground(), extent: land } : m.ground(), range = host.tileRange(ground.extent), [tx0, tz0, tx1, tz1] = land ? around(host.tileRange(), range) : range;
    const inside = (k: string) => { const [x, z] = k.split(',').map((v) => Number(v) * SQUARE_TILES); return x <= range[2] && x + SQUARE_TILES > range[0] && z <= range[3] && z + SQUARE_TILES > range[1]; };
    for (const [k] of differs(host.groundShown!, to)) owed.add(k);
    for (const k of owed) { const [x, z] = k.split(',').map(Number); if (x < tx0 || x > tx1 || z < tz0 || z > tz1) owed.delete(k); }
    if (!owed.size && !land) { host.groundShown = to; return; }
    const tiles = new Set(owed), at = [...tiles].map((k) => k.split(',').map(Number)), next = new Terrain(ground), made: { key: string; mesh: THREE.Mesh }[] = [], coloured = new Set<string>();
    fixTerrain(next, to); let placed = false, late = 0;
    try {
      host.groundNext = next;
      if (host.far && !land) yield* host.far.lay(host.farColours(), tiles);   // the far form before the rest: it says how deep a square's skirt goes
      const keys = new Set(at.map((t) => t.map((v) => Math.floor(v / SQUARE_TILES)).join(',')));
      for (;;) { // also a square that is drawn for the first time meanwhile, on the old ground
        const key = [...keys].find((k) => inside(k) && (host.sectors.has(k) || land && !host.far && !host.coarse.has(k)) && !made.some((w) => w.key === k));
        if (key) { made.push({ key, mesh: yield* host.squareSteps(key, next, () => { coloured.add(key); }) }); yield; continue; }
        const left = made.filter((w) => !coloured.has(w.key)); if (!left.length) break;
        // no answer in time: the colours they have; the finer ones may still come
        if (performance.now() > (late ||= performance.now() + COLOURS_LATE_MS)) for (const w of left) (w.mesh.userData.finish as () => void)();
        else { this.waits = true; yield; this.waits = false; }
      }
      if (land) { ground.waters = m.ground().waters; (m.constants as { extent: number }).extent = Math.max(land[2] - land[0], land[3] - land[1]); }
      m.terrain = next; host.groundShown = to; placed = true;
      if (land) for (const k of [...host.sectors.keys()]) if (!inside(k)) host.dropSector(k);
      for (const w of made) if (host.sectors.has(w.key) || land && !host.far) { host.placeSector(w.key, w.mesh); host.coarse.delete(w.key); } else host.giveBack(w.mesh);
      if (host.groundWork && keys.has(host.groundWork.key)) host.dropGroundWork();
      host.dropParts(); host.dropParts('streamParts');   // begun on the old land: anew on this one (#10723)
      if (land && host.far) host.rebuildTerrain(); // seen from afar, it has another number of squares: made anew, in one go
    } finally { this.waits = false; host.groundNext = null; if (!placed) for (const w of made) host.giveBack(w.mesh); }
    if (at.length) { // other bounds alone (back from a moment whose tiles were those of now) change no height
      const rect = at.map(([x, z]): Rect => [x * TILE_M, z * TILE_M, (x + 1) * TILE_M, (z + 1) * TILE_M]).reduce(around);
      this.list.push({ n: ++host.groundChanges.count, rect }); if (this.list.length > LISTED) this.list.shift();
      dealAgain(host.cover, rect);
    }
    yield;
    // what is laid on the ground (roads, painted ground, scrub), one a step; a thing with a place of its own has its height in it
    for (const e of [...m.entities.values()]) if (host.drawn.get(e.id)?.world && m.entities.get(e.id) === e && host.reaches(e, tiles)) { host.draw(e, false, true); yield; }
    if (land || at.some(([x, z]) => x === tx0 || x === tx1 || z === tz0 || z === tz1)) host.buildHorizon();
    if (land) host.rebuildWater();
    host.sites.refreshAll(true); owed.clear();
  }
}
const around = (a: Rect, b: Rect): Rect => [Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.max(a[2], b[2]), Math.max(a[3], b[3])];
/** The grass in a rectangle is dealt again, a few cells a frame; what stood there stays till then (gen-mesh/ground-cover.ts). */
function dealAgain(cover: unknown, [x0, z0, x1, z1]: Rect): void {
  const c = cover as { cells: Map<string, { gen: number }>; dirty: boolean }, side = 8;
  for (const [key, cell] of c.cells) { const [i, j] = key.split(',').map(Number); if (i * side <= x1 && (i + 1) * side >= x0 && j * side <= z1 && (j + 1) * side >= z0) cell.gen = -1; }
  c.dirty = true;
}
