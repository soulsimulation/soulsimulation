// #11010: the core library, checked and hashed when the page is built. A def that breaks its schema stops the build, not the visitor.
// The finished form takes the place of the file that would build it, in the same bundle: a page cannot have one without the other.
import type { Plugin } from 'vite';
import { CORE_KIT } from '../../../packages/world-compiler/src/core-kit.ts';
import { finishLibrary } from '../../../packages/world-compiler/src/library.ts';

let made: string | null = null;
/** What the page gets in place of packages/world-compiler/src/core-library.ts: the kit as it is, and beside it what the check and the hashes gave. */
export const finishedLibraryCode = () => made ??= `import { CORE_KIT } from './core-kit.ts';\nimport { finishedLibrary } from './library.ts';\nexport const makeCoreLibrary = () => finishedLibrary(${JSON.stringify(finishLibrary('core', CORE_KIT))}, CORE_KIT);`;
/** Also for the workers' build. Not where the kit can change while this stands (the dev server, `vite build --watch`): there the page builds it itself. */
export function finishedCoreLibrary(): Plugin {
  return { name: 'souls-finished-library', apply: 'build', transform(_code, id) { return !this.meta.watchMode && /\/world-compiler\/src\/core-library\.ts$/.test(id.replace(/\\/g, '/')) ? { code: finishedLibraryCode(), map: null } : null; } };
}
