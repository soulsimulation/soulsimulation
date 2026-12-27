import { mkdirSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
const [root, out, name] = process.argv.slice(2);
const w = await import(pathToFileURL(`${root}/v2/tools/walk-gate/walk.mjs`));
mkdirSync(out, { recursive: true });
console.log(w.factsOf(w.templates(root).find((t) => t.name === name), out, root));
