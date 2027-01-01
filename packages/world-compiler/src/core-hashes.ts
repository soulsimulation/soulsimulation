// The core kit's hashes, one for each of CORE_KIT in its order. A def's hash is reckoned from all it says, its description and
// synonyms too, and the page reads neither: the page's build leaves those words out of the kit's files and writes here the
// hashes reckoned with them (apps/web/vite.config.ts `kitWords`), so a def has the same hash on the page as in a world.
// Empty everywhere else: the hash is then reckoned from the def itself.
export const CORE_HASHES: readonly string[] = [];
