// The indoor camera's code (interior.ts) is a file of its own: nothing it does shows before the map of the rooms has come
// from its worker. It is asked for when a camera is made, and until it is here the planner films as it does before that map.
import type { Interior } from './interior.ts';
import { loadAlone } from '../start/quietly.ts';
import { retryImport } from '../start/retry-import.ts';

type Code = typeof import('./interior.ts');
let code: Code | null = null, load: Promise<Code | null> | null = null;
/** It, once it is here; asked for if nobody has. One that did not come is asked for again by the next camera. */
export const loadIndoors = (from: () => Promise<Code> = () => import('./interior.ts')): Promise<Code | null> =>
  load ??= retryImport('Indoor camera', () => loadAlone(from)).then((m) => code = m, () => load = null);
/** Hands `then` a new indoor camera on `map`: now if the code is here, else when it has come. */
export function indoors(map: ConstructorParameters<Code['Interior']>[0], then: (it: Interior) => void): void {
  if (code) then(new code.Interior(map)); else void loadIndoors().then((m) => { if (m) then(new m.Interior(map)); });
}
