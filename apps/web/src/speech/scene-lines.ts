// How the words of the scene that Broadcast follows stand in the picture (camera/one-scene.ts; speech/subtitles.ts asks): one line at a time,
// at the pace a viewer reads who also looks at the picture, and whole exchanges left out where they talk faster than that. Everywhere else
// (Follow, the free camera) every line has its place as `addLine` in subtitles.ts gives it. Pure, no page.
import { cutLine, partsFrom, textWidth, voiceMs, type Spoken, type Timed } from './subtitles.ts';

/** A part of a line stands as long as it takes to read: so many letters a second (a wide letter counts two), and never under READ_MIN_MS. */
export const READ_PER_S = 12, READ_MIN_MS = 2_500;
export const readMs = (text: string): number => Math.max(READ_MIN_MS, textWidth(text) / READ_PER_S * 1000);
/** Between two lines nothing stands for this long. A line waits at most WAIT_MS for the one before it, and is read to its end at most
 *  BEHIND_MS after it was said: else the whole line is left out (the log of the conversation holds it). */
export const REST_MS = 1_000, WAIT_MS = 5_000, BEHIND_MS = 8_000;
/** Where nothing has stood for so long there is room: every line is shown, also one that begins BEHIND_MS late. Leaving out is for crowded moments. */
export const ROOM_MS = 2_000;
/** Who says something within this long after another in the same conversation answers them, or goes on. */
export const ANSWER_MS = 10_000;

type Cut = (line: Spoken) => readonly string[];
const whole: Cut = l => cutLine(l.text);
/** Finds `line` its time after the lines of `out`, which keep theirs, each read to its end; false: it is left out. `since`: nothing begins
 *  before it (the moment last drawn). */
function addRead(out: Timed[], line: Spoken, tickMs: number, cut: Cut, since: number, wait: number, room: boolean): boolean {
  const at = line.tick * tickMs, last = out.at(-1), from = Math.max(at, since, last ? last.until + REST_MS : -Infinity);
  if (from - at > wait) return false;
  const texts = cut(line), until = from + texts.reduce((n, x) => n + readMs(x), 0);
  if (!texts.length || !room && until - at - voiceMs(line.text) > BEHIND_MS && from > at + READ_MIN_MS) return false;
  out.push({ line, from, until, row: 1, rises: null, parts: partsFrom(texts, from, until, readMs) }); return true;
}
/** Whole exchanges are left out, not single lines of them. An answer to a line that is shown is waited for longer (still at most
 *  BEHIND_MS behind); what is said to a line that was left out goes with it, and after that answer another exchange may begin.
 *  `last`: each conversation's last line. */
export type Exchange = Map<string, { soul: string; at: number; shown: boolean; /** An answer, or what goes on after one. */ answer: boolean }>;
export function addInExchange(last: Exchange, out: Timed[], line: Spoken, tickMs: number, cut: Cut = whole, since = -Infinity): boolean {
  const at = line.tick * tickMs, id = line.thread ?? '', b = last.get(id), to = b && at - b.at < ANSWER_MS ? b : null, same = to?.soul === line.soulId;
  const room = !out.length || Math.max(at, since) - out.at(-1)!.until >= ROOM_MS;
  const lost = !!to && !to.shown && (same ? !room || to.answer : !to.answer), shown = !lost && addRead(out, line, tickMs, cut, since, room || to?.shown ? BEHIND_MS : WAIT_MS, room);
  last.set(id, { soul: line.soulId, at, shown, answer: !!to && (same ? to.answer : lost || to.shown && shown) }); return shown;
}
