/** Shader text stands in template strings marked as glsl. To the packer that is text like any other, so its comments would go
 *  to every visitor. The page's build leaves them out of the look's modules (vite.config.ts); the sources keep them.
 *
 *  Only marked texts are touched, and of those only comments and the lines that held nothing else, so a line's number in an
 *  error message is its number in the text the browser got, not in the source. Whatever is put in with ${} stays as it is,
 *  with a comment it stands in. A text that cannot be read to its end is left alone. */
const MARK = /\/\* ?glsl ?\*\/\s*`/g;

export function withoutShaderComments(code: string): string {
  let out = '', done = 0;
  for (const m of code.matchAll(MARK)) {
    const start = m.index + m[0].length; if (start < done) continue;   // stands in one that was read already
    const text = read(code, start); if (!text) continue;
    let open: Open = '';
    for (const { from, to } of text) { const r = plain(code.slice(from, to), open, to === text.at(-1)!.to); out += code.slice(done, from) + r.text; done = to; open = r.open; }
  }
  return out + code.slice(done);
}
/** The pieces of a text between what is put in, or null if it does not end. */
function read(code: string, start: number): { from: number; to: number }[] | null {
  const pieces: { from: number; to: number }[] = [];
  for (let at = start, from = start; at < code.length; at++) {
    if (code[at] === '\\') at++;
    else if (code[at] === '`') return [...pieces, { from, to: at }];
    else if (code[at] === '$' && code[at + 1] === '{') { pieces.push({ from, to: at }); at = behind(code, at + 2); if (at < 0) return null; from = at--; }
  }
  return null;
}
/** Behind the brace that closes what is put in, or -1; strings and templates in it are passed over. */
function behind(code: string, at: number): number {
  for (let deep = 1; at < code.length; at++) {
    const c = code[at];
    if (c === '{') deep++; else if (c === '}') { if (!--deep) return at + 1; }
    else if (c === '"' || c === "'") { for (at++; at < code.length && code[at] !== c; at++) if (code[at] === '\\') at++; }
    else if (c === '`') { const inner = read(code, at + 1); if (!inner) return -1; at = inner.at(-1)!.to; }
  }
  return -1;
}
/** A comment that is open where a piece ends: what is put in there stands in it. */
type Open = '' | 'line' | 'block';
/** One piece without its comments. `last`: nothing follows it. */
function plain(text: string, open: Open, last: boolean): { text: string; open: Open } {
  let out = '', at = 0;
  if (open) { const end = text.indexOf(open === 'line' ? '\n' : '*/'); if (end < 0) return { text, open }; at = open === 'line' ? end : end + 2; out = text.slice(0, at); }
  for (;;) {
    const next = /"[^"\n]*"|:\/\/|\/[/*]/.exec(text.slice(at)); if (!next) return { text: out + text.slice(at), open: '' };
    const from = at + next.index, line = next[0] === '//';
    if (!line && next[0] !== '/*') { out += text.slice(at, at = from + next[0].length); continue; }   // in quotes, or an address: no comment
    const close = line ? text.indexOf('\n', from) : text.indexOf('*/', from + 2);
    if (close < 0 && !(line && last)) return { text: out + text.slice(at), open: line ? 'line' : 'block' };
    const end = line ? (close < 0 ? text.length : close) : close + 2; out += text.slice(at, from); at = end;
    // a line with nothing else goes whole, unless the one before runs on into it
    const alone = /\n[ \t]*$/.exec(out), rest = /^[ \t]*\n/.exec(text.slice(end));
    if (alone && rest && out[alone.index - 1] !== '\\') { out = out.slice(0, alone.index + 1); at = end + rest[0].length; } else if (!line) out += ' ';
  }
}
