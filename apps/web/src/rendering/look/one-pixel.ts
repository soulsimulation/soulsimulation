// TRIAL, #10212, not for main: `?onepixel=1`. Does one draw of one pixel, before there is a picture, save the later first draw with that program?
// Of the large programs that are ready before the first frame, every other one is drawn with once, into a target of the page's own kind: colour,
// depth and samples alike, with the thing's own shape, blending and sides. The others get the same draw with a small program, so that shapes and
// pictures are sent for both, and what is left between the two is what the driver does at the first draw. Then the first real draw of each is
// timed, the graphics process empty before it and waited for after it. Of the cover's own time such a visit says nothing: it waits all the time.
import * as THREE from 'three';
import { AsPage } from './as-page.ts';
import { kindOf } from './first-picture.ts';

type Program = { isReady?(): boolean; vertexShader: WebGLShader; fragmentShader: WebGLShader };
export type Made = { program: Program; object: THREE.Object3D; material: THREE.Material };
type Row = { group: 'early' | 'other' | 'late'; name: string; chars: number; before: number; real: number };
const LARGE = 80_000, EACH = 10, A_TURN = 2, NOTHING = () => {};

export function onePixel(renderer: THREE.WebGLRenderer, scene: THREE.Scene) {
  if (typeof location === 'undefined' || new URLSearchParams(location.search).get('onepixel') !== '1') return null;
  const gl = renderer.getContext() as WebGL2RenderingContext, page = new AsPage(16), small = new THREE.MeshBasicMaterial(), rows = new Map<Program, Row>(), seen = new Set<string>(), done = new WeakSet<Program>();
  const of = (m: THREE.Material) => (renderer as unknown as { properties: { get(m: object): { currentProgram?: Program } } }).properties.get(m).currentProgram;
  const charsOf = (p: Program) => { try { return (gl.getShaderSource(p.vertexShader)?.length ?? 0) + (gl.getShaderSource(p.fragmentShader)?.length ?? 0); } catch { return 0; } };
  const timed = (work: () => void) => { gl.finish(); const from = performance.now(); work(); gl.finish(); return performance.now() - from; };

  /** One pixel of the thing with this material, in the light of the page's scene. Nothing is written to the thing but the matrices three works out in every draw. */
  const pixel = ({ object, material }: Made, camera: THREE.Camera, wear: THREE.Material) => {
    const own = <T extends object>(o: T, more: Record<string, unknown>): T => Object.create(o, Object.fromEntries(Object.entries({ children: [], ...more }).map(([k, value]) => [k, { value, writable: true }]))) as T;
    const lights: THREE.Object3D[] = []; scene.traverseVisible((o) => { if ((o as THREE.Light).isLight && o.layers.test(camera.layers)) lights.push(own(o, {})); });
    const thing = own(object, { material: wear, visible: true, frustumCulled: false, layers: camera.layers, onBeforeRender: NOTHING, onAfterRender: NOTHING, ...((object as THREE.InstancedMesh).isInstancedMesh ? { count: 1 } : {}) });
    const alone = own(scene, { children: [...lights, thing], matrixWorldAutoUpdate: false, background: null, overrideMaterial: null, onBeforeRender: NOTHING, onAfterRender: NOTHING });
    const { geometry } = object as THREE.Mesh, { start, count } = geometry.drawRange, { shadowMap, sortObjects, autoClear } = renderer, { autoUpdate, needsUpdate } = shadowMap, was = renderer.getRenderTarget(), face = renderer.getActiveCubeFace(), level = renderer.getActiveMipmapLevel();
    try {
      for (const t of Object.values(material)) if ((t as THREE.Texture | null)?.isTexture && (t as THREE.Texture).version > 0 && (t as THREE.Texture).image) renderer.initTexture(t as THREE.Texture);
      geometry.setDrawRange(start, 3); shadowMap.autoUpdate = shadowMap.needsUpdate = false; renderer.sortObjects = false; renderer.autoClear = true; // sorting would ask three for the size of a shape still being built, for good
      renderer.setRenderTarget(page.target(renderer, scene, 1, 1)); renderer.render(alone, camera);
    } finally { geometry.setDrawRange(start, count); Object.assign(shadowMap, { autoUpdate, needsUpdate }); Object.assign(renderer, { sortObjects, autoClear }); renderer.setRenderTarget(was, face, level); }
  };

  let turn = 0;
  const draw = renderer.renderBufferDirect;
  renderer.renderBufferDirect = (camera, whose, geometry, material, object, group) => {
    const plain = () => draw.call(renderer, camera, whose, geometry, material, object, group), to = renderer.getRenderTarget(), key = material.uuid + kindOf(object);
    // the page's own picture only: not a pixel from here, not a shadow, not the ground from above or a mirror
    if (whose !== scene || !to || to.width < 300 || seen.has(key)) { plain(); return; }
    const { calls } = renderer.info.render, ms = timed(plain), p = of(material); if (renderer.info.render.calls === calls || !p) return; // left out: its program is not ready
    seen.add(key); if (done.has(p)) return; done.add(p);
    const row = rows.get(p); if (row) { row.real = ms; return; }
    const chars = charsOf(p); if (chars > LARGE) rows.set(p, { group: 'late', name: material.name, chars, before: 0, real: ms });
  };
  return {
    /** Programs asked for ahead that are ready now: a few of them get their pixel. Gives back the ones that wait for the next turn. */
    turn(made: Made[], camera: THREE.Camera): Made[] {
      let left = A_TURN; const rest: Made[] = [];
      for (const m of made) {
        if (m.program.isReady?.() === false) { rest.push(m); continue; } if (turn >= 2 * EACH) continue; if (left <= 0) { rest.push(m); continue; }
        const chars = charsOf(m.program); if (chars <= LARGE) continue;
        const group = turn++ % 2 ? 'other' : 'early', { length } = renderer.info.programs ?? []; left--;
        let before = NaN; try { before = timed(() => pixel(m, camera, group === 'early' ? m.material : small)); } catch (e) { console.warn(`look: one pixel failed ${m.material.name || m.object.name}: ${String(e).slice(0, 120)}`); }
        const same = of(m.material) === m.program, more = (renderer.info.programs?.length ?? 0) - length;
        if (group === 'early' && (!same || more)) console.warn(`look: one pixel made another program: ${m.material.name || m.object.name}, ${more} more`);
        rows.set(m.program, { group, name: m.material.name || m.object.name, chars, before, real: NaN });
      }
      return rest;
    },
    /** The first picture is whole. */
    tell() {
      renderer.renderBufferDirect = draw; page.dispose(); small.dispose(); const all = [...rows.values()]; (globalThis as { __onePixel?: unknown }).__onePixel = all;
      const mid = (v: number[]) => { const s = v.filter(Number.isFinite).sort((a, b) => a - b); return s.length ? `${s[s.length >> 1].toFixed(0)} (${s[0].toFixed(0)}-${s[s.length - 1].toFixed(0)}, ${s.length})` : 'none'; };
      for (const g of ['early', 'other', 'late'] as const) { const r = all.filter((x) => x.group === g); console.warn(`look: one pixel, ${g} ${r.length}: first real draw ms ${mid(r.map((x) => x.real))}; the pixel before ${g === 'late' ? '-' : mid(r.map((x) => x.before))}`); }
      for (const r of all) console.warn(`look: one pixel . ${r.group} ${r.chars} ${r.name.slice(0, 40)} pixel ${r.before.toFixed(1)} real ${r.real.toFixed(1)}`);
    },
  };
}
