// The boards Souls write on by hand: how much each holds, where each note, line, vote, mark and poster sits, and how its
// text is read.
// The page reads these on its first load; the definitions built from them (writable-boards.ts) are not wanted there, so they stay apart.
/** Board text a Soul may write: short, a few lines, shown on the face and returned only to a reader. */
export const BOARD_TEXT_MAX = 100, BOARD_TEXT_LINES = 3;
export const PIN_NOTES_MAX = 6, PIN_TEXT_MAX = 60, PIN_PER_SOUL = 2;
/** Where note i sits on the cork face (face-local metres, x right, y up): three across, two down. Shared by the viewer's
 *  cards and the hand that pins or takes it down. */
export const pinSlot = (i: number): [number, number] => [(i % 3 - 1) * 0.39, i < 3 ? 0.19 : -0.19];
export const SIGNUP_MAX = 8, POLL_OPTIONS_MAX = 4;
/** Where sign-up line i sits on the sheet (face-local metres, x right, y up), under the title. */
export const signupSlot = (i: number): [number, number] => [-0.02, 0.15 - i * 0.047];
/** #429: a sign-up list's data. Its capacity is its `text` field's declared `lines` (else SIGNUP_MAX); its noun is its first
 *  synonym (else the sheet's words); a list tagged `keeps-newest` turns a page when full (its oldest page of SIGNUP_MAX gives
 *  way) instead of refusing. The face shows the current page, SIGNUP_MAX lines at signupSlot. */
export const signupCapacity = (def: { state?: Record<string, unknown> }) => { const l = (def.state?.text as { lines?: unknown } | undefined)?.lines; return typeof l === 'number' && l > 0 ? l : SIGNUP_MAX; };
export const signupNoun = (def: { synonyms?: string[] }): string | null => def.synonyms?.[0] ?? null;
/** The first entry on the page a list of `count` entries shows (0 until it runs past one page). */
export const signupPageStart = (count: number) => (count > 0 ? Math.floor((count - 1) / SIGNUP_MAX) * SIGNUP_MAX : 0);
export const GUESTBOOK_WORDS_MAX = 40;
/** Where option i's tally sits on the poll board (face-local), to the right of its label. */
export const pollSlot = (i: number): [number, number] => [0.22, 0.13 - i * 0.12];
/** A poll's options from its maker's `options` state ("Soup|Salad|Bread"), at most four. */
export const pollOptions = (state: Record<string, unknown>): string[] => (typeof state.options === 'string' ? state.options.split('|').map(o => o.trim()).filter(Boolean) : []).slice(0, POLL_OPTIONS_MAX);
/** Where square i (0..8, row by row from the top left) sits on the face (face-local metres, x right, y up). */
export const gameSquare = (i: number): [number, number] => [((i % 3) - 1) * 0.17, (1 - Math.floor(i / 3)) * 0.17];
export const GAME_LINES = [[0, 1, 2], [3, 4, 5], [6, 7, 8], [0, 3, 6], [1, 4, 7], [2, 5, 8], [0, 4, 8], [2, 4, 6]] as const;
/** The grid's state: whose turn (X or O), the winner and its line, or a draw. */
export function gameStatus(grid: string): { turn: 'X' | 'O'; winner: 'X' | 'O' | null; line: readonly number[] | null; draw: boolean; moves: number } {
  const g = (grid || '.........').padEnd(9, '.').slice(0, 9), moves = [...g].filter(c => c !== '.').length;
  for (const l of GAME_LINES) { const [a, b, c] = l; if (g[a] !== '.' && g[a] === g[b] && g[a] === g[c]) return { turn: moves % 2 ? 'O' : 'X', winner: g[a] as 'X' | 'O', line: l, draw: false, moves }; }
  return { turn: moves % 2 ? 'O' : 'X', winner: null, line: null, draw: moves === 9, moves };
}
/** The square a Soul names: 1-9, or words (top left, centre, middle right, bottom...). -1 = not a square. */
export function gameSquareOf(v: unknown): number {
  const s = typeof v === 'string' ? v.trim().toLowerCase().replace(/\b(?:the|square|box|corner|one)\b/g, ' ').replace(/\s+/g, ' ').trim() : typeof v === 'number' ? String(v) : '';
  if (/^[1-9]$/.test(s)) return Number(s) - 1;
  const row = /\btop\b|\bupper\b/.test(s) ? 0 : /\bbottom\b|\blower\b/.test(s) ? 2 : /\b(?:middle|centre|center)\b/.test(s) ? 1 : -1;
  const col = /\bleft\b/.test(s) ? 0 : /\bright\b/.test(s) ? 2 : /\b(?:middle|centre|center)\b/.test(s) || /^(?:top|bottom|upper|lower)$/.test(s) ? 1 : -1;
  if (row < 0 && col >= 0) return 3 + col;   // "left" / "right" alone: the middle row
  return row >= 0 && col >= 0 ? row * 3 + col : -1;
}
/** Posters: one row of 4 at natural height (centres 1.36 m), at most 2 per Soul; out of date after 3 world days. */
export const POSTERS_MAX = 4, POSTERS_PER_SOUL = 2, POSTER_TITLE_MAX = 40, POSTER_DETAIL_MAX = 80, POSTER_STALE_DAYS = 3;
/** A poster's size on the wall (metres): a little under A2. */
export const POSTER_W = 0.4, POSTER_H = 0.52;
/** Where poster slot i's centre sits on the wall's face (face-local metres, x right, y up). */
export const posterSlot = (i: number): [number, number] => [(i - 1.5) * 0.6, 0];   // centres 1.36 m: corners 1.62 / 1.10, the palms within easy reach of every rig (take 4)
/** A poster's paper (index into the viewer's papers), chosen by its title and author so every viewer agrees. */
export const posterPaper = (title: string, name: string) => { let h = 2166136261; for (const ch of title + '|' + name) h = Math.imul(h ^ ch.charCodeAt(0), 16777619); return (h >>> 0) % 5; };
export type PosterRec = { s: number; t: string; d: string; by: string; n: string; day: number };
export function posterList(state: Record<string, unknown>): PosterRec[] {
  try { const v = typeof state.textBy === 'string' && state.textBy.startsWith('[') ? JSON.parse(state.textBy) : []; return Array.isArray(v) ? v.filter(p => p && typeof p.t === 'string' && Number.isInteger(p.s)) : []; } catch { return []; }
}
/** Wanted/offered: two columns of 3 notes, 2 notes per Soul, replies of up to 40 characters (2 per note), one taker. */
export const WANTED_ROWS = 2, WANTED_TEXT_MAX = 60, WANTED_PER_SOUL = 2, WANTED_REPLY_MAX = 40, WANTED_REPLIES = 2;
/** Where a note sits on the wanted/offered face: column 0 (wanted, left) or 1 (offered, right), rows top to bottom. */
export const wantedSlot = (col: number, row: number): [number, number] => [col ? 0.37 : -0.37, 0.07 - row * 0.24];   // rows at 1.47 and 1.23 m (take 4: a 1.60 m row made one rig lean)
export type WantedRec = { c: 'w' | 'o'; r: number; t: string; by: string; n: string; re: { t: string; by: string; n: string }[]; tk?: { by: string; n: string } };
export function wantedList(state: Record<string, unknown>): WantedRec[] {
  try { const v = typeof state.textBy === 'string' && state.textBy.startsWith('[') ? JSON.parse(state.textBy) : []; return Array.isArray(v) ? v.filter(n => n && (n.c === 'w' || n.c === 'o') && typeof n.t === 'string').map(n => ({ ...n, re: Array.isArray(n.re) ? n.re : [] })) : []; } catch { return []; }
}
