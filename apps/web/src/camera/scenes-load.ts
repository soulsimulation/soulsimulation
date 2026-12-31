// #10946: Broadcast's scenes as channels are a piece of their own (scenes.ts), asked for in a quiet moment once their line is due.
// Until it is there Broadcast is as it was, and the arrows are the camera's.
import { loadAlone } from '../start/quietly.ts';
import { retryImport } from '../start/retry-import.ts';
type Piece = typeof import('./scenes.ts');
let piece: Piece | null = null, load: Promise<Piece | null> | null = null;
export const scenesPiece = () => piece;
/** Nobody has asked for it yet, so a piece that does not come is no reason to load the page anew (`loadAlone`): Broadcast stays as it was.
 *  `from`: for a test that runs without a page. */
export const loadScenes = (from: () => Promise<Piece> = () => import('./scenes.ts')): Promise<Piece | null> => load ??= retryImport('Scenes', () => loadAlone(from)).then((m) => piece = m, () => load = null);
