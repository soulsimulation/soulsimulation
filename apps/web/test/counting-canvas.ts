// For tests of what the page asks of the graphics driver, and when it waits for it.
import * as THREE from 'three';

/** three's own renderer over a canvas that only keeps count: programs linked, how often the page was held for one that was not ready, draws. */
export function canvas() {
  const seen = { linked: 0, held: 0, drawn: 0, ready: false, askedGone: 0 }, ready = new WeakSet<object>(), gone = new WeakSet<object>(), PARALLEL = { COMPLETION_STATUS_KHR: 0x91b1 };
  const known: Record<string, unknown> = {
    getContextAttributes: () => ({ alpha: true, depth: true }), getExtension: (name: string) => name === 'KHR_parallel_shader_compile' ? PARALLEL : name === 'EXT_color_buffer_float' ? {} : null, getInternalformatParameter: () => new Int32Array([4]), isContextLost: () => false,
    getParameter: (what: number) => what === 0x1f02 ? 'WebGL 2.0' : what === 0x8b8c ? 'WebGL GLSL ES 3.00' : what === 0x0c10 || what === 0x0ba2 ? new Int32Array(4) : 16,
    getShaderPrecisionFormat: () => ({ precision: 23, rangeMin: 127, rangeMax: 127 }), getShaderInfoLog: () => '', getProgramInfoLog: () => '', getError: () => 0, checkFramebufferStatus: () => 0x8cd5,
    linkProgram: () => { seen.linked++; }, getAttribLocation: () => 0,
    deleteProgram: (p: object) => { gone.add(p); },
    getProgramParameter: (p: object, what: number) => { if (gone.has(p)) { seen.askedGone++; return null; } if (what === 0x91b1) { if (seen.ready) ready.add(p); return ready.has(p); } if (what === 0x8b82) { if (!ready.has(p) && !seen.ready) seen.held++; ready.add(p); return true; } return 0; },
    drawElements: () => { seen.drawn++; }, drawArrays: () => { seen.drawn++; }, drawElementsInstanced: () => { seen.drawn++; },
  };
  const gl = new Proxy(known, { get: (all, k: string) => k in all ? all[k] : k in GL ? GL[k as keyof typeof GL] : /^[A-Z]/.test(k) ? 0 : /^create/.test(k) ? () => ({}) : () => null, has: () => true });
  const dom = { width: 64, height: 64, style: {}, addEventListener() {}, removeEventListener() {}, getContext: () => gl };
  return { seen, renderer: new THREE.WebGLRenderer({ canvas: dom as unknown as HTMLCanvasElement, context: gl as unknown as WebGL2RenderingContext }) };
}
const GL = { VERSION: 0x1f02, SHADING_LANGUAGE_VERSION: 0x8b8c, SCISSOR_BOX: 0x0c10, VIEWPORT: 0x0ba2, LINK_STATUS: 0x8b82, FRAMEBUFFER_COMPLETE: 0x8cd5, ACTIVE_UNIFORMS: 0x8b86, ACTIVE_ATTRIBUTES: 0x8b89, TRIANGLES: 4 };
/** Three things of three makes, one of them seen through and drawn from both sides, in a sun that casts shadows. */
export function world() {
  const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(50, 1, 0.1, 100), sun = new THREE.DirectionalLight(); camera.position.z = 5; sun.position.set(1, 3, 2); sun.castShadow = true; scene.add(sun, sun.target);
  const pane = new THREE.MeshStandardMaterial({ transparent: true, side: THREE.DoubleSide }); pane.forceSinglePass = false;
  for (const m of [new THREE.MeshStandardMaterial(), new THREE.MeshLambertMaterial(), pane]) { const o = new THREE.Mesh(new THREE.BoxGeometry(), m); o.castShadow = o.receiveShadow = true; scene.add(o); }
  return { scene, camera };
}
