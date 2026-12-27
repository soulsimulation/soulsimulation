// #11506: small pictures of the kinds Build offers, drawn by the page itself: a kind's own look (what a thing of it is drawn
// by in a hand, held-kind.ts, or else its entry's record, creator-kinds.ts `kindDef`), once, off screen, with the world's own
// renderer. Nothing is stored anywhere and nothing is asked of a server, but for a kind drawn by a model: its file, the same
// one a placed thing needs. A creator's own kind is drawn like any other. This code comes when Place is first open.
//
// A kind's meshes are laid together into one plain mesh of coloured faces (`bake`), so every picture is drawn by the same
// three small programs, and none of the world's geometry or materials is touched. The work goes in steps while the page is
// idle, each a few milliseconds; the finished pixels come back without waiting for the graphics card.
import * as THREE from 'three';
import type { Entity, StoredDef, WorldModel } from '@souls/world-compiler';
import { GENERATORS } from '@souls/generators';
import { meshFor, type MeshCtx } from '../gen-mesh/index.ts';
import { MaterialLib } from '../gen-mesh/materials.ts';
import { prefetchBuilding } from '../gen-mesh/building.mesh.ts';
import { paletteTint } from '../gen-mesh/vocab-look.ts';
import { assetUrl, instantiate, loadAsset } from '../gen-mesh/gltf-assets.ts';
import { heldKindOf, isBox } from '../v2-engine/held-kind.ts';
import { kindDef } from '../v2-engine/creator-kinds.ts';
import { kindEntry } from '../v2-engine/kind-entries.ts';

/** A picture's side, pixels: twice a tile's, for a sharp screen. */
export const SIDE = 128;
/** A step of the work ends after this long (ms), and the next waits for the page's next idle moment. */
const STEP_MS = 3;
/** A model's file up to this size is fetched as soon as its tile is in view; a larger one, or one that does not say, once the tile has rested there. */
export const LIGHT_BYTES = 3e6;
export const RESTS_MS = 1000;
/** How many pictures out of view are kept: on a phone none but those around the view (`want`). */
export const SPARE = 200;

/** What a tile shows: its picture; or none (the kind's name stands there); `bytes`: its model is this large, and not fetched yet. */
export type Picture = { url?: string; none?: true; bytes?: number };
type Look = { def: StoredDef; state: Record<string, boolean | number | string> };

/** What `kind` is drawn by; null: it has no look of its own (a box of its size says less than its name). */
export function lookOf(kind: string, entries: readonly unknown[] | null = null): Look | null {
  const held = heldKindOf({ id: 'picture', kind, parent: null, slot: null, pos: [0, 0, 0], rot: [2 ** 30, 0, 0, 0] });
  if (held && !isBox(held.def) && held.def.make.kind !== 'parts') return { def: held.def, state: held.state };
  const plain = kind.split('@')[0]!, own = entries?.find((e) => (e as { kind?: unknown } | null)?.kind === plain), bytes = own ? new TextEncoder().encode(JSON.stringify(own)) : kindEntry(plain);
  const d = bytes && kindDef(kind, bytes);
  return d && !isBox(d.def) && d.def.make.kind !== 'parts' ? { def: d.def, state: {} } : null;
}

/** What a builder reads of a thing of this look that stands nowhere. */
function contextOf({ def, state }: Look, model: WorldModel, materials: MaterialLib): MeshCtx {
  const gen = def.make.kind === 'gen' ? GENERATORS[def.make.gen] : undefined, params: MeshCtx['params'] = {};
  for (const [k, f] of Object.entries({ ...(gen?.params ?? {}), ...def.params })) { const v = (f as { default?: MeshCtx['params'][string] }).default; if (v !== undefined) params[k] = v; }
  return { canonicalContext: true, preview: true, def, entity: { id: 'picture', def: def.ref, in: { parent: 'world' }, state } as Entity, params, args: def.make.kind === 'gen' ? def.make.args ?? {} : {},
    baked: model.bake(def, {}, 0), model, materials, tint: paletteTint(def, params, state) };
}
/** The thing itself, as the page builds it to stand in the world, in steps where its builder has them; null: nothing to draw. */
export function* build(look: Look, model: WorldModel, materials: MaterialLib): Generator<void, THREE.Object3D | null> {
  const builder = meshFor(look.def); if (!builder) return null;
  const ctx = contextOf(look, model, materials); yield;
  return builder.buildSteps ? yield* builder.buildSteps(ctx) : builder.build(ctx);
}

/** The faces of a thing as plain meshes of our own: `solid` and `clear` by their colours, `mapped` one for each image. */
export type Baked = { solid: THREE.BufferGeometry | null; clear: THREE.BufferGeometry | null; mapped: { geometry: THREE.BufferGeometry; map: THREE.Texture }[]; box: THREE.Box3 };
type Soup = { p: number[]; n: number[]; c: number[]; uv: number[] };
const soup = (): Soup => ({ p: [], n: [], c: [], uv: [] });
const geometryOf = (s: Soup, map = false): THREE.BufferGeometry | null => {
  if (!s.p.length) return null;
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.Float32BufferAttribute(s.p, 3)); g.setAttribute('normal', new THREE.Float32BufferAttribute(s.n, 3)); g.setAttribute('color', new THREE.Float32BufferAttribute(s.c, 4));
  if (map) g.setAttribute('uv', new THREE.Float32BufferAttribute(s.uv, 2));
  return g;
};
/** What is drawn of a mesh on the page and not here: smoke, a shadow's stand-in, what is hidden. */
const unseen = (mesh: THREE.Object3D, root: THREE.Object3D) => {
  if (mesh.userData.shadowProxy) return true;
  for (let o: THREE.Object3D | null = mesh; o; o = o.parent) { if (!o.visible || ['steam', 'smoke'].includes(String(o.userData.role))) return true; if (o === root) break; }
  return false;
};
/** Lays the faces of `root` together, in steps of some thousand corners. */
export function* bake(root: THREE.Object3D): Generator<void, Baked> {
  root.updateMatrixWorld(true);
  const solid = soup(), clear = soup(), byMap = new Map<THREE.Texture, Soup>(), box = new THREE.Box3(), meshes: THREE.Mesh[] = [];
  root.traverse((o) => { const m = o as THREE.Mesh; if (m.isMesh && m.geometry?.attributes.position && !unseen(m, root)) meshes.push(m); });
  const at = new THREE.Matrix4(), one = new THREE.Matrix4(), turn = new THREE.Matrix3(), v = new THREE.Vector3(), a = new THREE.Vector3(), b = new THREE.Vector3(), tint = new THREE.Color(), own = new THREE.Color();
  let since = 0;
  for (const mesh of meshes) {
    const g = mesh.geometry, P = g.attributes.position!, N = g.attributes.normal, C = g.attributes.color, U = g.attributes.uv, index = g.index, many = (mesh as THREE.InstancedMesh).isInstancedMesh ? mesh as THREE.InstancedMesh : null;
    const materials = [mesh.material].flat() as THREE.MeshStandardMaterial[], whole = { start: 0, count: Math.min(index?.count ?? P.count, g.drawRange.count) + g.drawRange.start, materialIndex: 0 };
    whole.start = g.drawRange.start;
    const groups = Array.isArray(mesh.material) && g.groups.length ? g.groups : [{ ...whole, count: Math.min(whole.count, index?.count ?? P.count) - whole.start }];
    for (const group of groups) {
      const m = materials[group.materialIndex ?? 0]; if (!m || !m.visible || !m.colorWrite || (m.transparent && m.opacity <= 0.02)) continue;
      const map = U && m.map?.image ? m.map : null, alpha = m.transparent ? m.opacity : 1, glow = m.emissive && !m.emissiveMap ? Math.min(m.emissiveIntensity ?? 0, 1) * 0.7 : 0;
      let to = alpha < 0.98 ? clear : solid; if (map) { to = byMap.get(map) ?? soup(); byMap.set(map, to); }
      for (let i = 0; i < (many?.count ?? 1); i++) {
        at.copy(mesh.matrixWorld); if (many) { many.getMatrixAt(i, one); at.multiply(one); }
        turn.getNormalMatrix(at); tint.copy(m.color ?? own.set('#fff')); if (many?.instanceColor) { many.getColorAt(i, own); tint.multiply(own); }
        if (glow) tint.r += m.emissive.r * glow, tint.g += m.emissive.g * glow, tint.b += m.emissive.b * glow;
        for (let k = group.start; k + 2 < group.start + group.count; k += 3) {
          const three = [0, 1, 2].map((q) => index ? index.getX(k + q) : k + q), first = to.p.length;
          for (const q of three) {
            mesh.getVertexPosition(q, v).applyMatrix4(at); to.p.push(v.x, v.y, v.z); box.expandByPoint(v);
            if (N) { v.fromBufferAttribute(N, q).applyMatrix3(turn).normalize(); to.n.push(v.x, v.y, v.z); }
            if (C && m.vertexColors) to.c.push(tint.r * C.getX(q), tint.g * C.getY(q), tint.b * C.getZ(q), alpha); else to.c.push(tint.r, tint.g, tint.b, alpha);
            if (map) { map.updateMatrix(); const u = U!.getX(q), w = U!.getY(q), e = map.matrix.elements; to.uv.push(e[0]! * u + e[3]! * w + e[6]!, e[1]! * u + e[4]! * w + e[7]!); }
          }
          if (!N) { // flat faces
            v.fromArray(to.p, first); a.fromArray(to.p, first + 3).sub(v); b.fromArray(to.p, first + 6).sub(v); a.cross(b).normalize();
            for (let q = 0; q < 3; q++) to.n.push(a.x, a.y, a.z);
          }
          if ((since += 3) >= 1500) { since = 0; yield; }
        }
      }
    }
  }
  return { solid: geometryOf(solid), clear: geometryOf(clear), mapped: [...byMap].map(([map, s]) => ({ map, geometry: geometryOf(s, true)! })), box };
}

/** Looks at `box` from its front, a little from the right and from above (a flat thing from higher up), all of it in the picture. */
export function aim(camera: THREE.PerspectiveCamera, box: THREE.Box3): void {
  const at = box.getCenter(new THREE.Vector3()), size = box.getSize(new THREE.Vector3()), flat = size.y < 0.15 * Math.max(size.x, size.z);
  camera.up.set(0, 1, 0); camera.position.copy(at).add(new THREE.Vector3(0.5, flat ? 1.1 : 0.45, 1).normalize()); camera.lookAt(at); camera.updateMatrixWorld();
  const seen = camera.matrixWorld.clone().setPosition(0, 0, 0).invert(), tan = Math.tan(camera.fov * Math.PI / 360) * 0.94, p = new THREE.Vector3(); let far = 0.01;
  for (const x of [-1, 1]) for (const y of [-1, 1]) for (const z of [-1, 1]) { p.set(x * size.x / 2, y * size.y / 2, z * size.z / 2).applyMatrix4(seen); far = Math.max(far, p.z + Math.max(Math.abs(p.x), Math.abs(p.y)) / tan); }
  camera.position.sub(at).normalize().multiplyScalar(far).add(at); camera.near = Math.max(far - size.length(), far / 100); camera.far = far + size.length(); camera.updateProjectionMatrix(); camera.updateMatrixWorld();
}

type Renderer = Pick<THREE.WebGLRenderer, 'getRenderTarget' | 'setRenderTarget' | 'getViewport' | 'setViewport' | 'getScissor' | 'setScissor' | 'getScissorTest' | 'setScissorTest' | 'getClearColor' | 'getClearAlpha' | 'setClearColor' | 'autoClear' | 'render' | 'compileAsync' | 'readRenderTargetPixelsAsync'>;
/** The one small scene every picture is drawn in. */
export class Studio {
  private readonly target = new THREE.WebGLRenderTarget(SIDE, SIDE, { depthBuffer: true, samples: 4 });
  private readonly scene = new THREE.Scene();
  private readonly camera = new THREE.PerspectiveCamera(24, 1, 0.01, 100);
  private readonly solid = new THREE.MeshLambertMaterial({ vertexColors: true, side: THREE.DoubleSide });
  private readonly clear = new THREE.MeshLambertMaterial({ vertexColors: true, side: THREE.DoubleSide, transparent: true, depthWrite: false });
  private readonly maps = new Map<THREE.Texture, THREE.MeshLambertMaterial>();
  private ready: Promise<unknown> | null = null;
  private readonly renderer: Renderer;
  constructor(renderer: Renderer) {
    this.renderer = renderer; this.target.texture.colorSpace = THREE.SRGBColorSpace;
    const sun = new THREE.DirectionalLight(0xffffff, 2.2); sun.position.set(-1.2, 3, 2.4); this.scene.add(new THREE.HemisphereLight(0xffffff, 0xb9ab98, 2.1), sun);
  }
  private mapped(map: THREE.Texture) { return new THREE.MeshLambertMaterial({ map, vertexColors: true, side: THREE.DoubleSide, alphaTest: 0.3 }); }
  /** The three programs, made beside the page's own work before the first picture. */
  warm(): Promise<unknown> {
    if (this.ready) return this.ready;
    const g = new THREE.BufferGeometry(), dot = new THREE.DataTexture(new Uint8Array([255, 255, 255, 255]), 1, 1), some = new THREE.Group(), last = this.mapped(dot); dot.needsUpdate = true; dot.colorSpace = THREE.SRGBColorSpace;
    for (const [name, size] of [['position', 3], ['normal', 3], ['color', 4], ['uv', 2]] as const) g.setAttribute(name, new THREE.Float32BufferAttribute(new Array(3 * size).fill(0), size));
    for (const m of [this.solid, this.clear, last]) some.add(new THREE.Mesh(g, m));
    this.scene.add(some);
    const compiled = this.within(() => this.renderer.compileAsync(this.scene, this.camera)); this.scene.remove(some);
    return this.ready = compiled.finally(() => { g.dispose(); dot.dispose(); last.dispose(); });
  }
  private within<T>(go: () => T): T {
    const r = this.renderer, target = r.getRenderTarget(), viewport = r.getViewport(new THREE.Vector4()), scissor = r.getScissor(new THREE.Vector4()), test = r.getScissorTest(), colour = r.getClearColor(new THREE.Color()), alpha = r.getClearAlpha(), auto = r.autoClear;
    try { r.setRenderTarget(this.target); r.setScissorTest(false); r.setClearColor(0, 0); r.autoClear = true; return go(); }
    finally { r.setRenderTarget(target); r.setViewport(viewport); r.setScissor(scissor); r.setScissorTest(test); r.setClearColor(colour, alpha); r.autoClear = auto; }
  }
  /** Draws it, and frees what was made for it; the pixels, bottom row first, once they are here. */
  shoot(b: Baked): Promise<Uint8Array> {
    const things: THREE.Mesh[] = [], own: THREE.Material[] = [];
    if (b.solid) things.push(new THREE.Mesh(b.solid, this.solid));
    for (const { geometry, map } of b.mapped) { const m = this.mapped(map); own.push(m); things.push(new THREE.Mesh(geometry, m)); }
    if (b.clear) things.push(new THREE.Mesh(b.clear, this.clear));
    try {
      this.scene.add(...things); aim(this.camera, b.box);
      const pixels = new Uint8Array(SIDE * SIDE * 4);
      return this.within(() => { this.renderer.render(this.scene, this.camera); return this.renderer.readRenderTargetPixelsAsync(this.target, 0, 0, SIDE, SIDE, pixels) as Promise<Uint8Array>; });
    } finally { this.scene.remove(...things); for (const t of things) t.geometry.dispose(); for (const m of own) m.dispose(); }
  }
  dispose(): void { this.target.dispose(); this.solid.dispose(); this.clear.dispose(); }
}

/** The pixels as a picture's address; null when nothing is to be seen in them. */
async function encoded(pixels: Uint8Array): Promise<string | null> {
  const canvas = document.createElement('canvas'); canvas.width = canvas.height = SIDE;
  const ctx = canvas.getContext('2d'); if (!ctx) return null;
  const image = ctx.createImageData(SIDE, SIDE), to = image.data; let seen = 0;
  for (let y = 0; y < SIDE; y++) for (let x = 0; x < SIDE; x++) {
    const f = ((SIDE - 1 - y) * SIDE + x) * 4, t = (y * SIDE + x) * 4, a = pixels[f + 3]!; if (!a) continue;
    seen++; for (let k = 0; k < 3; k++) to[t + k] = Math.min(255, pixels[f + k]! * 255 / a); to[t + 3] = a; // (an edge's colour was laid on nothing)
  }
  if (seen < SIDE * SIDE / 100) return null; // some dots say less than the name
  ctx.putImageData(image, 0, 0);
  const blob = await new Promise<Blob | null>((done) => canvas.toBlob(done, 'image/webp', 0.9));
  return blob && URL.createObjectURL(blob);
}

/** Next idle moment of the page; Safari has none to ask for. */
const idle = () => new Promise<void>((go) => (typeof requestIdleCallback === 'function' ? requestIdleCallback(() => go(), { timeout: 300 }) : setTimeout(go, 30)));
/** How large a model's file is, by its server; null when it does not say. */
const sizeOf = async (sha: string): Promise<number | null> => { try { const r = await fetch(assetUrl(sha), { method: 'HEAD' }); return r.ok ? Number(r.headers.get('content-length')) || null : null; } catch { return null; } };

export type Page = { renderer: Renderer; model: () => WorldModel | null | undefined };
type Tools = { idle(): Promise<void>; now(): number; studio: Pick<Studio, 'warm' | 'shoot' | 'dispose'>; encode(p: Uint8Array): Promise<string | null>; size(sha: string): Promise<number | null>; model(def: StoredDef): Promise<THREE.Object3D>; house(ctx: MeshCtx): Promise<void> | null; free(url: string): void };
export class KindPictures {
  /** The longest step so far, ms, the steps over 8 ms, and how many pictures were drawn: for a check in a real browser. */
  readonly spent = { longest: 0, slow: [] as string[], drawn: 0 };
  /** Which kinds' entries the world has given (`GET /v2/entries`). */
  entries: readonly unknown[] | null = null;
  private readonly made = new Map<string, Picture>();
  private seen: string[] = [];
  private near = new Set<string>();
  private readonly since = new Map<string, number>();
  private readonly heard = new Set<() => void>();
  private busy = false;
  private gone = false;
  private readonly lib = new MaterialLib();
  private readonly page: Page;
  private readonly spare: number;
  private readonly tools: Tools;
  constructor(page: Page, spare = SPARE, tools: Partial<Tools> = {}) {
    this.page = page; this.spare = spare;
    this.tools = { idle, now: () => performance.now(), studio: tools.studio ?? new Studio(page.renderer), encode: encoded, size: sizeOf, house: prefetchBuilding, free: (u) => URL.revokeObjectURL(u),
      model: async (def) => instantiate(await loadAsset((def.make as { lod1?: string; asset: string }).lod1 ?? (def.make as { asset: string }).asset), { box: def.size.box as [number, number, number] }).object, ...tools };
  }
  /** What the tile of `kind` shows now; undefined: not known yet. */
  get(kind: string): Picture | undefined { return this.made.get(kind); }
  /** Told each time a picture came or went; returns what ends it. */
  listen(f: () => void): () => void { this.heard.add(f); return () => { this.heard.delete(f); }; }
  private tell() { for (const f of this.heard) f(); }
  /** The kinds in view, first first, and those within a screen of it: only these are drawn; of the others `spare` are kept. */
  want(seen: readonly string[], near: readonly string[]): void {
    const now = this.tools.now();
    for (const k of seen) if (!this.since.has(k)) this.since.set(k, now);
    this.seen = [...seen]; this.near = new Set([...seen, ...near]);
    for (const k of [...this.since.keys()]) if (!seen.includes(k)) this.since.delete(k);
    const out = [...this.made].filter(([k, p]) => p.url && !this.near.has(k)); // the longest unseen first
    for (const [k, p] of out.slice(0, Math.max(0, out.length - this.spare))) { this.made.delete(k); this.tools.free(p.url!); }
    for (const k of this.near) { const p = this.made.get(k); if (p) { this.made.delete(k); this.made.set(k, p); } }
    void this.go();
  }
  /** A kind's look may have come since it was found to have none (the world's entries, a new revision). */
  again(): void { for (const [k, p] of [...this.made]) if (p.none) this.made.delete(k); void this.go(); }
  /** The next kind to draw: in view, then near; a large model only once its tile has rested in view. */
  private next(): string | null {
    const now = this.tools.now(), open = (k: string) => { const p = this.made.get(k); return !p || (p.bytes !== undefined && this.seen.includes(k) && now - this.since.get(k)! >= RESTS_MS); };
    return this.seen.find(open) ?? [...this.near].find((k) => !this.made.has(k) && !this.files.has(k)) ?? null;
  }
  /** How large the file is of each kind drawn by a model (null: it does not say): nothing is fetched for one that is only near. */
  private readonly files = new Map<string, number | null>();
  private async go(): Promise<void> {
    if (this.busy || this.gone) return;
    this.busy = true;
    try {
      await this.tools.idle(); await this.tools.studio.warm();
      for (let k = this.next(); k && !this.gone; k = this.next()) {
        const p = await this.draw(k).catch((): Picture => ({ none: true }));
        if (this.gone) { if (p?.url) this.tools.free(p.url); return; }
        if (p) { this.made.set(k, p); this.tell(); }
      }
    } catch { /* no programs: the names stay */ } finally { this.busy = false; }
    // a large model waits for its tile to rest: look again then
    const rests = this.gone ? [] : this.seen.filter((k) => this.made.get(k)?.bytes !== undefined);
    if (rests.length) setTimeout(() => void this.go(), RESTS_MS);
  }
  /** One step: idle first, then `f`, timed. */
  private async step<T>(what: string, f: () => T): Promise<T> {
    await this.tools.idle(); const t = this.tools.now(), r = f(), ms = this.tools.now() - t;
    this.spent.longest = Math.max(this.spent.longest, ms); if (ms > 8 && this.spent.slow.length < 200) this.spent.slow.push(`${what} ${ms.toFixed(1)}`); return r;
  }
  private async all<T>(what: string, steps: Generator<void, T>): Promise<T> {
    for (;;) { const r = await this.step(what, () => { const until = this.tools.now() + STEP_MS; for (;;) { const s = steps.next(); if (s.done || this.tools.now() >= until) return s; } }); if (r.done) return r.value; }
  }
  private async draw(kind: string): Promise<Picture | null> {
    const model = this.page.model(); if (!model) return { none: true };
    const look = await this.step(`look ${kind}`, () => lookOf(kind, this.entries)); if (!look) return { none: true };
    let thing: THREE.Object3D | null;
    if (look.def.make.kind === 'mesh') {
      const { lod1, asset } = look.def.make as { lod1?: string; asset: string };
      if (!this.files.has(kind)) this.files.set(kind, await this.tools.size(lod1 ?? asset));
      if (!this.seen.includes(kind)) return this.made.get(kind) ?? null;
      const bytes = this.files.get(kind) ?? null;
      if ((bytes === null || bytes > LIGHT_BYTES) && this.tools.now() - this.since.get(kind)! < RESTS_MS) return { bytes: bytes ?? 0 };
      thing = await this.tools.model(look.def);
    } else {
      // a house is made ready in the page's own worker, as one that comes into view is
      if (look.def.make.kind === 'gen' && look.def.make.gen === 'building/1') await (await this.step(`send ${kind}`, () => ({ p: this.tools.house(contextOf(look, model, this.lib)) }))).p;
      thing = await this.all(`build ${kind}`, build(look, model, this.lib));
    }
    if (!thing) return { none: true };
    const baked = await this.all(`bake ${kind}`, bake(thing)); new THREE.Group().add(thing).remove(thing); // (what it began for itself ends)
    if (baked.box.isEmpty()) return { none: true };
    const pixels = await (await this.step(`draw ${kind}`, () => ({ p: this.tools.studio.shoot(baked) }))).p;
    for (const { map } of baked.mapped) if ((map as THREE.CanvasTexture).isCanvasTexture) map.dispose(); // (words written for this picture)
    const url = await (await this.step(`keep ${kind}`, () => ({ p: this.tools.encode(pixels) }))).p;
    this.spent.drawn++;
    return url ? { url } : { none: true };
  }
  dispose(): void { this.gone = true; for (const p of this.made.values()) if (p.url) this.tools.free(p.url); this.made.clear(); this.heard.clear(); this.tools.studio.dispose(); }
}
