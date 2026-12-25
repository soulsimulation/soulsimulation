// The pictures of imported models, held once (#10584). A picture that is on the graphics card was also kept decoded by
// the page, four bytes a point, for as long as the page was open. Now the decoded copy is closed once the card has it, and
// the picture's file, which the model holds anyway and which is some twenty times smaller, is decoded again when a card
// asks for it: a restored context, a new view, another renderer, a clone with another way of sampling.
//
// three reads `source.dataReady` before it fills a texture. With it false it makes the texture's room and leaves it empty,
// and then calls the texture's onUpdate, which is where an empty one is noticed. Models shown again in a new view wait for
// their pictures (gltf-assets.ts), so an empty one is only ever seen for a moment after a lost context.
import * as THREE from 'three';

type Source = THREE.Texture['source'];
type Bytes = () => Blob;
type Kept = { bytes: Bytes; cap: number; held: number; /** The ways of sampling a card has made room for. */ ways: Set<string>; /** On a card with an empty picture, until it is decoded. */ asked: Set<THREE.Texture>; /** Every texture that shows this picture. */ worn: Set<WeakRef<THREE.Texture>>; failed: number; retry?: ReturnType<typeof setTimeout>; coming: Promise<void> | null };
type Decode = (job: { file: Blob; cap: number }) => Promise<ImageBitmap>;
const kept = new WeakMap<Source, Kept>();
/** On the card since the last sweep; their decoded copies go together, when nothing more has been uploaded for a while. */
const drawn = new Set<Source>();
const AFTER_MS = 2000, AT_ONCE = 4;
let decode: Decode | null = null, timer: ReturnType<typeof setTimeout> | undefined;
/** Closed copies and their bytes, and pictures decoded a second time, since the page opened (probes). */
export const pictureStats = { closed: 0, bytes: 0, again: 0 };

/** A model's picture. A clone shares its source and is one too. */
export class ModelPicture extends THREE.Texture {
  constructor(image?: TexImageSource) { super(image as never); this.onUpdate = uploaded; this.addEventListener('dispose', left); }
  override copy(from: THREE.Texture): this { super.copy(from); kept.get(this.source)?.worn.add(new WeakRef<THREE.Texture>(this)); return this; }
  /** Once the decoded copy is gone, an update alone does not ask for it: the card has the picture. Another way of sampling
   *  needs it in new room, and then it is decoded first, while the card goes on showing what it has. */
  override set needsUpdate(value: boolean) {
    const k = value ? kept.get(this.source) : undefined;
    if (!k || !gone(this.source)) super.needsUpdate = value;
    else if (this.version === 0 || k.ways.has(wayOf(this))) this.version++;
    else { k.asked.add(this); void again(this.source, k); }
  }
}
/** What three keeps separate room on the card for (WebGLTextures.getTextureCacheKey). */
const wayOf = (t: THREE.Texture) => [t.wrapS, t.wrapT, t.magFilter, t.minFilter, t.anisotropy, t.internalFormat, t.format, t.type, t.generateMipmaps, t.premultiplyAlpha, t.flipY, t.unpackAlignment, t.colorSpace].join();
/** `t`'s picture can be decoded from `bytes` at any time, so its decoded copy may go. */
export function keepBytes(t: ModelPicture, bytes: Bytes, by: Decode, cap = Infinity): void {
  decode = by; if (!kept.has(t.source)) kept.set(t.source, { bytes, cap, held: 0, ways: new Set(), asked: new Set(), worn: new Set(), failed: 0, coming: null });
  kept.get(t.source)!.worn.add(new WeakRef<THREE.Texture>(t));
}
/** One picture as the download worker gave it, for every file that holds the same (#10584): the same bytes at the same
 *  size share one source, so the card has them once, however many files bring them. */
export type SharedPicture = { source: Source; key: string | undefined; files: number; worn: boolean };
const byKey = new Map<string, WeakRef<SharedPicture>>(), sharedOf = new WeakMap<Source, SharedPicture>();
/** The picture for a file being read: from its bitmap, or, with none, the one an earlier file brought. Null when that one
 *  is gone. Each one taken is given back with `leavePicture` when the file has been read. */
export function takePicture(bitmap: ImageBitmap | null, key?: string): SharedPicture | null {
  const known = key ? byKey.get(key)?.deref() : undefined;
  if (known) { bitmap?.close(); known.files++; return known; }
  if (!bitmap) return null;
  const p: SharedPicture = { source: new THREE.Texture(bitmap).source, key, files: 1, worn: false };
  p.source.version = 1; sharedOf.set(p.source, p);   // held by its source, so it lives as long as any texture wears it
  if (key) byKey.set(key, new WeakRef(p));
  return p;
}
export function leavePicture(p: SharedPicture): void {
  if (--p.files || p.worn) return;
  if (p.key && byKey.get(p.key)?.deref() === p) byKey.delete(p.key);
  (p.source.data as ImageBitmap | null)?.close?.();
}
/** A texture of its own for the material that asks, on the shared picture. */
export function wear(p: SharedPicture): ModelPicture {
  const t = new ModelPicture(); t.source = p.source; t.version = 1; p.worn = true;   // its own version only: the card is not asked to take the picture again
  return t;
}
/** The page shrank this picture to `cap` points on its longer side: so it is when it is decoded again. */
export function shrunkTo(t: THREE.Texture, cap: number): void { const k = kept.get(t.source); if (k) k.cap = cap; }
/** `t`'s picture was shrunk before it came here, or by the page. */
export const isShrunk = (t: THREE.Texture): boolean => Number.isFinite(kept.get(t.source)?.cap ?? Infinity);

const gone = (s: Source) => s.dataReady === false;
function uploaded(t: THREE.Texture): void {
  const s = t.source, k = kept.get(s); if (!k) return;
  k.ways.add(wayOf(t));
  if (gone(s)) { k.asked.add(t); void again(s, k); return; }
  // three counts a picture's uploads once for all its ways of sampling, so the room of the next one is only filled if the
  // picture has changed since. Without this only the first came back after a lost context.
  if (k.ways.size > 1) s.needsUpdate = true;
  if (k.held) return;
  drawn.add(s); clearTimeout(timer); timer = setTimeout(sweep, AFTER_MS);
}
/** A texture given back may have been the last to wear its picture this way, and then the card's room is gone too: whoever
 *  brings the picture next has it decoded before it is shown (#10667). */
const left = ({ target: t }: { target: THREE.Texture }): void => { kept.get(t.source)?.ways.delete(wayOf(t)); };
function sweep(): void { timer = undefined; for (const s of drawn) close(s); drawn.clear(); }
function close(s: Source): void {
  const k = kept.get(s), image = s.data as ImageBitmap | null;
  if (!k || k.held || gone(s) || typeof image?.close !== 'function' || !image.width) return;
  const { width, height } = image;
  s.data = { width, height }; s.dataReady = false; image.close();
  pictureStats.closed++; pictureStats.bytes += width * height * 4;
}

let running = 0; const line: (() => void)[] = [];
const turn = async () => { if (running >= AT_ONCE) await new Promise<void>((go) => line.push(go)); else running++; };
const next = () => { const go = line.shift(); if (go) go(); else running--; };
function again(s: Source, k: Kept): Promise<void> {
  return k.coming ??= (async () => {
    await turn();
    try {
      const image = await decode!({ file: k.bytes(), cap: k.cap });
      s.data = image; s.dataReady = true; pictureStats.again++;
      // Of several that wear the picture alike, three tells only of the first that their common room is empty. That one may
      // never be drawn again, so all of them bring the picture.
      const ways = new Set([...k.asked].map(wayOf));
      for (const x of k.worn) { const t = x.deref(); if (!t) k.worn.delete(x); else if (t.source === s && ways.has(wayOf(t))) t.needsUpdate = true; }
      k.asked.clear(); k.failed = 0;
    } catch {   // the card has made its room and does not ask twice, so it is tried again from here: after 1 s, 2 s, 4 s … 64 s
      clearTimeout(k.retry); if (k.asked.size) k.retry = setTimeout(() => { if (gone(s)) void again(s, k); }, 1000 * 2 ** Math.min(k.failed++, 6));
    } finally { next(); k.coming = null; }
  })();
}
/** The decoded pictures of `textures` are there again, for a card that does not have them yet, and stay until it has them. */
export async function picturesBack(textures: Iterable<THREE.Texture>): Promise<void> {
  await Promise.all([...textures].map((t) => { const k = kept.get(t.source); drawn.delete(t.source); return k && gone(t.source) ? again(t.source, k) : undefined; }));
}
/** Of `textures`, the pictures an earlier file brought and the card has only in another way of sampling: decoded again before
 *  the new file is shown, so that it never appears with an empty picture. */
export const picturesForRoom = (textures: Iterable<THREE.Texture>): Promise<void> =>
  picturesBack([...textures].filter((t) => !kept.get(t.source)?.ways.has(wayOf(t))));
/** Keeps `t`'s decoded copy until the undo: whoever takes it off the card can show it again at once. */
export async function holdPicture(t: THREE.Texture): Promise<() => void> {
  const k = kept.get(t.source); if (!k) return () => {};
  k.held++; drawn.delete(t.source); await picturesBack([t]);
  let mine = true; return () => { if (mine) { mine = false; k.held--; } };
}
