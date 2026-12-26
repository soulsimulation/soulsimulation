// #10946: Broadcast's scenes as channels are a piece of their own (scenes.ts), asked for in a quiet moment once their line is due.
// Until it is there Broadcast is as it was, and the arrows are the camera's.
import { retryImport } from './retry-import.ts';
type Piece = typeof import('./scenes.ts');
let piece: Piece | null = null, load: Promise<Piece | null> | null = null;
export const scenesPiece = () => piece;
/** `from`: for a test that runs without a page. */
export const loadScenes = (from: () => Promise<Piece> = () => import('./scenes.ts')): Promise<Piece | null> => load ??= retryImport('Scenes', from).then((m) => piece = m, () => load = null);
/** Runs `go` when the page has a moment, 2 s from now at the latest; returns what calls it off. */
export function quietly(go: () => void): () => void {
  if (typeof requestIdleCallback !== 'function') { const t = setTimeout(go, 300); return () => clearTimeout(t); }
  const id = requestIdleCallback(go, { timeout: 2000 }); return () => cancelIdleCallback(id);
}
