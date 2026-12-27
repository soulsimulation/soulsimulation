// #11010: what `coreLibrary()` (library.ts) hands out, in a file of its own because the page's build puts another one in its place: there
// every def of the kit was checked and hashed when the page was built (apps/web/src/finished-library.ts), instead of on every visit, 0.45 s on a
// phone. Everybody else, tests, tools and servers, builds it here on first use.
import { CORE_KIT } from './core-kit.ts';
import { buildLibrary } from './library.ts';
import type { DefLibrary } from './model.ts';

export const makeCoreLibrary = (): DefLibrary => buildLibrary('core', CORE_KIT);
