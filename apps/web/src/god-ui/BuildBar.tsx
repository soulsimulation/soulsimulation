// 0.133 item 6: Build in the creator's panel on a world the new engine runs. Place: search every kind the world pins
// (#5006 row 7, creator-catalogue.ts), pick one and click the ground. Select: click a thing; drag it, or move it with
// the arrow keys; turn it with the turn buttons or [ and ] (#5006 row 9); Delete (or Remove) removes it. Click an area
// on the open ground (a place) where no thing is, and "New Souls arrive here" names it the world's arrival (#5006).
// Every change is one creator edit on the creator socket (creator-socket.ts, creator-build.ts); nothing moves on the
// page until the world's stream says so, and a refusal is said in plain words (refused-plainly.ts).
// K41 (#6097): Name. Drag a box on the ground and type a name, aliases and a description: a named place, the edit
// `name-place --area` sends. Click a thing or a place and type: its words, the sets `about` sends; Remove place removes
// a named place, Clear name clears a thing's words. Every Soul's `find` reads the same node.
// #11471: Ground, behind its switch (features.ts): press for the middle, drag for the size, let go: the ground is raised, lowered, made
// flat or holds water, as `land` does it (ground-tool.ts, fetched with the first press on Ground).
import { useEffect, useMemo, useRef, useState, type CSSProperties } from 'react';
import * as THREE from 'three';
import type { Asked, Op, V2Creator } from '../v2-engine/creator-socket.ts';
import { aboutSets, arrivalSet, boxIn, boxOf, buildHeader, buildKinds, buildNodes, isNamedPlace, isPlace, isThing, moveOp, namePlaceOp, namingOf, placeKind, placeMiddle, placeOp, placeUnder, placedAt, removeOp, setBuildClicks, shortKind, thingNear, thingOf, turnOp, unnameSets, type Naming } from '../v2-engine/creator-build.ts';
import { catalogueOf, pinnedKinds, searchKinds } from '../v2-engine/creator-catalogue.ts';
import { choose, chosen } from './message-about.ts';
import { entityId } from '../v2-engine/entity-id.ts';
import { placedOf } from '../v2-engine/world-state.ts';
import { floats, movedTo, restsAt } from '../v2-engine/on-water.ts';
import { AsAsked, Turns } from './as-asked.ts';
import { handEdits } from './hand-edits.ts';
import { EVERY_MS, TurnButtons } from './hand-turn.tsx';
import { HandUndo } from './hand-undo.tsx';
import { refusedName, refusedPlainly } from './refused-plainly.ts';
import type { Box, DrawnThing, EditPreview } from './edit-preview.ts';
import { buildWords } from './build-words.ts';
import { drawnFor, loadPreview, type Copies, type Preview } from './edit-preview-part.ts';
import { groundTool } from './features.ts';
import { loadAlone } from '../quietly.ts';
import type { GroundLayer, Shape } from './ground-tool.ts';

type Entity = { layer?: GroundLayer & { groundChanges?: { count: number }; group?: THREE.Object3D; drawn?: ReadonlyMap<string, DrawnThing>; terrainMeshes?(): THREE.Object3D[]; instancer?: Copies }; camera?: THREE.Camera; scene?: THREE.Scene;
  renderer?: { domElement: HTMLCanvasElement; compile?(o: THREE.Object3D, camera: THREE.Camera, scene: THREE.Scene): unknown }; controls?: { enabled: boolean } };
const world = () => (window as unknown as { __soulsEntity?: Entity }).__soulsEntity ?? null;
/** An arrow key's step, metres. */
const STEP = 1;
/** How near (m) to the selected thing a press starts a drag: a large thing is pressed on its side, not its middle. */
const GRAB = 3;
/** A turn's step: 15 degrees. */
const TURN = Math.PI / 12;
/** How many of a search's kinds are shown at once. */
const SHOWN = 60;
const typing = (t: EventTarget | null) => t instanceof HTMLElement && (/^(INPUT|SELECT|TEXTAREA)$/.test(t.tagName) || t.isContentEditable);

/** The Ground tool's code, and its choices on the bar. */
type Ground = typeof import('./ground-tool.ts');
const SHAPES: readonly (readonly [Shape, string])[] = [['raise', 'Raise'], ['lower', 'Lower'], ['flat', 'Flat'], ['water', 'Water']];
/** How long the ring waits for the changed ground to be drawn, ms. */
const RING_WAITS_MS = 4000;

export function BuildBar({ creator, start, onClose: closed }: { creator: Promise<V2Creator>; start: 'place' | 'select' | 'ground'; onClose: () => void }) {
  // the God panel takes Build's place while it is open: what was selected is kept for the message sent there and for
  // Build when it comes back (message-about.ts); closing Build lets it go
  const onClose = () => { choose(null); closed(); };
  const [mode, setMode] = useState<'place' | 'select' | 'name' | 'ground'>(start);
  /** What a drag does to the ground (null: it turns the camera), and the size of the one being drawn. */
  const [shape, setShape] = useState<Shape | null>('raise'), [size, setSize] = useState('');
  const groundOn = useMemo(() => groundTool(), []);
  /** A box drawn in Name, not yet named: its corners ([x, z] m) and the building it is in, if any. */
  const [draft, setDraft] = useState<{ area: [number, number][]; at: { in?: string; level?: number } } | null>(null);
  /** What the creator types in Name: a name, aliases (by commas) and a description. */
  const [words, setWords] = useState({ name: '', aliases: '', what: '' });
  /** The selected node's words as the stream shows them now (Name's form follows them). */
  const [shownWords, setShownWords] = useState('');
  const [kinds, setKinds] = useState<string[]>([]);
  const [kind, setKind] = useState('');
  const [q, setQ] = useState('');
  const [pinned, setPinned] = useState<string[] | null>(null);
  const [entries, setEntries] = useState<unknown[] | null>(null);
  const [selected, setSelected] = useState<string | null>(() => chosen()?.selected ?? null);
  /** The spot last clicked in Select or Name where no thing stands. */
  const [spot, setSpot] = useState<[number, number, number] | null>(null);
  useEffect(() => {
    const at = draft?.area;
    choose({ ...(selected ? { selected } : {}), ...(at ? { box: [at[0][0], at[0][1], at[2][0], at[2][1]] } : {}), ...(spot && !at ? { point: spot } : {}) });
  }, [selected, draft, spot]);
  const [note, setNote] = useState<{ text: string; bad?: boolean; name?: string } | null>(null);
  const [busy, setBusy] = useState(false);
  const live = useRef({ mode, kind, selected, busy, onClose, entries, shape, pinned });
  live.current = { mode, kind, selected, busy, onClose, entries, shape, pinned };

  // the world's kinds, as the stream shows them
  useEffect(() => {
    const read = () => { const n = buildNodes(); if (!n) return; const next = buildKinds(n); setKinds((k) => (k.join() === next.join() ? k : next)); };
    read(); const t = setInterval(read, 1000); return () => clearInterval(t);
  }, []);
  // every kind the world pins (its stream's header), with the words its entries give them (creator-catalogue.ts)
  useEffect(() => {
    let gone = false, asked = false;
    void creator.then((c) => c.entries()).then((e) => { if (!gone) setEntries(e); }, () => {});
    const ask = () => { const h = buildHeader(); if (asked || !h) return; asked = true; void pinnedKinds(h).then((p) => { if (!gone) setPinned(p); }); };
    ask(); const t = setInterval(ask, 1000);
    return () => { gone = true; clearInterval(t); };
  }, [creator]);
  const catalogue = useMemo(() => catalogueOf(pinned ?? [], entries, kinds), [pinned, entries, kinds]);
  const hits = useMemo(() => searchKinds(catalogue, q), [catalogue, q]);
  // a selected thing that leaves the world (removed, undone) is no longer selected
  // (one just placed is selected before the stream shows it)
  useEffect(() => {
    if (!selected) return;
    let shown = false;
    // K41: Name's form fills again when the stream first shows it, or shows its words changed since
    const at = buildNodes()?.get(selected);
    let was = at ? JSON.stringify(namingOf(at)) : null;
    const t = setInterval(() => {
      const n = buildNodes()?.get(selected);
      if (!n) { if (shown) setSelected(null); return; }
      shown = true;
      const k = JSON.stringify(namingOf(n));
      if (k !== was) { was = k; setShownWords(`${selected} ${k}`); }
    }, 500);
    return () => clearInterval(t);
  }, [selected]);

  // Name: what a thing or place clicked is called now fills the form; a box drawn starts empty
  useEffect(() => {
    if (mode !== 'name') return;
    const n = selected ? buildNodes()?.get(selected) : undefined, w = n ? namingOf(n) : null;
    if (selected && !n) return; // just named: the stream has not shown it yet, and the form holds its words
    setWords(w ? { name: w.name, aliases: w.aliases.join(', '), what: w.what } : { name: '', aliases: '', what: '' });
  }, [mode, selected, draft, shownWords]);
  useEffect(() => { if (mode !== 'name') setDraft(null); }, [mode]);

  /** Turning the chosen thing, or the one on its way (`held`: more may follow); let go of. */
  const turnRef = useRef<{ step(way: 1 | -1, held: boolean): void; letGo(): void; go(): void }>({ step() {}, letGo() {}, go() {} });
  const askedRef = useRef<AsAsked | null>(null), asked = askedRef.current ??= new AsAsked();
  const removeRef = useRef<(id: string) => void>(() => {});
  /** Fetches the Ground tool's code. */
  const toolRef = useRef<() => void>(() => {});
  /** Hides Name's box once it is named, abandoned or left. */
  const boxRef = useRef<(on: boolean) => void>(() => {});
  useEffect(() => { if (!draft) boxRef.current(false); }, [draft]);
  const send = useRef(async (ops: Op[] | Asked, done: string, refused?: (name: string | undefined) => string | void) => {
    setBusy(true); setNote(null);
    try { const r = await (await creator).answer(Array.isArray(ops) ? { ops } : ops, done); handEdits(creator).did(r.entries); setNote({ text: r.said }); return r.names; }
    catch (e) { const said = (e as Error).message; const name = refusedName(said); setNote({ text: refused?.(name) || refusedPlainly(said), bad: true, name }); return null; }
    finally { setBusy(false); }
  }).current;

  useEffect(() => {
    const w = world(), canvas = w?.renderer?.domElement, host = canvas?.parentElement, camera = w?.camera;
    if (!w || !canvas || !host || !camera) { setNote({ text: 'The world view is not ready.', bad: true }); return; }
    setBuildClicks(true);
    // the boxes (edit-preview.ts), where this page shows them: under the pointer, and at the place asked for. Null: none, or not here yet
    let boxes: Preview | null = null, boxed: EditPreview | null = null, left = false;
    const ray = new THREE.Raycaster(), ndc = new THREE.Vector2(), down = new THREE.Vector3(0, -1, 0), flat = new THREE.Plane(new THREE.Vector3(0, 1, 0), 0);
    const terrain = () => w.layer?.terrainMeshes?.() ?? [];
    const aim = (x: number, y: number) => { const r = canvas.getBoundingClientRect(); ndc.set(((x - r.left) / r.width) * 2 - 1, -((y - r.top) / r.height) * 2 + 1); ray.setFromCamera(ndc, camera); };
    /** The ground under the pointer, the world's frame. */
    const groundAt = (x: number, y: number): THREE.Vector3 | null => {
      aim(x, y);
      const hit = ray.intersectObjects(terrain(), false)[0];
      return hit ? hit.point.clone() : ray.ray.intersectPlane(flat, new THREE.Vector3());
    };
    /** Where a thing would stand under the pointer: on the floor of the room the camera is in, else on the ground. */
    const spotAt = (x: number, y: number): { at: THREE.Vector3; yaw: number; room?: string } | null => {
      const g = groundAt(x, y), nodes = boxes && buildNodes(), f = nodes ? boxes!.floorUnder(nodes, ray.ray.origin, ray.ray.direction) : null; // (groundAt has aimed the ray)
      return f ?? (g && { at: afloat(g), yaw: 0 });
    };
    /** #11249: where the pointer meets the water, for the kind to be placed or the thing dragged when it floats (on-water.ts); else `g`, the ground there. */
    const afloat = (g: THREE.Vector3): THREE.Vector3 => {
      const nodes = buildNodes(), { mode: m, kind: k, selected: s, entries: list } = live.current, kind = m === 'place' ? k : s && nodes?.get(s)?.kind;
      if (!nodes || !kind || !floats(nodes, kind, list)) return g;
      const level = restsAt(nodes, { x: g.x, z: g.z, ground: g.y }); if (level === g.y) return g;
      const p = ray.ray.intersectPlane(new THREE.Plane(new THREE.Vector3(0, 1, 0), -level), new THREE.Vector3()) ?? g, ground = heightAt(p.x, p.z);
      return ground === null ? g : p.setY(restsAt(nodes, { x: p.x, z: p.z, ground }));
    };
    /** The ground's height at (x, z), or null off it. */
    const heightAt = (x: number, z: number) => { ray.set(new THREE.Vector3(x, 1000, z), down); return ray.intersectObjects(terrain(), false)[0]?.point.y ?? null; };
    /** The thing under the pointer: the entity a hit names, else the thing standing nearest where the ray lands. */
    const pick = (x: number, y: number): string | null => {
      const nodes = buildNodes(); if (!nodes) return null;
      aim(x, y);
      const here = boxes && boxes.roomRound(nodes, ray.ray.origin);
      const hits = w.layer?.group ? ray.intersectObject(w.layer.group, true) : [];
      if (here) { // what is drawn there, if it is in this room; else the box the pointer is in
        for (const h of hits) for (const e of drawnFor(h, w.layer?.instancer)) { const id = thingOf(nodes, e); if (id && boxes!.within(nodes, id, here.room)) return id; }
        return boxes!.thingIn(nodes, here.room, ray.ray, (k) => boxes!.kindSize(k, live.current.entries));
      }
      for (const h of hits) for (const e of drawnFor(h, w.layer?.instancer)) { const id = thingOf(nodes, e); if (id) return id; }
      const at = hits[0]?.point ?? groundAt(x, y);
      return at ? thingNear(nodes, [at.x, at.z]) : null;
    };
    /** Selects the thing under the pointer, else the place there (the smallest area on the open ground holding the point)
     *  and the spot itself. */
    const select = (x: number, y: number) => {
      const nodes = buildNodes(), g = groundAt(x, y), id = pick(x, y);
      setNote(null); // what the last edit did is not about this one
      setSelected(id ?? (nodes && g ? placeUnder(nodes, [g.x, g.z]) : null)); setSpot(id || !g ? null : [g.x, g.y, g.z]);
    };
    /** Whether a press at (x, y) is on thing `id`: the thing hit, or the ground or a surface within GRAB of it. */
    const onThing = (id: string, x: number, y: number) => {
      if (pick(x, y) === id) return true;
      const p = buildNodes() && placedAt(buildNodes()!, id), g = groundAt(x, y);
      return !!p && !!g && Math.hypot(p[0] - g.x, p[2] - g.z) <= GRAB;
    };
    /** Where `id` lands at (x, z): its height over the ground kept, as a move on the open ground does. */
    const landing = (id: string, x: number, z: number): [number, number, number] | null => {
      const nodes = nodesNow(), p = nodes && placedAt(nodes, id); if (!p) return null;
      if (boxes && nodes.get(nodes.get(id)!.parent!)?.outline?.length) return [x, p[1], z]; // in a room: its floor is level, whatever the ground below does
      const h0 = heightAt(p[0], p[2]), h1 = heightAt(x, z);
      if (h0 !== null && h1 !== null && floats(nodes, nodes.get(id)!.kind, live.current.entries)) return [x, movedTo(nodes, p[1], { x: p[0], z: p[2], ground: h0 }, { x, z, ground: h1 }), z];
      return [x, h0 !== null && h1 !== null ? p[1] + h1 - h0 : p[1], z];
    };
    /** The things as they stand by now: the page may still show an edit of a moment ago as not made (as-asked.ts). */
    const nodesNow = () => { const n = buildNodes(); return n && asked.over(n); };
    const move = (id: string, to: [number, number, number] | null) => {
      const nodes = nodesNow(); if (!nodes || !to) return;
      const op = moveOp(nodes, id, to);
      if ('why' in op) { setNote({ text: op.why, bad: true }); return; }
      const e = entityOf(id);
      void shown(boxOfThing(id, to), 'stands', () => send([op], `Moved the ${shortKind(nodes.get(id)!.kind)} to (${to[0].toFixed(1)}, ${to[2].toFixed(1)}).`), () => e).then((names) => { if (names) asked.took(buildNodes() ?? nodes, op); });
    };
    const turns = new Turns(async (id, yaw) => {
      const nodes = nodesNow(); if (!nodes) return null;
      const op = turnOp(nodes, id, yaw);
      if ('why' in op) { setNote({ text: op.why, bad: true }); return null; }
      const e = entityOf(id), by = Math.round(yaw * 180 / Math.PI) % 360;
      const names = await shown(boxOfThing(id, null, yaw), 'stands', () => send([op], `Turned the ${shortKind(nodes.get(id)!.kind)} ${Math.abs(by)}° ${by > 0 ? 'left' : 'right'}.`), () => e);
      if (names) asked.took(buildNodes() ?? nodes, op);
      return names;
    }, () => !live.current.busy);
    /** Steps pressed for a thing that is still being placed: its turn comes as soon as the world has named it. */
    let coming: { yaw: number } | null = null;
    turnRef.current = {
      step: (way, held) => { const s = live.current.selected; if (coming) coming.yaw += way * TURN; else if (s && thingSelected()) turns.step(s, way * TURN, held); },
      letGo: () => turns.letGo(), go: () => turns.go(),
    };
    const remove = (id: string) => { const k = buildNodes()?.get(id)?.kind, e = entityOf(id); void shown(boxOfThing(id), 'goes', () => send([removeOp(id)], `Removed the ${k ? shortKind(k) : 'thing'}.`), () => e).then((names) => { if (names) asked.took(buildNodes() ?? new Map(), removeOp(id)); }); };
    removeRef.current = remove;
    // a ring on the selected thing, and where a drag would put it: interface only, never the thing itself
    const ring = new THREE.Mesh(new THREE.RingGeometry(0.7, 0.85, 40).rotateX(-Math.PI / 2), new THREE.MeshBasicMaterial({ color: '#ffb02e', depthTest: false, transparent: true, opacity: 0.9, side: THREE.DoubleSide }));
    /** The box of thing `id` at `to` (where it stands, if not said), turned by `by`; null when the page can't say how large it is. */
    const boxOfThing = (id: string, to?: readonly number[] | null, by = 0): Box | null => {
      const nodes = nodesNow(), n = nodes?.get(id), at = n && placedOf(nodes!, id), size = n && boxes?.thingSize(n, (k) => boxes!.kindSize(k, live.current.entries));
      return at && size ? { at: [...(to ?? at.p)] as Box['at'], yaw: at.yaw + by, size } : null;
    };
    /** Shows `b` until the edit `sent` is answered, and its thing is drawn. */
    const shown = (b: Box | null, how: 'stands' | 'goes', sent: () => Promise<Map<number, string> | null>, entity: (names: Map<number, string>) => string | null) => {
      const p = b && boxed; p?.ask(b!, how);
      const r = sent();
      if (p) void r.then((names) => { if (names) p.took(entity(names)); else p.refused(); });
      return r;
    };
    const entityOf = (id: string) => { const o = buildNodes()?.get(id)?.origin; return o && world()?.layer?.drawn?.has(o) ? o : entityId(id); };
    ring.renderOrder = 998; ring.visible = false; ring.name = 'build-ring'; w.scene?.add(ring);
    // Name's box while it is drawn and until it is named: interface only, never sent
    const box = new THREE.Mesh(new THREE.PlaneGeometry(1, 1).rotateX(-Math.PI / 2), new THREE.MeshBasicMaterial({ color: '#ffb02e', depthTest: false, transparent: true, opacity: 0.35, side: THREE.DoubleSide }));
    box.renderOrder = 997; box.visible = false; box.name = 'name-box'; w.scene?.add(box);
    const showBox = (a: THREE.Vector3, b: THREE.Vector3) => {
      box.visible = true; box.position.set((a.x + b.x) / 2, Math.max(a.y, b.y) + 0.06, (a.z + b.z) / 2);
      box.scale.set(Math.max(Math.abs(a.x - b.x), 0.01), 1, Math.max(Math.abs(a.z - b.z), 0.01));
    };
    boxRef.current = (on) => { if (!on) box.visible = false; };
    let press: { x: number; y: number; drag: boolean; from?: THREE.Vector3; shapes?: { by: number; shape: Shape; r: number } } | null = null, dragTo: THREE.Vector3 | null = null;
    // Ground: its code and its ring, from the first press on it
    let tool: Ground | null = null, round: InstanceType<Ground['GroundRing']> | null = null, last = 0;
    const lies = (x: number, z: number) => w.layer?.model?.terrain.sample(x, z) ?? heightAt(x, z) ?? 0;
    const stopShape = () => { if (press?.shapes) press = null; round?.hide(); setSize(''); if (w.controls) w.controls.enabled = true; };
    toolRef.current = () => { if (!tool) void loadAlone(() => import('./ground-tool.ts')).then((m) => { if (left) return; tool = m; round ??= new m.GroundRing(w.scene); }, () => setNote({ text: 'This tool did not load. Check your connection, then press Ground again.', bad: true })); };
    if (live.current.mode === 'ground') toolRef.current();
    const makeGround = async (g: Ground, s: Shape, from: THREE.Vector3, r: number) => {
      const nodes = buildNodes(), c: [number, number] = [from.x, from.z], mine = ++last, was = w.layer?.groundChanges?.count; if (!nodes) { stopShape(); return; }
      setBusy(true);
      const a = await g.ask(nodes, w.layer, s, c, r, live.current.pinned ?? [], live.current.entries).catch(() => ({ why: 'The page could not work this out. Nothing changed.' }) as Awaited<ReturnType<Ground['ask']>>);
      if ('why' in a) { setBusy(false); setNote({ text: a.why, bad: true }); if (a.at) setSelected(a.at); stopShape(); return; }
      const names = await send(a.ops, g.done(s, r, a.moved), (name) => {
        const w = g.inTheWay(buildNodes() ?? nodes, name, c, r); if (w) setSelected(w.id); return w?.says; // named, and ringed
      });
      // the ring stays until the ground is drawn as it is now
      const until = performance.now() + RING_WAITS_MS;
      while (names && !left && was !== undefined && w.layer?.groundChanges?.count === was && performance.now() < until) await new Promise((ok) => setTimeout(ok, 50));
      if (mine === last && !press?.shapes) stopShape();
    };
    const follow = setInterval(() => {
      if (press?.drag) return;
      const id = live.current.selected, nodes = buildNodes(), n = id ? nodes?.get(id) : undefined;
      // a place is ringed at its middle, where new Souls named to it arrive
      const mid = n && nodes && isPlace(nodes, n) ? placeMiddle(n) : null;
      const p = mid ? [mid[0], 0, mid[1]] as const : id && nodes ? placedAt(nodes, id) : null;
      const h = p && heightAt(p[0], p[2]); // a thing that stands higher than the ground is ringed where it stands: a boat on its water, a chair upstairs
      ring.visible = !!p; if (p) ring.position.set(p[0], (mid ? h ?? p[1] : Math.max(p[1], h ?? p[1])) + 0.05, p[2]);
    }, 100);
    /** Whether the selected node is a thing (a place is not dragged, moved or removed here). */
    const thingSelected = () => { const s = live.current.selected, n = s ? nodesNow()?.get(s) : undefined; return !!n && isThing(n); };

    // the box under the pointer, once a picture: the kind to be placed, or the selected thing while it is dragged
    let over: { x: number; y: number } | null = null, aiming = 0;
    let placed: { x: number; y: number } | null = null; // where one was just placed: no box for the next before the pointer leaves it
    const follows = () => {
      aiming = requestAnimationFrame(follows);
      const { mode: m, kind: k, selected: s, busy: b, entries: list } = live.current;
      const wait = turns.waiting; if (wait) { boxed!.aim(boxOfThing(wait.id, null, wait.yaw)); return; }
      if (b) { boxed!.aim(null); return; }
      if (press?.drag && !press.from && s && dragTo) { boxed!.aim(boxOfThing(s, landing(s, dragTo.x, dragTo.z))); return; }
      const size = m === 'place' && k && over && !press ? boxes!.kindSize(k, list) : null, g = size && over ? spotAt(over.x, over.y) : null;
      boxed!.aim(size && g ? { at: g.at.toArray(), yaw: g.yaw, size } : null);
    };
    void loadPreview().then((m) => {
      if (!m || left) return;
      boxed = new m.EditPreview({ scene: () => world()?.scene, drawn: (e) => world()?.layer?.drawn?.get(e), warm: (o) => { if (w.scene) w.renderer?.compile?.(o, camera, w.scene); } });
      boxes = m; aiming = requestAnimationFrame(follows);
    });

    const onDown = (e: PointerEvent) => {
      if (press?.shapes && e.pointerId !== press.shapes.by) { stopShape(); return; } // a second finger: nothing is made
      if (e.button !== 0 || e.target !== canvas) return;
      press = { x: e.clientX, y: e.clientY, drag: false }; dragTo = null;
      const { mode: m, selected: s, busy: b } = live.current;
      if (m === 'ground') {
        if (!live.current.shape) return; // the camera turns
        if (b || !tool) { press = null; e.stopPropagation(); e.preventDefault(); return; } // the last one is still on its way
        const g = groundAt(e.clientX, e.clientY); if (!g) return; // past the horizon: the camera
        press.drag = true; press.shapes = { by: e.pointerId, shape: live.current.shape!, r: 0 }; press.from = g; e.stopPropagation(); e.preventDefault(); if (w.controls) w.controls.enabled = false;
        setNote(null); setSelected(null); setSpot(null); return;
      }
      const from = m === 'name' && !b ? groundAt(e.clientX, e.clientY) : null;
      if (from) {
        // Name: a press on the ground draws a box (the camera holds still); a press that does not move is a click
        press.drag = true; press.from = from; e.stopPropagation(); e.preventDefault(); if (w.controls) w.controls.enabled = false;
        return;
      }
      if (m === 'select' && s && !b && thingSelected() && onThing(s, e.clientX, e.clientY)) {
        // a drag of the selected thing: the camera does not orbit while it is held
        press.drag = true; e.stopPropagation(); e.preventDefault(); if (w.controls) w.controls.enabled = false;
      }
    };
    const onMove = (e: PointerEvent) => {
      if (placed && Math.hypot(e.clientX - placed.x, e.clientY - placed.y) > 12) placed = null;
      over = e.target === canvas && !placed ? { x: e.clientX, y: e.clientY } : null;
      if (!press?.drag) return;
      if (press.shapes) {
        const p = press.shapes, c = press.from!; if (e.pointerId !== p.by) return;
        e.stopPropagation(); const to = groundAt(e.clientX, e.clientY); if (!to || Math.hypot(e.clientX - press.x, e.clientY - press.y) <= 6) return;
        p.r = tool!.radiusOf([c.x, c.z], [to.x, to.z]); round!.show([c.x, c.z], p.r, lies, camera.position.distanceTo(c)); setSize(tool!.shapeSaid(p.shape, p.r));
        return;
      }
      e.stopPropagation();
      const g = press.from ? groundAt(e.clientX, e.clientY) : spotAt(e.clientX, e.clientY)?.at; if (!g) return;
      if (!dragTo) setNote(null); // a drag begins: the last edit's words go
      dragTo = g;
      if (press.from) { if (Math.hypot(e.clientX - press.x, e.clientY - press.y) > 6) showBox(press.from, g); return; }
      ring.visible = !boxed; ring.position.set(g.x, g.y + 0.05, g.z);
    };
    const onUp = (e: PointerEvent) => {
      if (e.pointerType !== 'mouse') over = null; // a lifted finger points at nothing
      if (press?.shapes && e.pointerId !== press.shapes.by) return;
      const p = press; press = null; if (!p) return;
      if (p.shapes) {
        e.stopPropagation(); if (w.controls) w.controls.enabled = true;
        if (p.shapes.r && Math.hypot(e.clientX - p.x, e.clientY - p.y) > 6) void makeGround(tool!, p.shapes.shape, p.from!, p.shapes.r);
        else { stopShape(); setNote({ text: 'Press and drag: the further, the larger.' }); }
        return;
      }
      if (p.from) {
        e.stopPropagation(); if (w.controls) w.controls.enabled = true;
        const to = dragTo; dragTo = null;
        if (to && Math.hypot(e.clientX - p.x, e.clientY - p.y) > 6) {
          const nodes = buildNodes(), area = boxOf([p.from.x, p.from.z], [to.x, to.z]);
          setSelected(null); setSpot(null); setDraft({ area, at: nodes ? boxIn(nodes, area) : {} });
          return;
        }
        box.visible = false; setDraft(null);
        select(e.clientX, e.clientY);
        return;
      }
      if (p.drag) {
        e.stopPropagation(); if (w.controls) w.controls.enabled = true;
        const s = live.current.selected, to = dragTo; dragTo = null;
        if (Math.hypot(e.clientX - p.x, e.clientY - p.y) > 6) { if (s && to) move(s, landing(s, to.x, to.z)); return; }
        const other = pick(e.clientX, e.clientY); // no drag but a click: on another thing near the chosen one it means that one
        if (other && other !== s) select(e.clientX, e.clientY);
        return;
      }
      if (Math.hypot(e.clientX - p.x, e.clientY - p.y) > 6 || live.current.busy) return; // the camera orbited
      if (live.current.mode === 'place') {
        const nodes = buildNodes(), stands = spotAt(e.clientX, e.clientY), g = stands?.at, k = live.current.kind;
        if (!nodes || !g || !k) return;
        const op = placeOp(nodes, k, [g.x, g.y, g.z], stands.room);
        if ('why' in op) { setNote({ text: op.why, bad: true }); return; }
        const size = boxes?.kindSize(k, live.current.entries);
        placed = { x: e.clientX, y: e.clientY }; over = null; const mine = coming = { yaw: 0 };
        void shown(size ? { at: g.toArray(), yaw: stands.yaw, size } : null, 'stands', () => send([op], `Placed a ${shortKind(k)} at (${g.x.toFixed(1)}, ${g.z.toFixed(1)}).`), (names) => (names.has(1) ? entityId(names.get(1)!) : null)).then((names) => {
          const id = names?.get(1); if (coming === mine) coming = null;
          if (id) { asked.took(buildNodes() ?? nodes, op, id); setSelected(id); setSpot(null); if (mine.yaw) turns.step(id, mine.yaw); }
        });
        return;
      }
      select(e.clientX, e.clientY);
    };
    /** The browser took the press for itself (a second finger, a system gesture): nothing is placed or moved. */
    const onCancel = () => {
      if (press?.shapes) stopShape();
      over = null; dragTo = null; if (press?.drag && w.controls) w.controls.enabled = true;
      if (press?.from) box.visible = false;
      press = null;
    };
    let stepped = 0;
    const onKeyUp = () => turns.letGo(), onBlur = onKeyUp; // any key: where [ is typed with AltGr, its release can bear another name
    const onKey = (e: KeyboardEvent) => {
      if (typing(e.target)) return;
      if (e.key === 'Escape') { e.stopPropagation(); if (press?.shapes) stopShape(); else if (box.visible) setDraft(null); else if (live.current.selected) setSelected(null); else live.current.onClose(); return; }
      const s = live.current.selected, { mode: m } = live.current;
      if ((e.key === '[' || e.key === ']') && !e.metaKey && (!e.ctrlKey || e.altKey) && m !== 'name' && (coming || s && thingSelected())) { // held down it turns on, at the buttons' pace
        e.stopPropagation(); e.preventDefault(); if (e.repeat && e.timeStamp - stepped < EVERY_MS) return;
        stepped = e.timeStamp; turnRef.current.step(e.key === '[' ? 1 : -1, true); return;
      }
      if (!s || live.current.busy || m === 'name' || !thingSelected()) return;
      if (e.key === 'Delete' || e.key === 'Backspace') { e.stopPropagation(); e.preventDefault(); remove(s); return; }
      if (m !== 'select') return; // the arrows are the camera's while one places
      const arrow = ({ ArrowUp: [0, 1], ArrowDown: [0, -1], ArrowLeft: [-1, 0], ArrowRight: [1, 0] } as Record<string, [number, number]>)[e.key];
      if (!arrow) return;
      e.stopPropagation(); e.preventDefault();
      // up is away from the camera, right is the camera's right, on the ground
      const f = camera.getWorldDirection(new THREE.Vector3()).setY(0);
      if (f.lengthSq() < 1e-6) f.set(0, 0, -1);
      f.normalize();
      const p = nodesNow() && placedAt(nodesNow()!, s); if (!p) return;
      const dx = (arrow[1] * f.x - arrow[0] * f.z) * STEP, dz = (arrow[1] * f.z + arrow[0] * f.x) * STEP;
      move(s, landing(s, p[0] + dx, p[2] + dz));
    };
    host.addEventListener('pointerdown', onDown, true);
    window.addEventListener('pointermove', onMove, true);
    window.addEventListener('pointerup', onUp, true);
    window.addEventListener('pointercancel', onCancel, true);
    window.addEventListener('keydown', onKey, true); window.addEventListener('keyup', onKeyUp, true); window.addEventListener('blur', onBlur);
    return () => {
      left = true; turns.forget(); turnRef.current = { step() {}, letGo() {}, go() {} }; setBuildClicks(false); clearInterval(follow); cancelAnimationFrame(aiming); boxed?.dispose();
      host.removeEventListener('pointerdown', onDown, true);
      window.removeEventListener('pointermove', onMove, true);
      window.removeEventListener('pointerup', onUp, true);
      window.removeEventListener('pointercancel', onCancel, true);
      window.removeEventListener('keydown', onKey, true); window.removeEventListener('keyup', onKeyUp, true); window.removeEventListener('blur', onBlur);
      if (w.controls) w.controls.enabled = true;
      ring.removeFromParent(); ring.geometry.dispose(); (ring.material as THREE.Material).dispose();
      round?.dispose(); toolRef.current = () => {};
      box.removeFromParent(); box.geometry.dispose(); (box.material as THREE.Material).dispose(); boxRef.current = () => {};
    };
  }, [send]);
  useEffect(() => { if (!busy) turnRef.current.go(); }, [busy]);

  /** What Ground had ringed (what was in its way) is not chosen for the next tool. */
  const go = (to: typeof mode) => { setNote(null); if (mode === 'ground' || to === 'ground') setSelected(null); setMode(to); };
  const shownNodes = buildNodes(), nodes = shownNodes && asked.over(shownNodes), sel = selected ? nodes?.get(selected) : undefined;
  const turning = <TurnButtons step={(way, held) => turnRef.current.step(way, held)} letGo={() => turnRef.current.letGo()} />;
  return <div className="gp-card gp-build" data-build-bar={mode} role="toolbar" aria-label="Build">
    <div className="gp-head">
      <b className="gp-title">Build</b>
      <div className="gm-tool-group" role="group" aria-label="Build mode">
        <button type="button" className={'gp-btn gp-small' + (mode === 'place' ? ' gp-armed' : '')} data-build-mode="place" aria-pressed={mode === 'place'} onClick={() => go('place')}>Place</button>
        <button type="button" className={'gp-btn gp-small' + (mode === 'select' ? ' gp-armed' : '')} data-build-mode="select" aria-pressed={mode === 'select'} onClick={() => go('select')}>Select</button>
        <button type="button" className={'gp-btn gp-small' + (mode === 'name' ? ' gp-armed' : '')} data-build-mode="name" aria-pressed={mode === 'name'} onClick={() => go('name')}>Name</button>
        {groundOn && <button type="button" className={'gp-btn gp-small' + (mode === 'ground' ? ' gp-armed' : '')} data-build-mode="ground" aria-pressed={mode === 'ground'} onClick={() => { go('ground'); toolRef.current(); }}>Ground</button>}
      </div>
      <HandUndo creator={creator} busy={busy} setBusy={setBusy} setNote={setNote} turned={() => asked.forget()} />
      <button className="gp-icon" data-build-close="1" onClick={onClose} title="Close Build (Escape)" aria-label="close build">×</button>
    </div>
    {mode === 'name'
      ? <NameForm nodes={nodes} selected={selected} draft={draft} words={words} busy={busy} setWords={setWords}
        onName={(w) => {
          if (!nodes || !draft) return;
          const op = namePlaceOp(nodes, placeKind(nodes, pinned ?? []), draft.area, w, draft.at);
          if ('why' in op) { setNote({ text: op.why, bad: true }); return; }
          void send([op], `Named ${w.name.trim()}.`).then((names) => { const id = names?.get(1); if (id) { setDraft(null); setSelected(id); } });
        }}
        onSave={(w) => {
          const n = selected ? nodes?.get(selected) : undefined; if (!n) return;
          const sets = aboutSets(n.id, w, namingOf(n));
          if ('why' in sets) { setNote({ text: sets.why, bad: sets.why !== 'Nothing changed.' }); return; }
          void send(sets, `Saved the words of ${w.name.trim()}.`);
        }}
        onRemove={() => {
          const n = selected ? nodes?.get(selected) : undefined; if (!n || !nodes) return;
          const name = namingOf(n).name || shortKind(n.kind);
          if (isNamedPlace(nodes, n)) void send([removeOp(n.id)], `Removed the place ${name}.`).then((r) => { if (r) setSelected(null); });
          else void send(unnameSets(n.id), `Cleared the name of the ${shortKind(n.kind)}.`);
        }} />
      : mode === 'ground'
      ? <>
        <div className="gm-tool-group" role="group" aria-label="What a drag does to the ground">
          {SHAPES.map(([k, words]) => <button type="button" key={k} className={'gp-btn gp-small' + (shape === k ? ' gp-armed' : '')} data-ground-shape={k} aria-pressed={shape === k} onClick={() => { setNote(null); setShape(shape === k ? null : k); }}>{words}</button>)}
        </div>
        <p className="gp-dim" data-ground-size={size || undefined}>{size || (shape ? 'Press on the ground and drag: the further, the larger.' : 'Choose one. Until then a drag moves the camera.')}</p>
      </>
      : mode === 'place'
      ? <>
        <div className="gp-row">
          <input type="search" data-build-search="1" aria-label="search the world's kinds" placeholder={catalogue.length ? `Search ${catalogue.length} kinds` : 'Loading the world\'s kinds…'}
            value={q} onChange={(e) => { setNote(null); setQ(e.target.value); }} onKeyDown={(e) => { if (e.key === 'Enter' && hits[0]) setKind(hits[0].kind); }} />
          <span className="gp-dim" data-build-kind={kind || undefined}>{kind ? <>{shortKind(kind)}: {buildWords().place}</> : 'pick a kind'}</span>
        </div>
        <div className="gp-build-kinds" role="listbox" aria-label="kinds to place" data-build-kinds={catalogue.length} data-build-hits={hits.length}>
          {hits.slice(0, SHOWN).map((k) => <button type="button" key={k.kind} role="option" aria-selected={k.kind === kind} data-build-pick={k.kind}
            className={'gp-btn gp-small' + (k.kind === kind ? ' gp-armed' : '')} title={k.card || k.kind} onClick={() => { setNote(null); setKind(k.kind); }}>{k.name}</button>)}
          {hits.length > SHOWN && <span className="gp-dim">and {hits.length - SHOWN} more: type to narrow</span>}
          {catalogue.length > 0 && !hits.length && <span className="gp-dim">No kind matches “{q}”.</span>}
        </div>
        {sel && nodes && isThing(sel) && <div className="gp-row" data-build-placed={selected!}>
          <b>{shortKind(sel.kind)}</b>
          <span>{turning}{' '}<button className="gp-btn gp-small" data-build-remove="1" disabled={busy} onClick={() => removeRef.current(selected!)}>Remove</button></span>
        </div>}
      </>
      : sel && nodes && isPlace(nodes, sel)
        ? <div className="gp-row" data-build-selected={selected!} data-build-place="1">
          <span><b>{sel.placeName || shortKind(sel.kind)}</b> <span className="gp-dim">a place</span></span>
          <button className="gp-btn gp-small" data-build-arrival="1" disabled={busy} onClick={() => {
            const s = selected!, set = arrivalSet(nodes, s);
            if ('why' in set) { setNote({ text: set.why, bad: true }); return; }
            void send(set, `New Souls arrive at ${sel.placeName || 'this place'} from the next one born.`);
          }}>New Souls arrive here</button>
        </div>
      : sel
        ? <div className="gp-row" data-build-selected={selected!}>
          <span><b>{shortKind(sel.kind)}</b> <span className="gp-dim">{buildWords().chosen}</span></span>
          <span>
            {turning}{' '}
            <button className="gp-btn gp-small" data-build-remove="1" disabled={busy} onClick={() => removeRef.current(selected!)}>Remove</button>
          </span>
        </div>
        : <p className="gp-dim">{buildWords().select}</p>}
    {busy && <p className="gp-dim">Sending…</p>}
    {note && <p className={note.bad ? 'gp-bad' : 'gp-ok'} data-build-note={note.bad ? 'refused' : 'done'} data-refused={note.name} role="status">{note.text}</p>}
  </div>;
}

type Nodes = NonNullable<ReturnType<typeof buildNodes>>;
type Words = { name: string; aliases: string; what: string };
const field: CSSProperties = { flex: 1, minWidth: 0, padding: '4px 8px', borderRadius: 8, border: '1px solid rgba(0, 0, 0, .2)', font: 'inherit' };

/** K41: Name's form, for a box drawn (a new place) or a thing or place clicked (its words). */
function NameForm({ nodes, selected, draft, words, busy, setWords, onName, onSave, onRemove }: {
  nodes: Nodes | null; selected: string | null; draft: { area: [number, number][]; at: { in?: string; level?: number } } | null; words: Words; busy: boolean;
  setWords: (w: Words) => void; onName: (w: Naming) => void; onSave: (w: Naming) => void; onRemove: () => void;
}) {
  const sel = selected ? nodes?.get(selected) : undefined;
  if (!draft && !sel && selected) return <p className="gp-dim">Waiting for the world to show it…</p>;
  if (!draft && !sel) return <p className="gp-dim">{buildWords().name}</p>;
  const naming = (): Naming => ({ name: words.name, aliases: words.aliases.split(',').map((a) => a.trim()).filter(Boolean), what: words.what });
  const xs = draft?.area.map((p) => p[0]) ?? [], zs = draft?.area.map((p) => p[1]) ?? [];
  const inside = draft?.at.in ? nodes?.get(draft.at.in) : undefined;
  const what = draft
    ? <>A new place, {(Math.max(...xs) - Math.min(...xs)).toFixed(1)} by {(Math.max(...zs) - Math.min(...zs)).toFixed(1)} m{inside ? <>, in the {shortKind(inside.kind)}{draft.at.level !== undefined ? <> (level {draft.at.level})</> : null}</> : null}</>
    : <>{nodes && sel && isPlace(nodes, sel) ? 'A place' : `The ${shortKind(sel!.kind)}`}</>;
  const named = !!sel && !!nodes && (isNamedPlace(nodes, sel) || !!namingOf(sel).name);
  return <form data-build-name={draft ? 'new' : selected!} onSubmit={(e) => { e.preventDefault(); (draft ? onName : onSave)(naming()); }}>
    <div className="gp-row"><span className="gp-dim">{what}</span></div>
    <div className="gp-row"><input style={field} data-name-field="name" aria-label="name" placeholder="Name, e.g. the cinema" maxLength={120} value={words.name} onChange={(e) => setWords({ ...words, name: e.target.value })} autoFocus /></div>
    <div className="gp-row"><input style={field} data-name-field="aliases" aria-label="aliases" placeholder="Other names, by commas" value={words.aliases} onChange={(e) => setWords({ ...words, aliases: e.target.value })} /></div>
    <div className="gp-row"><input style={field} data-name-field="what" aria-label="description" placeholder="What it is (optional)" value={words.what} onChange={(e) => setWords({ ...words, what: e.target.value })} /></div>
    <div className="gp-row">
      <button className="gp-btn gp-small" type="submit" data-name-send={draft ? 'name' : 'save'} disabled={busy || !words.name.trim()}>{draft ? 'Name it' : 'Save'}</button>
      {!draft && named && <button className="gp-btn gp-small" type="button" data-name-remove="1" disabled={busy} onClick={onRemove}>{nodes && isNamedPlace(nodes, sel!) ? 'Remove place' : 'Clear name'}</button>}
    </div>
  </form>;
}
