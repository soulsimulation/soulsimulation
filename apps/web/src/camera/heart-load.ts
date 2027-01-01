// #11376: the choice of the overview (heart.ts) is a part of its own: a phone never needs it. Any other page asks for it at its very start
// (early-entry.ts), beside its own script, so it is there long before a world is. Nothing waits for it: where it has not come when the
// world's records have, the page opens as it does where it cannot travel (arrival-shot.ts `travels`).
import { loadAlone } from '../start/quietly.ts';
import { retryImport } from '../start/retry-import.ts';
type HeartPiece = typeof import('./heart.ts');
let piece: HeartPiece | null = null, load: Promise<void> | null = null;
export const heartPiece = () => piece;
export const loadHeart = (): Promise<void> => load ??= retryImport('Overview', () => loadAlone(() => import('./heart.ts'))).then((m) => { piece = m; }, () => { load = null; });
