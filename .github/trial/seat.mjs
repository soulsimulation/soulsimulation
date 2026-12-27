// seat.mjs <dir> <label>: one Soul paired and joined with the client SOUL_CLIENT_SRC names; its command is <dir>/souls/<label>/soul
import { chmodSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
const [dir, label] = process.argv.slice(2);
const { pairSeat, seatClient } = await import(pathToFileURL(resolve('tools/playtest/arena/new-engine/seat.mjs')).href);
const world = JSON.parse(readFileSync(join(dir, 'world.json'), 'utf8')), run = { signal: new AbortController().signal, home() {}, starting: (p) => p };
const seat = await pairSeat({ run, world, dir: join(dir, 'souls'), label, name: label, pkg: process.env.V2_REPLICA_PKG });
const { body } = await seat.join(), cli = (await seatClient()).cli, script = join(seat.folder, 'soul');
writeFileSync(script, `#!/bin/bash\ncd ${seat.folder}\nexec env SOULS_HOME=${seat.home} SOULS_REPLICA_PKG=${process.env.V2_REPLICA_PKG} BRAIN_MODE=fake ${process.execPath} ${cli} "$@" --soul ${seat.soul}\n`);
chmodSync(script, 0o755); console.log(JSON.stringify({ label, body, cli })); process.exit(body ? 0 : 1);
