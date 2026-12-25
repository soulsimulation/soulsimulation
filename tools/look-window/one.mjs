// node one.mjs <world> [--mode before|after|bloom] [--out <folder>]
import { selfTest } from './self-test.mjs'; import { WORLDS } from './worlds.mjs';
const [name, ...args] = process.argv.slice(2); process.exit(await selfTest({ name, world: WORLDS[name], args: ['--out', process.env.LOOKS_OUT ?? 'pictures', ...args], say: console.log, folder: import.meta.url }));
