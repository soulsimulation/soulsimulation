// One local world of the checkout this file lies in: prints its page, stands until its input closes.
import { startOldPage } from '../playtest/arena/new-engine/old-page.mjs';
import { mkdirSync } from 'node:fs';
const [, , template, dir] = process.argv; mkdirSync(dir, { recursive: true });
const world = await startOldPage({ template, dir, pkg: process.env.V2_REPLICA_PKG, bin: process.env.V2_BIN, timeoutMs: 580_000, log: (l) => { if (/fail|error|refus/i.test(l)) console.error('world:', String(l).slice(0, 200)); } });
console.log(`PAGE ${world.page}`);
let gone = false; const down = async () => { if (gone) return; gone = true; await world.stop().catch(() => {}); process.exit(0); };
process.stdin.on('end', down).resume(); for (const s of ['SIGTERM', 'SIGINT']) process.on(s, down);
