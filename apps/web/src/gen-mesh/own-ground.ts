// A ground's own colours (#11569, `replica::mood` field 177: rows `[name, rgb]`), said in the name of its palette, so that
// whoever reads the ground's palette reads them too: `desert~~9c3b22~~` is the desert with its level ground in red. The
// four parts are low, base, high and rock; an empty one is the palette's own.
const PARTS = ['ground:low', 'ground:base', 'ground:high', 'ground:rock'];

/** `palette` with the colours `rows` give, or just `palette` when they give none. */
export function withColours(palette: string, rows: unknown): string {
  const given = new Map((Array.isArray(rows) ? rows : []).filter((r): r is [string, number] => Array.isArray(r) && typeof r[1] === 'number' && r[1] >= 0 && r[1] <= 0xffffff).map(([n, x]) => [n, Math.round(x)]));
  const own = PARTS.map((n) => given.get(n)?.toString(16).padStart(6, '0') ?? '');
  return own.some(Boolean) ? [palette, ...own].join('~') : palette;
}
/** What the ground is made of, whatever its colours: the palette's name without them. */
export const madeOf = (palette: string | undefined): string | undefined => palette?.split('~', 1)[0];
/** The colours of its own: `#rrggbb` or undefined for low, base, high and rock; null when it has none. */
export function coloursOf(palette: string | undefined): (string | undefined)[] | null {
  const [, ...own] = palette?.split('~') ?? [];
  return own.length === PARTS.length && own.some(Boolean) ? own.map((c) => (/^[0-9a-f]{6}$/.test(c) ? `#${c}` : undefined)) : null;
}
