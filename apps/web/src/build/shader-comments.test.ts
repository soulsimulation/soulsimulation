import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { withoutShaderComments } from './shader-comments.ts';

const G = '/* glsl */', T = '`', $ = '${';
const marked = (text: string) => `${G}${T}${text}${T}`;
void test('comments in a marked text go, with the lines that held nothing else; all else stays', () => {
  assert.equal(withoutShaderComments(`// the module's own\nconst A = ${marked('\n// what it does\nfloat a = 1.0; // one\n\t/* two\n lines */\nfloat b = a /* half */ / 2.0;\n')};\nconst B = ${T}x // not marked${T}; // stays\n`),
    `// the module's own\nconst A = ${marked('\nfloat a = 1.0; \nfloat b = a   / 2.0;\n')};\nconst B = ${T}x // not marked${T}; // stays\n`);
});
void test('two strokes in quotes or in an address are no comment', () => {
  const text = marked('\n#error "see // here"\n#pragma https://soul.game/a\nfloat a;\n'); assert.equal(withoutShaderComments(text), text);
});
void test('lines that begin with # keep their ends, and one that runs on is not joined to the line after a comment', () => {
  assert.equal(withoutShaderComments(marked('\n#define A 1 // one\n#define B \\\\\n// two\nfloat c;\n')), marked('\n#define A 1 \n#define B \\\\\n\nfloat c;\n'));
});
void test('what is put in is not touched, nor a comment it stands in', () => {
  const put = `${$}[1, 2].map((n) => ${T}f( ${$}n} ); // ${$}'}'}${T}).join('} // ')}`;
  for (const text of [`\n${put}\n`, `\n// up to ${$}N} metres // or so\nfloat a;\n`, `\n/** from ${$}A}\n * to ${$}B} // m */\nfloat a;\n`]) assert.equal(withoutShaderComments(marked(text)), marked(text));
  assert.equal(withoutShaderComments(marked(`x; // one\n${put}// two\n/* ${$}A} */ y; // three`)), marked(`x; \n${put}\n/* ${$}A} */ y; `));
});
void test('a text that does not end is left alone', () => { for (const text of [`${G}${T}float a; // one`, `${G}${T}float a; // one\n${$}b(`]) assert.equal(withoutShaderComments(text), text); });
void test('every shader text of the look says the same without its comments, word for word', () => {
  const look = new URL('../rendering/look/', import.meta.url), words = (s: string) => s.replace(/\/\*[\s\S]*?\*\/|(?<!:)\/\/[^\n]*/g, ' ').match(/\w+|[^\s\w]/g)!; let changed = 0, left = 0;
  for (const file of readdirSync(look, { recursive: true, encoding: 'utf8' }).filter((f) => /\.ts$/.test(f) && !/\.test\.ts$/.test(f))) {
    const was = readFileSync(new URL(file, look), 'utf8'), is = withoutShaderComments(was); if (is === was) continue;
    changed++; left += was.length - is.length; assert.deepEqual(words(is), words(was), file);
  }
  assert.ok(changed > 10 && left > 5000, `${changed} files, ${left} characters`);
});
