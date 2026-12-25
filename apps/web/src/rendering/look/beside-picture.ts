// #9588: what the page's first picture does not show, drawn once behind its cover.
//
// The driver ends its work on a program in the first draw with it, a tenth to a third of a second each on a laptop, and for one kind of target at a
// time. Asking for a program ahead of time does not spare that, so on a first visit the page stood still whenever something came into view that had
// not been drawn yet: seconds in one piece when the camera turned round. So once the first picture is whole the cover stays a little longer, the page goes
// on drawing behind it, and in each of these frames a few things that are out of the picture are drawn along: by three itself, in what
// they wear, as they are always drawn, into the page's own target. They lie outside the picture, so not a pixel of it is another one.
import * as THREE from 'three';
import { kindOf } from './first-picture.ts';
import { lookWarn } from './material-hooks.ts';

/** So many things at most are tried in one frame, and so many programs newly asked for; and so long the page may work on their draws, ms. */
const TRIED = 80, NEW = 6, WORK_MS = 25;
/** Once the cover is gone: so few, so seldom. */
const LATE_TRIED = 4, LATE_MS = 100;
/** What stands farther away than this, metres, has its turn after the rest; and on either side what would be the longest stop goes first. */
const NEAR = 40;
/** One that three passes over for a reason of its own (nothing of it is to be drawn) is not tried for ever. */
const TRIES = 3;

type Tried = { keys: [THREE.Material, string][]; /** Its shadow's program is one that no shadow was drawn with yet; null: it is not, or it throws none. */ shade: string | null; batch: boolean; drawn: boolean; shaded: boolean; lacks: boolean };
export class BesidePicture {
  /** Something visible that is out of the picture was not drawn yet, when last looked at. */
  left = false;
  /** A shadow of one of them is to be drawn for the first time: the page draws the maps in the next frame. */
  shades = false;
  /** Drawn once: materials, by what makes three write another program for them. */
  private done = new WeakMap<THREE.Material, Set<string>>();
  private passed = new WeakMap<THREE.Object3D, number>(); private readonly shaded = new Set<string>();
  private readonly now = new Map<THREE.Object3D, Tried>();
  private broken = false; private lately = 0; private spent = 0; private since = 0; private had = 0;
  private readonly renderer: THREE.WebGLRenderer; private readonly scene: THREE.Scene;
  constructor(renderer: THREE.WebGLRenderer, scene: THREE.Scene) { this.renderer = renderer; this.scene = scene; }

  /** Before the page draws its scene, when all that hides things for this frame has done so. `end` must follow. `late`: the cover is gone. */
  begin(camera: THREE.Camera, late = false) {
    if (this.broken) return; try { this.choose(camera, late); } catch (e) { this.end(); this.broken = true; this.left = this.shades = false; lookWarn('beside', e); }
  }
  private choose(camera: THREE.Camera, late: boolean) {
    this.end(); const most = late ? LATE_TRIED : TRIED, now = performance.now(); if (late && now - this.lately < LATE_MS) return; this.lately = now; this.spent = 0; this.had = this.renderer.info.programs?.length ?? 0; if (this.scene.matrixWorldAutoUpdate) this.scene.updateMatrixWorld(); camera.updateMatrixWorld(); // one that came just now stands nowhere yet
    const { scene, done } = this, seen = new THREE.Frustum().setFromProjectionMatrix(new THREE.Matrix4().multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse), camera.coordinateSystem, camera.reversedDepth);
    const eye = new THREE.Vector3().setFromMatrixPosition(camera.matrixWorld), at = new THREE.Vector3(), out: { object: THREE.Object3D; keys: Tried['keys']; turn: number; away: number }[] = [];
    scene.traverseVisible((object) => {
      const { material, count, isSprite } = object as THREE.InstancedMesh & { isSprite?: boolean }; if (!material || count === 0 || !object.layers.test(camera.layers) || object.userData.shadowProxy) return;
      const kind = kindOf(object), keys = (Array.isArray(material) ? material : [material]).filter((m) => m?.visible).map((m): [THREE.Material, string] => [m, kind]);
      // in the picture: three draws it anyway, and the cover waits for that
      if (!object.frustumCulled || (isSprite ? seen.intersectsSprite(object as THREE.Sprite) : seen.intersectsObject(object))) { for (const [m, k] of keys) note(done, m, k); return; }
      if (keys.some(([m, k]) => !done.get(m)?.has(k))) { const away = at.setFromMatrixPosition(object.matrixWorld).distanceTo(eye); out.push({ object, keys, away, turn: (away > NEAR ? 2 : 0) + (keys.some(([m]) => (m as THREE.MeshStandardMaterial).isMeshStandardMaterial) ? 0 : 1) }); }
    });
    const chosen = new WeakMap<THREE.Material, Set<string>>(), throws = this.renderer.shadowMap.enabled; this.left = this.shades = false;
    for (const { object, keys } of out.sort((a, b) => a.turn - b.turn || a.away - b.away)) {
      if (keys.every(([m, k]) => done.get(m)?.has(k))) continue; // another like it is in the picture
      this.left = true; if (this.now.size >= most) break;
      if (keys.every(([m, k]) => chosen.get(m)?.has(k))) continue; // one of a kind is enough
      for (const [m, k] of keys) note(chosen, m, k);
      const b = object as THREE.BatchedMesh, batch = b.isBatchedMesh === true && b.perObjectFrustumCulled; if (batch) b.perObjectFrustumCulled = false;
      const shade = throws && !late && object.castShadow ? shadeOf(object, keys) : null, wants = shade !== null && !this.shaded.has(shade); this.shades ||= wants;
      object.frustumCulled = false; this.now.set(object, { keys, shade: wants ? shade : null, batch, drawn: false, shaded: false, lacks: false });
    }
  }
  /** As before, whatever happened in between. */
  end() {
    for (const [object, { keys, shade, batch, drawn, shaded, lacks }] of this.now) {
      object.frustumCulled = true; if (batch) (object as THREE.BatchedMesh).perObjectFrustumCulled = true;
      if (shaded && !lacks) this.shaded.add(shade!);
      if (!lacks && (!drawn || shade !== null && !shaded)) { const n = (this.passed.get(object) ?? 0) + 1; this.passed.set(object, n); if (n < TRIES) continue; }
      if (!lacks) for (const [m, k] of keys) note(this.done, m, k);
    }
    this.now.clear();
  }

  // first-picture.ts asks for each draw, in the picture or in a shadow
  has(o: THREE.Object3D): boolean { return this.now.has(o); }
  full(): boolean { if (this.spent >= WORK_MS || (this.renderer.info.programs?.length ?? 0) - this.had >= NEW) return true; this.since = performance.now(); return false; }
  drew(o: THREE.Object3D, shade: boolean) { if (!shade) this.spent += performance.now() - this.since; const t = this.now.get(o); if (t) if (!shade) t.drawn = true; else if (t.shade !== null) t.shaded = true; }
  lacks(o: THREE.Object3D) { this.spent += performance.now() - this.since; this.passes(o); }
  fails(o: THREE.Object3D, why: unknown) { this.passed.set(o, TRIES); const t = this.now.get(o); if (t) t.drawn = t.lacks = false; lookWarn('beside', why); }
  passes(o: THREE.Object3D) { const t = this.now.get(o); if (t) t.lacks = true; }
}
/** What makes three write another program for a shadow. */
const shadeOf = (o: THREE.Object3D, keys: Tried['keys']) => keys.map(([m, kind]) => { const { alphaTest, alphaMap, map } = m as THREE.MeshStandardMaterial; return [kind, o.customDepthMaterial?.uuid, alphaTest > 0, !!alphaMap, alphaTest > 0 && !!map, m.side].join(); }).join('|');
function note(all: WeakMap<THREE.Material, Set<string>>, m: THREE.Material, kind: string) { const had = all.get(m); if (had) had.add(kind); else all.set(m, new Set([kind])); }
