// What things give off (given-off.ts) is drawn by a part of its own: most worlds have nothing that steams, smokes or drips.
// The entity layer holds this stand-in. It keeps what is put before the drawing is here, loads it at the first such thing,
// and from then on passes everything on. A still waits for it. If it does not come, the page goes on without it and asks again.
import type * as THREE from 'three';
import { settlesWith } from '../gen-mesh/gltf-assets.ts';
import { loadAlone } from '../start/quietly.ts';
import { partFor, type SpotOnPart } from './given-off-part.ts';
import type { GivenOffLayer, GivesOffDef } from './given-off.ts';

type Put = [def: GivesOffDef, state: Record<string, unknown> | undefined, obj: () => THREE.Object3D | null, built: THREE.Object3D | undefined, as: string, part: SpotOnPart[]];

/** So long after it did not come it is asked for again, if something still waits. */
const AGAIN_MS = 30_000;

export class LateGivenOff {
  /** Settled once the drawing is here, or did not come (for tests and tools). */
  ready: Promise<void> | null = null;
  private layer: GivenOffLayer | null = null; private waiting = new Map<string, Put>(); private disposed = false; private notBefore = 0;
  private into: THREE.Object3D; private options: ConstructorParameters<typeof GivenOffLayer>[0];
  /** `into`: what the one draw stands in once it is here. */
  constructor(into: THREE.Object3D, options: ConstructorParameters<typeof GivenOffLayer>[0]) { this.into = into; this.options = options; }

  private load() {
    if (this.ready || performance.now() < this.notBefore) return;
    this.ready = loadAlone(() => import('./given-off.ts')).then(({ GivenOffLayer }) => {
      if (this.disposed) return;
      const layer = this.layer = new GivenOffLayer(this.options); this.into.add(layer.points);
      // one that can't be drawn takes none of the others with it
      for (const [id, p] of this.waiting) try { layer.put(id, ...p); } catch (e) { console.warn(`what ${id} gives off is not drawn`, e); }
      this.waiting.clear();
    }).catch(() => { this.ready = null; this.notBefore = performance.now() + AGAIN_MS; });
    settlesWith(this.ready);
  }
  put(id: string, def: GivesOffDef, state: Record<string, unknown> | undefined, obj: () => THREE.Object3D | null, built?: THREE.Object3D, as = id) {
    if (this.layer) { this.layer.put(id, def, state, obj, built, as); return; }
    const rows = def.gives_off?.rows ?? []; if (!rows.length) { this.drop(id); return; }
    // a part may have turned by the time the drawing is here: where the spot sits on it is measured now
    this.waiting.set(id, [def, { ...state }, obj, built, as, rows.map((r) => partFor(r, built))]); this.load();
  }
  drop(id: string) { this.waiting.delete(id); this.layer?.drop(id); }
  step() { if (this.layer) this.layer.step(); else if (this.waiting.size) this.load(); }
  dispose() { this.disposed = true; this.waiting.clear(); this.layer?.dispose(); }
}
