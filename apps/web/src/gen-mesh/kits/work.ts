// A work a Soul left on a canvas, drawn as it was saved. The world keeps a work as text: marks laid out in rows (coloured
// squares, letters set as a drawing), or words that say what is painted. Marks are drawn each in its own cell, so what the
// maker set under one another stands so for every viewer, whatever font they have; words are broken at the canvas's edge.
// Nothing is made up for words: they stand there as a caption. The text is somebody's own: plain characters drawn on a
// canvas, never markup, and no address in it is loaded.
import { letters, wrap, type Measure } from './slide.ts';

/** `smallest`: the smallest letters on a canvas, as a part of its height; what does not fit so ends in an ellipsis (the
 *  thing's card has it whole). */
export const WORK_LIMITS = Object.freeze({ chars: 4000, rows: 64, columns: 96, smallest: 1 / 24, titleRows: 2 });
/** A mark, the cell it starts in and how many cells it takes. */
export type Mark = { text: string; col: number; row: number; wide: 1 | 2 };
export type Marks = { cols: number; rows: number; marks: Mark[] };

/** What draws nothing or turns a row round: control characters, bidi marks, zero-width ones, tags; not the two joiners
 *  (Persian and Indian words have them, and pictures) and the variation signs a picture character is made of. */
const UNSEEN = /(?![\u200c\u200d\ufe0e\ufe0f])[\p{Cc}\p{Cf}]/gu;
/** A work's rows as they were saved, their spaces with them; empty rows before and after it left out. */
export function workRows(work: string): string[] {
  const rows = work.slice(0, WORK_LIMITS.chars).split(/\r\n?|\n/).map((l) => l.replace(/\t/g, '  ').replace(UNSEEN, '').trimEnd());
  while (rows.length && !rows[0]!.trim()) rows.shift();
  while (rows.length && !rows.at(-1)!.trim()) rows.pop();
  return rows;
}

/** Two cells wide, as a terminal has them: pictures, and the full-width characters and space of East Asian writing. */
const WIDE = /\p{Emoji_Presentation}|\ufe0f|[\u1100-\u115f\u2e80-\u303e\u3041-\ua4cf\uac00-\ud7a3\uf900-\ufaff\ufe30-\ufe6f\uff00-\uff60\uffe0-\uffe6]/u;

/** The marks of a work laid out in rows; null when it is words: one row, or rows that are mostly letters (a
 *  verse, a list). */
export function marksOf(work: string): Marks | null {
  const rows = workRows(work).slice(0, WORK_LIMITS.rows);
  if (rows.length < 2) return null;
  const seen = [...rows.join('').replace(/\s/g, '')], said = seen.filter((c) => /[\p{L}\p{M}\p{N}.,;:!?'’"()-]/u.test(c)).length;
  if (said > seen.length / 2) return null;
  const marks: Mark[] = [];
  let cols = 0;
  rows.forEach((r, row) => {
    let col = 0;
    for (const text of letters(r)) {
      const wide = WIDE.test(text) ? 2 : 1;
      if (col + wide > WORK_LIMITS.columns) break;
      if (text.trim()) { marks.push({ text, col, row, wide }); cols = Math.max(cols, col + wide); }
      col += wide;
    }
  });
  return { cols, rows: rows.length, marks };
}

/** Where writing without spaces may be broken: before and after each Chinese or Japanese character. */
const BETWEEN = /(?<=[\u2e80-\u30ff\u3400-\ua4cf\uf900-\ufaff\uff00-\uff60])|(?=[\u2e80-\u30ff\u3400-\ua4cf\uf900-\ufaff\uff00-\uff60])/u;
/** `lines` in a room of `w` by `h` px: as large as lets every row stand whole, at least `smallest` px; there the rows that
 *  fit, the last ended with an ellipsis. A word is broken between its letters only at the smallest size. Never more work
 *  than a few thousand measurings, however long the text and its words are: it is drawn while people look on. */
function fitted(lines: string[], o: { w: number; h: number; largest: number; smallest: number; most?: number; weight: string }, measure: Measure): { size: number; rows: string[] } {
  // (one Chinese or Japanese character alone always has room)
  const words = [...new Set(lines.flatMap((l) => l.split(/\s+/)).flatMap((x) => x.split(BETWEEN)))].filter((x) => x.length > 1), whole = (px: number) => words.every((x) => measure(x, px, o.weight) <= o.w);
  const room = (px: number) => Math.min(o.most ?? Infinity, Math.max(1, Math.floor(o.h / (px * 1.2))));
  const at = (px: number) => { const out: string[] = []; for (const l of lines) { if (out.length > room(px)) break; out.push(...(l.trim() ? wrap(l.trim(), o.w, px, o.weight, measure, room(px)) : [''])); } return out; };
  // the largest size, by halving: a device meets new characters slowly, at every size again
  let size = o.smallest, rows: string[] | null = null;
  for (let lo = 0, hi = Math.max(0, Math.ceil((o.largest - o.smallest) / 2)); lo < hi;) {
    const k = (lo + hi + 1) >> 1, px = Math.min(o.largest, o.smallest + 2 * k), r = whole(px) ? at(px) : null;
    if (r && r.length <= room(px)) { lo = k; size = px; rows = r; } else hi = k - 1;
  }
  rows ??= at(size);
  const most = room(size);
  if (rows.length > most) {
    rows = rows.slice(0, most);
    let last = letters(rows[most - 1]!);
    while (last.length && measure(`${last.join('')}…`, size, o.weight) > o.w) last = last.slice(0, -1);
    rows[most - 1] = `${last.join('').trimEnd()}…`;
  }
  return { size, rows };
}

type Rows = { size: number; rows: string[]; top: number };
/** `cell`: the width of a mark's cell (it is twice as high); `x`, `y`: where the first one stands. */
export type LaidWork = { marks?: Marks & { cell: number; x: number; y: number }; words?: Rows; title?: Rows };
/** Where a work and, under it, its title stand on a canvas of `w` by `h` px. */
export function layWork(work: string, title: string, w: number, h: number, measure: Measure): LaidWork {
  const pad = Math.round(Math.min(w, h) * 0.05), smallest = Math.ceil(h * WORK_LIMITS.smallest), out: LaidWork = {};
  const name = workRows(title).join(' ').replace(/\s+/g, ' ').trim();
  let bottom = h - pad;
  if (name) {
    const t = fitted([name], { w: w - 2 * pad, h: h * 0.16, largest: Math.round(h * 0.07), smallest, most: WORK_LIMITS.titleRows, weight: 'italic 600' }, measure);
    out.title = { ...t, top: bottom - t.rows.length * t.size * 1.2 };
    bottom = out.title.top - pad * 0.6;
  }
  const marks = marksOf(work), room = { w: w - 2 * pad, h: bottom - pad };
  if (marks) {
    const cell = Math.min(room.w / marks.cols, room.h / (marks.rows * 2));
    out.marks = { ...marks, cell, x: (w - marks.cols * cell) / 2, y: pad + (room.h - marks.rows * 2 * cell) / 2 };
  } else {
    const t = fitted(workRows(work), { ...room, largest: Math.round(h * 0.16), smallest, weight: '600' }, measure);
    out.words = { ...t, top: pad + (room.h - t.rows.length * t.size * 1.2) / 2 };
  }
  return out;
}

const FONT = (weight: string, px: number) => `${weight} ${px}px Georgia, 'Iowan Old Style', serif`;
const MARK = (px: number) => `600 ${px}px ui-monospace, Menlo, Consolas, monospace`;
/** Draws a work and its title on `g`, a canvas of `w` by `h` px. */
export function drawWork(g: CanvasRenderingContext2D, work: string, title: string, w: number, h: number, look: { bg: string; ink: string }): void {
  const at = layWork(work, title, w, h, (text, px, weight) => { g.font = FONT(weight, px); return g.measureText(text).width; });
  g.fillStyle = look.bg; g.fillRect(0, 0, w, h);
  g.fillStyle = look.ink; g.textAlign = 'center'; g.textBaseline = 'middle';
  if (at.marks) {
    const { cell, x, y } = at.marks;
    for (const m of at.marks.marks) {
      // never wider than its cells, whatever width this device's font gives it
      g.font = MARK(cell * 2);
      const fits = (m.wide * cell) / Math.max(1, g.measureText(m.text).width);
      if (fits < 1) g.font = MARK(cell * 2 * fits);
      g.fillText(m.text, x + (m.col + m.wide / 2) * cell, y + (m.row + 0.5) * 2 * cell);
    }
  }
  for (const [part, weight] of [[at.words, '600'], [at.title, 'italic 600']] as const) {
    if (!part) continue;
    g.font = FONT(weight, part.size);
    part.rows.forEach((r, i) => g.fillText(r, w / 2, part.top + (i + 0.5) * part.size * 1.2));
  }
}
