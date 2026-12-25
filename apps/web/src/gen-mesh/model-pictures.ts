// The pictures of imported models, held once (#10584). A picture that is on the graphics card was also kept decoded by
// the page, four bytes a point, for as long as the page was open. Now the decoded copy is closed once the card has it, and
// the picture's file, which the model holds anyway and which is some twenty times smaller, is decoded again when a card
// asks for it: a restored context, a new view, another renderer, a clone with another way of sampling.
//
// three reads `source.dataReady` before it fills a texture. With it false it makes the texture's room and leaves it empty,
// and then calls the texture's onUpdate, which is where an empty one is noticed. Models shown again in a new view wait for
// their pictures (gltf-assets.ts), so an empty one is only ever seen for a moment after a lost context.
import * as THREE from 'three';
import { PACKED } from './picture-sizes.ts';

type Source = THREE.Texture['source'];
type Bytes = () => Blob;
type Kept = { bytes: Bytes; cap: number; held: number; /** The ways of sampling a card has had it in. */ ways: Set<string>; asked: Set<THREE.Texture>; coming: Promise<void> | null };
type Decode = (job: { file: Blob; cap: number }) => Promise<ImageBitmap>;
const kept = new WeakMap<Source, Kept>();
/** On the card since the last sweep; their decoded copies go together, when nothing more has been uploaded for a while. */
const drawn = new Set<Source>();
const AFTER_MS = 2000, AT_ONCE = 4;
let decode: Decode | null = null, timer: ReturnType<typeof setTimeout> | undefined;
/** Closed copies and their bytes, and pictures decoded a second time, since the page opened (probes). */
export const pictureStats = { closed: 0, bytes: 0, again: 0 };

/** Who packs pictures on the card, when the page asked for that (pack-pictures.ts, #10595). A packed picture has a source of
 *  its own that no file is known for here; everybody who needs the points themselves gets the plain one back first. */
export type Packing = {
  packed(s: Source): boolean;
  /** `t` is on the card, plain. */ plain(t: THREE.Texture): void;
  /** A card made room for `t` that nobody filled. */ empty(t: THREE.Texture): void;
  /** The plain picture is worn again, once its points are there. */ unpack(t: THREE.Texture): Promise<void>;
  /** `t` wears the packed picture, if the card has it in the way `t` asks for. */ adopt(t: THREE.Texture): boolean;
};
let packing: Packing | null = null;
export const setPacking = (p: Packing | null): void => { packing = p; };
/** Every model's picture there is, on a page that packs them. */
export const everyone: Set<WeakRef<ModelPicture>> | null = PACKED ? new Set() : null;

/** A model's picture. A clone shares its source and is one too. */
export class ModelPicture extends THREE.Texture {
  constructor(image?: TexImageSource) { super(image as never); this.onUpdate = uploaded; everyone?.add(new WeakRef(this)); }
  get isCompressedTexture(): boolean { return packing?.packed(this.source) ?? false; }
  /** Once the decoded copy is gone, an update alone does not ask for it: the card has the picture. Another way of sampling
   *  needs it in new room, and then it is decoded first, while the card goes on showing what it has. */
  override set needsUpdate(value: boolean) {
    if (value && packing?.packed(this.source)) { this.version++; return; }   // the card has it; there is nothing to fill it with again
    const k = value ? kept.get(this.source) : undefined;
    if (!k || !gone(this.source)) super.needsUpdate = value;
    else if (this.version === 0 || k.ways.has(wayOf(this))) this.version++;
    else { k.asked.add(this); void again(this.source, k); }
  }
}
/** What three keeps separate room on the card for (WebGLTextures.getTextureCacheKey). */
export const wayOf = (t: THREE.Texture) => [t.wrapS, t.wrapT, t.magFilter, t.minFilter, t.anisotropy, t.internalFormat, t.format, t.type, t.generateMipmaps, t.premultiplyAlpha, t.flipY, t.unpackAlignment, t.colorSpace].join();
/** `t`'s picture can be decoded from `bytes` at any time, so its decoded copy may go. */
export function keepBytes(t: ModelPicture, bytes: Bytes, by: Decode, cap = Infinity): void {
  decode = by; if (!kept.has(t.source)) kept.set(t.source, { bytes, cap, held: 0, ways: new Set(), asked: new Set(), coming: null });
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
  if (packing?.packed(t.source)) return packing.empty(t);
  const s = t.source, k = kept.get(s); if (!k) return;
  if (gone(s)) { k.asked.add(t); void again(s, k); return; }
  k.ways.add(wayOf(t)); if (k.held) return;
  packing?.plain(t);
  drawn.add(s); clearTimeout(timer); timer = setTimeout(sweep, AFTER_MS);
}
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
      for (const t of k.asked) t.needsUpdate = true;
    } catch { /* it is asked for again with the next upload */ } finally { next(); k.asked.clear(); k.coming = null; }
  })();
}
/** A plain picture that may be packed: it has a file to come back from, and nobody is holding it. */
export const mayLeave = (s: Source): boolean => { const k = kept.get(s); return !!k && !k.held && !k.coming; };
/** The card no longer has `s` in this way of sampling. */
export const leftCard = (s: Source, way: string): void => { kept.get(s)?.ways.delete(way); };
/** The points of a plain picture are there. */
export async function pointsBack(s: Source): Promise<void> { const k = kept.get(s); if (k && gone(s)) await again(s, k); }
/** The decoded pictures of `textures` are there again, for a card that does not have them yet. */
export async function picturesBack(textures: Iterable<THREE.Texture>): Promise<void> {
  textures = [...textures]; if (packing) await Promise.all([...textures].map((t) => packing!.packed(t.source) ? packing!.unpack(t) : undefined));
  await Promise.all([...textures].map((t) => { const k = kept.get(t.source); return k && gone(t.source) ? again(t.source, k) : undefined; }));
}
/** Of `textures`, the pictures an earlier file brought and the card has only in another way of sampling: decoded again before
 *  the new file is shown, so that it never appears with an empty picture. */
export const picturesForRoom = (textures: Iterable<THREE.Texture>): Promise<void> =>
  picturesBack([...textures].filter((t) => !kept.get(t.source)?.ways.has(wayOf(t)) && !packing?.adopt(t)));
/** Keeps `t`'s decoded copy until the undo: whoever takes it off the card can show it again at once. */
export async function holdPicture(t: THREE.Texture): Promise<() => void> {
  if (packing?.packed(t.source)) await packing.unpack(t);
  const k = kept.get(t.source); if (!k) return () => {};
  k.held++; drawn.delete(t.source); await picturesBack([t]);
  let mine = true; return () => { if (mine) { mine = false; k.held--; } };
}
