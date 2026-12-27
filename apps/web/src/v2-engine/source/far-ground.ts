// #10197: a large world's ground. Its stream's first file names the ground instead of holding it (86 MB at 4 km a side):
// the ground's node carries its sheets' names (`far`), a sheet is a file with the ground every 32 m and the names of its 64
// squares, a square a file with its 16 tiles as a smaller world's node carries them (replica `stream::far`). This asks for
// the sheets as they are named and for the squares the page wants, nearest first, and tells the page of each. Nothing here
// holds up the picture: what is late or not there is asked for again, less often each time, and said (`late`).

/** A sheet as the stream's state names it: its place in sheets of 2,048 m, its file's hash and size. */
export type SheetName = { x: number; z: number; hash: string; bytes: number };
/** A square of 256 m: its place in squares, its file's hash and size, and how far (mm) the ground leaves the simple form. */
export type SquareName = { x: number; z: number; hash: string; bytes: number; miss: number };
/** `[tx, tz, heights, classes]`, as a smaller world's ground carries them (NodeRec `tiles`). */
export type Tile = [number, number, Uint8Array, Uint8Array];
/** The ground from afar, row by row to +z, x first: 65 points a side (32 m apart, the edge its neighbour's too), 64 cells. */
export type Sheet = SheetName & {
  /** At each point the ground's own height, mm; NO_GROUND where there is none (read "none" from the heights alone). */
  heights: Int32Array;
  /** At each point the mean slope within 16 m to +x and to +z, 1024 a slope of 1. */
  slopeX: Int16Array; slopeZ: Int16Array;
  /** At each point the steepest slope of the cells that touch it, 255 a slope of 1 or more. */
  steepest: Uint8Array;
  /** In each cell its lowest and highest height, mm, and what most of it is: 0 walk, 1 wade, 2 swim, 3 too steep, 4 outside. */
  lowest: Int32Array; highest: Int32Array; classes: Uint8Array;
  squares: SquareName[];
};
export const NO_GROUND = -2147483648;

/** What the page is told: sheets new or changed (each with `changed`, the squares whose ground is another than its last
 *  sheet said) and those gone; a wanted square's ground; and a file that did not come, asked for again until it does. */
export type GroundMsg =
  | { t: 'sheets'; ground: string; sheets: (Sheet & { changed: [number, number][] })[]; gone: [number, number][] }
  | { t: 'square'; ground: string; x: number; z: number; hash: string; tiles: Tile[] }
  | { t: 'late'; ground: string; what: 'sheet' | 'square'; x: number; z: number; tries: number; why: string };

type Files = {
  /** A file's bytes by its hash, or null when it is not there; throws when it cannot be read. */
  file: (hash: string) => Promise<Uint8Array | null>;
  sheet: (name: SheetName, file: Uint8Array) => Sheet;
  square: (ground: string, name: SquareName, file: Uint8Array) => Tile[];
  post: (m: GroundMsg, transfer: ArrayBuffer[]) => void;
  /** The page is hidden: nothing is asked for until `go`. */
  idle?: () => boolean;
  later?: (f: () => void, ms: number) => void;
};

/** Squares fetched at once. */
const AT_ONCE = 4;
/** The wait before a file that did not come is asked for again, doubled each time up to the last. */
const AGAIN_MS = 2000, AGAIN_MAX_MS = 30_000;
const at = (x: number, z: number) => `${x},${z}`;

export class FarGround {
  private readonly files: Files;
  private ground = '';
  private names = new Map<string, SheetName>();
  /** The sheets the page has, by place, for their hashes and squares alone: the grids are the page's. */
  private readonly read = new Map<string, { hash: string; squares: Map<string, SquareName> }>();
  private wanted: string[] = [];
  /** The hash of the ground the page was last given for each square it still wants. */
  private readonly given = new Map<string, string>();
  /** The hashes being read, the reads that failed (how often, and whether their wait goes on). */
  private readonly reading = new Set<string>();
  private readonly failed = new Map<string, { tries: number; waits: boolean }>();

  constructor(files: Files) { this.files = files; }

  /** The ground's node names its sheets, as it is first shown and at each change. Answers once each new one has been asked
   *  for once, so that a first picture can have them all. */
  async named(ground: string, names: readonly SheetName[]): Promise<void> {
    if (ground !== this.ground) { this.read.clear(); this.given.clear(); this.ground = ground; }
    this.names = new Map(names.map((n) => [at(n.x, n.z), n]));
    const gone = [...this.read.keys()].filter((k) => !this.names.has(k));
    for (const k of gone) this.read.delete(k);
    if (gone.length) this.files.post({ t: 'sheets', ground, sheets: [], gone: gone.map((k) => k.split(',').map(Number) as [number, number]) }, []);
    await Promise.all([...this.names].map(([k, n]) => this.readSheet(k, n)));
  }

  /** The squares the page wants, the whole list, nearest first: one off it is not begun, and is given again when it is back. */
  want(squares: readonly (readonly [number, number])[], atOnce = AT_ONCE): void { this.atOnce = atOnce; // TRIAL ?squares=<n>
    this.wanted = squares.map(([x, z]) => at(x, z));
    const kept = new Set(this.wanted);
    for (const k of [...this.given.keys()]) if (!kept.has(k)) this.given.delete(k);
    this.go();
  }

  /** Asks for what is wanted and not on its way: after a change, and when the page is shown again. */
  go(): void {
    if (this.files.idle?.()) return;
    for (const [k, n] of this.names) void this.readSheet(k, n);
    for (const k of this.wanted) {
      if (this.squaresBeingRead >= this.atOnce) return;
      const square = this.squareNamed(k);
      if (square && this.given.get(k) !== square.hash && this.free(square.hash)) void this.readSquare(k, square);
    }
  }

  private squaresBeingRead = 0; private atOnce = AT_ONCE; private took: number[] = [];
  private free(hash: string): boolean { return !this.reading.has(hash) && !this.failed.get(hash)?.waits; }
  private squareNamed(k: string): SquareName | undefined {
    const [x, z] = k.split(',').map(Number) as [number, number];
    return this.read.get(at(Math.floor(x / 8), Math.floor(z / 8)))?.squares.get(k);
  }

  private async readSheet(k: string, name: SheetName): Promise<void> {
    if (this.read.get(k)?.hash === name.hash || !this.free(name.hash)) return;
    const ground = this.ground;
    await this.fetched(name.hash, 'sheet', name, (b) => {
      if (ground !== this.ground || this.names.get(k)?.hash !== name.hash) return;
      const sheet = this.files.sheet(name, b), had = this.read.get(k)?.squares ?? new Map<string, SquareName>();
      const squares = new Map(sheet.squares.map((q) => [at(q.x, q.z), q]));
      const changed = [...new Set([...squares.keys(), ...had.keys()])].filter((q) => squares.get(q)?.hash !== had.get(q)?.hash);
      this.read.set(k, { hash: name.hash, squares });
      this.files.post({ t: 'sheets', ground, sheets: [{ ...sheet, changed: changed.map((q) => q.split(',').map(Number) as [number, number]) }], gone: [] },
        [sheet.heights, sheet.slopeX, sheet.slopeZ, sheet.steepest, sheet.lowest, sheet.highest, sheet.classes].map((a) => a.buffer as ArrayBuffer));
    });
    this.go();
  }

  private async readSquare(k: string, name: SquareName): Promise<void> {
    const ground = this.ground;
    this.squaresBeingRead++;
    await this.fetched(name.hash, 'square', name, (b) => {
      // one that left the list meanwhile, or whose ground has changed again, is not the page's to draw
      if (ground !== this.ground || !this.wanted.includes(k) || this.squareNamed(k)?.hash !== name.hash) return;
      const tiles = this.files.square(ground, name, b);
      this.given.set(k, name.hash);
      this.files.post({ t: 'square', ground, x: name.x, z: name.z, hash: name.hash, tiles, took: [...this.took, performance.timeOrigin + performance.now()] } as GroundMsg, tiles.flatMap((t) => [t[2].buffer as ArrayBuffer, t[3].buffer as ArrayBuffer]));
    });
    this.squaresBeingRead--;
    this.go();
  }

  /** Reads a file and hands it to `take`, which is done with it before the file counts as read. One that did not come whole
   *  is said, and asked for again after a wait. */
  private async fetched(hash: string, what: 'sheet' | 'square', { x, z }: { x: number; z: number }, take: (b: Uint8Array) => void): Promise<void> {
    this.reading.add(hash);
    try {
      const from = performance.timeOrigin + performance.now(), b = await this.files.file(hash); this.took = [from, performance.timeOrigin + performance.now(), b?.length ?? 0]; // TRIAL
      if (!b) throw new Error('not there');
      take(b);
      this.failed.delete(hash);
    } catch (e) {
      const tries = (this.failed.get(hash)?.tries ?? 0) + 1;
      this.failed.set(hash, { tries, waits: true });
      (this.files.later ?? later)(() => {
        const f = this.failed.get(hash);
        if (f) f.waits = false;
        this.go();
        if (!this.files.idle?.() && !this.reading.has(hash)) this.failed.delete(hash); // nobody wants it any more
      }, Math.min(AGAIN_MAX_MS, AGAIN_MS * 2 ** (tries - 1)));
      this.files.post({ t: 'late', ground: this.ground, what, x, z, tries, why: String((e as Error)?.message ?? e) }, []);
    } finally { this.reading.delete(hash); }
  }
}

// unref: under Node (the reader's tests) a pending read never holds the process open; a browser has none
const later = (f: () => void, ms: number): void => { (setTimeout(f, ms) as unknown as { unref?: () => void }).unref?.(); };
