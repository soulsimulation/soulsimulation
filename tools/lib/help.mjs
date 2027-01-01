// `--help` of a tool started by hand: prints the comment at the top of its file and ends. What a tool does and every form
// it takes stand there already; so there is one text, and a call for help never starts the tool's work.
//   if (isMain(import.meta.url)) { help(import.meta.url); ... }
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

/** The comment at the top of a file's text (`//` or `#`), without its marks and without the `#!` line. */
export function headComment(text) {
  const lines = text.split('\n'), out = [];
  if (lines[0].startsWith('#!')) lines.shift();
  for (const line of lines) { const m = /^(?:\/\/|#) ?(.*)$/.exec(line); if (!m) break; out.push(m[1]); }
  return out.join('\n').trimEnd();
}

/** When the first argument asks for help: prints the file's head comment and ends the process with 0.
 *  @param {string} url the tool's import.meta.url */
export function help(url) {
  if (!['--help', '-h'].includes(process.argv[2])) return;
  console.log(headComment(readFileSync(fileURLToPath(url), 'utf8')));
  process.exit(0);
}
