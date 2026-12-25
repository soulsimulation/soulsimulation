// The pictures of models, packed by the graphics card once they are on it (#10595): a quarter of the card's memory at the
// same size. Asked for with `?tex=packed`; otherwise this file is not loaded.
//
// A model comes up with its plain pictures as always. Then, a small part a frame, the card packs one picture after another
// (pack-on-card.ts), compares what came of it with the plain one, and only a picture that came close enough takes the plain
// one's place. The page's texture objects stay the same ones and change what they wear, so no material changes and no
// program is built again. Whatever does not work out leaves the plain picture where it is: a card that cannot read the
// format, a size that is no multiple of 4, a picture that lost too much, an answer that never comes.
// The plain picture comes back from its file (model-pictures.ts) when the card is lost, for another view, or when somebody
// needs its points.
import * as THREE from 'three';
import { arrivalGate } from './lazy-assets.ts';
import { everyone, leftCard, mayLeave, type Packing, pointsBack, setPacking, wayOf } from './model-pictures.ts';
import { CardPacker, type Closeness, LARGEST, levelsOf, type Task } from './pack-on-card.ts';

type Source = THREE.Texture['source'];
type Level = { data: null; width: number; height: number };
/** A packed picture: what it wears instead of `plain`, for one way of sampling. */
type Packed = { source: Source; plain: Source; way: string; levels: Level[]; card: THREE.WebGLRenderer };
type Properties = { properties: { has(o: object): boolean; get(o: object): { __webglTexture?: WebGLTexture } } };

/** What a packed picture must keep. dB over all points for the full size and for each smaller step; and how many of its blocks may be far off. */
export const CLOSE = { dB: 42, smaller: 30, far: 0.002 };
export const closeEnough = (l: readonly Closeness[]): boolean =>
  l.length > 0 && l[0].dB >= CLOSE.dB && l.every((x) => x.dB >= CLOSE.smaller && x.alpha >= CLOSE.dB) && l[0].far <= CLOSE.far;
/** Blocks a frame. While somebody sees the world, a part may take the card TAKES ms: it begins small and grows only where the
 *  card's own clock can be read. Behind the arrival card, more. */
const PART = { least: 1024, first: 2048, most: 16384, behind: 65536 }, TAKES = 1.6;
export const nextPart = (now: number, ms: number): number => (ms > TAKES ? Math.max(PART.least, now >> 1) : ms < TAKES / 2.5 ? Math.min(PART.most, now * 2) : now);
/** Smaller ones would free next to nothing. */
const SMALLEST = 128 * 128;

/** What happened so far (probes): pictures packed, left plain and why, bytes freed on the card and bytes of those
 *  that stay plain; the longest time the page spent
 *  on one part and on taking an answer, and the longest the card took for a part, in ms (partsMs, answersMs: all
 *  together); blocks a part now. */
export const packedStats = { packed: 0, freed: 0, plain: 0, left: {} as Record<string, number>, back: 0, partMs: 0, partsMs: 0, cardMs: 0, blocks: 0, answerMs: 0, answersMs: 0, waiting: 0, busy: false, say: [] as unknown[],
  /** For a proof: blocks a frame, when it does not want to wait; and nothing is packed yet, so that it can look first. */ part: 0, hold: false };
if (typeof window !== 'undefined') (window as unknown as { __packedPictures?: unknown }).__packedPictures = packedStats;
const leave = (why: string, t?: THREE.Texture) => {
  packedStats.left[why] = (packedStats.left[why] ?? 0) + 1; const i = t?.image as { width?: number; height?: number } | undefined; packedStats.plain += Math.round((i?.width ?? 0) * (i?.height ?? 0) * 16 / 3);
};

const bytesOf = (levels: readonly Level[], a: (l: Level) => number) => levels.reduce((n, l) => n + a(l), 0);

/** Packs for one renderer; the undo gives every picture back plain. */
export function packPictures(renderer: THREE.WebGLRenderer, frame: (f: () => void) => void = (f) => { requestAnimationFrame(f); }, make: (gl: WebGL2RenderingContext) => CardPacker = (gl) => new CardPacker(gl)): () => void {
  const gl = renderer.getContext() as WebGL2RenderingContext; let packer = make(gl);
  const onCard = (renderer as unknown as Properties).properties;
  if (!everyone || !packer.reads('bc7')) { leave('card'); return () => {}; }
  const of = new WeakMap<Source, Packed>(), ways = new WeakMap<Source, Map<string, Packed>>();
  /** Pictures that stay plain on this card. */
  const never = new WeakSet<Source>(), queued = new Set<THREE.Texture>();
  let ended = false, asked = false, making = false, job: Generator<boolean> | null = null;

  const wearing = function* (s: Source) { for (const r of everyone!) { const t = r.deref(); if (!t) everyone!.delete(r); else if (t.source === s) yield t; } };
  function put(t: THREE.Texture, p: Packed) {
    t.dispose(); t.source = p.source; t.format = THREE.RGBA_BPTC_Format as never; t.mipmaps = p.levels.slice() as never; t.generateMipmaps = false; t.version++;
  }
  function takeOff(t: THREE.Texture, p: Packed) {
    t.dispose(); t.source = p.plain; t.format = THREE.RGBAFormat; t.mipmaps = []; t.generateMipmaps = true; t.needsUpdate = true;
  }
  function forget(p: Packed) { const w = ways.get(p.plain); if (w?.get(p.way) === p) { w.delete(p.way); packedStats.back++; packedStats.packed--; } }
  function allBack(p: Packed) { forget(p); for (const t of wearing(p.source)) takeOff(t, p); }

  const me: Packing = {
    packed: (s) => of.has(s),
    plain(t) { if (ended || queued.has(t)) return; queued.add(t); packedStats.waiting = queued.size; packedStats.busy = true; next(); },
    empty(t) {
      const p = of.get(t.source); if (making || !p) return;
      never.add(p.plain); queueMicrotask(() => { if (of.get(t.source) === p) allBack(p); });   // never while three is in the middle of it
    },
    async unpack(t) { const p = of.get(t.source); if (!p) return; await pointsBack(p.plain); if (of.get(t.source) === p) allBack(p); },
    adopt(t) {
      const p = ways.get(t.source)?.get(wayOf(t)); if (!p || ended) return false;
      for (const other of wearing(p.source)) if (onCard.has(other)) { put(t, p); return true; }
      forget(p); return false;
    },
  };

  /** Why a picture that is on the card stays as it is; null when it can be packed. */
  function unfit(t: THREE.Texture): string | null {
    const i = t.image as { width?: number; height?: number } | null, w = i?.width ?? 0, h = i?.height ?? 0;
    if (of.has(t.source) || never.has(t.source)) return 'known';
    if (!mayLeave(t.source)) return 'held';
    if (!onCard.has(t) || !onCard.get(t).__webglTexture) return 'gone';
    if (w % 4 || h % 4) return 'size';
    if (w * h < SMALLEST) return 'small';
    if (Math.max(w, h) > LARGEST) return 'large';
    if (t.format !== THREE.RGBAFormat || t.type !== THREE.UnsignedByteType || !t.generateMipmaps || t.flipY || t.premultiplyAlpha || (t.colorSpace !== THREE.SRGBColorSpace && t.colorSpace !== THREE.NoColorSpace)) return 'kind';
    return null;
  }
  function* one(t: THREE.Texture): Generator<boolean> {
    const no = unfit(t); if (no) { if (no !== 'known') leave(no, t); return; }
    const plain = t.source, way = wayOf(t), { width: w, height: h } = t.image as { width: number; height: number }, n = levelsOf(w, h), shown = t.colorSpace === THREE.SRGBColorSpace;
    const levels: Level[] = Array.from({ length: n }, (_, i) => ({ data: null, width: Math.max(1, w >> i), height: Math.max(1, h >> i) }));
    const source = new THREE.TextureSource({ width: w, height: h }) as Source; source.dataReady = false; source.version = 1;
    const p: Packed = { source, plain, way, levels, card: renderer };
    // room for it, made by three, so that three knows it; worn by nobody yet
    const first = Object.assign(new THREE.Texture(), { isCompressedTexture: true, wrapS: t.wrapS, wrapT: t.wrapT, magFilter: t.magFilter, minFilter: t.minFilter, anisotropy: t.anisotropy, internalFormat: t.internalFormat, type: t.type, flipY: t.flipY, unpackAlignment: t.unpackAlignment, colorSpace: t.colorSpace });
    of.set(source, p);
    try {
      making = true; put(first, p); renderer.initTexture(first); making = false;
      const from = onCard.get(t).__webglTexture!, to = onCard.get(first).__webglTexture!, task: Task = { from, to, w, h, levels: n, shown };
      const still = () => !ended && t.source === plain && onCard.has(t) && onCard.get(t).__webglTexture === from && mayLeave(plain);
      for (const work of [packer.parts('bc7', task, part), packer.measure(task, part)]) for (const full of work) { yield full; if (!still()) return leave('gone'); }
      const fence = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0); if (!fence) return leave('answer'); gl.flush();
      for (let i = 0; gl.getSyncParameter(fence, gl.SYNC_STATUS) !== gl.SIGNALED; i++) { if (i > 600 || !still()) { gl.deleteSync(fence); return leave(i > 600 ? 'answer' : 'gone'); } yield false; }
      gl.deleteSync(fence);
      const t0 = performance.now(), came = packer.closeness(task), held = performance.now() - t0; packedStats.answerMs = Math.max(packedStats.answerMs, held); packedStats.answersMs += held;
      const close = closeEnough(came); if (packedStats.say.length < 2000) packedStats.say.push({ w, h, shown, close, levels: came.map((x) => [+x.dB.toFixed(1), +x.far.toFixed(4)]) });
      if (!close) { never.add(plain); return leave('close', t); }
      const w8 = ways.get(plain) ?? new Map<string, Packed>(); ways.set(plain, w8); w8.set(way, p);
      making = true;
      for (const x of wearing(plain)) if (wayOf(x) === way && onCard.has(x)) { put(x, p); renderer.initTexture(x); }
      making = false; leftCard(plain, way);
      packedStats.packed++; packedStats.freed += bytesOf(levels, (l) => l.width * l.height * 4 - Math.ceil(l.width / 4) * Math.ceil(l.height / 4) * 16);
    } finally { making = false; first.dispose(); }   // its room stays for as long as another wears it
  }
  let blocks: number = PART.first; const part = () => packedStats.part || (arrivalGate.pending() ? PART.behind : blocks);
  // the card's own clock, one part at a time; what it says of a part of the usual size sets the next one's
  type Clock = { TIME_ELAPSED_EXT: number; GPU_DISJOINT_EXT: number }; let clock: Clock | null | undefined, asking: { query: WebGLQuery; usual: boolean } | null = null;
  /** `work` says whether it was a part of the full size. */
  function clocked(work: () => boolean): void {
    if (clock === undefined) clock = gl.getExtension('EXT_disjoint_timer_query_webgl2') as Clock | null;
    if (asking && gl.getQueryParameter(asking.query, gl.QUERY_RESULT_AVAILABLE)) {
      const ms = gl.getParameter(clock!.GPU_DISJOINT_EXT) ? NaN : gl.getQueryParameter(asking.query, gl.QUERY_RESULT) / 1e6; gl.deleteQuery(asking.query);
      if (asking.usual && ms >= 0) { packedStats.cardMs = Math.max(packedStats.cardMs, ms); packedStats.blocks = blocks = nextPart(blocks, ms); }
      asking = null;
    }
    const query = clock && !asking ? gl.createQuery() : null; if (!query) { work(); return; }
    const usual = !packedStats.part && !arrivalGate.pending(), mine: NonNullable<typeof asking> = { query, usual: false }; asking = mine; gl.beginQuery(clock!.TIME_ELAPSED_EXT, query); try { mine.usual = work() && usual; } finally { gl.endQuery(clock!.TIME_ELAPSED_EXT); }
  }

  function next() { if (!asked && !ended) { asked = true; frame(step); } }
  function step() {
    asked = false; if (ended || gl.isContextLost()) return;
    if (packedStats.hold) { setTimeout(next, 250); return; }
    const t0 = performance.now(); let touched = false;
    try {
      if (!packer.ready()) return next();
      touched = true;
      let done: boolean | undefined = true; if (job) { const now = job; clocked(() => { const r = now.next(); done = r.done; return r.value === true; }); }
      if (done) { const t = queued.values().next().value; if (t) { queued.delete(t); packedStats.waiting = queued.size; job = one(t); } else job = null; }
    } catch (e) { leave('error'); console.warn('pictures stay plain', e); if (!job) { queued.clear(); ended = true; } job = null; }
    if (touched) renderer.resetState();
    const spent = performance.now() - t0; packedStats.partMs = Math.max(packedStats.partMs, spent); packedStats.partsMs += spent;
    packedStats.busy = !!job || !!queued.size; if (packedStats.busy) next();
  }

  const allPlain = () => { job?.return(undefined); job = null; queued.clear(); packedStats.waiting = 0; for (const r of [...everyone!]) { const t = r.deref(), p = t && of.get(t.source); if (p) { forget(p); takeOff(t, p); } } };
  // Everything on a lost card is gone: the plain pictures are asked for again as after any lost card, and packed again then.
  const lost = () => { allPlain(); packer = make(gl); asking = null; clock = undefined; }, canvas = renderer.domElement;
  const back = () => { if (!packer.reads('bc7')) ended = true; };
  canvas.addEventListener('webglcontextlost', lost); canvas.addEventListener('webglcontextrestored', back);
  try { packer.ready(); } catch { /* said when the first picture asks */ }   // its programs are built from now on, while the arrival card is up
  setPacking(me);
  for (const r of everyone) { const t = r.deref(); if (t && onCard.has(t)) me.plain(t); }   // those that were there first
  return () => { if (!ended) allPlain(); ended = true; canvas.removeEventListener('webglcontextlost', lost); canvas.removeEventListener('webglcontextrestored', back); packer.dispose(); setPacking(null); };
}
