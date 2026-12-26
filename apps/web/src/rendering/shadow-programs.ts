// #11010: three asks for a shadow's program in the first draw that needs it, and holds the page until the driver has it. Behind the card only
// what throws a shadow near the first view is drawn; the first cut to another place then stood for 1.5 to 2.2 s at one program, the one for
// shapes seen from both sides (a power line, merged buildings). Nothing else asks for these: `compile` knows a thing's own materials only.
// So once the card is gone and the first figures stand (on a phone they come some 10 s after the card, and wait for programs of their own)
// they are asked for here, one after another, and the driver makes them beside the page.
import * as THREE from 'three';
import { whenMarked } from '../arrival-marks.ts';
import { kindOf } from './look/first-picture.ts';

type Program = { isReady?(): boolean };
/** So long after the card at most the figures are waited for: a world can be empty. Then the ones that come with the first. */
const FIGURES_MS = 20_000, OTHERS_MS = 2000, LOOK_MS = 500;
/** What comes into the scene later throws other shadows: looked again so long after the first time. */
const AGAIN_MS = [0, 3000, 10_000, 30_000];
/** So long at most one program is waited for before the next is asked for. */
const ONE_MS = 5000;
/** The side three draws into the map for each side of a material (WebGLShadowMap.js). */
const SIDE = { [THREE.FrontSide]: THREE.BackSide, [THREE.BackSide]: THREE.FrontSide, [THREE.DoubleSide]: THREE.DoubleSide } as Record<number, THREE.Side>;
type From = THREE.Material & { map?: THREE.Texture | null; alphaMap?: THREE.Texture | null; displacementMap?: THREE.Texture | null; displacementScale?: number; displacementBias?: number; wireframe?: boolean };

/** The material three draws this one's shadow with (getDepthMaterial in WebGLShadowMap.js), as far as its program goes. */
function shadowOf(m: From): THREE.MeshDepthMaterial {
  const d = new THREE.MeshDepthMaterial({ map: m.map ?? null, alphaMap: m.alphaMap ?? null, alphaTest: m.alphaToCoverage ? 0.5 : m.alphaTest, wireframe: !!m.wireframe, side: m.shadowSide ?? SIDE[m.side] });
  d.displacementMap = m.displacementMap ?? null; d.displacementScale = m.displacementScale ?? 1; d.displacementBias = m.displacementBias ?? 0; return d;
}
/** Things whose shadows are drawn with one program. */
const same = (o: THREE.Object3D, m: From) => [kindOf(o), m.shadowSide ?? SIDE[m.side], m.map?.channel ?? '-', m.alphaMap?.channel ?? '-', m.alphaToCoverage || m.alphaTest > 0 ? 1 : 0, m.displacementMap && m.displacementScale ? 1 : 0, m.wireframe ? 1 : 0].join();

export class ShadowPrograms {
  private readonly asked = new Map<string, THREE.Material>(); private on = true;
  private readonly renderer: THREE.WebGLRenderer; private readonly scene: THREE.Scene; private readonly camera: THREE.Camera;
  constructor(renderer: THREE.WebGLRenderer, scene: THREE.Scene, camera: THREE.Camera) { this.renderer = renderer; this.scene = scene; this.camera = camera; }

  /** Once the card is gone, and again as more comes. A browser that cannot tell whether a program is ready is left as it is. */
  async start(wait: (ms: number) => Promise<void> = (ms) => new Promise((r) => { setTimeout(r, ms); })) {
    if (!this.renderer.extensions.has('KHR_parallel_shader_compile')) return;
    await whenMarked('card-done');
    if (!this.figures()) { for (let ms = 0; this.on && ms < FIGURES_MS && !this.figures(); ms += LOOK_MS) await wait(LOOK_MS); await wait(OTHERS_MS); }
    let at = 0;
    for (const ms of AGAIN_MS) { if (ms > at) { await wait(ms - at); at = ms; } if (!this.on) return; await this.ask(wait); }
  }
  /** Does a body with bones stand in the scene? */
  private figures(): boolean { let one = false; this.scene.traverseVisible((o) => { one ||= (o as THREE.SkinnedMesh).isSkinnedMesh === true; }); return one; }
  /** Asks for what no shadow asked for yet, the most frequent first: after a cut most of what is seen is of such a make. */
  async ask(wait: (ms: number) => Promise<void>) {
    const { renderer, scene, camera, asked } = this, programs = renderer.info.programs as unknown as Program[] | null;
    const found = new Map<string, { o: THREE.Object3D; m: From; n: number }>(); let into: THREE.WebGLRenderTarget | null = null;
    scene.traverseVisible((o) => {
      const light = o as THREE.DirectionalLight; if (light.isDirectionalLight && light.castShadow) into ??= light.shadow.map as THREE.WebGLRenderTarget | null;
      const { material } = o as THREE.Mesh; if (!o.castShadow || !material || o.customDepthMaterial) return;
      for (const m of (Array.isArray(material) ? material : [material]) as From[]) { if (!m?.visible) continue; const key = same(o, m); if (asked.has(key)) continue; const had = found.get(key); if (had) had.n++; else found.set(key, { o, m, n: 1 }); }
    });
    if (!into || !programs) return;   // no shadow has been drawn yet
    for (const [key, { o, m }] of [...found].sort((a, b) => b[1].n - a[1].n)) {
      if (!this.on) return; const twin = shadowOf(m), had = programs.length; asked.set(key, twin);   // kept: without a material three throws a program away
      const was = renderer.getRenderTarget(), face = renderer.getActiveCubeFace(), level = renderer.getActiveMipmapLevel();
      // it alone, without what hangs on it, and for such a target as a shadow is drawn into
      try { renderer.setRenderTarget(into); renderer.compile(Object.create(o, { children: { value: [] }, material: { value: twin } }) as THREE.Object3D, camera, scene); } catch { /* linked when it is drawn */ } finally { renderer.setRenderTarget(was, face, level); }
      const news = programs.slice(had), until = performance.now() + ONE_MS;
      if (news.length) do await wait(16); while (this.on && performance.now() < until && news.some((p) => programs.includes(p) && p.isReady?.() === false));
    }
  }
  dispose() { this.on = false; for (const m of this.asked.values()) m.dispose(); this.asked.clear(); }
}
