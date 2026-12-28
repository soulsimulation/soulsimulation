// #11039: the subtitles are a part of their own (Subtitles.tsx), asked for in a quiet moment once the page is live. Until it is there, or
// where it does not come, the words stand over the heads.
import { loadAlone } from './quietly.ts';
import { retryImport } from './retry-import.ts';
export type SubtitlesPiece = typeof import('./Subtitles.tsx');
let piece: SubtitlesPiece | null = null, load: Promise<SubtitlesPiece | null> | null = null;
export const subtitlesPiece = () => piece;
/** After this long a part that did not come is asked for again. */
export const SUBTITLES_AGAIN_MS = 30_000;
/** Null: it did not come; the next call asks again. `from`: for a test that runs without a page. */
export const loadSubtitles = (from: () => Promise<SubtitlesPiece> = () => import('./Subtitles.tsx')): Promise<SubtitlesPiece | null> => load ??= retryImport('Subtitles', () => loadAlone(from)).then((m) => piece = m, () => load = null);
