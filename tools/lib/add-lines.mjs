// Whole lines added to a file of lines (#9989). When the last line there was cut short (a full disk, a power cut), the
// new ones begin on a line of their own: only the cut one is lost.
import { closeSync, fstatSync, openSync, readSync, writeFileSync } from 'node:fs';

/** Adds `text` (whole lines, each with its line break) to `file`; returns how many bytes that took. */
export function addLines(file, text) {
  const fd = openSync(file, 'a+');
  try {
    const { size } = fstatSync(fd), last = Buffer.from('\n');
    if (size) readSync(fd, last, 0, 1, size - 1);
    const out = (last.toString('latin1') === '\n' ? '' : '\n') + text;
    writeFileSync(fd, out);
    return Buffer.byteLength(out);
  } finally { closeSync(fd); }
}
