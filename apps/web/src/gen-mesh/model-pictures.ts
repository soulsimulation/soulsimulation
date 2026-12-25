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
type Kept = { bytes: Bytes; cap: number; held: number; asked: Set<THREE.Texture>; coming: Promise<void> | null };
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
  constructor(image?: TexImageSource) { super(image as never); this.onUpdate = uploaded; }
}
/** `t`'s picture can be decoded from `bytes` at any time, so its decoded copy may go. */
export function keepBytes(t: ModelPicture, bytes: Bytes, by: Decode): void {
  decode = by; kept.set(t.source, { bytes, cap: Infinity, held: 0, asked: new Set(), coming: null });
}
/** The page shrank this picture to `cap` points on its longer side: so it is when it is decoded again. */
export function shrunkTo(t: THREE.Texture, cap: number): void { const k = kept.get(t.source); if (k) k.cap = cap; }

const gone = (s: Source) => s.dataReady === false;
function uploaded(t: THREE.Texture): void {
  const s = t.source, k = kept.get(s); if (!k) return;
  if (gone(s)) { k.asked.add(t); void again(s, k); return; }
  if (k.held) return;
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
/** The decoded pictures of `textures` are there again, for a card that does not have them yet. */
export async function picturesBack(textures: Iterable<THREE.Texture>): Promise<void> {
  await Promise.all([...textures].map((t) => { const k = kept.get(t.source); return k && gone(t.source) ? again(t.source, k) : undefined; }));
}
/** Keeps `t`'s decoded copy until the undo: whoever takes it off the card can show it again at once. */
export async function holdPicture(t: THREE.Texture): Promise<() => void> {
  const k = kept.get(t.source); if (!k) return () => {};
  k.held++; drawn.delete(t.source); await picturesBack([t]);
  let mine = true; return () => { if (mine) { mine = false; k.held--; } };
}
