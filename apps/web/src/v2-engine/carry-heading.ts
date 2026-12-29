// A native carry's facing. The take (takes.ts) asks; the page's carry feed answers. Its own small module so neither
// imports the other: the take's code stays in its chunk.
/** The heading (radians, atan2(dz, dx)) the world has body `entity` turned to at world time t µs while it holds a
 *  carried load; `stands`: it has let go and has not stepped away since; else null. */
export type CarryHeading = (entity: string, t: number) => number | { stands: number } | null;
let source: CarryHeading | null = null, names: (() => ReadonlySet<string>) | undefined;
/** Set by the page's carry feed; null (the default): no body holds a native carry. `carriers`: the bodies any hold it knows of
 *  names; no other has a heading here at any time. */
export const setCarryHeading = (f: CarryHeading | null, carriers?: () => ReadonlySet<string>) => { source = f; names = carriers; };
/** To ask many times over (a chunk): the bodies no hold names are passed over, not looked for in every crew at every tick. */
export function carryHeadings(): CarryHeading {
  const f = source, some = names?.();
  return (entity, t) => (f && (!some || some.has(entity)) ? f(entity, t) : null);
}
