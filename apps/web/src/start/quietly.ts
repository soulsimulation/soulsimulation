/** app-cdn.ts's own names, held to them by the type: importing it would tie the chunk that lazy parts share to main (vite.config.ts vendorGroups). */
const ALONE: typeof import('./app-cdn.ts').ALONE = '__soulsAlone';

const FROM_ORIGIN: typeof import('./app-cdn.ts').FROM_ORIGIN = '__soulsFromOrigin';

/** The page anew, because the viewer pressed for it: from the origin where its code came from the CDN. A file that fails only there would fail again. */
export function pageAnew(): void {
  const origin = (globalThis as unknown as Record<string, (() => void) | undefined>)[FROM_ORIGIN];
  if (origin) origin(); else location.reload();
}

/** Runs `go` when the page has a moment, 2 s from now at the latest; returns what calls it off. Safari has no such moment
 *  to ask for: 300 ms there. */
export function quietly(go: () => void): () => void {
  if (typeof requestIdleCallback !== 'function') { const t = setTimeout(go, 300); return () => clearTimeout(t); }
  const id = requestIdleCallback(go, { timeout: 2000 }); return () => cancelIdleCallback(id);
}

/** Loads a part whose failure stays its own affair. A page that takes its code from the CDN is loaded anew when any part fails to come
 *  (phased-entry.ts): right for a part the page cannot do without, never for one fetched before anybody asked for it, or whose place says
 *  itself that it did not come. Such a part's error is noted here, and the page's rule leaves it alone. `stays`: asked when it fails; false: the rule takes it. */
export function loadAlone<T>(load: () => Promise<T>, stays: () => boolean = () => true): Promise<T> {
  return load().catch((e: unknown) => {
    if (e && typeof e === 'object' && stays()) ((globalThis as unknown as Record<string, WeakSet<object> | undefined>)[ALONE] ??= new WeakSet()).add(e);
    throw e;
  });
}
