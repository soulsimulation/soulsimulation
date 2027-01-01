// The planner of Follow (follow-page.ts) is a file of its own: until it is here, or without it, the old Follow films. It is asked for when the world
// opens; one that did not come is asked for again at the next press of Follow (#11100), and nobody is told: Follow works either way.
import { retryImport } from '../start/retry-import.ts';
type Code = typeof import('./follow-page.ts');
/** Asks for it now and hands it to `got`. Returns what each frame says to: whom Follow is on (null: nobody). Another Soul, or Follow pressed again, asks anew. */
export function followCode(got: (code: Code) => void, from: () => Promise<Code> = () => import('./follow-page.ts')): (on: string | null) => void {
  let asked = false, was: string | null = null;
  const ask = () => { if (asked) return; asked = true; void retryImport('Follow camera', from).then(got, () => { asked = false; }); };
  ask();
  return (on) => { if (on !== was) { was = on; if (on !== null) ask(); } };
}
