/** Runs `go` when the page has a moment, 2 s from now at the latest; returns what calls it off. Safari has no such moment
 *  to ask for: 300 ms there. */
export function quietly(go: () => void): () => void {
  if (typeof requestIdleCallback !== 'function') { const t = setTimeout(go, 300); return () => clearTimeout(t); }
  const id = requestIdleCallback(go, { timeout: 2000 }); return () => cancelIdleCallback(id);
}
