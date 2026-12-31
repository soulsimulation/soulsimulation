// #8120: how a device takes in imported models: all that are asked for, at once, as ever, but for a phone in a world with very many things. There one
// is under way at a time, from the file's download to its pictures being on the graphics card, and in the download worker one picture unpacked at a time and shrunk at once
// (asset-fetch.ts): unpacked pictures are many times their file, and a big world's, all together, ended the page on an iPhone 12.
// `?modelLoads=<how many>,<largest side in px>` to compare; 0 for how many: no limit, 0 px: pictures as in the file, all at once.

export class ModelLoads {
  private under = 0; private readonly line: (() => void)[] = [];
  /** `most` under way at once (0: no limit); `cap`: the largest side a picture leaves the download worker with (0: as in the file). */
  most: number; cap: number; private readonly asked: boolean;
  constructor(most: number, cap: number, asked = false) { this.most = most; this.cap = cap; this.asked = asked; }
  /** The world turned out to be one a phone can only just hold (WorldEntityLayer): smaller steps from here on, unless the address says otherwise. */
  tighten(to: { most: number; cap: number }) { if (!this.asked) { this.most = to.most; this.cap = to.cap; } }
  /** Runs `load` when its turn comes, in the order asked; the place is free again when it ends, well or not. */
  take<T>(load: () => Promise<T>): Promise<T> {
    if (!this.most) return load();
    return new Promise<T>((resolve, reject) => {
      const start = () => { this.under++; void Promise.resolve().then(load).then(resolve, reject).finally(() => { this.under--; if (this.under < this.most) this.line.shift()?.(); }); };
      if (this.under < this.most) start(); else this.line.push(start);
    });
  }
}
/** In a world with very many things (quality-tier.ts PHONE_NEAR_BUILD). */
export const PHONE_TIGHT_LOADS = Object.freeze({ most: 1, cap: 512 });
export function modelLoadsOf(search: string): ModelLoads {
  const asked = new URLSearchParams(search).get('modelLoads')?.split(',').map(Number);
  return asked?.length && asked.every((n) => Number.isFinite(n) && n >= 0) ? new ModelLoads(asked[0]!, asked[1] ?? 0, true) : new ModelLoads(0, 0);
}
export const modelLoads = modelLoadsOf(typeof location === 'undefined' ? '' : location.search);
