/** One thing of the world drawn from many files, each part of it with its own levels of detail, in place of its own model (#10653).
 *
 *  The world keeps its one thing. Which files, where they stand and when they are worn is said in the world's look record
 *  (worlds.ts), and the things are named once more in LOOK_MANY (first-names.ts), which the page has before that record:
 *    detail: { many: [{ things: ['tower', 'tower-panes'], when: { value: 'solids', is: '<print>' }, parts: [
 *      { at: [0, 2, 0], box: [-4, 0, -4, 4, 9, 4], levels: [{ file: '<sha or address>', triangles: 9000, edge: 0.4 }, ...] }, ...] }] }
 *   - `things`: definition names, one thing of each in the world. The parts are drawn as part of the first; all change together.
 *   - `parts`: in metres and axes of the first thing's own frame, moved by `at`, never turned or scaled to fit. `box` is where
 *     the part is, in its files' own coordinates. `levels` in any order, each with an `edge` in metres: by that and nothing
 *     else the page's rule chooses among them, on phones too (detail-levels.ts; a phone's list can be a `tiered` one). It is the
 *     usual triangle edge, or, to have a level come in farther off or nearer, a chosen number: a level is drawn from
 *     `edge` x (picture height / 2 / tan(half the view angle)) / `detail.edgePx` metres on.
 *   - Materials of one name are one: that of the coarsest file of the first part, so only that one needs maps.
 *   - `when`: a value of the first thing's record as the world's stream sends it, by its print: worn while it `is` this one, or
 *     while it is `not` that one. In a running page `__manyFiles()` says the print of now. So the world itself changes the
 *     picture, for all who look at once, and taking the change back takes the picture back.
 *
 *  The coarsest level of what is in view comes first, the nearest first; then, of the same parts, the level the rule draws from
 *  here, which nothing waits for; then the coarsest of the rest; other levels as anywhere, after the arrival card. What was drawn stays until all of these are loaded, on the GPU and linked; then all change between two frames.
 *  Where nothing was drawn yet, those in view are enough, and the rest joins them. A file that does not come leaves the thing
 *  its own model, and the console says so. While the look is on, a thing's own file is not asked for before its record has been
 *  heard (first-names.ts, HOLD_MS): whoever arrives when the files are worn never loads it. Pictures (`?shot`) load both,
 *  and show the own model until the files are ready. Rays meet the level that is drawn. */
import * as THREE from 'three';
import type { GLTF } from 'three/addons/loaders/GLTFLoader.js';
import { clone as cloneSkinned } from 'three/addons/utils/SkeletonUtils.js';
import { computeBounds } from '../../gen-mesh/fast-geometry.ts';
import { assetShown } from '../../gen-mesh/lazy-assets.ts';
import { levelSource, placedAnew, placeModel, type PlacedModel } from '../../gen-mesh/placed-models.ts';
import { addShadowProxy, trackShadowProxies } from '../../gen-mesh/shadow-proxy.ts';
import { captureTexturePreparation, compileObject } from '../../gen-mesh/texture-budget.ts';
import { streamRecords } from '../../v2-engine/held-kind.ts';
import { behindCard } from './behind-card.ts';
import { apart, distanceTo, eachMesh, Feeder, inScene, measureShape, namedAs, pickLevel, pixelsAtOne, type LevelFile } from './detail-levels.ts';
import { askOwn, holdOwn, letOwn, ownModels, type OwnModel } from './first-names.ts';
import { lookProbe, type LookFrame, type LookFrameContext } from './registry.ts';

type Box = readonly [number, number, number, number, number, number];
export type ManyFiles = {
  things: readonly string[];
  parts: readonly { levels: readonly (LevelFile & { edge: number })[]; box: Box; at?: readonly [number, number, number] }[];
  when: { value: string; is?: string; not?: string };
};

/** The print of a value: the same for equal values, on every page. */
export function printOf(value: unknown): string {
  const text = JSON.stringify(value ?? null); let a = 0xdeadbeef, b = 0x41c6ce57;
  for (let i = 0; i < text.length; i++) { const c = text.charCodeAt(i); a = Math.imul(a ^ c, 2654435761); b = Math.imul(b ^ c, 1597334677); }
  a = Math.imul(a ^ (a >>> 16), 2246822507) ^ Math.imul(b ^ (b >>> 13), 3266489909); b = Math.imul(b ^ (b >>> 16), 2246822507) ^ Math.imul(a ^ (a >>> 13), 3266489909);
  return ((b >>> 0).toString(16).padStart(8, '0') + (a >>> 0).toString(16).padStart(8, '0'));
}
const nodes = new Map<string, string>();
/** What the stream has said of a thing, by the id the page knows it by; null: nothing yet. */
function recordOf(entity: string): object | null {
  const seen = streamRecords(); if (!seen?.size) return null;
  const known = seen.get(nodes.get(entity) ?? ''); if (known?.origin === entity) return known;
  for (const [id, n] of seen) if (n.origin === entity) { nodes.set(entity, id); return n; }
  return null;
}

/** Files on their way at once; and a failed one is asked for again after this long, this many times. */
const PARALLEL = 6, AGAIN_MS = 60_000, TRIES = 3;
type Part = { of: ManyFiles['parts'][number]; first: LevelFile & { edge: number }; state: 'waiting' | 'coming' | 'loaded' | 'making' | 'ready' | 'failed';
  object: THREE.Group; box: THREE.Box3; placed: PlacedModel | null; inView: boolean; far: number; /** The file of the level the rule draws from here, if finer. */ then: string | null };
type Many = { entry: ManyFiles; parts: Part[]; failed: boolean; tries: number; again: number; value: unknown; print: string; group: THREE.Group; wear: Map<string, THREE.Material>;
  feeder: Feeder | null; making: Part[];
  /** Finer files asked for ahead of their turn: still on their way? */ ahead: Map<string, boolean>;
  /** The things whose own models are out of the picture, the first of them with the files; and what tells each that it changed. */
  shown: OwnModel[]; marks: THREE.Group[]; swapping: boolean };

const start = (entry: ManyFiles): Many => {
  const group = new THREE.Group(); group.name = 'many files';
  const parts = entry.parts.map((of): Part => { const object = new THREE.Group(); object.name = 'part'; if (of.at) object.position.set(...of.at); object.updateMatrix();
    const [a, b, c, d, e, f] = of.box; return { of, first: of.levels.reduce((x, y) => y.edge > x.edge ? y : x), state: 'waiting', object, box: new THREE.Box3(new THREE.Vector3(a, b, c), new THREE.Vector3(d, e, f)).applyMatrix4(object.matrix), placed: null, inView: true, far: 0, then: null }; });
  return { entry, parts, failed: false, tries: 0, again: 0, value: undefined, print: '', group, wear: new Map(), feeder: null, making: [], ahead: new Map(), shown: [], marks: [], swapping: false };
};
const texturesOf = (m: THREE.Material) => Object.values(m).filter((v): v is THREE.Texture => !!(v as THREE.Texture | null)?.isTexture);
/** A part's file is here. Each is a task of its own, and nothing of this is left for the frame of the change. */
function make(p: Part, gltf: GLTF, wear: Map<string, THREE.Material>) {
  gltf.userData.shadowCasters ??= addShadowProxy(gltf.scene);
  gltf.scene.traverse((o) => { const g = (o as THREE.Mesh).geometry; if (g && !(g.boundingSphere && g.boundingBox) && !computeBounds(g)) { g.computeBoundingSphere(); g.computeBoundingBox(); } });
  const model = cloneSkinned(gltf.scene), spare = new Set<THREE.Material>(), files = p.of.levels.filter((l) => l !== p.first);
  const worn = (x: THREE.Material) => {
    if (!x.name) return x;
    const { vertexColors, flatShading } = x as THREE.MeshStandardMaterial, key = [x.type, x.name, vertexColors, flatShading].join('|'), one = wear.get(key);
    if (!one) { wear.set(key, x); return x; } if (one !== x) spare.add(x); return one;
  };
  eachMesh(model, (o) => {
    o.material = Array.isArray(o.material) ? o.material.map(worn) : worn(o.material);
    o.userData.keepDetail = true;   // its levels are its own (WorldMeshLod, WorldDistanceDetail)
    o.onBeforeRender = apart;
  });
  const kept = new Set([...wear.values()].flatMap(texturesOf)); for (const x of spare) for (const t of texturesOf(x)) if (!kept.has(t)) t.dispose();
  p.object.add(model); p.placed = { gltf, object: p.object, model, levels: { files, shape: { ...measureShape(model), edge: p.first.edge } } }; p.state = 'loaded';
}

/** The ready parts that are not in the picture yet: in it, where a hole would show or when they are all there; each change has the still shadows drawn anew. */
function join(m: Many) {
  const all = m.parts.every((p) => p.state === 'ready'); let some = false;
  for (const p of m.parts) if (p.state === 'ready' && !p.object.parent && (all || p.inView)) { m.group.add(p.object); placeModel(p.placed!); some = true; }
  if (some) { m.group.updateWorldMatrix(true, true); trackShadowProxies(m.group); }
}
/** Between two frames: a thing that changes is then let go by the batches before it is next drawn (WorldEntityLayer.freeze). */
function show(m: Many, things: OwnModel[]) {
  for (const mark of m.marks) mark.removeFromParent();
  for (const t of things) for (const o of [...t.holder.children]) if (o.name === m.group.name && o !== m.group) o.removeFromParent();   // an earlier start's, whose own models never came
  for (const t of things) { clearTimeout(t.timer); t.own.removeFromParent(); assetShown(t.file); }
  things[0].holder.add(m.group); placedAnew(); join(m); m.group.updateWorldMatrix(true, true); trackShadowProxies(m.group);
  m.marks = things.slice(1).map((t) => { const mark = new THREE.Group(); t.holder.add(mark); return mark; });
  m.shown = things;
}
function hide(m: Many) {
  if (m.shown.length && !m.group.parent) { for (const mark of m.marks) mark.removeFromParent(); m.shown = []; m.marks = []; return; }   // others were drawn in its place meanwhile
  m.group.removeFromParent(); placedAnew(); for (const mark of m.marks) mark.removeFromParent();
  for (const t of m.shown) { t.holder.add(t.own); t.own.updateWorldMatrix(true, true); trackShadowProxies(t.own); }
  m.shown = []; m.marks = [];
}

export function manyFiles(): LookFrame {
  let all: Many[] = [], from: readonly ManyFiles[] | null = null, life = {}, scene: THREE.Scene | null = null, rule: LookFrameContext['record']['detail'] | null = null, behind: (() => void) | null = null, at = 0;
  const frustum = new THREE.Frustum(), seen = new THREE.Matrix4(), box = new THREE.Box3(), eye = new THREE.Vector3(), here = new THREE.Vector3(), within = new THREE.Matrix4();

  /** The things of an entry as they stand in the scene now; none unless the first is there, and one of each. */
  const thingsOf = ({ entry }: Many): OwnModel[] => {
    const there = entry.things.map((name) => [...ownModels.values()].filter((o) => o.name === name && inScene(o.holder, scene!)));
    return there[0]?.length === 1 && there.every((x) => x.length < 2) ? there.flat() : [];
  };
  /** Are the files worn? null: the world has not said. */
  const wanted = (m: Many, first: OwnModel): boolean | null => {
    const record = recordOf(first.entity), { value, is, not } = m.entry.when; if (!record) return null;
    const now = (record as Record<string, unknown>)[value]; if (!m.print || now !== m.value) { m.value = now; m.print = printOf(now); }
    return is !== undefined ? m.print === is : m.print !== not;
  };
  const survey = (m: Many, holder: THREE.Object3D) => {
    const page = captureTexturePreparation(), renderer = page?.renderer, camera = page?.camera as THREE.PerspectiveCamera | null | undefined; if (!camera) return;   // the page's own, also before its first frame
    camera.updateMatrixWorld(); frustum.setFromProjectionMatrix(seen.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse)); eye.setFromMatrixPosition(camera.matrixWorld);
    holder.updateWorldMatrix(true, false); for (const p of m.parts) { box.copy(p.box).applyMatrix4(holder.matrixWorld); p.inView = frustum.intersectsBox(box); p.far = box.distanceToPoint(eye); p.then = null;
      if (!p.placed || !p.inView || !rule || !renderer?.domElement) continue;
      // the rule of detail-levels.ts, as it stands with the coarsest level drawn
      const levels = [...p.of.levels].sort((a, b) => a.edge - b.edge); within.multiplyMatrices(holder.matrixWorld, p.object.matrix).multiply(p.placed.model.matrix).invert();
      const far = Math.max(distanceTo(p.placed.levels!.shape, here.copy(eye).applyMatrix4(within)), levels[0].edge), pick = levels[pickLevel(levels.map((l) => l.edge * pixelsAtOne(renderer, camera) / far), levels.length - 1, rule)];
      if (pick !== p.first) p.then = pick.file;
    }
  };
  const fetch = (m: Many) => {
    const load = levelSource.load, mine = life; if (!load || m.failed) return;
    // the first part before all others: its materials are everybody's
    const lead = m.parts[0], open = lead.state === 'waiting' ? [lead] : lead.state === 'coming' ? [] : m.parts.filter((p) => p.state === 'waiting').sort((a, b) => Number(b.inView) - Number(a.inView) || a.far - b.far);
    let free = PARALLEL - m.parts.filter((p) => p.state === 'coming').length - [...m.ahead.values()].filter(Boolean).length;
    const next = (p: Part) => {
      p.state = 'coming';
      load(p.first.file).then((g) => { if (mine !== life) return; make(p, g, m.wear); const things = thingsOf(m); if (things.length && wanted(m, things[0])) { survey(m, things[0].holder); fetch(m); } }).catch((e: unknown) => {
        if (mine !== life) return; p.state = 'failed'; if (m.failed) return;
        m.failed = true; m.tries++; m.again = performance.now() + AGAIN_MS; console.warn(`look: '${m.entry.things[0]}' keeps its own model, a file of the others did not load:`, e);
      });
    };
    for (const p of open) if (p.inView || p === lead) { if (free-- <= 0) return; next(p); }
    if (m.parts.some((p) => p.state === 'coming' && (p.inView || p === lead))) return;   // the outline closes before anything else is asked for
    for (const { then } of [...m.parts].sort((a, b) => a.far - b.far)) if (then && !m.ahead.has(then)) {
      if (free-- <= 0) return; m.ahead.set(then, true);
      void load(then).catch(() => {}).then(() => { m.ahead.set(then, false); if (mine === life) fetch(m); });   // kept by the loader; detail-levels.ts asks again
    }
    for (const p of open) if (p.state === 'waiting') { if (free-- <= 0) return; next(p); }
  };
  /** Asks for what is wanted. Draws nothing, so it can go before the first picture. */
  const ask = (m: Many): { things: OwnModel[]; want: boolean | null } => {
    const things = thingsOf(m), want = things.length ? wanted(m, things[0]) : null;
    if (want) {
      if (m.failed && m.tries < TRIES && performance.now() > m.again) { m.failed = false; for (const p of m.parts) if (p.state === 'failed') p.state = 'waiting'; }
      survey(m, things[0].holder); fetch(m); if (!m.failed) for (const t of things) clearTimeout(t.timer);
    }
    if (want === false || want && m.failed) for (const t of things) void (m.shown.length ? askOwn(t) : letOwn(t));
    return { things, want: want && !m.failed };
  };
  const follow = (many: readonly ManyFiles[]) => {
    if (many === from) return; from = many;
    const had = new Map(all.map((m) => [JSON.stringify(m.entry), m]));
    all = many.filter((e) => e.parts.length).map((entry) => { const key = JSON.stringify(entry), m = had.get(key); had.delete(key); return m ?? start(entry); });
    for (const m of had.values()) if (m.shown.length) giveBack(m); else { m.feeder?.dispose(); for (const t of thingsOf(m)) void letOwn(t); }
  };
  /** The own models come back: now, or when they are there, if the view still is. */
  const giveBack = (m: Many) => {
    const was = m.shown, view = scene; m.feeder?.dispose(); m.feeder = null;
    if (was.every((t) => t.loaded)) return hide(m);
    setTimeout(() => { if (view && inScene(was[0].holder, view)) void Promise.all(was.map(askOwn)).then(() => hide(m)); }, 0);
  };
  const end = () => {
    behind?.(); behind = null; life = {}; holdOwn(false); const view = scene;
    for (const m of all) giveBack(m); all = []; from = null; scene = null; nodes.clear();
    setTimeout(() => { for (const o of ownModels.values()) if (!o.asked && view && inScene(o.holder, view)) void letOwn(o); }, 0);
  };
  /** What has come goes to the GPU a few buffers a frame, is dressed as part of the thing, and linked in the background. */
  const prepare = (m: Many, ctx: LookFrameContext) => {
    if (!m.making.length) {
      m.making = m.parts.filter((p) => p.state === 'loaded'); if (!m.making.length) return;
      m.feeder = new Feeder(); for (const p of m.making) { p.state = 'making'; m.feeder.start(p.object, null); }
    }
    if (!m.feeder?.step(ctx)) return;
    m.feeder.dispose(); m.feeder = null;
    const mine = life, making = m.making, first = thingsOf(m)[0]?.holder, { top, inner } = namedAs(first ?? new THREE.Group()), some = new THREE.Group();
    if (first) { first.updateWorldMatrix(true, false); first.matrixWorld.decompose(inner.position, inner.quaternion, inner.scale); }
    for (const p of making) some.add(p.object); inner.add(some); top.updateMatrixWorld(true); ctx.dress(top); some.removeFromParent();
    void compileObject(some).then(() => { if (mine !== life) return; for (const p of making) { p.object.removeFromParent(); p.state = 'ready'; } m.making = []; });
  };

  return {
    id: 'many-files',
    beforeLink(ctx) {
      scene = ctx.scene; rule = ctx.record.detail; follow(ctx.record.detail.many); if (!all.length) return;
      behind ??= behindCard('start', () => { for (const m of all) ask(m); });
      return end;
    },
    start(ctx) {
      scene = ctx.scene; const things = ctx.record.detail.many.filter((e) => e.parts.length).flatMap((e) => e.things); holdOwn(!ctx.shot && ctx.tier !== 'phone' && things.length > 0, things);
      const unask = lookProbe('__manyFiles', () => all.map((m) => { const things = thingsOf(m), want = things.length ? wanted(m, things[0]) : null, count = (state: Part['state']) => m.parts.filter((p) => p.state === state).length;
        return { things: things.map((t) => ({ name: t.name, own: !!t.own.parent, loaded: !!t.loaded })), print: m.print, want, shown: m.shown.length > 0, parts: m.parts.length, drawn: m.group.children.length, inView: m.parts.filter((p) => p.inView).length, coming: count('coming'), ready: count('ready'), failed: count('failed') }; }));
      return () => { unask(); end(); };
    },
    frame(ctx) {
      rule = ctx.record.detail; follow(rule.many); if (!all.length) return;
      const look = ctx.changed || at++ % 10 === 0;
      for (const m of all) {
        prepare(m, ctx);
        // the world drew the thing anew: the files go with it, in this very frame
        const again = m.shown.length > 0 && m.shown.some((t) => ownModels.get(t.entity) !== t), waits = m.group.children.length < m.parts.length && m.parts.some((p) => p.state === 'ready' && !p.object.parent);
        if (!look && !again && !waits) continue;
        const { things, want } = ask(m); if (again && things.length) show(m, things);
        if (want && m.shown.length) join(m);
        const enough = m.parts.every((p) => p.state === 'ready' || !p.inView && !things.some((t) => t.own.parent)) && m.parts.some((p) => p.state === 'ready');
        const change = want ? enough && things.length !== m.shown.length : want === false && m.shown.length > 0 && m.shown.every((t) => t.loaded);
        if (!change || m.swapping) continue;
        const mine = life; m.swapping = true;
        setTimeout(() => { m.swapping = false; if (mine !== life) return; if (want) { const now = thingsOf(m); if (now.length) show(m, now); } else hide(m); }, 0);
      }
    },
  };
}
