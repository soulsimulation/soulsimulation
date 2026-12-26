// #11140: the core library's words, each thing's description and its parameters' notes, are for who makes a world. No part of the page reads
// them, so its build leaves them out. A thing's hash is that of the whole thing: it was written down with its words (finished-library.ts), so
// this holds only where that does. desert.json and scenery.json stay whole: WorldMarsForkLand.ts hashes their things on the page.
import type { Plugin } from 'vite';

type Thing = { description?: string; params?: Record<string, { doc?: string }> };
/** A kit file's things without their words. An empty description stays, for the families that write theirs from another's. */
export const withoutWords = (things: readonly Thing[]): Thing[] => things.map((d) => ({ ...d, ...(d.description === undefined ? {} : { description: '' }),
  ...(d.params ? { params: Object.fromEntries(Object.entries(d.params).map(([k, { doc: _doc, ...p }]) => [k, p])) } : {}) }));
const KIT = /\/world-compiler\/src\/core-kit\/(?!desert|scenery)[\w-]+\.json$/;
export function libraryWords(): Plugin {
  return { name: 'souls-library-words', apply: 'build', enforce: 'pre', transform(code, id) {
    if (this.meta.watchMode || !KIT.test(id.replace(/\\/g, '/'))) return null;
    const things: unknown = JSON.parse(code); return Array.isArray(things) ? { code: JSON.stringify(withoutWords(things as Thing[])), map: null } : null;
  } };
}
